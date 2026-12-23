"""Independent checks for the detached Haus am Hof Nature, R and VMC examples."""
import argparse
from datetime import datetime, timedelta
from pathlib import Path
import json
import math

FIRST_ROW = {
    "580c2562257315c70ab311d89058f4706353a3ca00e6b53166e3d78e20297911": 33,
    "df7f4e6ac2e005a703910633d18ab9695df07fcd5af9b3caa461d36ba630ab24": 35,
}
OBJECT = "Objektdaten - dati dell'oggetto!"


def read(path):
    return json.loads(path.read_bytes())


def ventilation(audit, use, zones, i):
    flow, maximum, recovery = [(245, 350, 81), (315, 450, 91)][i]
    unit, = audit["indoor"]["units"]
    device = audit["mechanical"]["devices"]["1"]
    point = device["point"]
    assert point["row"] == FIRST_ROW[point["sha256"]] + i and point["position"] == 2
    assert point["title"].endswith(["LG 350 F", "LG 450 V"][i])
    assert point["specific"] == [.16, .22][i]
    assert point.get("latent") == [69, None][i]
    assert point["flow"] == point["reference"] == device["gross_flow"] == flow
    assert point["maximum"] == maximum and point["recovery"] == recovery
    assert math.isclose(flow / maximum, .7)
    assert unit["route"] == "mechanical" and unit["supply"] == {"1": flow}
    assert set(unit["zones"]) == set(device["zones"]) == {z["id"] for z in zones}
    assert math.isclose(use["air_change"] * sum(z["volume"] for z in zones), flow)
    assert use["night_air"] == 0 and math.isclose(use["recovery"], recovery / 100)
    radon = audit["radon"]
    assert radon["municipality"] == 8 and radon["contact"] is True
    assert all(radon[k] is None for k in ("basic", "slab", "extraction", "basement"))


def static(folder, i, mode):
    v = f"V0{i + 1}"
    d = folder / "Berechnung" / v if (folder / "Berechnung").is_dir() else folder / v
    result = read(d / "Statik.json")
    assert result["elevation"] == dict(reference_m=262, building_m=262, offset_m=0)
    assert len(result["sections"]) == 71 and all(not row["engine_errors"] for row in result["sections"])
    assert result["seasonal_sum_ok"] and len(result["months"]) == 12
    fields = read(d / "Eingabeplan.json")["Eingaben"]
    assert fields[OBJECT + "J8"] == (3 if mode == "r" else 1)
    assert fields[OBJECT + "J6"] is (i == 0 and mode != "vmc")
    if mode == "vmc":
        expected = [(5928.647085, 3653.964616), (5968.922802, 1661.968473)][i]
        assert not (d / "ProCasaClima" / "Abgleich.json").exists()
        checks = {x["id"]: x["outcome"] for x in result["review"]["checks"]}
        for k in ("nature-vent-13", "nature-air-u1-q", "nature-air-u1-n"):
            assert checks[k] == ("met" if i else "failed")
        for k in ("nature-vent-ref", "nature-vent-max", "nature-vent-volume-1", "nature-vent-allocation-1"):
            assert checks[k] == "met"
        assert checks["nature-vent-report"] == "document"
        assert checks["nature-radon-base"] == checks["nature-radon-slab"] == "missing"
        guide = folder / "Plaene" / v / "Zeichenhilfe"
        if guide.is_dir():
            data = read(guide / "Zeichenhilfe.json")
            unit, = data["ventilation"]["units"]
            device, = unit["devices"]
            assert data["radon"]["code"] == "021008"
            assert not device["warnings"] and not data["ventilation"]["warnings"]
            assert unit["reference_m3h"] == unit["design_m3h"] == [245, 315][i]
            assert round(unit["required_m3h"], 2) == [246.31, 270.96][i]
            assert device["lookup_row"] == 90 + i and device["ratio"] == 70
    else:
        expected = [(6560.981942, 3858.353535), (7295.532545, 1948.781677)][i]
    for key, value in zip(("heat", "cool"), expected):
        assert abs(result["values"][key] - value) < 1e-5, (key, result["values"][key], value)


def check(study, mode, base, result=None, original=None):
    data = read(study)["data"]
    project = data["project"]
    source = read(base)["data"]["project"]
    assert project["sample"] and project["uid"] == source["uid"] == "DEMO-HUELLE-6"
    assert not data.get("link") and not data.get("dossiers") and not data.get("joint_runs")
    assert data["selected"] == 1 and len(data["records"]) == 10
    assert project["site"]["kind"] == ("renovation" if mode == "r" else "new")
    assert source["weather"] == project["weather"] and source["weather_site"] == project["weather_site"]
    hours = project["weather"]["hours"]
    assert len(hours) in (24, 8760, 8784)
    if len(hours) > 24:
        first, last = (datetime.fromisoformat(hours[k]["time_utc"].replace("Z", "+00:00")) for k in (0, -1))
        assert first.isoformat().endswith("-01-01T01:00:00+00:00")
        assert last == first + timedelta(hours=len(hours) - 1)
        assert last.isoformat() == f"{first.year + 1:04}-01-01T00:00:00+00:00"
    control = read(original)["data"]["project"] if original else None
    assert [c["name"] for c in project["cases"]] == ["A", "B"]
    for i, case in enumerate(project["cases"]):
        cfg = case["kh_static"]
        assert cfg["example"] and not cfg.get("reference") and not cfg["audit"].get("evidence")
        assert cfg["fields"][OBJECT + "J8"] == (3 if mode == "r" else 1)
        assert cfg["fields"][OBJECT + "J6"] is (i == 0 and mode != "vmc")
        audit = cfg["audit"]
        assert audit["target"] == ("renovation" if mode == "r" else "nature")
        assert audit["legal"]["intervention"] == ("first" if mode == "r" else "new")
        if mode == "r":
            assert audit["legal"]["existing"] == "before2005" and audit["generators"]["units"]
        pv, thermal = cfg["solar"]["arrays"]
        assert pv["rows"] * pv["columns"] * pv["peak_w"] == [3000, 4400][i]
        assert pv["tilt"] == thermal["tilt"] == 35
        assert pv["azimuth"] == thermal["azimuth"] == 90 * i
        zones = case["model"]["zones"]
        assert len(zones) == 9 and math.isclose(case["usage"]["occupancy"] * len(zones), 4)
        if mode == "vmc":
            ventilation(audit, case["usage"], zones, i)
        records = {r["result"]["method"]: r["result"]["values"] for r in data["records"] if r["case"] == i}
        assert set(records) == {"Heat", "Bridge", "Energy", "Light", "Sound"}
        energy = records["Energy"]
        assert energy["hours"] == len(hours) and len(energy["monthly"]) == (1 if len(hours) == 24 else 12)
        for key in ("heat", "cool"):
            assert math.isclose(energy[key], sum(r[key] for r in energy["monthly"]), abs_tol=1e-7)
        if control:
            assert mode != "vmc"
            old = control["cases"][i]
            assert old["model"] == case["model"] and old["parts"] == case["parts"]
            for field in (set(cfg) | set(old["kh_static"])) - {"notes", "reference"}:
                assert old["kh_static"].get(field) == cfg.get(field), field
        if result:
            static(result, i, mode)
        print("BP-NATURE-EXAMPLE", mode, case["name"], len(hours), round(energy["heat"], 3),
              round(energy["cool"], 3), "OK")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("study", type=Path)
    p.add_argument("mode", choices=("nature", "r", "vmc"))
    p.add_argument("base", type=Path)
    p.add_argument("--result", type=Path)
    p.add_argument("--original", type=Path)
    args = p.parse_args()
    check(args.study, args.mode, args.base, args.result, args.original)
