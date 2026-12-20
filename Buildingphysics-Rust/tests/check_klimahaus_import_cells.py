"""Audit the locally recomputed import and its independent saved references."""
import argparse
import json
from pathlib import Path

from check_klimahaus_cells import check_table, table

STAGES = {"original": "Original", "import_cache": "Import-Excel",
          "received": "Import", "preview": "Probe", "replay": "Kontrolle"}


def differences(c):
    return sum(c[k] for k in ("changed", "missing_formula", "additional_formula",
                              "missing_cache", "engine_errors"))


TRIALS = {"types": "Bauteiltypen", "auxiliary": "E85"}


def targeted(folder, rt, variant, registered):
    trial = rt.get("targeted")
    checked = set()
    if not trial:
        assert not registered
        return checked
    assert trial["schema"] == "kionov.klimahaus.targeted-trial/1"
    assert trial["written"] is trial["approved"] is False
    assert trial["from_preview"] == sum(s["added"] for s in rt.get("preview", {}).get("stages", []))
    fields = {f["xlsm"]: f for f in rt["fields"]}
    added = set()
    inputs = table(folder / "Einzelproben.csv")
    results = table(folder / "Einzelproben-Ergebnisse.csv")
    assert len(inputs[0]) == 8 and len(results[0]) == 10
    i, j = 1, 1
    for step in trial["steps"]:
        kind = step["kind"]
        name = TRIALS[kind]
        assert name not in checked and step["addresses"]
        checked.add(name)
        total = check_table(step["cells"], folder / "Zellen" / name,
                            clean=registered and kind == "auxiliary")
        assert step["different"] == sum(row["state"] == "different" for row in step["readings"])
        for address in step["addresses"]:
            assert address not in added
            added.add(address)
            f = fields[address]
            assert inputs[i][2:4] == [address, f["xlsx"]]
            assert list(map(int, inputs[i][6:])) == [differences(total), step["different"]]
            if kind == "types":
                part, cell = address.split("!")
                assert cell == "P6" and 1 <= int(part) <= 30
                code = fields[part + "!AG6"]
                assert code["state"] == code["export_status"] == f["export_status"] == "equal"
                assert code["xlsx"] == f["xlsx"]
                assert code["original"] == code["sent"] == code["received"] == f["sent"]
                assert f["original"] == f["type_label"] and f["received"] == {"value": None}
                label = f["original"]["value"]
                display = "'" + label if label.lstrip().startswith(("=", "+", "-", "@")) or label.startswith(("\t", "\r", "\n")) else label
                assert inputs[i][4] == "" and inputs[i][5] == display
            else:
                assert address == "Elektr Ener - Ausil elettrici!E85"
                assert f["xlsx"] == "Elektr Ener - Ausil elettrici!C64"
                assert f["original"] == f["sent"] == {"value": None}
                assert f["received"]["value"] == 3 and not inputs[i][5]
            i += 1
        for reading, reference in zip(step["readings"], rt["results"], strict=True):
            assert reference["id"] == reading["id"] == results[j][2]
            assert reference["xlsm"] == results[j][3]
            j += 1
        if registered:
            assert step["different"] == 0
            if kind == "types":
                assert len(step["addresses"]) == (5 if variant == "A" else 6)
                assert differences(total) == 2
                locations = {(s["sheet"], x["address"]) for s in step["cells"]["sheets"] for x in s["examples"]}
                assert locations == {("Elektr Ener - Ausil elettrici", a) for a in ("V85", "W85")}
            else:
                assert total == rt["cells"]["original"]["total"]
    assert i == len(inputs) and j == len(results)
    assert trial["untouched"] + len(added) + trial["from_preview"] == rt["changed"]
    if registered:
        assert [s["kind"] for s in trial["steps"]] == ["types", "auxiliary"]
        assert trial["untouched"] == 18
    return checked


def check(folder, kind=None, variant=None):
    report = json.loads((folder / "Importvergleich.json").read_bytes())
    rt = report["roundtrip"]
    if kind in ("home", "height", "nature", "r") and (
            "structure" in report or "original_structure" in report):
        for record in [report["structure"], report["original_structure"]]:
            assert record["schema"] == "kionov.klimahaus.formulas/1"
            assert record["sheets_equal"] and record["date_system_equal"]
            assert record["overlaps"] == 0 and not record["examples"]
            if "controls" in record:
                assert record["controls"] == dict(expected=8692, changed=0, missing=0, additional=0)
            for k, n in [("formulas", 811612), ("definitions", 580), ("tables", 11)]:
                assert record[k] == dict(expected=n, changed=0, missing=0, additional=0)
    proof = rt["cells"]
    assert proof["schema"] == "kionov.klimahaus.import-cells/1"
    assert rt["original_sha256"] != report["import_sha256"]
    expected = {"original", "import_cache", "received"}
    if rt.get("preview", {}).get("stages"):
        expected.add("preview")
    replay = rt.get("replay", {})
    if replay.get("readings") and not replay["blocked"]:
        expected.add("replay")
    assert set(proof) - {"schema"} == expected
    totals, sections = {}, {}
    registered = kind in ("home", "height", "nature", "r")
    extra = targeted(folder, rt, variant, registered)
    assert {p.name for p in (folder / "Zellen").iterdir()} == {STAGES[k] for k in expected} | extra
    for key in STAGES:
        if key not in expected:
            continue
        audit = proof[key]
        clean = registered and key in ("original", "import_cache", "replay")
        totals[key] = check_table(audit, folder / "Zellen" / STAGES[key], clean=clean)
        sections[key] = {s["sheet"]: s["counts"]["evaluated"] for s in audit["sheets"]}
        assert totals[key]["engine_errors"] == 0
    assert sections["received"] == sections["import_cache"]
    if registered:
        assert len(rt["results"]) == 154
        assert rt["cache_differences"] == rt["cache_missing"] == 0
        assert totals["original"] == totals["replay"] and sections["original"] == sections["replay"]
        assert totals["original"]["evaluated"] > 500000
        assert replay["written"] is replay["approved"] is False
        assert ("preview" in totals) == (kind != "home")
        last = proof.get("preview", proof["received"])
        n = {"A": 17, "B": 20}[variant]
        assert differences(last["total"]) == last["total"]["changed"] == n
        affected = {s["sheet"]: s["counts"]["changed"] for s in last["sheets"] if s["examples"]}
        assert affected == {"aussen-ext": 4 if variant == "A" else 5, "T-diff": 1,
                            "Elektr Ener - Ausil elettrici": 2, "Konstruktionen": 10 if variant == "A" else 12}, affected
        assert (differences(totals["received"]) > n) == (kind != "home")
        assert rt["different"] > 0 if kind != "home" else rt["different"] == 0
    print("BP-IMPORT-CELLS", kind or "-", variant or "-",
          *(differences(totals[k]) if k in totals else "-" for k in STAGES),
          totals["original"]["evaluated"], "OK", flush=True)
    return totals


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--fixture", choices=("home", "height", "nature", "r"))
    parser.add_argument("--variant", choices=("A", "B"))
    args = parser.parse_args()
    if args.fixture and not args.variant:
        parser.error("--fixture requires --variant")
    check(args.folder, args.fixture, args.variant)
