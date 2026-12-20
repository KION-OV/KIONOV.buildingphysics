"""Independently check the two local technical design examples and the cost ledger."""
from argparse import ArgumentParser
from collections import defaultdict
from csv import reader
from math import fsum
from pathlib import Path

from check_klimahaus_residential import check_geometry, check_sun, close, read

BUDGET = "Investition-Investimento!"
ECON = "Daten-Dati!"
VENT = "Lüftung - ventilazione!"
HEAT = "Heizanlagen - Riscaldamento!"


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        values = reader(stream, delimiter=";")
        next(values)
        return list(values)


def quantities(case, review):
    # Derive the target quantities from a separate take-off of the
    # construction materials. Glass itself covers only part of a window.
    materials = review["materials"]
    surfaces = materials["surfaces"]
    entries = materials["entries"]
    windows = {e["location"]: e["area"] for e in entries if e["part"] == "glass"}
    assert len(windows) == 15
    doors = {e["location"]: e["quantity"] for e in entries if e["part"] == "door"}
    assert len(doors) == 1
    walls = [s for s in surfaces if s["id"].startswith("W-")]
    open_area = fsum(windows.values()) + fsum(doors.values())
    close(fsum(s["openings"] for s in walls), open_area)
    net = fsum(s["gross"] for s in walls) - open_area
    close(fsum(s["net"] for s in walls), net)
    def part(prefix):
        return fsum(s["net"] for s in surfaces if s["id"].startswith(prefix))
    pv = case["kh_static"]["solar"]["arrays"]
    amount = {9: net, 12: fsum(doors.values()), 13: fsum(windows.values()),
              18: part("roof-"), 22: part("floor-"),
              154: fsum(a["columns"] * a["rows"] * a["peak_w"] / 1000 for a in pv)}
    shaded = [windows[f"F-{k['id']}"] for k in review["sun"]["entries"]
              if k["kind"] == "exterior"]
    if shaded:
        amount[14] = fsum(shaded)
    b = case["name"] == "B"
    close(amount[9], 248.767228 if b else 246.40678)
    close(amount[18], 95.3296)
    close(amount[22], 95.3296)
    close(amount[154], 5.6 if b else 4)
    assert (14 in amount) == b
    if b:
        close(amount[14], 44.0675)
    return amount


def budget(folder, case, cfg, inputs, review):
    expected = quantities(case, review)
    econ = review["economics"]
    linked = {q["row"]: q for q in econ["linked"]}
    positions = {q["row"]: q for q in econ["items"]}
    assert set(linked) == set(cfg["model_amounts"]) == set(expected)
    assert 140 not in positions and 140 not in linked
    assert not review["solar"]["thermal"]
    assert econ["years"] == 30
    assert not econ["issues"] and not econ["errors"], (econ["issues"], econ["errors"])
    assert econ["checks"] and all(q["ok"] for q in econ["checks"])
    assert ECON + "D17" not in cfg["fields"] and ECON + "E17" not in cfg["fields"]
    sources = defaultdict(dict)
    for addr, title, source, unit, value, total in rows(folder / "Kostenmengen.csv"):
        assert title and addr.startswith(BUDGET + "G")
        k = int(addr.split("!G")[1])
        assert unit == ("kWp" if k == 154 else "m²")
        assert source and source not in sources[k]
        sources[k][source] = float(value)
        close(float(total), expected[k])
    assert sources.keys() == linked.keys()
    for k, wanted in expected.items():
        key = BUDGET + "G" + str(k)
        assert key not in cfg["fields"]
        close(inputs[key], wanted)
        close(positions[k]["amount"], wanted)
        parts = linked[k]["parts"]
        assert sources[k].keys() == parts.keys()
        for token, value in parts.items():
            close(sources[k][token], value)
            deduction = k == 9 and token.startswith(("T-", "F-"))
            assert (value < 0) == deduction
        close(fsum(parts.values()), wanted)
        close(fsum(sources[k].values()), wanted)
    invested = rows(folder / "Investitionen.csv")
    assert len(positions) == len(invested)
    for row, _, desc, price, amount, years, value in invested:
        item = positions[int(row)]
        assert desc == item["name"] and int(years) == item["years"]
        close(float(price), item["unit"])
        close(float(amount), item["amount"])
        close(float(value), item["total"])
        close(item["unit"] * item["amount"], item["total"])
    close(econ["initial"], fsum(p["total"] for p in positions.values()))
    close(econ["specific"] * econ["area"], econ["total"])
    return econ


def services(case, cfg, inputs, review):
    audit = cfg["audit"]
    assert audit["legal"]["application"] == "2026-12-10"
    assert not audit.get("evidence") and not audit.get("facts")
    assert not audit["generators"]["units"]["WP-H"].get("hot_proof")
    assert not review["moisture"]["orphan"]
    products = {s["assembly"].removeprefix("BP ") for s in review["materials"]["surfaces"]}
    assert products == set(audit["moisture"]["elements"])
    assert products == {q["product"] for q in review["moisture"]["elements"]}
    zones = case["model"]["zones"]
    device = audit["mechanical"]["devices"]["1"]
    assert set(device["zones"]) == {z["id"] for z in zones}
    assert device["source"] == review["mechanical"]["rows"][0]["source"] == "default_values"
    volume = fsum(z["volume"] for z in zones)
    close(volume * case["usage"]["air_change"], device["gross_flow"])
    close(case["usage"]["recovery"], 0.7)
    for cell, expected in (("G13", 160), ("G14", 70), ("G16", 0), ("G17", 0.4),
                           ("G18", volume), ("G19", 24)):
        assert VENT + cell not in cfg["fields"]
        close(inputs[VENT + cell], expected)
    generator = review["generators"]["units"][0]
    assert generator["id"] == "WP-H" and generator["dhw"]
    assert len(generator["points"]) == 4
    for i, cop in enumerate([2.7, 1.9, 4.5, 3.0]):
        point = generator["points"][i]
        key = HEAT + f"J{121 + i}"
        assert point["address"] == key
        close(point["input"], cop)
        close(point["effective"], cop * 0.7)
        close(inputs[key], cop * 0.7)
    states = {q["id"]: q["outcome"] for q in review["checks"]}
    assert states["gen-WP-H-derating"] == "review"
    for key in ["gen-WP-H-hot", "bdt-count", "n50", "etics-install", "joint-temperature"]:
        assert states[key] == "missing", (key, states[key])
    for key in ["gen-WP-H-report", "blower", "junctions", "plant"]:
        assert states[key] == "document", (key, states[key])
    assert states.get("moisture-scope") in (None, "met")


def check(study, root):
    data = read(study)["data"]
    project = data["project"]
    assert [q["name"] for q in project["cases"]] == ["A", "B"]
    for i, case in enumerate(project["cases"]):
        b = i == 1
        cfg = case["kh_static"]
        assert cfg["example"] and not cfg["surfaces_confirmed"] and not cfg.get("reference")
        variant = "V0" + str(i + 1)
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
        assert inputs["Allg. Daten - dati generali!E13"] == "KIONOV Hof Planung " + case["name"]
        plan = read(root / "Plaene" / variant / "Einreichplan/Plan.json")
        check_sun(case, cfg, b)
        check_geometry(case, plan, inputs, review, b)
        services(case, cfg, inputs, review)
        econ = budget(folder, case, cfg, inputs, review)
        vals = calc["values"]
        assert vals["rating"] == vals["winter_class"] == ("A" if b else "B")
        close(vals["heat"], 4556.93769863 if b else 5330.98998797)
        close(vals["cool"], 748.99076661 if b else 4364.189387106)
        close(vals["hot_water"], 2237.52615181)
        h = next(q["result"]["values"] for q in data["records"]
                 if q["case"] == i and q["result"]["method"] == "Energy")
        assert h["hours"] == 8760
        for key in ("heat", "cool"):
            close(fsum(m[key] for m in h["monthly"]), h[key])
        print("BP-MODEL-AMOUNTS", variant, len(econ["linked"]), round(econ["initial"], 2),
              round(econ["total"], 2), round(vals["heat"], 3), round(vals["cool"], 3),
              "hourly", round(h["heat"], 3), round(h["cool"], 3), "OK")


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("study", type=Path)
    parser.add_argument("dossier", type=Path)
    args = parser.parse_args()
    check(args.study, args.dossier)
