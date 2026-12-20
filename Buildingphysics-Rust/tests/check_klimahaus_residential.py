"""Cross-check the synthetic two-storey residential examples without Excel."""
from argparse import ArgumentParser
from math import isclose
from pathlib import Path
import json


def read(path):
    return json.loads(path.read_bytes())


def close(value, expected):
    assert isinstance(value, (int, float)) and isclose(
        value, expected, abs_tol=1e-6, rel_tol=1e-10
    ), (value, expected)


def check_sun(case, config, improved):
    devices = config["audit"]["sun"]
    assert devices["complete"]
    windows = {o["id"] for f in case["model"]["faces"]
               for o in f["openings"] if o["kind"] == "window"}
    assert len(windows) == 15
    assert {str(i) for i in windows} == set(devices["windows"])
    for key in windows:
        device = devices["windows"][str(key)]
        if not improved:
            assert device["kind"] == "none" and not device.get("gtot")
            continue
        parts = case["parts"]
        product = parts["assignments"][f"F-{key}"]
        assert product in {"FE01@2", "FE02@2", "FE03@2"}
        window = parts["products"][product]["part"]["window"]
        assert (window["ug"], window["uf"], window["edge_psi"]) == (0.58, 0.95, 0.032)
        assert not window.get("declared_uw")
        assert device["kind"] == "exterior" and device["product"] == 1
        assert device["reference"] == "Beispiel / Esempio"
        close(device["gtot"], window["g"] * 0.18)
    if improved:
        for code in ("BP01", "DA02", "FE01", "FE02", "FE03"):
            parts = case["parts"]
            assert code + "@1" not in parts["assignments"].values()
            assert code + "@2" in parts["assignments"].values()
            part = parts["products"][code + "@2"]["part"]
            assert part["revision"] == 2 and "Beispiel" in part["source"]
            for field in ("opening_alpha", "acoustic_source", "r_db", "ln_db"):
                assert part.get(field) is None
            if code in ("BP01", "DA02"):
                material, mm = ("X", 240) if code == "BP01" else ("M", 340)
                assert [l["mm"] for l in part["layers"] if l["material"] == material] == [mm]


def check_geometry(case, plan, inputs, review, improved):
    # L-shaped building, flat roof. All dimensions include the full envelope.
    footprint = 12.36 * 8.36 - 4.0 * 2.0
    perimeter = 2 * (12.36 + 8.36)
    foundation = 0.596 if improved else 0.496
    roof = 0.486 if case["name"] == "A" else (0.4502 if improved else 0.3302)
    height = foundation + 3.0 + 0.33 + 2.75 + roof
    zones = case["model"]["zones"]
    assert len(zones) == 9
    net = sum(z["area"] for z in zones)
    air = sum(z["volume"] for z in zones)
    close(net, 152.7692)
    close(air, 439.6031)
    assert plan["exterior"] and not plan["confirmed"]
    assert not plan["north_assumed"] and plan["north_deg"] == 0
    close(plan["area_m2"], 2 * footprint)
    close(plan["volume_m3"], height * footprint)
    close(plan["vertical_m2"], height * perimeter)
    close(plan["horizontal_m2"], 2 * footprint)
    close(plan["envelope_m2"], height * perimeter + 2 * footprint)
    assert len(plan["pages"]) == 1
    decks = plan["pages"][0]["decks"]
    assert len({d["id"] for d in decks}) == len(decks) == 9
    assert all(d["basis"] == "exterior" for d in decks)
    for floor, count in ((0, 5), (1, 4)):
        faces = [d for d in decks if d["floor"] == floor]
        assert len(faces) == count
        close(sum(d["model_m2"] for d in faces), footprint)
        close(sum(d["projection_m2"] for d in faces), footprint)
    for key, value in [("F9", 2 * footprint), ("F10", net), ("F11", height * footprint),
                       ("F12", air), ("G18", 0)]:
        close(inputs["Objektdaten - dati dell'oggetto!" + key], value)
    gauges = {"foundation": foundation * 1000, "wall": 360, "slab": 330, "roof": roof * 1000}
    assert {q["kind"] for q in review["dimensions"]["rows"]} == set(gauges)
    for q in review["dimensions"]["rows"]:
        assert not q["manual"]
        close(q["used_mm"], gauges[q["kind"]])
        close(q["used_delta_mm"], 0)
    solar = review["solar"]
    assert solar["pv"] and not solar["confirmed"] and not solar["issues"]
    assert len(solar["layout"]["fields"]) == len(solar["limits"]) == 1
    field = solar["layout"]["fields"][0]
    modules = 14 if improved else 10
    peak = 0.4 * modules
    assert field["count"] == modules and field["module"]["peak_w"] == 400
    close(field["kw"], peak)
    close(solar["inputs"]["J40"], footprint)
    close(solar["inputs"]["G42"], peak)
    limit = solar["limits"][0]
    assert not limit["nature"] and limit["density"] == 50
    close(limit["required"], 0.05 * footprint)
    close(limit["gap"], max(0, 0.05 * footprint - peak))
    assert limit["outcome"] == ("met" if improved else "failed")


def check(path, root, design):
    data = read(path)["data"]
    project = data["project"]
    assert project["uid"] == "DEMO-HUELLE-6" and not data.get("link")
    assert len(project["weather"]["hours"]) == 8760
    assert len(data["records"]) == 10 and data["selected"] == int(design)
    cases = project["cases"]
    assert [case["name"] for case in cases] == ["A", "B"]
    for index, case in enumerate(cases):
        variant = "V0" + str(index + 1)
        improved = design and index == 1
        config = case["kh_static"]
        assert config["example"] and config["north_confirmed"]
        assert not config.get("reference") and not config["surfaces_confirmed"]
        assert config["gauge"]["foundation"] == "raft"
        assert not case["per_zone"]
        close(case["usage"]["occupancy"] * len(case["model"]["zones"]), 4)
        folder = root / "Berechnung" / variant
        assert not (folder / "ProCasaClima").exists()
        calc = read(folder / "Statik.json")
        assert calc["variant"] == case["name"] and calc["example"]
        assert calc["version"] == "1.3.7" and calc["seasonal_sum_ok"]
        assert set(calc["issues"]) == {"example", "contour"}
        assert calc["elevation"] == dict(reference_m=262, offset_m=0, building_m=262)
        review = calc["review"]
        assert review["preliminary"]
        inputs = read(folder / "Eingabeplan.json")["Eingaben"]
        expected = "KIONOV Hof " + ("Entwurf " if design else "Aussen ") + case["name"]
        assert inputs["Allg. Daten - dati generali!E13"] == expected
        plan = read(root / "Plaene" / variant / "Einreichplan/Plan.json")
        assert (plan["name"], plan["variant"]) == (project["name"], case["name"])
        check_geometry(case, plan, inputs, review, improved)
        checks = {q["id"]: q for q in review["checks"]}
        assert checks["plan-dimensions"]["value"] == "17 / 17"
        assert checks["plan-dimensions"]["outcome"] == "met"
        failed = {k for k, q in checks.items() if q["outcome"] == "failed"}
        assert any(q["outcome"] == "document" for q in checks.values())
        if improved:
            assert not failed
        else:
            assert {"pv", "class"} <= failed
            assert ("summer-cooling" in failed) == (index == 0)
        if design:
            u = case["usage"]
            assert (u["start_hour"], u["end_hour"]) == (8, 18)
            close(u["air_change"] * 439.6031, 160)
            close(u["recovery"], 0.80)
            close(u["shade"], 0.38 if improved else 0)
            close(u["night_air"], 1.5 if improved else 0)
            for cell, value in [("G13", 160), ("G14", 80), ("G18", 439.6031), ("G19", 24)]:
                close(inputs["Lüftung - ventilazione!" + cell], value)
            check_sun(case, config, improved)
            assert review["sun"]["applicable"] == 9
            assert review["sun"]["qualified"] == (9 if improved else 0)
            assert ("sun-all" in failed) == (not improved)
        results = calc["values"]
        assert results["rating"] == ("A0" if improved else "B")
        assert results["winter_class"] == ("A" if improved else "B")
        close(results["hot_water"], 2237.52615181)
        records = {q["result"]["method"]: q["result"]["values"] for q in data["records"]
                   if q["case"] == index}
        assert set(records) == {"Heat", "Bridge", "Energy", "Light", "Sound"}
        hourly = records["Energy"]
        assert hourly["hours"] == sum(q["hours"] for q in hourly["monthly"]) == 8760
        assert [q["month"] for q in hourly["monthly"]] == list(range(1, 13))
        for kind in ("heat", "cool"):
            close(sum(q[kind] for q in hourly["monthly"]), hourly[kind])
            assert hourly[kind] > 0 and results[kind] > 0
        print("BP-RESIDENTIAL", variant, "design" if design else "base",
              results["rating"], "static", round(results["heat"], 3), round(results["cool"], 3),
              "hourly", round(hourly["heat"], 3), round(hourly["cool"], 3), "OK")


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("study", type=Path)
    parser.add_argument("dossier", type=Path)
    parser.add_argument("--design", action="store_true")
    args = parser.parse_args()
    check(args.study, args.dossier, args.design)
