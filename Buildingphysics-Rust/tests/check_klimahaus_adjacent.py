"""Check A.6–A.8 by room, opaque area, aperture and effective heat transfer."""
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


def check_plan(path, inside, pdf):
    key = "KH-26-0"
    sheet, = read(path/"Nebenraeume.json")
    assert sheet["code"] == key and sheet["floor"] == 0
    assert sheet["rows"] == rows(path/(key+".csv"))
    items = read(path/"KIONOV.plan"/(key+".json"))["items"]
    links = read(path/(key+"-IDs.json"))
    assert len(items) == len(set(i["id"] for i in items)) and all(i["kind"] == "line" for i in items)
    ids = {i["id"]: i for i in items}
    assert ids.keys() == {i["item"] for i in links}
    if pdf:
        import ezdxf
        doc = ezdxf.readfile(path/(key+".dxf"))
        audit = doc.audit()
        assert not audit.errors and not audit.fixes
    for room, width in [(1, 5.6), (2, 2.4)]:
        label = f"R{room}"
        layer = "KH-INCL" if inside and room == 1 else "KH-ADJ"
        sh, = [v for v in sheet["shapes"] if v["label"] == label]
        assert sh["layer"] == layer and sh["closed"]
        ring = [xy(p) for p in sh["points"]]
        eq(area(ring), width*3.25)
        assert any(q.get("text") == label and q.get("role") == layer for q in links)
        edges = [ids[i["item"]] for i in links if i["layer"] == layer and i["source"] == sh["key"]]
        assert len(edges) == 4
        # A shared edge can have the direction of its first owner.
        for i, a in enumerate(ring):
            b = ring[(i+1) % 4]
            assert sum(any(abs(xy(line[u]).conjugate()-a) < 1e-7 and
                           abs(xy(line[v]).conjugate()-b) < 1e-7 for u, v in (("a","b"),("b","a")))
                       for line in edges) == 1
        if pdf:
            polys = [p for p in doc.modelspace().query("POLYLINE") if p.dxf.layer == layer]
            assert any(poly.is_closed and len(poly.vertices) == 4 and
                       all(abs(complex(p.x, p.y)-q) < 1e-6 for p, q in zip(poly.points(), ring))
                       for poly in polys)
            assert any(q.dxf.text == label for q in doc.modelspace().query("TEXT"))
    first, second = sheet["rows"]
    assert first[0] == "R1" and second[0] == "R2"
    if inside:
        eq(first[3], 76.632)
        eq(first[4], 20.029)
    else:
        eq(first[2], .5)
    eq(second[2], .25 if inside else .8)


def check(root, variant, pdf):
    inside = variant == "V02"
    result, plans = root/"Berechnung"/variant, root/"Plaene"/variant
    values = read(result/"Eingabeplan.json")["Eingaben"]
    stats = read(result/"Statik.json")
    inv = read(plans/"Modell.json")
    report = stats["review"]
    assert report["adjacent"] == inv["adjacent"] and len(report["adjacent"]) == 2
    checks = {q["id"]: q["outcome"] for q in report["checks"]}
    rooms = rows(result/"Nebenraeume.csv")
    f2 = (20.-14.)/(20.+4.) if inside else .8
    assert rooms[0][0] == "R1" and rooms[1][0] == "R2"
    eq(rooms[1][5], f2)
    if inside:
        assert rooms[0][3:4] == ["A.7"] and rooms[0][5] == ""
        assert checks["neighbour-r1"] == "met" and checks["neighbour-r2-period"] == "review"
        eq(rooms[1][6], 14.)
        eq(rooms[1][7], -4.)
        eq(rooms[0][8], 20.0294 * 3.826)
        eq(rooms[0][9], 20.0294)
        eq(inv["exterior"]["space_m2"][0], 0.)
        eq(inv["exterior"]["space_m3"][0], 76.6324844)
        eq(values["T-diff!E8"], 20.0294)
    else:
        assert rooms[0][3] == "A.6" and checks["neighbour-r1"] == "review"
        eq(rooms[0][5], .5)
        for tag in ("owner", "use", "valve"):
            assert checks["neighbour-r1-"+tag] == "document"
    for row, size in zip(rooms, (16.1336, 6.6444)):
        eq(row[10], size)
        eq(row[11], size*3.)
    moisture = {p for e in report["moisture"]["elements"] for p in e["positions"]}
    assert ("B-"+report["adjacent"][0]["id"] in moisture) is inside
    assert any(p.startswith("D-16:") for p in moisture) is not inside
    assert ("I-9" in moisture) is inside
    fields = {k.split("!")[-1]: x for k, x in values.items() if k.startswith("Objektdaten - ")}
    floor = 87.166-20.0294 if inside else 67.4852
    gross_m3 = 629.92901492 if inside else 576.3523848
    for cell, prop, expected in [("F9", "contour_m2", 95.3296+floor),
                                 ("F10", "net_m2", 152.7692-16.1336-6.6444),
                                 ("F11", "contour_m3", gross_m3),
                                 ("F12", "net_m3", 439.6031-3.*(16.1336+6.6444))]:
        eq(fields[cell], expected)
        eq(inv["totals"][prop], expected)
        eq(sum(q[prop] for q in inv["floors"].values()), expected)
    heat = 5516.639149225752 if inside else 9326.926850100423
    assert stats["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
    eq(stats["values"]["heat"], heat, .00001)
    eq(stats["values"]["cool"], [2760.295392512121, 2077.5886390071573][int(variant == "V02")], .00001)
    assert sum(s["engine_errors"] for s in stats["sections"]) == 0
    doors = {r[0]:r for r in rows(result/"Oeffnungsbilanz.csv") if r[4] == "1"}
    assert doors.keys() == ({"T-15"} if inside else {"T-14", "T-15"})
    total = 0.
    positions = {
        "D-09-12": (2, 8.6082, .254 if inside else .745, 0.),
        "I-7-R2": (2, 8.72328 if inside else 8.95284, 2.563, .9*2.1),
        "I-10-R2": (2, 5.24162, .497, 0.),
    }
    if inside:
        positions["I-9-R2"] = (2, 12.89362, .497, 0.)
    else:
        positions["D-07-11"] = (1, 19.8254, .745, 0.)
        positions["I-7-R1"] = (1, 22.11428, 2.563, .95*2.1)
    parts = {r[1]:r for r in rows(result/"Temperaturfaktoren.csv")}
    assert len(parts) == 8 and {k for k, v in parts.items() if v[3]} == positions.keys()
    for part in report["partitions"]:
        r = part["link"]
        row = parts[r["code"]]
        assert part["verified"] and row[11] == "1"
        idx = r["row"]
        assert values[f"T-diff!C{idx}"] == r["code"]
        if r["room"] is None:
            assert f"T-diff!F{idx}" not in values and row[8] == ""
            continue
        n, gross, u, hole = positions[r["code"]]
        f = .5 if n == 1 else f2
        eq(values[f"T-diff!F{idx}"], f)
        eq(values[f"T-diff!E{idx}"], gross)
        assert r["room"] == n and row[3] == f"R{n}"
        net = gross-hole
        h = net*u*f
        for col, expected in enumerate((gross, hole, net, u, f, f, h), start=4):
            eq(row[col], expected)
        eq(part["watts"], h)
        total += h
        if hole:
            door = doors["T-14" if n == 1 else "T-15"]
            assert door[3] == r["code"] == values[f"Türen-porte!E{door[6]}"]
            for col, expected in [(10, hole), (12, 2.2), (13, f), (14, hole*2.2*f), (17, net)]:
                eq(door[col], expected)
            total += hole*2.2*f
    check_plan(plans/"Nebenraeume", inside, pdf)
    if pdf:
        import fitz
        with fitz.open(result/"Berechnung.pdf") as doc:
            text = " ".join(page.get_text() for page in doc)
            assert all(k in text for k in ("KH-26-0", "I-7-R2", "T-15", "F13", "I62"))
            assert f"{total:.5f}" in text.replace(",", ".")
        with fitz.open(plans/"KlimaHaus.pdf") as doc:
            page, = [p.get_text() for p in doc if "KH-26-0" in p.get_text()]
            assert "A.8" in page and ("A.7" if inside else "A.6") in page
            assert "…" not in page and "..." not in page
    print("BP-ADJACENT", variant, fields["F9"], round(total, 8), heat, len(parts), len(doors))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--pdf", action="store_true", help="check PDF and DXF using PyMuPDF and ezdxf")
    args = parser.parse_args()
    for name in ("V01", "V02"):
        check(args.root, name, args.pdf)
