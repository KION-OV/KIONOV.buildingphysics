"""Independently reconcile rain-exposed plan geometry, inputs and editable views."""
import argparse
import csv
import json
import math
from collections import Counter
from pathlib import Path


def load(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def equal(n, expected, tolerance=1e-8):
    if isinstance(n, str):
        n = float(n.replace(",", "."))
    assert math.isclose(n, expected, rel_tol=0, abs_tol=tolerance), (n, expected)


def point(q):
    return (q["x"], q["y"])


def signed(poly):
    pts = list(map(point, poly))
    return math.fsum(a[0]*b[1] - a[1]*b[0] for a, b in zip(pts, pts[1:] + pts[:1])) * 0.5


def line(a, b):
    return tuple(sorted((tuple(round(x, 6) for x in a), tuple(round(x, 6) for x in b))))


def plan(d, code, shapes):
    items = load(d/"KIONOV.plan"/(code+".json"))["items"]
    index = load(d/(code+"-IDs.json"))
    by_id = {i["id"]:i for i in items}
    assert len(items) == len(by_id) == 69
    assert {m["item"] for m in index} == set(by_id)
    expected, actual, labels = Counter(), Counter(), Counter()
    for shape in shapes:
        points = list(map(point, shape["points"]))
        for a,b in zip(points, points[1:] + points[:int(shape["closed"])]):
            expected[shape["key"], shape["layer"], line(a,b)] += 1
    for m in index:
        item = by_id[m["item"]]
        assert item["kind"] == "line"
        if m["layer"] == "KH-ID":
            labels[m["source"]] += 1
            continue
        a, b = item["a"], item["b"]
        edge = line((a["x"],-a["y"]), (b["x"],-b["y"]))
        actual[m["source"], m["layer"], edge] += 1
    assert expected == actual, expected - actual
    assert set(labels) == {s["key"] for s in shapes if s["label"]}
    assert sum(labels.values()) == 50
    return len(items)


def dxf(d, code, shapes):
    import ezdxf
    doc = ezdxf.readfile(d/(code+".dxf"))
    assert doc.dxfversion == "AC1009"
    assert not doc.audit().has_errors
    entities = list(doc.modelspace())
    polylines = [e for e in entities if e.dxftype() == "POLYLINE"]
    assert len(polylines) == len(shapes)
    for s,poly in zip(shapes,polylines):
        assert poly.dxf.layer == s["layer"] and poly.is_closed == s["closed"]
        pts = list(poly.points())
        assert len(pts) == len(s["points"])
        for q,p in zip(pts, s["points"]):
            equal(q[0],p["x"],1e-5)
            equal(q[1],p["y"],1e-5)
    texts = [e.dxf.text for e in entities if e.dxftype() == "TEXT"]
    assert all(v in texts for v in ("W01","W02","W03","W04","N"))
    assert any("95,3296" in v and "W01 / 16" in v for v in texts)
    assert any("32,0000" in v and "W03 / 17" in v for v in texts)
    assert all(v.isascii() for v in texts)


def pdf(t, d, code):
    import fitz
    with fitz.open(d/"Grundstueck.pdf") as doc:
        assert len(doc) == 1
        page = doc[0]
        equal(page.rect.width / 72 * 25.4, 210, 0.2)
        text = page.get_text()
        assert "…" not in text and "1 : 250" in text
        for word in (code,"420,0000","95,3296","145,4302","262,6704","32,0000","30,0000"):
            assert word in text, word
        for key in ("W01","W02","W03","W04"):
            assert text.count(key) == 2, key
        # The printed boundary must be 80 mm wide and 84 mm high at 1:250.
        sizes = [(g["rect"].width / 72 * 25.4,g["rect"].height / 72 * 25.4) for g in page.get_drawings()]
        assert any(abs(w - 80) < 0.05 and abs(h - 84) < 0.05 for w,h in sizes)
    with fitz.open(t/"KlimaHaus.pdf") as doc:
        assert any(code in p.get_text() and "95,3296" in p.get_text() for p in doc)

def check(root, key, with_pdf, with_cad):
    p, t = root/"Berechnung"/key, root/"Plaene"/key
    b = load(p/"Statik.json")["review"]["water"]
    q = b["parcel"]
    assert q == load(t/"Modell.json")["parcel"]
    assert q["floor"] == 0
    code = "KH-30-0"
    d = t/"Grundstueck"
    sheet, = load(d/"Grundstueck.json")
    assert sheet["code"] == code and sheet["subject"] == "parcel"
    shapes = sheet["shapes"]
    by_key = {s["key"]:s for s in shapes}
    assert by_key["parcel/boundary"]["points"] == q["boundary"]
    equal(abs(signed(q["boundary"])),420)
    expected = {14:420 - 30 - 32 - (12.36 * 8.36 - 8), 15:30, 16:12.36 * 8.36 - 8, 17:32}
    routes = {14:0, 15:0, 16:5 if key == "V01" else 6, 17:4 if key == "V01" else 2}
    coefficients = {14:0.1, 15:0.1, 16:0.95, 17:0.8}
    weighted = math.fsum(expected[n]*c for n,c in coefficients.items())
    equal(q["area_m2"], 420)
    equal(q["reference_m2"], 420)
    equal(q["excluded_m2"], 0)
    equal(q["sealed_m2"], weighted)
    equal(q["roofs_m2"], expected[16])
    equal(q["projection_m2"], expected[16])
    plan_rows = rows(d/(code+".csv"))
    assert plan_rows == sheet["rows"] and len(plan_rows) == 4
    sources = load(p/"Eingabeplan.json")["Quellen"]
    polygons = {}
    for part, row in zip(q["parts"], plan_rows):
        ident, n, geom = part["id"], part["row"], part["geometry"]
        assert part["spec"]["route"] == routes[n]
        assert row[0] == f"{ident} / {n}"
        equal(row[-2],coefficients[n])
        equal(row[-1],expected[n])
        shape = "parcel/"+ident
        assert geom["outer"] == by_key[shape]["points"]
        assert geom["center"] == by_key[shape]["anchor"]
        for i,h in enumerate(geom["holes"]):
            assert h == by_key[f"{shape}/hole/{i}"]["points"]
            assert signed(h) < 0
        assert len(geom["holes"]) == (3 if n == 14 else 0)
        area = signed(geom["outer"]) + math.fsum(map(signed,geom["holes"]))
        for match in [geom["area_m2"],q["allocated"][str(n)],expected[n],b["inputs"][f"I{n}"]]:
            equal(area,match)
        for col in ("IBG" if n >= 16 else "I"):
            assert sources[f"Wkw-idrico!{col}{n}"] == "model"
        polygons[n] = ident
    assert set(polygons) == set(expected)
    totals = rows(p/"Grundstueck.csv")
    assert len(totals) == 6
    cells = set()
    for addr, parts, _, calc, value, delta, status in totals:
        n = int(addr[1:])
        assert addr.startswith("I")
        assert parts.split() == ([polygons[n]] if n>=14 else sorted(polygons.values()))
        assert status == "="
        target = {**expected,6:420,7:weighted}[n]
        equal(calc, target)
        equal(value, target)
        equal(delta,0)
        cells.add(addr)
    assert cells == {s["cell"] for s in b["checks"] if s["from_parcel"]}
    count = plan(d, code, shapes)
    if with_cad:
        dxf(d, code, shapes)
    if with_pdf:
        pdf(t, d, code)
    print("BP-PARCEL", key, count, len(polygons), q["area_m2"], q["projection_m2"], q["sealed_m2"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--cad", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    for variant in ["V01", "V02"]:
        check(args.folder, variant, args.pdf, args.cad)
