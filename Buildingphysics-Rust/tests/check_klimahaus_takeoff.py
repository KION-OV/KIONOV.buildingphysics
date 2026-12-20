"""Cross-check KH-03 strips, the independently counted outline, CAD and input plan."""
import argparse
import csv
from collections import defaultdict
import json
import math
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def close(a, b, tol=1e-7):
    assert math.isclose(a, b, abs_tol=tol, rel_tol=1e-8), (a, b)


def signed(poly):
    # Triangulate against the first vertex, without consulting the strip widths.
    origin = poly[0]
    vector = [(p["x"] - origin["x"], p["y"] - origin["y"]) for p in poly[1:]]
    return sum(a * d - b * c for (a, b), (c, d) in zip(vector, vector[1:])) / 2


def check_transfer(variant, inputs, report):
    dossier = read(inputs.parent / "Pruefstand.json")
    plan = read(inputs / variant.name / "Eingabeplan.json")
    summary, = [v for v in dossier["variants"] if v["folder"] == variant.name]
    areas = summary["areas"]
    assert dossier["study_sha256"] == plan["SHA256"]
    assert summary["model_sha256"] == plan["Modell"]
    assert areas["input_sha256"] == summary["input_sha256"]
    assert areas["drawing_sha256"] == report["model"]
    assert summary["name"] == plan["Variante"] == report["case"]
    assert report["project"] == plan["Projekt"]
    assert not dossier["approved"]
    for field, attr in (("dimensions_complete","grid_complete"), ("exterior","exterior"),
                        ("reference_confirmed","confirmed"), ("quantities_equal","equal")):
        assert areas[field] == all(q[attr] for q in report["floors"])
    with (variant / "Flaechenplaene/Eingabevergleich.csv").open("r", encoding="utf-8-sig", newline="") as src:
        head, *entries = csv.reader(src, delimiter=";")
    assert len(head) == 10 and len(entries) == 4
    for cell, row, line in zip(["F9","F10","F11","F12"], areas["rows"], entries, strict=True):
        assert len(line) == 10
        assert line[:3] == [plan["Variante"],report["object_sheet"],cell] and row["cell"] == cell
        key = line[1] + "!" + cell
        assert line[4] == ("m²" if cell in ("F9","F10") else "m³")
        assert line[8] == row["source"] == plan["Quellen"].get(key, "")
        target = plan["Eingaben"].get(key)
        model = report["model_values"][cell]
        close(row["model"],model)
        close(float(line[5]),model)
        if type(target) not in (int,float):
            assert row["input"] is row["difference"] is None and not row["equal"]
            assert line[6:8] == ["",""] and line[9] in ("Fehlt","Manca")
        else:
            for field, n, expected in (("input",6,target), ("difference",7,target-model)):
                close(row[field],expected)
                close(float(line[n]),expected)
            assert row["equal"] == (abs(target-model) <= 1e-7)
            assert line[9] in (("Gleich","Uguale") if row["equal"] else ("Abweichung","Differenza"))
    assert areas["inputs_equal"] == all(row["equal"] for row in areas["rows"])
    return areas["inputs_equal"]


def check_areas(variant, *, inputs=None, pdf=False, dxf=False, sample=False, difference=False):
    model = read(variant / "Modell.json")
    sub = variant / "Flaechenplaene"
    report = read(sub / "Flaechen.json")
    assert report["model"] == model["fingerprint"] and report["case"] == model["case"]
    assert report["project"] == model["project"] and report["equal"]
    assert report["object_sheet"] == "Objektdaten - dati dell'oggetto"
    assert len(report["floors"]) == len(model["floors"])
    if inputs:
        fields = read(inputs / variant.name / "Eingabeplan.json")["Eingaben"]
        if variant.parent.parent.resolve() == inputs.parent.resolve():
            assert check_transfer(variant, inputs, report) == (not difference)
    for field, key in (("F9", "contour_m2"), ("F10", "net_m2"), ("F11", "contour_m3"), ("F12", "net_m3")):
        close(report["model_values"][field], model["totals"][key])
        if inputs and not difference:
            close(report["model_values"][field], fields[f"{report['object_sheet']}!{field}"])
    entries = defaultdict(list)
    with (sub / "Teilflaechen.csv").open("r", encoding="utf-8-sig", newline="") as src:
        for record in csv.DictReader(src, delimiter=";"):
            entries[record["sheet"]].append(record)
    if pdf:
        import fitz
        with fitz.open(variant / "KlimaHaus.pdf") as file:
            text = [p.get_text() for p in file]
    total = slabs = reductions = 0
    for sheet in report["floors"]:
        floor, code = sheet["floor"], sheet["code"]
        assert code == f"KH-03-{floor}" and sheet["equal"]
        basis = model["floors"][str(floor)]
        for field, key in (("model_m2","contour_m2"), ("model_m3","contour_m3"), ("net_m2","net_m2"), ("net_m3","net_m3")):
            close(sheet[field], basis[key])
        if "exterior" in model:
            assert sheet["exterior"]
            gross = sum(signed(r) for r in model["exterior"]["bands"][str(floor)]["outer"])
        else:
            assert not sheet["exterior"] and not sheet["confirmed"]
            gross = sum(abs(signed(s["points"])) for s in model["shapes"]
                        if s["floor"] == floor and s["layer"] == "KH-ZONE")
        close(sheet["projection_m2"], gross, 0.00001)
        parts = {s["label"]:s for s in sheet["shapes"] if s["layer"] == "KH-AREA"}
        assert len(parts) == len(sheet["pieces"]) > 0
        if pdf:
            pages = [page for page in text if f"{code} " in page]
            assert pages and all(any(p in page for page in pages) for p in parts)
        book = read(sub / "KIONOV.plan" / (code+".json"))
        links = read(sub / (code+"-IDs.json"))
        items = {i["id"]:i for i in book["items"]}
        assert all(t["item"] in items for t in links)
        chain = {q["key"]:q for q in sheet["shapes"] if q["layer"] == "KH-CHAIN"}
        assert len(chain) == sum(i["kind"] == "dim" for i in items.values())
        for link in links:
            if link["layer"] == "KH-CHAIN":
                shape = chain[link["source"]]
                dim = items[link["item"]]
                for end, pt in zip(("a","b"), shape["points"], strict=True):
                    close(dim[end]["x"], pt["x"])
                    close(dim[end]["y"], -pt["y"])
        if sample:
            assert sheet["grid_complete"] and {"bottom","left","width","height"} <= {
                k.split("/chain/")[1].split("/")[0] for k in chain}
            if "exterior" not in model:
                assert [round(q["m2"], 3) for q in sheet["pieces"]] == [64.0, 24.0]
        if dxf:
            import ezdxf
            doc = ezdxf.readfile(sub / (code+".dxf"))
            assert not doc.audit().has_errors
            lines = [obj for obj in doc.modelspace() if obj.dxftype() == "POLYLINE" and obj.dxf.layer=="KH-AREA"]
            assert len(lines) == len(parts)
            for poly, shape in zip(lines, parts.values(), strict=True):
                assert poly.is_closed
                for vert, pt in zip(poly.vertices, shape["points"], strict=True):
                    close(vert.dxf.location.x,pt["x"],1e-6)
                    close(vert.dxf.location.y,pt["y"],1e-6)
        for p in sheet["pieces"]:
            sh=parts[p["id"]]
            assert sh["closed"] and len(sh["points"]) in (3,4)
            close(p["m2"],abs(signed(sh["points"])))
            strip=p["strip"]
            close(p["m2"], (strip["x1"]-strip["x0"])*(sum(strip["top"])-sum(strip["bottom"]))/2)
            assert any(r["source"] == sh["key"] and r["layer"]=="KH-AREA" for r in links)
        rows=entries.pop(code)
        assert len(rows)==len(parts)+len(sheet["deductions"])
        assert all(int(q["floor"])==floor for q in rows)
        close(sum(float(q["signed_m2"]) for q in rows), sheet["model_m2"],0.001)
        close(gross-sum(r["m2"] for r in sheet["deductions"]),sheet["calculated_m2"],0.00001)
        close(sheet["calculated_m2"],sheet["model_m2"],0.001)
        for kind, row in (("atrium","gross_deduction_m2"),("enclosed","excluded_gross_m2")):
            source = model["openings"]["rows"] if kind == "atrium" else model.get("adjacent",[])
            close(sum(v["m2"] for v in sheet["deductions"] if v["reason"]==kind),
                  sum(v[row] for v in source if v["floor"]==floor))
        slabs += len(parts)
        reductions += len(sheet["deductions"])
        total += sheet["calculated_m2"]
    assert not entries
    close(total,model["totals"]["contour_m2"],0.001)
    print("BP-AREAS",variant.name,slabs,reductions,round(total,4),"OK",flush=True)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("plans",type=Path)
    p.add_argument("--inputs",type=Path)
    for option in ("sample","dxf","pdf","difference"):
        p.add_argument("--"+option,action="store_true")
    args=p.parse_args()
    variants=sorted(args.plans.glob("V[0-9]*"))
    assert variants
    for folder in variants:
        check_areas(folder,inputs=args.inputs,pdf=args.pdf,dxf=args.dxf,sample=args.sample,difference=args.difference)
