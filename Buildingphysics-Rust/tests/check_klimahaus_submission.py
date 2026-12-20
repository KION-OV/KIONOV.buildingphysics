"""Cross-check the submission drawings, model dimensions and both CAD files."""
import argparse
import csv
from collections import Counter, defaultdict
import json
import math
from pathlib import Path
import re
import unicodedata


def read(path):
    return json.loads(path.read_bytes())


def close(a, b, tol=1e-6):
    assert math.isfinite(a) and abs(a - b) <= tol, (a, b)


def xy(point):
    return point["x"], point["y"]


def entities(path):
    lines = path.read_text("ascii").splitlines()
    assert len(lines) % 2 == 0
    kind, values = None, {}
    for key, value in zip(lines[::2], lines[1::2]):
        if key == "0":
            if kind:
                yield kind, values
            kind, values = value, {}
        else:
            values[key] = value
    assert kind == "EOF"


def cad_text(s):
    s = unicodedata.normalize("NFKD", s.replace("°", " ").replace("·", "/"))
    s = s.replace("–", "-").replace("−", "-").upper()
    return " ".join(re.sub("[^A-Z0-9 /.,:+=()\\-]", " ", s.encode("ascii", "ignore").decode()).split())


def line_key(a, b):
    # The Plan document merges shared geometric edges at micrometre resolution.
    return tuple(sorted((tuple(round(x, 6) for x in a), tuple(round(x, 6) for x in b))))


def check_doc(folder, page):
    code = page["code"]
    unit = page["scale"] / 1000

    def model(q):
        return q["x"] * unit, (420 - q["y"]) * unit

    dxf = iter(entities(folder / f"{code}.dxf"))
    layers = set()
    for kind, attrs in dxf:
        if kind == "LAYER":
            layers.add(attrs["2"])
            if page.get("phase") and attrs["2"] in ("KH-KEEP", "KH-DEMO", "KH-NEW"):
                assert int(attrs["62"]) == {"KH-KEEP": 7, "KH-DEMO": 2, "KH-NEW": 1}[attrs["2"]]
        if kind == "SECTION" and attrs.get("2") == "ENTITIES":
            break
    expected = defaultdict(list)
    paths = [s for s in page["paths"] if s["stroke"] > 0]
    for s in paths:
        layer = {"KH-MARK": "KH-EXTEND", "KH-SLAB": "KH-OUTER",
                 "KH-ROOF": "KH-OUTER"}.get(s["layer"], s["layer"])
        kind, attrs = next(dxf)
        assert kind == "POLYLINE" and attrs["8"] == layer and layer in layers, (kind, layer)
        assert int(attrs["70"]) == int(s["closed"])
        pts = list(map(model, s["points"]))
        for x, y in pts:
            kind, attrs = next(dxf)
            assert kind == "VERTEX" and attrs["8"] == layer
            close(float(attrs["10"]), x)
            close(float(attrs["20"]), y)
        assert next(dxf)[0] == "SEQEND"
        if layer == "KH-TICK":
            continue
        dim = layer in ("KH-CHAIN", "KH-DIM", "KH-SIZE") and len(pts) == 2
        for a, b in zip(pts, pts[1:] + (pts[:1] if s["closed"] and not dim else [])):
            if dim or math.dist(a, b) >= .001 - 1e-8:
                expected[s["key"], layer, "dim" if dim else "line"].append((a, b))

    labels = sorted((c for c in page["captions"] if c["cad"]), key=lambda c: not c["mask"])
    ids = set()
    for c in labels:
        text = cad_text(c["text"])
        if not text:
            continue
        kind, attrs = next(dxf)
        assert kind == "TEXT" and attrs["8"] == "KH-ID" and attrs["1"] == text, (kind, attrs, text)
        assert float(attrs["40"]) > 0 and int(attrs["72"]) == int(c["centre"])
        x, y = model(c["at"])
        for xk, yk in (("10", "20"), ("11", "21")):
            close(float(attrs[xk]), x)
            close(float(attrs[yk]), y)
        if c["mask"]:
            ids.add((c["key"], text))
    assert next(dxf)[0] == "ENDSEC" and not list(dxf)

    items = read(folder / "KIONOV.plan" / f"{code}.json")["items"]
    doc = {item["id"]: item for item in items}
    assert len(doc) == len(items) and 0 < len(doc) <= 20000
    links = read(folder / f"{code}-IDs.json")
    assert set(doc) == {row["item"] for row in links}
    found, actual = set(), defaultdict(list)
    for link in links:
        item = doc[link["item"]]
        assert item["kind"] in ("line", "dim")
        if link["layer"] == "KH-ID":
            found.add((link["source"], link["text"]))
        else:
            ends = [(item[k]["x"], -item[k]["y"]) for k in ("a", "b")]
            actual[link["source"], link["layer"], item["kind"]].append(ends)
    assert ids <= found, ids - found
    assert expected.keys() == actual.keys(), (expected.keys() ^ actual.keys())
    for key, segments in expected.items():
        first = Counter(line_key(*v) for v in segments)
        other = Counter(line_key(*v) for v in actual[key])
        if first != other:
            # At a rounding boundary the surviving edge can be the adjacent
            # shape's edge. Match by actual distance, not just string output.
            assert len(segments) == len(actual[key]), key
            candidates = list(actual[key])
            for a, b in segments:
                pos = next((i for i, (c, d) in enumerate(candidates)
                            if min(max(math.dist(a, c), math.dist(b, d)),
                                   max(math.dist(a, d), math.dist(b, c))) < 2e-6), None)
                assert pos is not None, (key, a, b)
                candidates.pop(pos)
    return len(items)


def check_pdf(file, pages):
    import fitz

    with fitz.open(file) as pdf:
        assert len(pdf) == len(pages)
        for page, data in zip(pdf, pages):
            close(page.rect.width * 25.4 / 72, 594, .001)
            close(page.rect.height * 25.4 / 72, 420, .001)
            spans = [s for b in page.get_text("dict")["blocks"] if "lines" in b
                     for row in b["lines"] for s in row["spans"]]
            expected = Counter(c["text"] for c in data["captions"])
            actual = Counter(c["text"] for c in spans)
            assert expected == actual, (expected - actual, actual - expected)
            for i, s in enumerate(spans):
                rect = fitz.Rect(s["bbox"])
                assert page.rect.contains(rect), s["text"]
                for other in spans[:i]:
                    common = rect & fitz.Rect(other["bbox"])
                    assert common.is_empty or min(common.width, common.height) < 0.9, (
                        s["text"], other["text"], common)
            drawings = page.get_drawings()
            assert len(drawings) >= len(data["paths"])
            # Check every printed vector bounding box in millimetres. This also
            # catches an A4 origin slipping back into the A2 page transform.
            for path, drawing in zip(data["paths"], drawings):
                xs, ys = zip(*(xy(p) for p in path["points"]))
                for mm, pt in zip((min(xs), min(ys), max(xs), max(ys)), drawing["rect"]):
                    close(mm, pt * 25.4 / 72, .002)
                if data.get("phase") and path["ink"] in ("Keep", "Remove", "Build"):
                    rgb = {"Keep": (20, 20, 20), "Remove": (241, 183, 0), "Build": (214, 14, 15)}
                    assert drawing["color"] and all(abs(x*255-y) < 1 for x, y in zip(drawing["color"], rgb[path["ink"]]))

def check_decks(folder, pages, exterior):
    """Measure each deck in paper coordinates, independently of the 3D view."""
    with (folder / "Flaechenplaene" / "Decken.csv").open("r", encoding="utf-8-sig", newline="") as src:
        ledger = {(int(r["floor"]), r["id"]): r for r in csv.DictReader(src, delimiter=";")}
    for p in pages:
        for deck in p["decks"]:
            level, id_ = deck["floor"], deck["id"]
            assert level in p["floors"] and deck["key"] == f"deck/{level}/{id_}"
            row = ledger.pop((level, id_))
            assert row["source"] == deck["source"]
            for name in ("share", "slope_deg", "projection_m2", "model_m2"):
                if row[name]:
                    close(float(row[name]), deck[name])
                else:
                    assert deck[name] is None
            shapes = [s for s in p["paths"] if s["key"] == deck["key"] and s["closed"]]
            basis = deck["basis"]
            if basis in ("unlocated", "partial"):
                assert not shapes and "decks" in p["notices"]
                if basis == "partial":
                    assert deck["share"] is not None and 0 < deck["share"] < 1
                continue
            assert shapes and basis in ("axis", "interior", "exterior")
            assert (basis == "exterior") == exterior
            projected = 0.
            for s in shapes:
                assert s["layer"] in ("KH-AREA", "KH-VOID")
                points = list(map(xy, s["points"]))
                cross = sum(a[0]*b[1] - b[0]*a[1] for a, b in zip(points, points[1:] + points[:1]))
                projected += (1 if s["layer"] == "KH-AREA" else -1) * abs(cross) / 2
            measured = projected * (p["scale"]/1000)**2
            close(measured, deck["projection_m2"], .00006)
            if row["equal"] == "true":
                close(measured / math.cos(math.radians(deck["slope_deg"])), deck["model_m2"], .00012)
    assert not ledger, list(ledger)[:3]


def check_timber(folder, data, book, sample):
    pages = [p for p in book["pages"] if p.get("timber")]
    assert bool(pages) == ("timber" in book)
    if not pages:
        assert not sample
        return
    report = book["timber"]
    rows = {r["floor"]: r for r in report["floors"]}
    assert len(rows) == len(report["floors"]) and set(rows) == set(map(int, data["floors"]))
    assert report["open"] == len(report["unknown"]) + sum(r["kind"] is None for r in rows.values())
    for i, row in rows.items():
        close(row["area_m2"], data["floors"][str(i)]["contour_m2"])
        assert row["kind"] in ("above", "underground", None)
        if row["outdated"]:
            assert row["kind"] is None
    total = sum(r["area_m2"] for r in rows.values() if r["kind"] == "above")
    if report["open"] or not total:
        assert report["above_m2"] is None
    else:
        close(report["above_m2"], total)
    if report["entered_m2"] is None or report["above_m2"] is None:
        assert report["difference_m2"] is None
    else:
        close(report["difference_m2"], report["entered_m2"] - total)
    if sample:
        assert not report["confirmed"] and report["entered_m2"] is None
        assert sorted(rows) == [0, 1]
        assert rows[1]["kind"] == "above"
        if data["case"] == "A":
            assert rows[0]["kind"] is None and report["open"] == 1
        else:
            assert data["case"] == "B" and rows[0]["kind"] == "above"
            close(total, 190.6592)
    views = {v["code"]: v for v in data["views"]}
    gross = {f["code"]: f for f in read(folder/"Flaechenplaene/Flaechen.json")["floors"]}
    plan = {f"KH-02-{n}": n for n in rows}
    panels = defaultdict(dict)
    measurements = 0
    for p in pages:
        assert p["scale"] == 100 and not p["decks"]
        assert [x["code"] for x in p["timber"]] == [x["code"] for x in p["links"]]
        assert "view" not in p["notices"]
        assert any(c["text"] == "1 : 100" for c in p["captions"])
        assert any(c["text"] == "3 m" for c in p["captions"])
        if sample:
            assert "timber-area" in p["notices"] and (("levels" in p["notices"]) == (data["case"] == "A"))
        paths = [s for s in p["paths"] if s["layer"] not in ("KH-FRAME", "KH-LEADER")]
        for pane, link in zip(p["timber"], p["links"], strict=True):
            code = pane["code"]
            col, row, nx, ny = (pane[k] for k in ("column", "row", "columns", "rows"))
            assert 0 < col <= nx and 0 < row <= ny and not pane["omitted"]
            assert (col, row) not in panels[code]
            panels[code][col, row] = pane
            x, y, w, h = pane["frame_mm"]
            u, v, a, b = pane["window_m"]
            fx, fy, fw, fh = link["rect_mm"]
            assert fx-1e-7 <= x < x+w <= fx+fw+1e-7 and fy < y < y+h < fy+fh
            assert 0 < 10*a <= w+1e-6 and 0 < 10*b <= h+1e-6
            def in_panel(path):
                return all(x-1e-6 <= q["x"] <= x+w+1e-6 and y-1e-6 <= q["y"] <= y+h+1e-6
                           for q in path["points"])
            ink = [s for s in paths if in_panel(s)]
            paths = [s for s in paths if not in_panel(s)]
            if code in views:
                assert pane["floor"] is None and code in p["views"]
                keep = {"KH-WALL", "KH-ZONE", "KH-COLD", "KH-OUTER", "KH-CLEAR", "KH-SLAB",
                        "KH-ROOF", "KH-RIDGE", "KH-WINDOW", "KH-DOOR"}
                source = [s for s in views[code]["shapes"] if s["layer"] in keep]
            elif code in plan:
                n = plan[code]
                assert pane["floor"] == n and n in p["floors"]
                keep = {"KH-ZONE", "KH-COLD", "KH-OUTER", "KH-WALL", "KH-STEP", "KH-STAIR",
                        "KH-FLIGHT", "KH-VOID", "KH-CLEAR", "KH-DORMER", "KH-EXTEND", "KH-CHAIN",
                        "KH-MARK", "KH-SIZE", "KH-NORTH", "KH-CUT", "KH-WINDOW", "KH-DOOR"}
                source = [s for s in data["shapes"] if s["floor"] == n and s["layer"] in keep]
            else:
                f = gross[code]
                n = f["floor"]
                assert pane["floor"] == n and n in p["floors"]
                source = [s for s in f["shapes"] if s["layer"] in {"KH-OUTER", "KH-ADJ", "KH-VOID"}]
                source += [s for s in data["shapes"] if s["floor"] == n and s["layer"] == "KH-CLEAR"]
                for piece in f["pieces"]:
                    strip = piece["strip"]
                    loop = [{"x": strip["x"+str(i)], "y": strip["bottom"][i]} for i in (0, 1)]
                    loop += [{"x": strip["x"+str(i)], "y": strip["top"][i]} for i in (1, 0)
                             if strip["top"][i] - strip["bottom"][i] > 1e-8]
                    source.append(dict(key=f'area/{n}/{piece["id"]}', points=loop, closed=True, layer="KH-AREA"))
            # Undo the 1:100 transform. Compare against source vertices rather
            # than coordinates copied from the file used to render the PDF.
            if nx * ny == 1:
                assert pane["overlap_m"] == 0 and len(ink) == len(source) > 0, (code, len(ink), len(source))
                for path in ink:
                    actual = [(u+a/2+(px-x-w/2)/10, v+b/2-(py-y-h/2)/10) for px, py in map(xy, path["points"])]
                    def same(s):
                        return (all(s[k] == path[k] for k in ("key", "layer", "closed")) and
                                len(actual) == len(s["points"]) and
                                all(math.dist(a, xy(b)) < 1e-6 for a, b in zip(actual, s["points"])))
                    i = next((i for i, s in enumerate(source) if same(s)), None)
                    assert i is not None, (code, path["key"], path["layer"], actual[:2])
                    source.pop(i)
                    measurements += len(actual)
            else:
                assert pane["overlap_m"] == 1 and not sample
        assert not paths, (p["code"], paths[:1])
    assert set(panels) == set(views) | set(gross) | set(plan)
    if sample:
        assert len(pages) == 2 and {"KH-04-A", "KH-04-B"} <= set(panels)
        for left, right in [("KH-05-02", "KH-05-03"), ("KH-05-05", "KH-05-04")]:
            x, y, w, h = panels[left][1, 1]["frame_mm"]
            r, t, _, height = panels[right][1, 1]["frame_mm"]
            close(x+w, r)
            close(y, t)
            close(h, height)
    for group in panels.values():
        for (i, j), part in group.items():
            assert len(group) == part["rows"] * part["columns"]
            u, v, a, b = part["window_m"]
            if i > 1:
                x, _, w, _ = group[i-1, j]["window_m"]
                close(x + w - u, 1.)
            if j > 1:
                close(v + b - group[i, j-1]["window_m"][1], 1.)
    print("BP-TIMBER", folder.name, len(pages), len(panels), measurements, report["open"], "OK")


def check_phases(folder, book):
    """Project every KH-22/23 segment back to metres and account for every row."""
    source = folder / "Bauphasen/Bauphasen.json"
    pages = [p for p in book["pages"] if p.get("phase")]
    if not source.exists():
        assert not pages
        return
    sheets = {s["code"]: s for s in read(source)}
    assert sheets and set(sheets) == {p["phase"]["code"] for p in pages}
    values = {"KH-KEEP": "Keep", "KH-DEMO": "Remove", "KH-NEW": "Build"}
    progress = Counter()
    notes = defaultdict(list)
    points = 0
    for p in pages:
        pane = p["phase"]
        code = pane["code"]
        src = sheets[code]
        assert all(pane[k] == src[k] for k in ("code", "title", "legend", "floor"))
        assert not any(p.get(k) for k in ("components", "timber", "floors", "views", "decks"))
        link, = p["links"]
        assert link["code"] == code and link["title"] == src["title"]
        u, v, a, b = pane["world_m"]
        x, y, w, h = pane["body_mm"]
        coords = [xy(q) for s in src["shapes"] for q in s["points"]]
        xs, ys = zip(*coords)
        for actual, expected in zip((u, v, a, b), (min(xs), min(ys), max(xs)-min(xs), max(ys)-min(ys))):
            close(actual, expected)
        shapes = [s for s in p["paths"] if s["layer"] in (*values, "KH-NORTH")]
        for actual, expected in zip(shapes, src["shapes"], strict=True):
            for key in ("key", "layer", "closed"):
                assert actual[key] == expected[key]
            if actual["layer"] in values:
                assert actual["ink"] == values[actual["layer"]]
            assert actual["stroke"] > 0
            k = p["scale"] / 1000
            for (px, py), ref in zip(map(xy, actual["points"]), expected["points"], strict=True):
                assert x <= px <= x+w and y <= py <= y+h
                close(u+a/2+(px-x-w/2)*k, ref["x"])
                close(v+b/2-(py-y-h/2)*k, ref["y"])
                points += 1
        labels = Counter(c["text"] for c in p["captions"] if c["mask"])
        if "labels" not in p["notices"]:
            assert labels == Counter(s["label"] for s in src["shapes"] if s["label"])
        start, end = pane["start"], pane["end"]
        assert start == progress[code] <= end <= pane["total"] == len(src["rows"])
        progress[code] = end
        notes[code].extend(pane["notes"])
        rows = [c["text"] for c in p["captions"] if c["key"].startswith(code + "/")]
        assert rows == [t for row in src["rows"][start:end] for t in row]
        head = [c["text"] for c in p["captions"] if c["key"] == code]
        assert pane["title"] in head and all(t in head for t in pane["notes"])
        if start < end:
            assert all(t in head for t in src["header"])
    for code, s in sheets.items():
        assert progress[code] == len(s["rows"])
        assert " ".join(" ".join(s["info"]).split()) in " ".join(notes[code])
    print("BP-PHASE-A2", folder.name, len(pages), points, sum(progress.values()), "OK")


def check(folder, pdf=False, timber=False):
    data = read(folder / "Modell.json")
    target = folder / "Einreichplan"
    book = read(target / "Plan.json")
    assert book["schema"] == "kionov.klimahaus.submission/1"
    for dest, key in (("model", "fingerprint"), ("project", "project"), ("variant", "case"),
                      ("revision", "revision"), ("north_deg", "north_deg"), ("north_assumed", "north_assumed")):
        assert book[dest] == data.get(key), (dest, key)
    assert book["exterior"] == (data.get("exterior") is not None)
    if book["confirmed"]:
        assert book["exterior"]
    t = data["totals"]
    for field, key in (("area_m2", "contour_m2"), ("volume_m3", "contour_m3"),
                       ("vertical_m2", "wall_m2"), ("horizontal_m2", "horizontal_m2")):
        close(book[field], t[key])
        close(book[field], sum(q[key] for q in data["floors"].values()))
    close(book["envelope_m2"], t["wall_m2"] + t["horizontal_m2"])
    pages = book["pages"]
    assert pages and (folder / "Einreichplan.pdf").is_file()
    check_timber(folder, data, book, timber)
    check_phases(folder, book)
    overview = [p for p in pages if not p.get("timber") and not p.get("phase")]
    assert [level for p in overview for level in p["floors"]] == sorted(map(int, data["floors"]))
    assert {v for p in overview for v in p["views"]} == {v["code"] for v in data["views"]}
    docs = {p.stem for p in folder.rglob("KH-*.dxf")}
    items = 0
    for idx, p in enumerate(pages):
        assert p["code"] == f"KH-00-{idx+1:02d}"
        assert p["size_mm"] == [594, 420] and p["scale"] > 0
        assert p["paths"] and p["captions"]
        codes = {link["code"] for link in p["links"]}
        assert set(p["views"]) <= codes and codes <= docs, codes - docs
        for link in p["links"]:
            x, y, w, h = link["rect_mm"]
            assert 0 < x < x+w < 594 and 0 < y < y+h < 420 and link["title"]
        labels = {q["text"] for q in p["captions"] if q["mask"]}
        for level in ([] if p.get("timber") else p["floors"]):
            assert {f"KH-02-{level}", f"KH-03-{level}"} <= codes
            ids = {s["id"] for s in data["surfaces"] if s["floor"] == level}
            if "labels" not in p["notices"] and "outline" not in p["notices"]:
                if "decks" in p["notices"]:
                    ids = {id_ for id_ in ids if not id_.startswith("D-")}
                assert ids <= labels, (level, ids - labels)
        for path in p["paths"]:
            assert path["key"] and len(path["points"]) >= 2
            assert all(0 <= q["x"] <= 594 and 0 <= q["y"] <= 420 for q in path["points"])
            if path["layer"] == "KH-SIZE":
                matched = [sh for sh in data["shapes"]
                           if sh["layer"] == "KH-SIZE" and sh["key"] == path["key"]]
                if matched:
                    a, b = map(xy, path["points"])
                    length = math.dist(a, b) * p["scale"] / 1000
                    close(length, math.dist(*map(xy, matched[0]["points"])))
        for text in p["captions"]:
            assert 0 < text["at"]["x"] < 594 and 0 < text["at"]["y"] < 420
        items += check_doc(target, p)
    check_decks(folder, pages, book["exterior"])
    if pdf:
        check_pdf(folder / "Einreichplan.pdf", pages)
    print("BP-SUBMISSION", folder.name, len(pages), sum(len(p["links"]) for p in pages),
          items, round(book["area_m2"], 3), round(book["volume_m3"], 3), "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plans", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--timber", action="store_true", help="Require the two illustrative N3H variants")
    args = parser.parse_args()
    variants = sorted(args.plans.glob("V[0-9]*"))
    assert variants
    for variant in variants:
        check(variant, args.pdf, args.timber)
