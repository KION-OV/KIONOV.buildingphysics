"""Verify A.9, the actual gable, editable plans and transparent glass for Nature 6.1."""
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


def check_plan(path, variant, projections, pdf, normal=.36):
    folder = path/"Dachgauben"
    key = "KH-28-1"
    sheet, = read(folder/"Dachgauben.json")
    assert sheet["code"] == key and sheet["floor"] == 1
    assert sheet["rows"] == rows(folder/(key+".csv"))
    items = read(folder/"KIONOV.plan"/(key+".json"))["items"]
    links = read(folder/(key+"-IDs.json"))
    ids = {i["id"]: i for i in items}
    assert len(items) == len(ids) and all(i["kind"] == "line" for i in items)
    assert ids.keys() == {i["item"] for i in links}
    if pdf:
        import ezdxf
        doc = ezdxf.readfile(folder/(key+".dxf"))
        audit = doc.audit()
        assert not audit.errors and not audit.fixes
        texts = {q.dxf.text for q in doc.modelspace().query("TEXT")}
        assert {"DG-01", "DG-02", "R6", "R8"} <= texts, texts
        assert doc.layers.get("KH-RIDGE").dxf.linetype == "KH-DASH"
    for row, pos in zip(sheet["rows"], projections, strict=True):
        assert row[0] == pos["id"] and row[1].startswith(f'R{pos["room"]} ')
        assert int(row[2]) == len(pos["entry"]["windows"])
        eq(row[3], pos["projected_m2"], .000051)
        eq(row[4], pos["patch_m2"], .000051)
        assert any(q.get("text") == pos["id"] and q.get("role") == "KH-DORMER" for q in links)
    roof = [v for v in sheet["shapes"] if v["layer"] in ("KH-RIDGE", "KH-DORMER")]
    assert len(roof) == 3
    for sh in roof:
        layer = sh["layer"]
        ring = [xy(p) for p in sh["points"]]
        if layer == "KH-RIDGE":
            assert not sh["closed"] and len(ring) == 2
            eq(abs(ring[0]-ring[1]), [12.36, 8.36][variant])
            for point in ring:
                eq(point.real if variant else point.imag, 6 if variant else 4)
        else:
            assert sh["closed"] and len(ring) == 4
            entry, = [v["entry"] for v in projections if v["id"] == sh["label"]]
            assert sh["points"] == entry["points"]
        edges = [ids[i["item"]] for i in links if i["layer"] == layer and i["source"] == sh["key"]]
        assert len(edges) == len(ring)-(not sh["closed"])
        for i, line in enumerate(edges):
            assert abs(xy(line["a"]).conjugate()-ring[i]) < 1e-7
            assert abs(xy(line["b"]).conjugate()-ring[(i+1) % len(ring)]) < 1e-7
        if pdf:
            lines = [q for q in doc.modelspace().query("POLYLINE") if q.dxf.layer == layer]
            assert any(q.is_closed == sh["closed"] and len(q.vertices) == len(ring)
                       and all(abs(complex(v.x, v.y)-r) < 1e-6 for v, r in zip(q.points(), ring))
                       for q in lines)
    light = read(path/"Nature"/"KH-15-1-IDs.json")
    assert {q["text"] for q in light if q.get("role") == "KH-DORMER"} == {"DG-01"}
    assert {q["source"] for q in light if q.get("layer") == "KH-DORMER"} == {
        "DG-01/"+projections[0]["key"]}
    plan = read(path/"KIONOV.plan"/"KH-02-1.json")["cad_ng"]
    house = plan["house"]
    assert house["active"] == 1 and len(house["levels"]) == 2 and len(house["stairs"]) == 1
    slope, = plan["volumes"]["bodies"]
    assert slope["kind"] == "roof" and slope["id"] == "slope" and slope["level"] is None
    eq(slope["angle"], [180, 90][variant])
    eq(slope["pitch"], 35)
    eq(slope["ridge"], .5)
    eq(slope["depth"], normal)
    eq(slope["z"], 6.08+normal/math.cos(math.radians(35)))
    eq(area([xy(p) for p in slope["ring"]]), 12.36*8.36-8)
    if pdf:
        import fitz
        with fitz.open(path/"KlimaHaus.pdf") as doc:
            pages = [p.get_text() for p in doc]
            page, = [p for p in pages if key in p and "DG-02" in p]
            assert "DG-01" in page and "…" not in page and "..." not in page
            assert any("KH-15-1" in p and "DG-01-F01" in p for p in pages)


def check(root, variant, pdf, ventilated=False, aligned=False):
    name = f"V0{variant+1}"
    p = root/"Berechnung"/name
    t = root/"Plaene"/name
    s = read(p/"Statik.json")
    a = s["review"]
    model = read(t/"Modell.json")
    e = read(p/"Eingabeplan.json")["Eingaben"]
    assert s["seasonal_sum_ok"]
    if not ventilated:
        assert s["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
    normal = [.486, .3302][variant] if aligned else .36
    assert set(s["issues"]) == ({"example"} if aligned else {"example", "geometry-slab-difference"})
    if aligned:
        assert not s["errors"] and s["fields"] == [917, 1165][variant]
        assert model["revision"] == "Dach-2" and not model["exterior"]["issues"]
        eq(s["values"]["heat"], [6560.981941589765, 7295.532545245064][variant])
        eq(s["values"]["cool"], [3858.353535196128, 1948.7816774359999][variant])
        eq(s["values"]["gwp_lifecycle"], [454.98531572488207, 570.3985072929618][variant])
        roof_shift = normal/math.cos(math.radians(35))
        for pos in model["exterior"]["roofs"].values():
            eq(pos["slope"]["top_shift_m"], roof_shift)
        details = read(t/"Anschluesse"/"Anschluesse.json")["details"]
        roof_edges = [q for q in details if q["kind"] == "roof"]
        assert len(roof_edges) == [6, 5][variant]
        for edge in roof_edges:
            eq(edge["dimensions"][1]["mm"], roof_shift*1000)
            assert all("Planstärke" not in msg and "Spessore del tetto diverso" not in msg for msg in edge["note"])
    elif ventilated:
        assert s["fields"] == [962, 1212][variant] and not s["errors"]
        eq(s["values"]["heat"], [7461.03429259312, 8920.16702215324][variant])
        eq(s["values"]["cool"], [3201.32210065115, 1510.54057353556][variant])
        eq(s["values"]["gwp_lifecycle"], [473.189124754769, 592.755184834599][variant])
        comparison = read(p/"ProCasaClima"/"Abgleich.json")
        assert comparison["annual_complete"] and not comparison["deviations"]
        water = [q for q in comparison["results"] if q["id"].startswith("wkw-")]
        assert len(water) > 40 and len(comparison["results"]) - len(water) == [2076, 2083][variant]
        if variant == 0:
            costs = {q["id"]: q for q in comparison["results"]}
            for field in ("cool_cost", "cost-H40", "cost-L40"):
                assert costs[field]["reference"] == costs[field]["local"] == 0
    else:
        assert s["fields"] == [657, 820][variant]
        # Water and environmental declarations are not specified in the gable case.
        assert set(s["errors"]) <= {"drinking_water", "gwp_lifecycle", "water_fraction",
                                    "water_gain", "water_impact", "water_reference"}
        eq(s["values"]["heat"], [6711.722953757469, 7536.658193613888][variant])
        eq(s["values"]["cool"], [3869.9295400984383, 1947.2115844996997][variant])
    cut, = model["openings"]["rows"]
    assert cut["id"] == "ST-1" and cut["stair"]
    eq(cut["projection_m2"], 1.12*3.12)
    eq(cut["gross_deduction_m2"], 0)
    data = a["dormers"]
    assert data["total"] == 2 and data["all_confirmed"] and data["zone"] == "E"
    assert data["climate"] == data["count"] == data["outcome"] == "met"
    roof = [v for v in model["surfaces"] if v["boundary"] == "roof"]
    slope = math.cos(math.radians(35))
    eq(sum(q["area_m2"] for q in roof), (12.36*8.36-8)/slope)
    expect = ([(6, 180, 2.4*1.4), (9, 0, 2.2*1.9)],
              [(6, 270, 1.8*2.1), (8, 90, 1.6*2.5)])[variant]
    u = ([.151, .191] if ventilated else [.152, .14])[variant]
    glass = rows(p/"Gaubenfenster.csv")
    assert len(glass) == 2+variant
    for j, (row, pos, actual, (room, az, size)) in enumerate(zip(
            data["rows"], model["dormers"], rows(p/"Dachgauben.csv"), expect, strict=True)):
        assert pos == row["position"] and row["area_ok"] and row["outcome"] == row["match_u"] == "met"
        assert pos["room"] == room and pos["floor"] == 1 and pos["id"] == f"DG-0{j+1}"
        assert pos["north"] == 0 and pos["plan_deg"] == az and pos["pitch"] == 35
        eq(area([xy(q) for q in pos["entry"]["points"]]), size)
        eq(pos["projected_m2"], size)
        eq(pos["patch_m2"], size/slope)
        panel, = [v for v in roof if v["source"] == pos["source"] and v["azimuth"] == az]
        line = 20 + 4*j
        assert row["row"] == line and row["sheet"] == 2
        eq(row["roof_u"], u)
        eq(panel["area_m2"], pos["roof_m2"])
        eq(e[f"aussen-ext!E{line}"], pos["roof_m2"])
        eq(e[f"aussen-ext!G{line}"], 35)
        assert e[f"aussen-ext!C{line}"] == f"roof-{line}"
        assert actual[:7] == [pos["id"], f"R{room}", "KH-28-1", "E", "2", "2", "1"]
        for x, y in zip(actual[7:14], (size, 35, size/slope, pos["roof_m2"], line, 2, u)):
            eq(x, y)
        assert row["shelter"] == ("exception" if az == 0 else "met")
        for n, w in enumerate(row["windows"]):
            line, = [values for values in glass if values[0] == w["id"]]
            angle = 0 if n else az
            assert w["azimuth"] == angle and w["direction"] == angle/45
            assert w["exception"] == ("N" if angle == 0 else None)
            assert w["shade"] == ("exception" if angle == 0 else "met")
            assert line[10] == (w["exception"] or "")
            eq(line[4], .5*.8 if n else 1.2*1.05)
            eq(line[7], angle)
    status = {c["id"]: c["outcome"] for c in a["checks"]}
    assert status["dormer-simplified"] == "met" and status["dormer-proof"] == "document"
    daylight, = a["light_rooms"]
    assert daylight["id"] == model["dormers"][0]["entry"]["room"]
    assert daylight["over_wall"] is None and daylight["grid"] is None
    std, = daylight["windows"]
    assert std["window"] == 54
    base = (2.15-.22)*(1.45-.22)
    eq(std["applied_m2"], base)
    cross = rows(p/"Tageslichtfenster.csv")
    assert len(daylight["dormers"]) == 1+variant
    for n, pane in enumerate(daylight["dormers"]):
        window = f"DG-01-F0{n+1}"
        assert pane["id"] == window and status["nature-light-6-"+window.lower()+"-dop"] == "document"
        line, = [values for values in cross if values[2] == window]
        proof = glass[n]
        eq(line[9], [.88, .27][n])
        eq(line[10], pane["applied_m2"])
        eq(proof[13], [.88, .27][n])
        assert line[11] == proof[14] == pane["window"]["declaration"]["source"]
    total = base+.88+.27*variant
    eq(daylight["glass_m2"], total)
    eq(daylight["over_floor"], total/16.1336*100)
    assert status["nature-light-6"] == "met"
    check_plan(t, variant, model["dormers"], pdf, normal)
    print(f"BP-DORMER {name} 2 dormers checked, {len(glass)} windows, R6 {total:.4f} m2")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dossier", type=Path)
    parser.add_argument("--pdf", action="store_true", help="Also read PDF and DXF using PyMuPDF and ezdxf")
    views = parser.add_mutually_exclusive_group()
    views.add_argument("--aligned", action="store_true", help="Check coordinated structural depths and floor heights")
    views.add_argument("--ventilated", action="store_true", help="Check the gable with exterior cladding and Nature declarations")
    args = parser.parse_args()
    for v in range(2):
        check(args.dossier, v, args.pdf, args.ventilated, args.aligned)
