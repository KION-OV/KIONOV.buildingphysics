"""Cross-check A.5 on the two levels, the existing deck and the fictitious component."""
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


def check_plan(path, kind, pdf):
    folder = path/"Treppenraeume"
    sheets = read(folder/"Treppenraeume.json")
    assert len(sheets) == 2
    for level, sheet in enumerate(sheets):
        key = f"KH-27-{level}"
        assert sheet["code"] == key and sheet["floor"] == level
        assert sheet["rows"] == rows(folder/(key+".csv"))
        row, = sheet["rows"]
        assert row[:3] == ["TR-01", "R3 / R8", f"D-11 · {kind}"]
        eq(row[3], 1.12*3.12)
        eq(row[4], 1.5*4.8)
        items = read(folder/"KIONOV.plan"/(key+".json"))["items"]
        links = read(folder/(key+"-IDs.json"))
        ids = {i["id"]: i for i in items}
        assert len(items) == len(ids) and all(i["kind"] == "line" for i in items)
        assert ids.keys() == {i["item"] for i in links}
        assert any(q.get("text") == "TR-01" and q.get("role") == "KH-TR" for q in links)
        doors = {v["label"] for v in sheet["shapes"] if v["layer"] == "KH-DOOR"}
        assert doors == ({"T-50", "T-51", "T-52"} if level else {f"T-{i}" for i in range(13, 18)}), doors
        if pdf:
            import ezdxf
            doc = ezdxf.readfile(folder/(key+".dxf"))
            audit = doc.audit()
            assert not audit.errors and not audit.fixes
            texts = {q.dxf.text for q in doc.modelspace().query("TEXT")}
            assert {"TR-01", *doors} <= texts
        for layer, expected in [("KH-TR", 1.5*4.8), ("KH-FLIGHT", 1.12*4.08), ("KH-STCUT", 1.12*3.12)]:
            sh, = [v for v in sheet["shapes"] if v["layer"] == layer]
            assert sh["closed"] and sh["label"] == ("TR-01" if layer == "KH-TR" else "")
            ring = [xy(p) for p in sh["points"]]
            eq(area(ring), expected)
            edges = [ids[i["item"]] for i in links if i["layer"] == layer and i["source"] == sh["key"]]
            assert len(edges) == 4
            for i, line in enumerate(edges):
                assert abs(xy(line["a"]).conjugate()-ring[i]) < 1e-7
                assert abs(xy(line["b"]).conjugate()-ring[(i+1) % 4]) < 1e-7
            if pdf:
                p, = [q for q in doc.modelspace().query("POLYLINE") if q.dxf.layer == layer]
                assert p.is_closed and len(p.vertices) == 4
                assert all(abs(complex(v.x, v.y)-q) < 1e-6 for v, q in zip(p.points(), ring))
                if layer == "KH-STCUT":
                    assert doc.layers.get(layer).dxf.linetype == "KH-DASH"
        if pdf:
            import fitz
            with fitz.open(path/"KlimaHaus.pdf") as doc:
                page, = [p.get_text() for p in doc if key in p.get_text()]
                assert "TR-01" in page and "7.2000" in page.replace(",", ".")
                assert "…" not in page and "..." not in page

def check(root, variant, pdf):
    separate = variant == "V02"
    result, plans = root/"Berechnung"/variant, root/"Plaene"/variant
    values = read(result/"Eingabeplan.json")["Eingaben"]
    stats = read(result/"Statik.json")
    inv = read(plans/"Modell.json")
    report = stats["review"]
    r, = report["shafts"]
    pos, = inv["shafts"]
    assert pos == r["position"] and pos["id"] == "TR-01"
    assert pos["lower"] == 3 and pos["upper"] == 8 and pos["floor"] == 1
    assert pos["deck"] == "D-11" and pos["entry"]["stair"] == "ST-1"
    method = pos["entry"]["method"]
    kind = {"lower": 1, "upper": 2, "open": 3}[method]
    assert (kind == 3) == separate
    if kind == 1:
        assert r["multiple"] and pos["entry"]["unit_doors"]
        eq(pos["entry"]["wall_u"], .8)
    checks = [q["outcome"] for q in report["checks"] if q["id"].startswith("shaft-tr-01-")]
    assert len(checks) >= 5 and all(x == "met" for x in checks), checks
    assert all(r[k] is True for k in ("surface_ok", "transfer_ok", "scope", "proof"))
    assert pos["entry"]["confirmed"]
    eq(pos["cut"], 1.12*3.12)
    eq(area(list(map(xy, pos["flight"]))), 1.12*4.08)
    size = 1.5*4.8
    for a in [pos["area"], pos["footprint"], area(list(map(xy, pos["points"])))]:
        eq(a, size)
    initial = 41.5826
    offset = size if separate else 0.
    eq(pos["available"], initial)
    eq(r["replaced"], offset)
    eq(inv["exterior"]["deck_m2"][pos["key"]], initial)
    parts = report["partitions"]
    assert len(parts) == (6 if separate else 5) and all(q["verified"] for q in parts)
    eq(sum(q["net"] for q in parts), 95.3296)
    eq(sum(q["net"] for q in parts if q["link"]["source"] == pos["key"]), initial)
    host, = [q for q in parts if q["link"]["code"] == "D-11-10"]
    eq(host["net"], initial-offset)
    eq(values["T-diff!E10"], initial-offset)
    eq(values["T-diff!F10"], .5)
    eq(host["u"], .254 if separate else .745)
    eq(host["watts"], (initial-offset)*host["u"]*.5)
    if separate:
        assert values["T-diff!C13"] == "TR-01" and values["T-diff!D13"] == "BP A.5 T3"
        eq(values["T-diff!E13"], size)
        eq(values["T-diff!F13"], 1.)
        key, = [k.split("!")[0] for k, x in values.items() if k.endswith("!B6") and x == "BP A.5 T3"]
        eq(values[key+"!AG6"], 25)
        eq(values[key+"!L15"], 0)
        eq(1./(.34 + .01*values[key+"!E43"]/values[key+"!K15"]), 2.)
    else:
        assert "T-diff!C13" not in values and "BP A.5 T3" not in values.values()
    row = 13 if separate else 10
    u, f = (2., 1.) if separate else (.745, .5)
    h = u * f * size
    assert r["row"] == row
    eq(r["u"], u)
    eq(r["factor"], f)
    eq(r["watts"], h)
    t, = rows(result/"Treppenraeume.csv")
    assert t[:6] == ["TR-01", str(kind), "R3 / R8", "D-11", "KH-27-1", "ST-1"]
    for i, x in enumerate([1.12*3.12, 1.12*4.08, size, size, initial, initial-offset], 6):
        eq(t[i], x)
    assert t[12:14] == [f"O{row}", values[f"T-diff!D{row}"]]
    for i, x in enumerate([u, f, h], 14):
        eq(t[i], x)
    assert t[17:22] == ["1"]*5 and t[22] == pos["entry"]["reference"]
    fields = {k.split("!")[-1]: x for k, x in values.items() if k.startswith("Objektdaten - ")}
    for cell, prop, val in [("F9", "contour_m2", 95.3296), ("F10", "net_m2", 74.818),
                            ("F11", "contour_m3", 324.61635392 if separate else 340.8986496),
                            ("F12", "net_m3", 205.7495)]:
        eq(fields[cell], val)
        eq(inv["totals"][prop], val)
    heat = 6125.31368714446 if separate else 5855.333321276098
    assert stats["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
    eq(stats["values"]["heat"], heat, .00001)
    eq(stats["values"]["cool"], [1101.1607865840724, 629.5871895180107][int(variant == "V02")], .00001)
    assert not sum(s["engine_errors"] for s in stats["sections"])
    check_plan(plans, kind, pdf)
    if pdf:
        import fitz
        with fitz.open(result/"Berechnung.pdf") as doc:
            p, = [q.get_text().replace(",", ".") for q in doc if "KH-27-1" in q.get_text()]
            assert all(x in p for x in ["KH-27-0", "TR-01", "ST-1", f"O{row}", f"{h:.5f}", "3.4944",
                                        "4.5696", "7.2000", f"{initial-offset:.4f}"])
    print("BP-SHAFT", variant, kind, fields["F9"], round(h, 6), heat, len(parts))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--pdf", action="store_true", help="check PDF and DXF using PyMuPDF and ezdxf")
    args = parser.parse_args()
    for name in ("V01", "V02"):
        check(args.root, name, args.pdf)
