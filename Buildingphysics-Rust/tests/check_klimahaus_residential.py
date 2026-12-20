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


def check_geometry(case, plan, inputs, review, improved, nature=False, systems=False):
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
    extra = improved and systems
    fields = solar["layout"]["fields"]
    assert len(fields) == (2 if extra else 1)
    modules = 14 if improved else 10
    count = modules + int(extra)
    peak = 0.4 * count
    assert len(solar["limits"]) == (2 if nature else 1)
    if nature:
        requirement = solar["limits"][1]
        assert requirement["nature"] and requirement["density"] == 60
        close(requirement["required"], 0.06 * footprint)
        close(requirement["gap"], max(0, 0.06 * footprint - peak))
        assert requirement["outcome"] == ("met" if extra else "failed")
    field = fields[0]
    assert field["count"] == modules and field["module"]["peak_w"] == 400
    close(field["kw"], 0.4 * modules)
    if extra:
        assert fields[1]["count"] == 1 and fields[1]["module"]["peak_w"] == 400
        close(fields[1]["kw"], 0.4)
    close(solar["inputs"]["G40"], 2 * count)
    close(solar["inputs"]["J40"], footprint)
    close(solar["inputs"]["G42"], peak)
    limit = solar["limits"][0]
    assert not limit["nature"] and limit["density"] == 50
    close(limit["required"], 0.05 * footprint)
    close(limit["gap"], max(0, 0.05 * footprint - peak))
    assert limit["outcome"] == ("met" if improved else "failed")


def check_station(folder, config, calc, advanced):
    """Check station provenance, May coverage and the annual controls for Haus am Hof."""
    plan = read(folder / "Eingabeplan.json")
    weather = config.get("weather")
    issues = {"example", "contour"}
    if weather is not None:
        assert weather == {"station": "Bolzano", "sha256":
                           "da933632c9662e9cc2e62c7f7dd9e61880ea24785e36a55314b594532c50a1cd"}
        profile = {"source": weather, "correction_m": 0.0}
        assert plan["Stundenklima"] == calc["weather"] == profile
        if advanced:
            issues.add("cooling-unmet")
        values = calc["review"]["production"]["values"]
        expected = 42.579080704968476 if advanced else 0
        close(values["monatliche Berechnung!QH170"], expected)
        close(values["monatliche Berechnung!QH162"], expected)
        for row in range(163, 167):
            close(values[f"monatliche Berechnung!QH{row}"], 0)
    else:
        assert plan.get("Stundenklima") is None and calc.get("weather") is None
    assert set(calc["issues"]) == issues


def check_station_pdf(folder, calc, reference):
    import fitz

    with fitz.open(folder / "Berechnung.pdf") as document:
        start = " ".join(document[0].get_text().split())
        text = " ".join(page.get_text() for page in document)
    weather = calc.get("weather")
    if weather is None:
        assert "Vorlagenwerte" in start or "Dati orari del modello" in start
        return
    src = weather["source"]
    assert src["station"] in start and ("Stationsdaten" in start or "Dati della stazione" in start)
    assert "8 760 h" in start and ("Höhenkorrektur" in start or "Correzione di quota" in start)
    assert src["sha256"] in "".join(text.split())
    if "cooling-unmet" in calc["issues"]:
        assert "42,58 kWh" in start and ("Mai" in start or "Maggio" in start), start[-520:]
        assert "Ungedeckter Kühlbedarf" in start or "Freddo non coperto" in start
    if reference:
        assert "8.760 Stunden gleich" in text or "8.760 ore uguali" in text


def check_reference(folder, refs, index, linked=None):
    """Match this synthetic study to its optional pair of read-only XLSM files."""
    path = folder / "ProCasaClima"
    if refs is None:
        assert linked is None and not path.exists()
        return
    from hashlib import sha256
    from check_klimahaus_return_pair import check_sheet_values, same_cell

    assert len(refs) == 2 and not refs[0].samefile(refs[1])
    variant = "AB"[index]
    data = read(folder / "Statik.json")
    plan = read(folder / "Eingabeplan.json")
    report = read(path / "Abgleich.json")
    content = refs[index].read_bytes()
    assert sha256(content).hexdigest() == report["source_sha256"], variant
    assert report["source_sha256"] != report["template_sha256"]
    assert variant == data["variant"] == plan["Variante"] == report["variant"]
    assert plan["Projekt"] == data["project"] == report["project"] == "DEMO-HUELLE-6"
    assert plan["Version"] == data["version"] == "1.3.7"
    assert plan["Modell"] == data["model_sha256"] == report["model_sha256"]
    assert plan["Vorlage"] == data["template_sha256"] == report["template_sha256"]
    assert data["input_sha256"] == report["input_sha256"]
    assert data.get("weather") == plan.get("Stundenklima")
    if data.get("weather"):
        assert report["weather"] == {
            "profile": data["weather"], "hours": 8760, "changed": 0, "first_hour": None,
        }
    else:
        assert report.get("weather") is None
    if linked is not None:
        assert linked == {
            "sha256": report["source_sha256"], "template": data["template_sha256"],
            "inputs": data["input_sha256"], "scope": data["review"]["scope"],
        }, variant
    inputs, results = plan["Eingaben"], report["results"]
    assert len(inputs) == data["fields"] == report["fields"]
    assert report["annual_complete"] and not report["extra"] and not report.get("input_changes")
    assert report["deviations"] == 0 and not report.get("precision")
    absent = {"gwp_lifecycle", "icc", "nature_lifecycle", "drinking_water",
              "water_impact", "water_reference", "water_fraction", "water", "water_gain"}
    ids = {item["id"] for item in results}
    title = inputs["Allg. Daten - dati generali!E13"]
    if title in ("KIONOV Hof Bilanz " + variant, "KIONOV Hof Technik " + variant):
        assert not report["missing"] and absent <= ids
        expected = (2186, 2194)
    else:
        assert sorted(report["missing"]) == sorted(absent)
        expected = (2066, 2074) if title == "KIONOV Hof Planung " + variant else (2052, 2059)
    assert len(ids) == len(results) == expected[index]
    assert {"heat", "cool", "hot_water", "rating", "co2", "primary"} <= ids
    for item in results:
        assert item["equal"] and same_cell({"value": item["local"]}, {"value": item["reference"]}), item["cell"]
        if item["id"] in data["values"]:
            assert same_cell({"value": item["local"]}, {"value": data["values"][item["id"]]}), item["id"]

    structure = report["structure"]
    assert structure["date_system_equal"] and structure["sheets_equal"]
    assert not structure["overlaps"] and not structure["examples"]
    for key in ("formulas", "tables", "controls", "definitions"):
        assert not any(structure[key][k] for k in ("changed", "missing", "additional"))
    total = report["cells"]["total"]
    assert total["evaluated"] == 811598 and not any(
        total[k] for k in ("changed", "missing_formula", "additional_formula", "missing_cache", "engine_errors"))
    # Reuse the standalone XML reader. The original, unchanged inputs must be
    # literals. Each compared result must be the saved value of a formula.
    fields = [{"xlsm": key, "original": {"value": value}} for key, value in inputs.items()]
    readings = [{"xlsm": m["cell"], "original": {"stored": {"value": m["reference"]}}}
                for m in results]
    check_sheet_values(content, {"roundtrip": {"fields": fields, "results": readings}}, "original")
    print("BP-RESIDENTIAL-XLSM", variant, len(fields), len(readings), len(report["missing"]), total["evaluated"], "OK")


def check(path, root, design, references=None, pdf=False):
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
        assert not config["surfaces_confirmed"]
        assert config["gauge"]["foundation"] == "raft"
        assert not case["per_zone"]
        close(case["usage"]["occupancy"] * len(case["model"]["zones"]), 4)
        folder = root / "Berechnung" / variant
        check_reference(folder, references, index, config.get("reference"))
        calc = read(folder / "Statik.json")
        assert calc["variant"] == case["name"] and calc["example"]
        assert calc["version"] == "1.3.7" and calc["seasonal_sum_ok"]
        check_station(folder, config, calc, improved)
        if pdf:
            check_station_pdf(folder, calc, references)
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
    parser.add_argument("--references", nargs=2, type=Path, metavar=("XLSM_A", "XLSM_B"))
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    check(args.study, args.dossier, args.design, args.references, args.pdf)
