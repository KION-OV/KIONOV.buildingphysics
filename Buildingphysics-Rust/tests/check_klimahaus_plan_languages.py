"""Compare the DE/IT work plans of the same synthetic R or A.11 study.

Read every DXF entity in drawing order, allowing translated text and a
consistent translation of layer names. Coordinates, measurements, units,
text placement and identifiers must remain unchanged.
"""
import argparse
from collections import Counter
from pathlib import Path

from check_klimahaus_plan_set import inside, previews, read, verify


def records(path):
    lines = path.read_bytes().splitlines()
    assert len(lines) % 2 == 0
    pairs = list(zip(lines[::2], lines[1::2]))
    assert pairs[:2] == [(b"0", b"SECTION"), (b"2", b"HEADER")]
    assert pairs[-1] == (b"0", b"EOF") and pairs.count((b"2", b"ENTITIES")) == 1
    cuts = [i for i, (code, _) in enumerate(pairs) if code == b"0"] + [len(pairs)]
    for start, end in zip(cuts, cuts[1:]):
        yield pairs[start:end]


def compare_entities(de, it, layers, totals):
    entities = False
    for a, b in zip(records(de), records(it), strict=True):
        assert a[0] == b[0], de.name
        kind = a[0][1]
        text = kind == b"TEXT"
        if kind == b"SECTION":
            entities = a[1] == (b"2", b"ENTITIES")
        elif kind == b"ENDSEC":
            entities = False
        elif entities:
            totals["labels" if text else "geometry"] += 1
        for (code, x), (other, y) in zip(a, b, strict=True):
            assert code == other, de.name
            if code == b"8" or (kind == b"LAYER" and code == b"2"):
                assert layers.setdefault(x, y) == y, (de.name, x, y)
            elif entities and text and code == b"1":
                totals["translated"] += int(x != y)
            else:
                assert x == y, (de.name, code, x, y)


def drawings(root, it, native, raft, pdf):
    verify(root, native=native, solar=not raft, it=it, raft=raft, heights=True, pdf=pdf)
    return {(r["variant"], r["code"]): r for r in read(root / "Planverzeichnis.json")["sheets"]}


def structured(root, row):
    data = read(inside(root, row["working_json"], ".json", row["json_sha256"]))
    # The editable line segments include actual glyph strokes. Check all
    # non-line objects independently, including dimensions and opening hosts.
    return [obj for obj in data["items"] if obj["kind"] != "line"]


def check(de, it, native=False, raft=False, pdf=False):
    first = drawings(de, False, native, raft, pdf)
    second = drawings(it, True, native, raft, pdf)
    assert first.keys() == second.keys()
    layers, totals = {}, Counter()
    for key, a in first.items():
        b = second[key]
        # A longer legend may push the same sheet to the next page. verify()
        # checks each local page number against its printed sheet identifier.
        assert len(a["pdf_pages"]) == len(b["pdf_pages"])
        for prop in ("case", "paper", "scale", "pdf", "return_to_model"):
            assert a[prop] == b[prop], (key, prop)
        for root, row in ((de, a), (it, b)):
            inside(root, row["dxf"], ".dxf", row["dxf_sha256"])
        compare_entities(de / a["dxf"], it / b["dxf"], layers, totals)
        assert structured(de, a) == structured(it, b), key
    assert len(set(layers.values())) == len(layers)
    assert totals["geometry"] > 0 and totals["translated"] > 0
    print("BP-PLAN-LANGUAGES", len(first), totals["geometry"], totals["labels"],
          totals["translated"], sum(a != b for a, b in layers.items()), "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("de", type=Path, help="German plan set")
    parser.add_argument("it", type=Path, help="Italian plan set")
    parser.add_argument("--native", action="store_true", help="Also check the native KIONOV.plan databases")
    parser.add_argument("--raft", action="store_true", help="Use the R + F2 fixture instead of R Solar")
    parser.add_argument("--pdf", action="store_true", help="Also check the printed output with PyMuPDF")
    parser.add_argument("--app", type=Path, help="Check floor previews in buildingphysics for both languages")
    parser.add_argument("--study", type=Path, help="Corresponding synthetic A/B study")
    args = parser.parse_args()
    if bool(args.app) != bool(args.study):
        parser.error("--app and --study must be used together")
    de, it = args.de.resolve(strict=True), args.it.resolve(strict=True)
    check(de, it, args.native, args.raft, args.pdf)
    if args.app:
        for folder in (de, it):
            previews(folder, args.app, args.study)
