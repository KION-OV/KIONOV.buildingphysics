"""Check both known Excel to launcher failures independently from the Rust engine.

Use ONLY with the synthetic R Solar pairs. This deliberately requires the bad
transfer. The ordinary saved-cell and two-export checks remain strict.
"""
import argparse
import hashlib
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from check_klimahaus_export import values
from check_klimahaus_import_cells import check as check_tables
from check_klimahaus_saved_cells import check_random_code, equal, manifest, results, stored


SPILL_SHEET = "1"
SPILL_CELLS = {f"AR{i}" for i in range(30, 35)}
TEXT_ERRORS = {"Dati gen_DLH6": {"G4", "G5", "G6", "G7"}, "Mobilität - Mobilità": {"D4", "J4"}}


def check_mixed_report(report):
    """Fingerprint the known 17-sheet ESPORTA to launcher fault on synthetic R Solar A/B."""
    rt = report["roundtrip"]
    assert report["layout"] == "excel" and report["version"] == "versione: 1.3.7"
    case = report["project"]
    assert case in {"KIONOV Hof R Solar A", "KIONOV Hof R Solar B"}
    assert rt["changed"] == (137 if case.endswith("A") else 138)
    assert (rt["equal"], rt["different"], len(rt["results"])) == (146, 8, 154)
    assert (rt["cache_differences"], rt["cache_missing"]) == (2, 0)
    assert rt["costs"]["original"] == rt["costs"]["exported_equal"] == rt["costs"]["missing_in_import"] == 109
    for name, count in (("original_structure", 5), ("structure", 0)):
        structure = report[name]
        assert structure["project_spill"] == count and structure["overlaps"] == 0
        assert all(structure["formulas"][key] == 0 for key in ("missing", "additional", "changed"))
    for name in ("original", "received"):
        mismatches = [row for row in rt["results"] if not row[name]["cache_matches"]]
        expected = set() if name == "original" else {"Dati gen_DLH6!G5", "Dati gen_DLH6!G6"}
        assert {row["xlsm"] for row in mismatches} == expected
        for row in mismatches:
            assert row["received"]["stored"] == {"error": "#NAME?", "value": None}
            assert row["received"]["calculated"] == row["original"]["stored"]
    proof = rt["cells"]["import_cache"]
    assert proof["total"]["missing_spill"] == len(SPILL_CELLS)
    assert sum(s["counts"].get("missing_spill", 0) for s in proof["sheets"] if s["sheet"] == SPILL_SHEET) == 5
    assert not proof["total"].get("additional_spill")
    issues = {(s["sheet"], x["address"], x["reason"]) for s in proof["sheets"] for x in s["examples"]}
    assert issues == ({(SPILL_SHEET, cell, "missing_spill") for cell in SPILL_CELLS} |
                      {(sheet, cell, "value") for sheet, cells in TEXT_ERRORS.items() for cell in cells})


def check_mixed_extent(book, sheet, strings, original):
    """Verify that one dynamic array kept its expression but changed extent."""
    data = ET.fromstring(book.read(sheet))
    anchors = data.findall(".//{*}c[@r='AR29']")
    assert len(anchors) == 1 and int(anchors[0].attrib["cm"]) > 0
    f, = anchors[0].findall("{*}f")
    assert f.get("t") == "array" and f.get("ref") == ("AR29:AR34" if original else "AR29")
    assert f.text and stored(anchors[0], strings) == ("n", 1.0)
    for address in SPILL_CELLS:
        member, = data.findall(f".//{{*}}c[@r='{address}']")
        assert not any(node.text for node in member.findall("{*}f"))
        expected = ("n", float(address[2:]) - 28) if original else ("missing", None)
        assert stored(member, strings) == expected
    return f.text


def check(directory, source, export, back):
    r = json.loads((directory / "Importvergleich.json").read_bytes())
    rt = r["roundtrip"]
    for path, digest in [(source, rt["original_sha256"]), (export, r["export_sha256"]), (back, r["import_sha256"])]:
        assert hashlib.sha256(path.read_bytes()).hexdigest().lower() == digest.lower(), path.name
    sheets, fields, errors = values(export)
    assert sheets == 17 and fields["Daten!C2"] == r["project"]
    assert errors == {"Daten!B402": "#VALUE!"}
    check_mixed_report(r)
    from check_klimahaus_return_pair import check_trial
    check_trial(r)
    local = rt["preview"]
    variant_a = r["project"].endswith("A")
    assert not local["blocked"] and len(local["changes"]) == 111
    assert [(s["source"], s["added"], s["equal"]) for s in local["stages"]] == [
        ("transfer", 109, 154), ("xlsx_area", 1, 154), ("xlsx_public_use", 1, 154)]
    area, public = local["changes"][-2:]
    assert area["xlsx"] == "Solaranlage - Impianti solari!C19" and area["value"] == 95.3296
    assert public["xlsx"] == "Daten!E42" and public["value"] is variant_a
    assert rt["replay"]["outside_preview"] == (26 if variant_a else 27)
    remaining = rt["cells"]["preview"]
    assert remaining["total"]["changed"] == (18 if variant_a else 21)
    assert {s["sheet"]: s["counts"]["changed"] for s in remaining["sheets"] if s["counts"]["changed"]} == {
        "aussen-ext": 4 if variant_a else 5, "T-diff": 1, "Elektr Ener - Ausil elettrici": 2,
        "monatliche Berechnung": 1, "Konstruktionen": 10 if variant_a else 12,
    }
    check_tables(directory)
    for side, expected in (("original", (0, 0)), ("import_cache", (6, 5))):
        c = rt["cells"][side]["total"]
        assert (c["changed"], c["missing_formula"]) == expected
        assert c["engine_errors"] == c["missing_cache"] == c["additional_formula"] == 0
        assert c["evaluated"] == 811598
    # Compare every saved static formula output. The original, imported Excel
    # cache and locally recomputed import are three different comparisons.
    audit = rt["cells"]["received"]
    coverage = {item["sheet"]: item for item in audit["sheets"]}
    assert len(coverage) == len(audit["sheets"]) == 87
    assert {SPILL_SHEET, *TEXT_ERRORS, "Bestimmung des Codes"} <= coverage.keys()
    raw = adjusted = lost = 0
    with ZipFile(source) as a, ZipFile(back) as b:
        m, s = manifest(a)
        n, t = manifest(b)
        assert m.keys() == n.keys() and coverage.keys() <= m.keys()
        for key in m.keys() - coverage.keys() - {"DB"}:
            assert not results(a, m[key], s) and not results(b, n[key], t), key
        assert check_mixed_extent(a, m[SPILL_SHEET], s, True) == check_mixed_extent(b, n[SPILL_SHEET], t, False)
        for key, sheet in coverage.items():
            first, second = results(a, m[key], s), results(b, n[key], t)
            absent = SPILL_CELLS if key == SPILL_SHEET else set()
            assert first.keys() - second.keys() == absent and not (second.keys() - first.keys()), key
            lost += len(absent)
            changes = {addr for addr in second if not equal(first[addr], second[addr])}
            if key == "Bestimmung des Codes":
                check_random_code(a, m[key], first)
                check_random_code(b, n[key], second)
                assert changes <= {"A1"}
                continue
            assert len(first) == sheet["counts"]["evaluated"]
            if sheet["expected"] is not None:
                assert len(first) == sheet["expected"]
            else:
                assert sheet["complete_helper"]
            raw += len(changes)
            cache_errors = TEXT_ERRORS.get(key, set())
            if cache_errors:
                left = ET.fromstring(a.read(m[key]))
                right = ET.fromstring(b.read(n[key]))
            for addr in cache_errors:
                query = f".//{{*}}c[@r='{addr}']/{{*}}f"
                original, = left.findall(query)
                imported, = right.findall(query)
                assert original.text == imported.text and "_xlfn.XLOOKUP(" in original.text
                assert first[addr][0] == "str" and first[addr][1] and second[addr] == ("e", "#NAME?")
            assert cache_errors <= changes
            compared = changes - cache_errors
            assert len(compared) == sheet["counts"]["changed"], (key, len(compared))
            assert all(x["reason"] == "value" and x["address"] in compared for x in sheet["examples"])
            adjusted += len(compared)
    assert adjusted == audit["total"]["changed"] == (465 if r["project"].endswith("A") else 431)
    assert raw == adjusted + 6 and lost == 5
    print("BP-EXCEL-LAUNCHER", r["project"][-1], adjusted, raw, lost, "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="Local --kh-check-roundtrip output")
    parser.add_argument("source", type=Path, help="Original R Solar XLSM")
    parser.add_argument("export", type=Path, help="17-sheet ESPORTA XLSX")
    parser.add_argument("back", type=Path, help="Saved result of the launcher import")
    args = parser.parse_args()
    check(args.directory, args.source, args.export, args.back)
