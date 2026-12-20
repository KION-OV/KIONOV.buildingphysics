"""Verify the prismatic volume, horizontal envelope, editable geometry and transfer."""
import argparse
import csv
from collections import defaultdict
import math
from pathlib import Path

from check_klimahaus_takeoff import close, read, signed


def csv_rows(sub, name):
    rows = defaultdict(list)
    with (sub / name).open("r", encoding="utf-8-sig", newline="") as src:
        for record in csv.DictReader(src, delimiter=";"):
            rows[record["sheet"]].append(record)
    return rows


def integrate(points, profile):
    # The roof is planar on each side of the ridge. Therefore the height
    # at the area centroid times the polygon area is an independent integral.
    ridge = profile["ridge_m"]
    if profile["pitch_deg"]:
        assert (min(p["x"] for p in points) >= ridge - 1e-8
                or max(p["x"] for p in points) <= ridge + 1e-8)
    area = signed(points)
    x0, y0 = points[0]["x"], points[0]["y"]
    moment = 0
    for a, b in zip(points[1:], points[2:]):
        cross = (a["x"]-x0)*(b["y"]-y0) - (b["x"]-x0)*(a["y"]-y0)
        moment += cross * (x0 + a["x"] + b["x"]) / 6
    height = profile["top_m"] - profile["base_m"]
    pitch = math.tan(math.radians(profile["pitch_deg"]))
    return abs(area) * (height - pitch * abs(moment/area - ridge))


def check_drawing(sub, sheet, dxf):
    code = sheet["code"]
    shapes = {s["label"]:s for s in sheet["shapes"] if s["layer"] == "KH-AREA"}
    assert len(shapes) == len(sheet["parts"]) > 0
    links = read(sub / (code+"-IDs.json"))
    book = read(sub / "KIONOV.plan" / (code+".json"))
    items = {i["id"]:i for i in book["items"]}
    assert links and all(q["item"] in items for q in links)
    assert all(any(q["source"] == p["key"] and q["layer"] == "KH-AREA" for q in links)
               for p in shapes.values())
    if not sheet["per_room"]:
        # Include the text anchor. The width line alone may clear the
        # section while its number still collides with the baseline.
        sections = [q for q in sheet["shapes"] if q["layer"] == "KH-WALL" and q["closed"]]
        heights = [q for q in sheet["shapes"] if q["layer"] == "KH-SIZE"]
        assert sections and heights
        base = min(pt["y"] for q in sections for pt in q["points"])
        marks = [q["anchor"]["y"] for q in sheet["shapes"] if q["layer"] == "KH-CHAIN" and q["label"]]
        clearance = (base - max(marks)) * 72000 / (25.4 * sheet["scale"])
        assert clearance >= 10, (code, "profile clearance in points", clearance)
        for size in heights:
            lo, hi = size["points"]
            close(lo["y"], base)
            close(lo["x"], hi["x"])
            assert hi["y"] > base
            assert abs(float(size["label"]) - (hi["y"] - base)) < 0.000501
    if dxf:
        import ezdxf
        doc = ezdxf.readfile(sub / (code+".dxf"))
        assert not doc.audit().has_errors
        lines = list(doc.modelspace().query('POLYLINE[layer=="KH-AREA"]'))
        assert len(lines) == len(shapes)
        for poly, shape in zip(lines, shapes.values(), strict=True):
            assert poly.is_closed
            for vert, pt in zip(poly.vertices, shape["points"], strict=True):
                close(vert.dxf.location.x, pt["x"], 1e-6)
                close(vert.dxf.location.y, pt["y"], 1e-6)
    return shapes

def check(variant, *, dxf=False, pdf=False, inputs=None, difference=False):
    model = read(variant / "Modell.json")
    sub = variant / "Flaechenplaene"
    report = read(sub / "Volumen.json")
    assert report["schema"] == "kionov.klimahaus.volume/1"
    assert report["model"] == model["fingerprint"] and report["case"] == model["case"]
    assert report["project"] == model["project"]
    assert report["object_sheet"] == "Objektdaten - dati dell'oggetto"
    assert len(report["floors"]) == len(model["floors"])
    if inputs:
        fields = read(inputs / variant.name / "Eingabeplan.json")["Eingaben"]
        if variant.parent.parent.resolve() == inputs.parent.resolve():
            doc = read(inputs.parent / "Pruefstand.json")
            summary, = [v for v in doc["variants"] if v["folder"] == variant.name]
            proof = summary["areas"]["volume"]
            assert proof["quantities_equal"] and proof["inputs_equal"] == (not difference)
            for row in proof["rows"]:
                cell = row["cell"]
                value = fields[report["object_sheet"]+"!"+cell]
                close(value, row["input_m3"])
                close(row["calculated_m3"], report["model_values"][cell])
                close(row["difference_m3"], value-row["calculated_m3"])
    for field, key in (("F11","contour_m3"),("F12","net_m3")):
        close(report["model_values"][field], model["totals"][key])
        if inputs and not difference:
            close(report["model_values"][field], fields[f"{report['object_sheet']}!{field}"])
    if pdf:
        import fitz
        with fitz.open(variant / "KlimaHaus.pdf") as file:
            pages = [p.get_text() for p in file]
    parts = csv_rows(sub, "Volumen.csv")
    decks = csv_rows(sub, "Decken.csv")
    air = csv_rows(sub, "Luftvolumen.csv")
    envelope = read(sub / "Huellflaechen.json")
    volume = net = surface = 0.
    strips = pitched = 0
    for sheet in report["floors"]:
        floor, code = sheet["floor"],sheet["code"]
        assert code == f"KH-03-V{floor}"
        basis = model["floors"][str(floor)]
        shapes = check_drawing(sub, sheet, dxf)
        if pdf:
            page = next(i for i, t in enumerate(pages) if code + " " in t)
            assert all(p["id"] in "\n".join(pages[page:page+3]) for p in sheet["parts"])
        measured = area = 0.
        for p, line in zip(sheet["parts"], parts.pop(code), strict=True):
            assert p["id"] == line["id"]
            trace = shapes[p["id"]]["points"]
            integrated = integrate(trace, p["profile"])
            close(integrated, p["volume_m3"])
            close(integrated, float(line["volume_m3"]))
            close(abs(signed(trace)), p["projection_m2"])
            area += abs(signed(trace))
            measured += integrated
            strips += 1
        if "exterior" in model:
            polygons = model["exterior"]["bands"][str(floor)]["outer"]
            gross = sum(signed(r) for r in polygons)
        else:
            gross = sum(abs(signed(s["points"])) for s in model["shapes"]
                        if s["floor"] == floor and s["layer"] == "KH-ZONE")
        close(area, gross, 0.00001)
        close(area,sheet["projection_m2"])
        close(measured, sheet["calculated_m3"])
        close(measured, basis["contour_m3"])
        volume += measured
        rooms = sum(r["volume_m3"] for r in sheet["rooms"] if not r["enclosed"])
        rooms += sum(o["gap_m"]*o["projection_m2"] for o in model["openings"]["rows"] if o["floor"]==floor+1)
        close(rooms, sum(float(r["counted_m3"]) for r in air.pop(code)))
        close(rooms, basis["net_m3"])
        net += rooms

        rows = [r for r in envelope["rows"] if r["floor"] == floor and r["kind"] in ("deck", "shaft")]
        horizontal = 0.
        for panel,row,line in zip(sheet["decks"], rows, decks.pop(code,[]), strict=True):
            assert panel["id"] == row["id"] == line["id"]
            assert panel["source"] == row["source"] == line["source"]
            assert panel["equal"], panel
            angle = math.radians(panel["slope_deg"])
            close(row["area_m2"],panel["model_m2"])
            close(math.cos(angle)*row["area_m2"],panel["projection_m2"])
            close(float(line["projection_m2"]),panel["projection_m2"])
            close(float(line["calculated_m2"]),panel["calculated_m2"])
            horizontal += panel["calculated_m2"]
            if angle:
                pitched += 1
                roof = model["exterior"]["roofs"][panel["source"]]["slope"]
                face = roof["sides"][int(panel["id"].rsplit("-",1)[1])-1]
                close(face["projected_m2"],panel["projection_m2"])
                close(face["tilt_deg"],panel["slope_deg"])
                if model.get("north_deg") is not None:
                    close((face["plan_deg"]-model["north_deg"]) % 360, panel["azimuth"])
        close(horizontal, sheet["horizontal_m2"])
        close(horizontal, basis["horizontal_m2"])
        assert sheet["volume_equal"] and sheet["net_equal"] and sheet["decks_equal"] and sheet["equal"]
        surface += horizontal
    assert not parts and not air and not decks
    close(volume,model["totals"]["contour_m3"])
    close(net,model["totals"]["net_m3"])
    close(surface,model["totals"]["horizontal_m2"])
    assert report["equal"]
    print("BP-VOLUME", variant.name, strips, pitched, round(volume,4), round(surface,4), "OK",flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plans", type=Path)
    parser.add_argument("--inputs", type=Path)
    for option in ("dxf","pdf","difference"):
        parser.add_argument("--"+option, action="store_true")
    args = parser.parse_args()
    variants = sorted(args.plans.glob("V[0-9]*"))
    assert variants
    for folder in variants:
        check(folder,inputs=args.inputs,pdf=args.pdf,dxf=args.dxf,difference=args.difference)
