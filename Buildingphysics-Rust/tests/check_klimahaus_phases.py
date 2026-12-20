"""Check the dedicated synthetic A -> B renovation drawing set."""
from pathlib import Path
from collections import Counter
import csv
import json
import math


def read(path):
    return json.loads(path.read_bytes())


def close(got, expected):
    assert math.isclose(got, expected, abs_tol=1e-8), (got, expected)


def check(plans, visual=False):
    assert not (plans/"V01/Bauphasen").exists()
    root = plans/"V02"
    group = root/"Bauphasen"
    data = read(group/"Bilanz.json")
    assert data["source"]["variant"]=="A" and data["target"]=="B"
    assert data["source"]["replace"]==["F-21"] and data["source"]["retain"]==["W-1"]
    assert len(data["source"]["sha256"])==64 and not data["review"]
    for field in ("opening_m2","wall_m3"):
        close(data["retained"][field]+data["removed"][field], data["before"][field])
        close(data["retained"][field]+data["added"][field],data["after"][field])
    # F-21: 2.00 m x 1.50 m from 0.90 m, then 2.20 m x 1.50 m from 0.85 m.
    common = 2.0 * (2.35-.90)
    close(data["removed"]["wall_m3"], (2.2*1.5-common)*.36)
    close(data["added"]["wall_m3"], (2.0*1.5-common)*.36)
    close(data["removed"]["opening_m2"],3.0)
    close(data["added"]["opening_m2"],3.3)
    changed=[x for x in data["positions"] if x["stage"]!="keep"]
    assert Counter((i["stage"],i["part"]) for i in changed)==Counter((k,v) for k in ("build","remove") for v in ("W-5","F-21"))
    for v in data["positions"]:
        calc=0.
        for q in v["pieces"]:
            length=math.dist([q["start"][k] for k in "xy"],[q["end"][k] for k in "xy"])
            assert 0<=q["half_core"]<q["half_width"] and q["sill"]<q["head"]
            calc+=length*(q["head"]-q["sill"])
        close(v["area_m2"],calc)
    for floor in range(2):
        doc=read(root/f"KIONOV.plan/KH-02-{floor}.json")
        old=doc["cad_ng"]["phases"]
        assert len(old)==2 and old[0]["keys"]["21"].startswith("stock/")
        assert old[0]["keys"]["1"].startswith("item/")
        assert sum(len(v["keys"]) for v in old)==sum(len(v["doc"]["items"]) for v in old)
        assert not any("assembly" in item for q in old for item in q["doc"]["items"])
    sheets=read(group/"Bauphasen.json")
    assert {q["code"] for q in sheets}=={"KH-22-0","KH-22-1","KH-23-0-5"}
    for view in sheets:
        code=view["code"]
        labels=Counter(q["label"] for q in view["shapes"] if q["label"])
        links=read(group/f"{code}-IDs.json")
        assert set(labels)=={q["text"] for q in links if q["layer"]=="KH-ID"}
        with (group/f"{code}.csv").open(encoding="utf-8-sig",newline="") as stream:
            assert list(csv.reader(stream,delimiter=";"))==[view["header"],*view["rows"]]
        layers={s["layer"] for s in view["shapes"]}
        assert "KH-KEEP" in layers
        assert ("KH-DEMO" in layers and "KH-NEW" in layers) == (view["floor"]==0)
        if visual:
            import fitz, ezdxf
            from check_klimahaus_plans import check_native
            with fitz.open(root/"KlimaHaus.pdf") as pdf:
                pages=[page for page in pdf if code in page.get_text()]
                text=" ".join(" ".join(page.get_text().split()) for page in pages)
                assert pages and all(k in text for k in labels)
                for row in view["rows"]:
                    assert all(q in text for q in row), (code,row)
                if view["floor"]==0:
                    colors=[v["color"] for v in pages[0].get_drawings() if v["color"]]
                    assert any(r>.8 and b<.1 and g<.1 for r,g,b in colors)
                    assert any(r>.9 and b<.1 and .65<g<.8 for r,g,b in colors)
            dxf=ezdxf.readfile(group/f"{code}.dxf")
            audit=dxf.audit()
            assert not audit.errors and not audit.fixes
            for k,n in [("KH-KEEP",7),("KH-DEMO",2),("KH-NEW",1)]:
                assert dxf.layers.get(k).dxf.color==n
            model=dxf.modelspace()
            assert Counter(t.dxf.text for t in model.query("TEXT"))==labels
            for line,shape in zip(model.query("POLYLINE"),view["shapes"],strict=True):
                assert line.is_closed==shape["closed"] and line.dxf.layer==shape["layer"]
                for p,q in zip(line.points(),shape["points"],strict=True):
                    assert math.hypot(p.x-q["x"],p.y-q["y"])<1e-6
            items=read(group/f"KIONOV.plan/{code}.json")["items"]
            check_native(items,links,view["shapes"],False)
    print("BP-PHASES",len(sheets),"sheets",data["removed"]["wall_m3"],data["added"]["wall_m3"])


def renovation(study, plans, annual):
    """Match both states of every window against the unrounded static input."""
    data = read(study)["data"]
    project = data["project"]
    assert project["sample"] and project["site"]["kind"] == "renovation"
    assert project["uid"] == "DEMO-HUELLE-6" and data["selected"] == 1
    assert len(data["records"]) == 10 and len(project["weather"]["hours"]) in (24, 8760)
    source = read(plans / "V02/Bauphasen/Bilanz.json")
    floor_sheets = [s for s in read(plans / "V02/Bauphasen/Bauphasen.json")
                    if s["code"].startswith("KH-22-")]
    phase_ids = {row[1] for s in floor_sheets for row in s["rows"] if row[1].startswith("F-")}
    assert len(phase_ids) == 15
    for i, label in enumerate(("A", "B")):
        case = project["cases"][i]
        cfg = case["kh_static"]
        assert label == case["name"] and cfg["example"] and not cfg.get("reference")
        close(case["usage"]["occupancy"] * len(case["model"]["zones"]), 4)
        variant = "V0" + str(i + 1)
        if i:
            assert cfg["audit"]["target"] == "renovation"
            assert cfg["application"]["code"] == "S2R" and not cfg["application"]["extended"]
            assert cfg["phase"]["sha256"] == source["source"]["sha256"]
        else:
            assert not cfg.get("phase")
        obj = "Objektdaten - dati dell'oggetto!"
        path = annual / variant
        values = read(path / "Eingabeplan.json")["Eingaben"]
        result = read(path / "Statik.json")
        assert result["example"] and result["variant"] == label
        assert values[obj + "J8"] == result["review"]["intervention_kind"] == (5, 4)[i]
        assert values[obj + "I6"] == 2 and values[obj + "G18"] == 0
        assert values["Allg. Daten - dati generali!E13"] == "KIONOV Hof Umbau " + label
        if i:
            assert any(q["id"] == "r-cool" and q["section"] == "5.3" for q in result["review"]["checks"])
        from_input = {}
        for addr, part in values.items():
            if not (addr.startswith("Fenster-finestre!B") and isinstance(part, str) and part.startswith("F-")):
                continue
            assert part not in from_input
            ref = addr.split("!B")[1]
            from_input[part] = tuple(values["Fenster-finestre!" + col + ref] for col in ("G", "H", "I"))
        assert set(from_input) == phase_ids
        host, width, height = from_input["F-21"]
        assert host == "W-5"
        close(width, (2.0, 2.2)[i])
        close(height, 1.5)
        active = [p for p in source["positions"] if p["stage"] != ("build", "remove")[i]]
        for part, (wall, width, height) in from_input.items():
            match = [p for p in active if p["part"] == part]
            assert match and all(p["wall"] == wall and p["opening"] for p in match)
            close(sum(p["area_m2"] for p in match), width * height)
        print("BP-UMBAU", label, int(values[obj + "J8"]), len(from_input), "OK")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plans", type=Path)
    parser.add_argument("--visual", action="store_true")
    parser.add_argument("--renovation", type=Path, nargs=2, metavar=("STUDY", "ANNUAL"))
    options = parser.parse_args()
    check(options.plans, options.visual)
    if options.renovation:
        renovation(options.renovation[0], options.plans, options.renovation[1])
