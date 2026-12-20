"""Cross-check a gallery against the two uncut storeys and original stairs."""
import argparse
import csv
import json
import math
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def eq(x, y, tol=1e-7):
    n = float(str(x).replace(",", "."))
    assert math.isclose(n, y, rel_tol=1e-9, abs_tol=tol), (n, y)


def area(p):
    return .5 * abs(sum(a.real*b.imag-a.imag*b.real for a, b in zip(p, p[1:]+p[:1])))


def xy(p):
    return complex(p["x"], p["y"])


def check_plan(path, sheet, layer, proj, size, pdf):
    key = sheet["code"]
    sh, = [v for v in sheet["shapes"] if v["layer"] == layer]
    ring = [xy(p) for p in sh["points"]]
    assert sh["label"] == "LU-01" and len(ring) == size and sh["closed"]
    eq(area(ring), proj)
    anchor = xy(sh["anchor"])
    for a, b in zip(ring, ring[1:]+ring[:1]):
        t = ((anchor-a)/(b-a)).real
        assert abs(anchor-a-max(0., min(1., t))*(b-a)) > .2
    assert sheet["rows"] == rows(path/(key+".csv"))
    items = read(path/"KIONOV.plan"/(key+".json"))["items"]
    links = read(path/(key+"-IDs.json"))
    assert len(items) == len(set(i["id"] for i in items)) and all(i["kind"] == "line" for i in items)
    ids = {i["id"]: i for i in items}
    assert ids.keys() == {i["item"] for i in links}
    assert any(q.get("text") == "LU-01" and q.get("role") == layer for q in links)
    edges = [ids[i["item"]] for i in links if i["layer"] == layer]
    assert len(edges) == size
    for i, line in enumerate(edges):
        assert abs(xy(line["a"]).conjugate()-ring[i]) < 1e-7
        assert abs(xy(line["b"]).conjugate()-ring[(i+1) % size]) < 1e-7
    if pdf:
        import ezdxf
        doc = ezdxf.readfile(path/(key+".dxf"))
        audit = doc.audit()
        assert not audit.errors and not audit.fixes
        assert doc.layers.get(layer).dxf.linetype == ("KH-DASH" if layer == "KH-ABOVE" else "CONTINUOUS")
        poly, = [p for p in doc.modelspace().query("POLYLINE") if p.dxf.layer == layer]
        assert poly.is_closed
        assert all(abs(complex(p.x, p.y)-q) < 1e-6 for p, q in zip(poly.points(), ring, strict=True))
        label, = [q for q in doc.modelspace().query("TEXT") if q.dxf.text == "LU-01"]
        assert label.dxf.halign == 1 and label.dxf.valign == 2


def check(root, variant, projection, gross_m3, heat, pdf):
    results, plans = root/"Berechnung"/variant, root/"Plaene"/variant
    values = read(results/"Eingabeplan.json")["Eingaben"]
    stats = read(results/"Statik.json")
    inv = read(plans/"Modell.json")
    size = 4 if variant == "V01" else 6
    fields = {k.split("!")[-1]: x for k, x in values.items() if k.startswith("Objektdaten - ")}
    stair, hole = inv["openings"]["rows"]
    assert stair["stair"] and not hole["stair"]
    assert (stair["lower"], stair["upper"], hole["lower"], hole["upper"]) == (3, 8, 1, 6)
    eq(stair["projection_m2"], 3.4944)
    for k in ("gross_deduction_m2", "net_deduction_m2", "air_added_m3"):
        eq(stair[k], 0.)
    for k in ("projection_m2", "gross_deduction_m2", "net_deduction_m2"):
        eq(hole[k], projection)
    extra = .33 * projection
    eq(hole["air_added_m3"], extra)
    gross = 8.36 * 12.36 - 4 * 2
    eq(inv["floors"]["0"]["contour_m2"], gross)
    eq(inv["floors"]["1"]["contour_m2"], gross-projection)
    for cell, prop, expected in [("F9", "contour_m2", 2*gross-projection),
                                 ("F10", "net_m2", 152.7692-projection),
                                 ("F11", "contour_m3", gross_m3),
                                 ("F12", "net_m3", 439.6031+extra)]:
        eq(fields[cell], expected)
        eq(inv["totals"][prop], expected)
        eq(sum(q[prop] for q in inv["floors"].values()), expected)
    eq(inv["totals"]["horizontal_m2"], 2*gross)
    eq(values["innen-int!E8"], 16.1336-projection)
    assert stats["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
    eq(stats["values"]["heat"], heat, .00001)
    eq(stats["values"]["cool"], [4353.312535440913, 2328.5728519443746][int(variant == "V02")], .00001)
    assert sum(s["engine_errors"] for s in stats["sections"]) == 0
    for f in ("Raumflaechen.csv", "Deckenoeffnungen.csv"):
        assert (results/f).read_bytes() == (plans/f).read_bytes()
    rooms = {r[0]:r for r in rows(plans/"Raumflaechen.csv")}
    assert len(rooms) == 9
    eq(rooms["R6"][2], 16.1336)
    eq(rooms["R6"][4], 16.1336-projection)
    eq(rooms["R1"][6], extra)
    eq(rooms["R8"][4], 31.0904)
    sides = read(plans/"KH-02-1-IDs.json")
    assert any(q.get("text") == f"R6-KH{16.1336-projection:.2f}" for q in sides)
    folder = plans/"Luftraeume"
    lower, upper = read(folder/"Luftraeume.json")
    assert lower["code"] == "KH-25-0" and upper["code"] == "KH-25-1"
    eq(lower["rows"][0][-1], extra)
    eq(upper["rows"][-1][3], projection)
    check_plan(folder, lower, "KH-ABOVE", projection, size, pdf)
    check_plan(folder, upper, "KH-VOID", projection, size, pdf)
    if pdf:
        import fitz
        for path in (results/"Berechnung.pdf", plans/"KlimaHaus.pdf"):
            with fitz.open(path) as doc:
                text = " ".join(page.get_text() for page in doc)
                assert all(k in text for k in ("LU-01", "ST-1", "KH-25-0", "KH-25-1", "R1 / R6"))
    print("BP-VOIDS", variant, fields["F9"], fields["F12"], heat, size)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--pdf", action="store_true", help="check PDF and DXF using PyMuPDF and ezdxf")
    args = parser.parse_args()
    check(args.root, "V01", 3., 673.2176352, 4997.7556587867275, args.pdf)
    check(args.root, "V02", 4., 658.36528352, 5124.008374585895, args.pdf)
