"""Audit the local Haus am Hof exports and the separately saved Launcher imports.

Run once per variant and layout. Read only the ZIP/XML of the three files.
The 17-sheet project and the 16-sheet residential, cost, CHP, network and
direct heating studies have different inputs.
"""
import argparse
from collections import Counter
import csv
from pathlib import Path
from xml.etree import ElementTree as ET
import zipfile

from check_klimahaus_dossier import digest, read, same
from check_klimahaus_roundtrip import values


def compare(actual, cell, address):
    expected = cell.get("error", cell["value"])
    assert same(actual, expected) or (actual is None and expected == ""), (address, actual, cell)


def example(folder, data):
    variant = folder.name.removeprefix("Rueckimport-")
    assert variant in ("A", "B")
    if data["layout"] == "excel":
        assert data["project"] == f"KIONOV Haus am Hof {variant}"
        return variant, ""
    assert data["layout"] == "launcher"
    if data["project"] in (f"KIONOV Hof Kosten {variant}", f"KIONOV Hof Wohnen {variant}"):
        return variant, ""
    if data["project"] == f"KIONOV Hof Hoehe Solar {variant}":
        return variant, "Netz"
    for system in ("KWK", "Netz", "Strom", "Nature", "R"):
        if data["project"] == f"KIONOV Hof {system} Solar {variant}":
            assert system != "Strom" or variant == "A"
            return variant, system
    raise AssertionError(data["project"])


PUBLIC = "Objektdaten - dati dell'oggetto!J6"
HEAT = "Heizanlagen - Riscaldamento!"
FACTOR = HEAT + "K189"
EFFICIENT = HEAT + "L191"
ENERGY = {"primary", "renewable", "global_primary"}


def declarations(system, variant):
    fields = {}
    if system == "Netz":
        fields.update({FACTOR: ("renewable_factor", "Factor", 0.161 if variant == "A" else 0.0),
                       EFFICIENT: ("efficient_district", "Efficient", variant == "A")})
    if system:
        public = system == "Strom" or (system in ("Nature", "R") and variant == "A")
        fields[PUBLIC] = ("public_use", "Public", public)
    return fields


def preview(folder, data, excel):
    variant, system = example(folder, data)
    audit = data["roundtrip"]
    trial = audit["preview"]
    assert trial["schema"] == "kionov.klimahaus.import-preview/1"
    assert not trial["written"] and not trial["approved"] and not trial["blocked"]
    inputs = {f["xlsm"]: f for f in audit["fields"]}
    changes = {c["xlsm"]: c for c in trial["changes"]}
    extra = declarations(system, variant)
    assert len(changes) == len(trial["changes"]) == 110 + len(extra)
    assert extra.keys() <= changes.keys()
    for key, c in changes.items():
        field = inputs[key]
        assert field["received"] == {"value": None}
        assert c["xlsx"] == field["xlsx"]
        compare(c["value"], field["original"], key)
        if key in extra:
            source, _, value = extra[key]
            assert c["source"] == source and field["xlsx"] is field["sent"] is field["export_status"] is None
            assert type(value) is type(c["value"]) and same(c["value"], value)
        elif key == "Daten-Dati!D22":
            assert c["source"] == "market_rate" and not c["xlsx"]
        elif key == "Solaranlage - Impianti solari!J40":
            assert c["source"] == "area"
            assert c["xlsx"] == "Solaranlage - Impianti solari!C19"
        else:
            assert c["source"] == "transfer" and c["xlsx"].startswith("Costi-Benefici!B")
            compare(c["value"], field["sent"], key)
    pv = set() if system == "R" or (system and variant == "A") else {"pv_verification"}
    energy = ENERGY if system == "Netz" and variant == "A" else set()
    expected = [
        ("transfer", 108, "Transfer", {"owner_cost", "user_cost", "global_cost"} | pv | energy),
        ("market_rate", 1, "Costs", pv | energy),
        ("area", 1, "Restored", energy),
    ]
    expected.extend((source, 1, label, set()) for source, label, _ in extra.values())
    for stage, (source, added, filename, different) in zip(trial["stages"], expected, strict=True):
        assert (stage["source"], stage["added"]) == (source, added)
        assert stage["equal"] == (154 if system else 145) - len(different)
        assert stage["different"] == len(different) and stage["empty"] == (0 if system else 3) and stage["errors"] == (0 if system else 6)
        live = None
        if excel:
            doc = read(excel / f"{variant}-{filename}.json")
            assert doc["source_sha256"] == data["import_sha256"] and doc["version"] == "1.3.7"
            assert doc["variant"] == variant and doc["file"] == filename
            assert len(doc["errors"]) == (0 if system else 6)
            live = doc["values"] | doc["errors"]
            assert len(live) == 154
        for row, value in zip(audit["results"], stage["readings"], strict=True):
            ident = row["id"]
            original = row["original"]["calculated"]
            assert ident == value["id"]
            if ident in different:
                assert value["state"] == "different"
                assert not same(original["value"], value["value"]["value"])
            else:
                assert value["state"] == (row["state"] if row["state"] in ("error", "empty") else "equal")
                compare(value["value"].get("error", value["value"]["value"]), original, ident)
            if live is not None:
                compare(live[ident], value["value"], ident)
        print("BP-TRIAL", variant, source, added, stage["equal"], stage["different"])
    for name, count in (("Ergaenzungen", len(changes)), ("Proberechnung", len(expected) * 154)):
        with (folder / f"{name}.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            table = list(csv.reader(stream, delimiter=";"))
            assert len(table) == count + 1 and len({len(v) for v in table}) == 1


def replay(folder, data, excel=None):
    variant, system = example(folder, data)
    audit = data["roundtrip"]
    check = audit["replay"]
    assert check["schema"] == "kionov.klimahaus.original-input-check/1"
    assert not (check["written"] or check["approved"] or check["blocked"])
    assert (check["equal"], check["different"], check["errors"], check["empty"]) == ((154, 0, 0, 0) if system else (145, 0, 6, 3))
    launcher = data["layout"] == "launcher"
    costs = launcher and data["project"] != f"KIONOV Hof Wohnen {variant}"
    types = 5 if variant == "A" else 6
    adjusted = {r["xlsm"]: r for r in check["adjustments"]}
    assert len(adjusted) == len(check["adjustments"]) == audit["changed"]
    extra = declarations(system, variant)
    residual = 19 if launcher else 21
    assert len(adjusted) == types + residual + (110 if costs else 0) + len(extra)
    assert check["outside_preview"] == types + residual
    groups = {"construction": types, "window": 4, "ground": 14, "electric": 1}
    if costs:
        groups.update(costs=109, solar=1)
    elif not launcher:
        groups.update(heating=2)
    if system == "Netz":
        groups.update(heating=2)
    if system:
        groups.update(other=1)
        assert adjusted["Objektdaten - dati dell'oggetto!J6"]["section"] == "other"
    assert Counter(c["section"] for c in adjusted.values()) == groups
    assert {k for k, v in adjusted.items() if v["in_preview"]} == {
        c["xlsm"] for c in audit.get("preview", {}).get("changes", [])}
    assert check["cleared_errors"] == 14 and check["cleared"] == (1 if launcher else 2)
    assert check["replaced"] == 0 and check["filled"] == types + (114 if costs else 4 if launcher else 5) + len(extra)
    for f in audit["fields"]:
        k = f["xlsm"]
        assert (k in adjusted) == (f["state"] == "different")
        if k not in adjusted:
            continue
        if f["received"].get("error") == "#N/A":
            assert f["original"] == {"value": None} and adjusted[k]["operation"] == "clear_error"
        elif f["received"]["value"] is None:
            assert f["original"]["value"] is not None and adjusted[k]["operation"] == "fill"
        else:
            assert f["original"] == {"value": None} and adjusted[k]["operation"] == "clear"
    live = None
    if excel:
        info = read(excel / f"{variant}-Inputs.json")
        assert data["version"] == ("1.3.7" if launcher else "versione: 1.3.7")
        assert info["version"] == "1.3.7" and info["file"] == "Inputs" and info["variant"] == variant
        assert info["source_sha256"] == data["import_sha256"]
        live = info["values"] | info["errors"]
    for row, value in zip(audit["results"], check["readings"], strict=True):
        assert row["id"] == value["id"]
        assert value["state"] == (row["state"] if row["state"] in ("error", "empty") else "equal")
        compare(value["value"].get("error", value["value"]["value"]), row["original"]["calculated"], row["id"])
        if live is not None:
            compare(live[row["id"]], value["value"], row["id"])
    for name, count in (("Kontrolleingaben", len(adjusted)), ("Kontrollrechnung", 154)):
        with (folder / f"{name}.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            table = list(csv.reader(stream, delimiter=";"))
            assert len(table) == count + 1 and len({len(v) for v in table}) == 1
    print("BP-CONTROL", variant, len(adjusted), check["outside_preview"], check["equal"])


def check(folder, original, source, imported, layout, excel=None, trial=False, control=False):
    data = read(folder / "Importvergleich.json")
    variant, system = example(folder, data)
    audit = data["roundtrip"]
    assert data["layout"] == layout
    launcher = layout == "launcher"
    home = data["project"] == f"KIONOV Hof Wohnen {variant}"
    costs = launcher and not home
    assert data["schema"] == "kionov.klimahaus.import/1"
    assert audit["schema"] == "kionov.klimahaus.roundtrip/1"
    assert data["export_sha256"] == digest(source)
    assert audit["original_sha256"] == digest(original)
    assert data["import_sha256"] == digest(imported)
    assert len({data["template_sha256"], data["import_sha256"], audit["original_sha256"]}) == 3
    with zipfile.ZipFile(source) as book:
        sheets = ET.fromstring(book.read("xl/workbook.xml")).find("{*}sheets")
        assert len(sheets) == (16 if launcher else 17)
        assert any(e.get("name") == "Dati gen_DLH6" for e in sheets) != launcher
    errors = {"Costi-Benefici!B546": "#N/A"} if launcher else {"Daten!B402": "#VALUE!"}
    assert data["errors"] == errors
    assert audit["cache_missing"] == audit["cache_differences"] == 0
    fields, results = audit["fields"], audit["results"]
    if home or system in ("Nature", "R") or data["project"] == f"KIONOV Hof Hoehe Solar {variant}":
        value = next(r for r in fields if r["xlsm"] == "Objektdaten - dati dell'oggetto!G18")
        assert value["xlsx"] == "Daten!C53" and value["state"] == value["export_status"] == "equal"
        for key in ["original", "sent", "received"]:
            assert type(value[key]["value"]) in (int, float) and value[key]["value"] == 0
    assert len(results) == 154
    assert audit["changed"] == sum(v["state"] == "different" for v in fields)
    count = (7 if variant == "A" else 9) if system else (8 if costs else 0)
    if system in ("Nature", "R"):
        count = 8 + int(system == "Nature" and variant == "B")
    if system == "Netz" and variant == "A":
        count += len(ENERGY)
    total = 154 if system else 145
    assert Counter(v["state"] for v in results) == Counter({
        "different": count, "equal": total - count, "empty": 0 if system else 3, "error": 0 if system else 6})
    assert audit["equal"] + audit["different"] == total
    assert audit["export_differences"] == (1 if costs else 0)
    if home:
        assert {r["id"] for r in results if r["state"] == "empty"} == {"icc", "nature_lifecycle", "water"}
        assert {r["id"] for r in results if r["state"] == "error"} == {
            "gwp_lifecycle", "drinking_water", "water_impact", "water_reference", "water_fraction", "water_gain"
        }
    for name, count in (("Importvergleich", len(data["rows"])), ("Projektfelder", len(fields)),
                        ("Rechenvergleich", len(results))):
        with (folder / (name + ".csv")).open("r", encoding="utf-8-sig", newline="") as stream:
            table = list(csv.reader(stream, delimiter=";"))
            assert len(table) == count + 1 and len({len(v) for v in table}) == 1
    names = {v["xlsm"] for v in fields + results}
    assert len(names) == len(fields) + len(results)
    for side, path in (("original", original), ("received", imported)):
        if excel:
            title = "Original" if side == "original" else "Import"
            ref = read(excel / f"{variant}-{title}.json")
            assert ref["file"] == title and ref["variant"] == variant
            assert ref["source_sha256"] == digest(path) and ref["version"] == "1.3.7"
            assert set(ref["values"]).isdisjoint(ref["errors"])
            live = ref["values"] | ref["errors"]
            assert set(live) == {row["id"] for row in results}
            for row in results:
                compare(live[row["id"]], row[side]["calculated"], row["xlsm"])
            print("BP-EXCEL-LIVE", variant, title, len(live), len(ref["errors"]))
        stored, formulas = values(path, names)
        assert not formulas.intersection(v["xlsm"] for v in fields)
        for row in fields:
            address = row["xlsm"]
            compare(stored.get(address), row[side], address)
        for row in results:
            address = row["xlsm"]
            assert row[side]["cache_matches"] is True
            for key in ("stored", "calculated"):
                compare(stored.get(address), row[side][key], address)
    addrs = {v["xlsx"] for v in fields if v["xlsx"]} | set(errors)
    sent, formulas = values(source, addrs | {"Daten!C2", "Export Vers.!C3"})
    assert not formulas
    assert sent["Daten!C2"] == data["project"]
    assert sent.get("Export Vers.!C3") == (1 if launcher else None)
    for address, error in errors.items():
        assert sent[address] == error
    for row in fields:
        if row["xlsx"]:
            compare(sent.get(row["xlsx"]), row["sent"], row["xlsx"])
    windows = {r["xlsm"] for r in data["rows"] if r["xlsm"].startswith("Fenster-finestre!")
               and r["status"] == "missing" and r["sent"] is False and r["received"] is None}
    assert windows == {"Fenster-finestre!" + addr for addr in ("AB19", "AB34", "AC19", "AC34")}
    if launcher:
        heating = {r["xlsm"]: r for r in fields if r["xlsm"].startswith(HEAT)}
        switch = heating[HEAT + "L197"]
        assert switch["xlsx"] == HEAT + "C97" and switch["state"] == switch["export_status"] == "equal"
        assert switch["sent"]["value"] is (system == "Strom")
        if system == "Strom":
            power = heating[HEAT + "J198"]
            assert power["xlsx"] == HEAT + "C98" and power["state"] == power["export_status"] == "equal"
            assert power["sent"]["value"] == 7.875
    if costs:
        cost = audit["costs"]
        assert cost["original"] == cost["missing_in_import"] == 109
        assert cost["exported_equal"] == cost["missing_after_export"] == 108
        assert cost["original_unmapped"] == 1 and cost["market_rate_unmapped"]
        assert not (cost["exported_different"] or cost["changed_in_import"] or cost["added_in_import"])
        groups = {"Daten-Dati": 25, "Investition-Investimento": 44, "Betrieb-Esercizio": 40}
        original_costs = [f for f in fields if f["xlsm"].split("!")[0] in groups and f["original"]["value"] is not None]
        assert Counter(f["xlsm"].split("!")[0] for f in original_costs) == groups
        assert all(f["received"] == {"value": None} for f in original_costs)
        assert [f["xlsm"] for f in original_costs if not f["xlsx"]] == ["Daten-Dati!D22"]
        cells = [f["xlsx"] for f in original_costs if f["xlsx"]]
        assert len(set(cells)) == 108 and all(c.startswith("Costi-Benefici!B") for c in cells)
        differences = {v["id"]: v for v in results if v["state"] == "different"}
        expected = {"owner_cost", "user_cost", "global_cost", "heat_cost", "light_cost", "aux_cost"}
        if system:
            expected.add("cool_cost")
            profile = {f["xlsm"]: f for f in fields}
            for key, (_, _, actual) in declarations(system, variant).items():
                row = profile[key]
                assert row["xlsx"] is row["sent"] is row["export_status"] is None
                assert row["received"] == {"value": None}
                assert row["state"] == "different"
                assert type(row["original"]["value"]) is type(actual)
                compare(actual, row["original"], key)
            if system == "Netz" and variant == "A":
                expected.update(ENERGY)
            if system == "KWK" and variant == "B":
                for i, pct in enumerate([55, 80, 80, 40, 70, 80, 95, 95, 90, 65, 0, 85]):
                    for key, target, value in [("F", "D", 12), ("G", "E", pct / 100)]:
                        entry = profile[f"Objektdaten - dati dell'oggetto!{key}{39+i}"]
                        assert entry["xlsx"] == f"Daten!{target}{63+i}"
                        assert entry["state"] == entry["export_status"] == "equal"
                        for side in ("original", "sent", "received"):
                            compare(value, entry[side], entry["xlsx"])
        if not system or system in ("Nature", "R") or variant == "B":
            expected.add("water_cost")
        if not system or (variant == "B" and system != "R"):
            expected.add("pv_verification")
        assert set(differences) == expected
        for side, k in (("original", "original_total"), ("received", "imported_total")):
            assert same(cost[k], differences["global_cost"][side]["calculated"]["value"])
        if system in ("Nature", "R"):
            pv, = [v for v in results if v["id"] == "pv_verification"]
            before = "Nessun requisito" if system == "R" else ("Soddisfatto" if variant == "B" else "Non soddisfatto")
            after = "Nessun requisito" if system == "R" else "Non soddisfatto"
            assert pv["original"]["stored"]["value"] == before
            assert pv["received"]["stored"]["value"] == after
        if "pv_verification" in expected:
            pv = differences["pv_verification"]
            assert pv["original"]["stored"]["value"] == "Soddisfatto"
            assert pv["received"]["stored"]["value"] == "Non soddisfatto"
        area, = [v for v in fields if v["xlsm"] == "Solaranlage - Impianti solari!J40"]
        assert area["xlsx"].endswith("!C19")
        assert same(area["original"]["value"], audit["pv_area_missing_from_export"])
        assert area["sent"] == area["received"] == {"value": None}
        if trial:
            assert excel is not None
        if trial or "preview" in audit:
            preview(folder, data, excel if trial else None)
    else:
        assert "costs" not in audit and "pv_area_missing_from_export" not in audit
    if control or "replay" in audit:
        replay(folder, data, excel if control else None)
    print("BP-EXCHANGE", layout, variant, len(fields), len(results), audit["different"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("layout", choices=["excel", "launcher"])
    for tag in ("folder", "original", "xlsx", "imported"):
        parser.add_argument(tag, type=Path)
    parser.add_argument("--excel", type=Path, help="directory with independent CalculateFullRebuild JSON")
    parser.add_argument("--trial", action="store_true", help="compare all three stages with Excel -Trial observations")
    parser.add_argument("--control", action="store_true", help="compare the complete replay with Excel -CheckInputs")
    args = parser.parse_args()
    if args.control and not args.excel:
        parser.error("--control requires --excel")
    if args.trial and (args.layout != "launcher" or not args.excel):
        parser.error("--trial requires launcher and --excel")
    check(args.folder, args.original, args.xlsx, args.imported, args.layout, args.excel, args.trial, args.control)
