"""Audit mixed-format KlimaHaus detail books against the model in metres."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import re

PT = 72 / 25.4
WIDTH = 420 * PT
HEIGHT = 297 * PT


def model(folder):
    doc = json.loads((folder / "Anschluesse" / "Anschluesse.json").read_bytes())
    all_codes = {item["code"]: item for item in doc["details"]}
    assert len(all_codes) == len(doc["details"])
    for line in doc["lines"]:
        assert line["detail"] in all_codes
    return doc, {k: v for k, v in all_codes.items() if v["shapes"]}


def media(folder, items):
    raw = (folder / "Anschluesse.pdf").read_bytes()
    sizes = Counter()
    for w, h in re.findall(rb"/MediaBox\s*\[0 0 ([\d.]+) ([\d.]+)\]", raw):
        if abs(float(w) - WIDTH) < .02 and abs(float(h) - HEIGHT) < .02:
            sizes["A3"] += 1
        else:
            assert abs(float(w) - 595) < .02 and abs(float(h) - 842) < .02
            sizes["A4"] += 1
    assert sizes["A3"] == len(items) and sizes["A4"] > 0, (folder, sizes, len(items))
    return sizes


def check_insets(page, doc, section, text, paths):
    code = section["code"]
    ids = {e["id"] for e in doc["lines"] if e["detail"] == code}
    plans = [p for p in doc["positions"] if set(p["ids"]) & ids]
    references = {section["span"]["peer"]} if section.get("span") else set()
    assert set(re.findall(r"\bJ-\d+\b", text)) == ids | references, (code, ids, references)
    assert set(re.findall(r"\bKH-08-[\d-]+", text)) == {p["code"] for p in plans}, code
    frames = sorted((p["rect"] for p in paths
                     if p["fill"] and abs(p["fill"][0] - .981) < .001
                     and p["rect"].x0 < 560 and p["rect"].height > 90),
                    key=lambda r: r.x0)
    assert len(frames) == len(plans), (code, frames)
    orange = [p["items"][0] for p in paths if p["color"] and p["rect"].x0 < 562
              and abs(p["color"][0] - .55) < .001 and p["items"][0][0] == "l"]
    # Reconstruct the model-to-paper transform for each unscaled plan.
    # An entire selected edge and all eight sides of every node marker
    # must appear in orange. No unrelated positions may be highlighted.
    for rect, plan in zip(frames, plans, strict=True):
        shapes = [s for s in plan["shapes"] if s["key"] in ids
                  or s["layer"] not in ("KH-LEADER", "KH-EDGE", "KH-TAG", "KH-POINT")]
        xx = [p["x"] for s in shapes for p in s["points"]]
        yy = [p["y"] for s in shapes for p in s["points"]]
        k = min((rect.width - 23) / (max(xx) - min(xx)), (rect.height - 47) / (max(yy) - min(yy)))
        def xy(p):
            x = (rect.x0 + rect.x1) / 2 + (p["x"] - (min(xx) + max(xx)) / 2) * k
            y = (rect.y0 + rect.y1) / 2 + 9 - (p["y"] - (min(yy) + max(yy)) / 2) * k
            return x, y
        for s in shapes:
            if s["layer"] not in ("KH-POINT", "KH-EDGE"):
                continue
            pts = list(map(xy, s["points"]))
            for a, b in zip(pts, pts[1:] + (pts[:1] if s["closed"] else [])):
                index = next((i for i, (_, u, v) in enumerate(orange)
                              if math.dist(a, u) < .035 and math.dist(b, v) < .035), None)
                assert index is not None, (code, plan["code"], s["key"], a, b)
                orange.pop(index)
    assert not orange, (code, orange[:2])


def check_materials(page, paths, section, transform):
    # Captions can lie outside thin coats, but the end dot must stay inside.
    def inside(anchor, points):
        x, y = anchor
        return sum((ay > y) != (by > y) and
                   x < ax + (bx - ax) * (y - ay) / (by - ay)
                   for (ax, ay), (bx, by) in zip(points, points[1:] + points[:1], strict=True)) % 2
    labels = [((a + c) / 2, (b + d) / 2, text)
              for a, b, c, d, text, *_ in page.get_text("words") if a > 566 and 60 < b < 780]
    leaders = [p["items"][0][1:] for p in paths if p["rect"].x0 > 566 and p.get("width")
               and abs(p["width"] - .52) < .02 and len(p["items"]) == 1
               and p["items"][0][0] == "l"]
    dots = [((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2) for p in paths
            if (r := p["rect"]).x0 > 566 and p.get("fill")
            and abs(r.width - 2) < .015 and abs(r.height - 2) < .015]
    for shape in section["shapes"]:
        if not (shape["closed"] and shape["label"]):
            continue
        polygon = list(map(transform, shape["points"]))
        found = False
        for x, y, name in labels:
            if name != shape["label"]:
                continue
            if inside((x, y), polygon):
                found = True
                break
            if any(math.dist(end, (x, y)) < .8 and inside(start, polygon)
                   and any(math.dist(start, dot) < .02 for dot in dots)
                   for start, end in leaders):
                found = True
                break
        assert found, (section["code"], shape["label"], shape["layer"])


def check_page(page, doc, items, scales, compact_example):
    import fitz
    text = page.get_text()
    codes = set(re.findall(r"\bKH-(?:09|10|11|12)-\d+\b", text))
    assert len(codes) == 1, (page.number, codes)
    code = codes.pop()
    section = items.pop(code)
    match = re.search(r"1\s*:\s*(\d+(?:,\d+)?)", text)
    assert match and "A3" in text and "100 %" in text, (code, text[:400])
    scale = float(match[1].replace(",", "."))
    assert scale > 0
    scales[scale] += 1
    if compact_example:
        assert scale <= 10, (code, scale)
    paths = page.get_drawings()
    if compact_example:
        check_insets(page, doc, section, text, paths)
    boxes = []
    for p in paths:
        x0, y0, x1, y1 = p["rect"]
        if x0 < 566:
            continue
        assert x1 <= WIDTH - 15 and 14 <= y0 <= y1 <= HEIGHT - 13, (code, p["rect"])
        boxes.append(p["rect"])
    # The scale bar is 100 mm in model units.
    assert any(abs(b.width * scale / PT - 100) < 0.1 and b.height < .01
               and b.y0 < 60 for b in boxes), code
    points = [p for shape in section["shapes"] for p in shape["points"]]
    k = PT * 1000 / scale
    def middle(axis):
        return (max(p[axis] for p in points) + min(p[axis] for p in points)) / 2
    mx, my = middle("x"), middle("y")
    def position(p):
        return (867 + (p["x"] - mx) * k, 420 - (p["y"] - my) * k + page.rect.height - 842)
    if compact_example:
        check_materials(page, paths, section, position)
    for shape in section["shapes"]:
        xy = list(map(position, shape["points"]))
        xx, yy = zip(*xy)
        wanted = (min(xx), min(yy), max(xx), max(yy))
        index = next((i for i, b in enumerate(boxes)
                      if max(abs(x - y) for x, y in zip(b, wanted, strict=True)) < .02), None)
        assert index is not None, (code, shape["layer"], wanted)
        boxes.pop(index)
    expected = Counter(s["label"] for s in section["shapes"] if s.get("label"))
    labels = Counter()
    occupied = []
    for block in page.get_text("dict")["blocks"]:
        for line in block.get("lines", []):
            for span in line["spans"]:
                box = fitz.Rect(span["bbox"])
                if box.x0 < 562:
                    assert box.x1 < 564, (code, span["text"])
                    continue
                assert box.x1 <= WIDTH - 15 and 12 <= box.y0 <= box.y1 <= HEIGHT - 12
                assert "…" not in span["text"], (code, span["text"])
                if 60 < (box.y0 + box.y1) / 2 < 780:
                    labels[span["text"].strip()] += 1
                for other, value in occupied:
                    cut = box & other
                    assert cut.is_empty or min(cut.width, cut.height) < .65, (
                        code, value, span["text"], cut)
                occupied.append((box, span["text"]))
    assert not expected - labels, (code, expected - labels)
    return len(section["shapes"])


def check(folder, pdf, compact_example):
    doc, items = model(folder)
    sizes = media(folder, items)
    scales = Counter()
    paths = 0
    if pdf:
        import fitz
        with fitz.open(folder / "Anschluesse.pdf") as document:
            for page in document:
                if page.rect.width > 600:
                    paths += check_page(page, doc, items, scales, compact_example)
        assert not items, sorted(items)
    print("BP-DETAIL-PRINT", folder.name, sizes["A4"], sizes["A3"], paths, dict(scales), "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plans", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--compact-example", action="store_true",
                        help="Require 1:10 or larger on the small Haus am Hof sections")
    args = parser.parse_args()
    variants = sorted(args.plans.glob("V[0-9]*"))
    assert variants
    for variant in variants:
        check(variant, args.pdf, args.compact_example)
