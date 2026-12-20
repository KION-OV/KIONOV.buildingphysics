"""Verify original personal-detail pictures against the schedule and A3 vector plots."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re
import struct


def geometry_slot(d):
    layers = {s["layer"] for s in d["shapes"]}
    if "KH-OPEN" not in layers:
        if d["kind"] in {"sill", "jamb"} and {"KH-FRAME", "KH-WINDOW"} <= layers:
            return "2"
        if d["kind"] == "ground" and "KH-SOIL" in layers:
            return "9"
        if d["kind"] == "roof":
            for shape in d["shapes"]:
                if not shape["closed"] or not shape["label"].startswith("B"):
                    continue
                pts = shape["points"]
                if any(min(abs(q[a] - p[a]) for a in ("x", "y")) > 1e-6 for p, q in zip(pts, pts[1:])):
                    return "5"
    return ""


def jpeg(data):
    assert data.startswith(b"\xff\xd8\xff\xe0") and data.endswith(b"\xff\xd9")
    assert data[6:11] == b"JFIF\0"
    assert struct.unpack_from(">BHH", data, 13) == (1, 508, 508)
    start = data.index(b"\xff\xc0")
    assert struct.unpack_from(">BHHB", data, start + 4) == (8, 1600, 2200, 3)


def pages(folder):
    import fitz

    doc = fitz.open(folder / "Anschluesse.pdf")
    out = {}
    for page in doc:
        if page.rect.width < 1100:
            continue
        codes = set(re.findall(r"\bKH-(?:09|10|11|12)-\d+\b", page.get_text()))
        assert len(codes) == 1
        key = codes.pop()
        assert key not in out
        out[key] = page
    return doc, out


def compare(file, page):
    """Compare pixels and both directions of dark stroke coverage on the entire cut."""
    import fitz
    import numpy as np
    from PIL import Image

    # Logical picture origin in A3 print points. Do not compare the two different legends.
    with Image.open(file) as jpg:
        assert jpg.mode == "RGB" and jpg.size == (2200, 1600)
        data = np.asarray(jpg)
    assert (data[:, :930, 0] < 110).sum() > 3500
    cut = data[84:1516, 988:2160]
    vector = page.get_pixmap(matrix=fitz.Matrix(2, 2), clip=fitz.Rect(574, 62, 1160, 778), alpha=False)
    ref = np.frombuffer(vector.samples, dtype=np.uint8).reshape((vector.height, vector.width, 3))
    assert cut.shape == ref.shape
    error = np.abs(cut.astype(np.int16) - ref).mean()
    assert error < 4.0, (file, error)

    def check(a, b):
        # Allow one pixel either side for subpixel rasterization and JPEG quantisation.
        ink = (a.max(axis=2) < 112)
        assert ink.sum() > 300
        dark = np.pad(b.max(axis=2) < 172, 1)
        near = np.logical_or.reduce([dark[y:y+len(a), x:x+a.shape[1]] for x in range(3) for y in range(3)])
        ratio = (ink & near).sum() / ink.sum()
        assert ratio > .965, (file, ratio)
        return ratio

    return error, min(check(cut, ref), check(ref, cut))


def verify(folder, output, args, guide):
    source = json.loads((folder / "Anschluesse/Anschluesse.json").read_bytes())
    drawings = {d["code"]: d for d in source["details"]}
    if args.pdf:
        pdf, plots = pages(folder)
        assert plots.keys() == {code for code, d in drawings.items() if d["shapes"]}
    csv_file = output / "WB-Liste.csv"
    with csv_file.open(encoding="utf-8-sig", newline="") as stream:
        header, *rows = csv.reader(stream, delimiter=";")
    assert len(header) == 14 and len(rows) == len(drawings)
    assert header[:2] == (["Dettaglio", "Tipo"] if args.it else ["Detail", "Typ"])
    files = {csv_file}
    counts = Counter()
    quality = []
    for row in rows:
        code, name, slot, state, relative, sha, ids, length, parts, variant, rev, model, phase, link = row
        d = drawings.pop(code)
        assert d["name"] == name
        assert variant == source["variant"] and rev == source["revision"]
        assert model == source["model"] and link == guide
        assert parts == " | ".join(d["parts"])
        assert abs(float(length.replace(",", ".")) - d["length"]) < 1e-6
        assert ids.split(" | ") == [q["id"] for q in source["lines"] if q["detail"] == code]
        assert len(ids.split(" | ")) == d["count"]
        if args.example:
            assert phase == ("Esempio" if args.it else "Beispiel")
        if not d["shapes"]:
            assert not (relative or sha or slot)
            continue
        assert slot == geometry_slot(d), (code, slot, d["kind"])
        expected = f"Det._H_{int(slot):03}.jpg" if slot else f"{code}.jpg"
        assert relative == f"{code}/{expected}", relative
        if slot:
            assert state == ("Verificare proposta" if args.it else "Vorschlag prüfen")
        else:
            assert state == ("Senza associazione" if args.it else "Ohne Zuordnung")
        jpg = output / relative
        assert jpg not in files
        files.add(jpg)
        data = jpg.read_bytes()
        assert hashlib.sha256(data).hexdigest() == sha
        jpeg(data)
        if args.pdf:
            quality.append(compare(jpg, plots.pop(code)))
        counts[slot or "-"] += 1
    assert not drawings
    assert files == {f for f in output.rglob("*") if f.is_file()}
    if args.example:
        assert counts["2"] >= 2 and counts["9"] >= 2 and counts["-"] > 0
    if args.pdf:
        assert not plots
        pdf.close()
    print("BP-WB", folder.name, len(rows), sorted(counts.items()),
          round(max((e for e, _ in quality), default=0), 3),
          round(min((v for _, v in quality), default=1), 5), "OK")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plans", type=Path)
    parser.add_argument("pictures", type=Path)
    parser.add_argument("--it", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--example", action="store_true")
    args = parser.parse_args()
    # Guide URL is independent of the installed workbook or internet access.
    guide = "https://www.klimahaus.it/de/vorlage-excel-zu-den-details-des-klimahaus-katalogs-beispiele-gaengiger-bauteilanschluesse--10-1193.html"
    variants = {p.name for p in args.plans.glob("V[0-9]*") if p.is_dir()}
    assert variants and variants == {p.name for p in args.pictures.iterdir()}
    for name in sorted(variants):
        verify(args.plans / name, args.pictures / name, args, guide)


if __name__ == "__main__":
    main()
