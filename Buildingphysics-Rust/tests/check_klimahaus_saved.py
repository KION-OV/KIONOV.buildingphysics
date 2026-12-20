"""Cross-check synthetic Excel SaveCopyAs experiments against their real import.

Read the raw XML for every original/returned address, including rows which
disappeared from the later KIONOV report when both values became empty.
Never edits a project or a workbook. Uses only the Python standard library.
"""
import argparse
from pathlib import Path
from zipfile import ZipFile

from check_klimahaus_dossier import read, digest
from check_klimahaus_exchange import compare
from check_klimahaus_roundtrip import values


def check(before, after, excel, original, transfer, imported, stage, data_only=False):
    case = before.name
    assert case in ("A", "B") and stage in ("Restored", "Inputs")
    path = excel / f"{case}-{stage}" / "KIONOV-Pruefung.xlsm"
    first = read(before / "Importvergleich.json")
    second = read(after / "Importvergleich.json")
    for key in ("schema", "version", "project", "layout", "export_sha256", "errors", "template_sha256"):
        assert first[key] == second[key], key
    assert first["export_sha256"] == digest(transfer)
    assert first["import_sha256"] == digest(imported)
    assert second["import_sha256"] == digest(path)
    old, new = first["roundtrip"], second["roundtrip"]
    assert old["original_sha256"] == new["original_sha256"] == digest(original)
    assert len({new["original_sha256"], first["import_sha256"], second["import_sha256"]}) == 3
    with ZipFile(imported) as source, ZipFile(path) as copy:
        # Excel reserializes the VBA container on SaveCopyAs, even with
        # AutomationSecurity=3. Record byte differences explicitly. This
        # is a data comparison and never authorizes or executes macros.
        parts = ("xl/vbaProject.bin", "xl/vbaProjectSignature.bin",
                 "xl/vbaProjectSignatureAgile.bin", "xl/vbaProjectSignatureV3.bin")
        changed = []
        for part in parts:
            assert copy.getinfo(part).file_size > 0 and source.getinfo(part).file_size > 0
            if source.read(part) != copy.read(part):
                changed.append(part)
        print("BP-EXCEL-PACKAGE", case, stage, "changed", changed)
    launcher = first["layout"] == "launcher"
    original_count = (2592 if case == "A" else 2733) if launcher else (2479 if case == "A" else 2620)
    assert len(old["fields"]) == original_count
    assert old["changed"] == (134 if launcher else 26) + int(case == "B")
    restored = {c["xlsm"] for c in old.get("preview", {}).get("changes", [])}
    if stage == "Restored":
        assert launcher and len(restored) == 110
    pending = {f["xlsm"] for f in old["fields"] if f["state"] == "different"} - restored
    if stage == "Inputs":
        pending.clear()
    assert {f["xlsm"] for f in new["fields"] if f["state"] == "different"} == pending
    assert new["changed"] == len(pending)
    assert new["cache_missing"] == new["cache_differences"] == 0
    assert (new["equal"], new["different"], new["errors"], new["empty"]) == (145, 0, 6, 3)
    report = read(excel / f"{case}-{stage}.json")
    assert report["source_sha256"] == digest(imported) and report["variant"] == case and report["file"] == stage
    live = report["values"] | report["errors"]
    old_addresses = {f["xlsm"] for f in old["fields"]}
    assert len(old_addresses) == original_count
    assert {f["xlsm"] for f in new["fields"]} <= old_addresses
    assert len(new["results"]) == len(live) == 154
    output = {v["xlsm"] for v in new["results"]}
    raw, formulas = values(path, old_addresses | output)
    assert not (old_addresses & formulas)
    for field in old["fields"]:
        key = field["xlsm"]
        want = field["received" if key in pending else "original"]
        # Also check that all restored blanks have no literal zero or False.
        compare(raw.get(key), want, key)
    for row in new["results"]:
        address = row["xlsm"]
        for reading in (row["original"], row["received"]):
            assert reading["cache_matches"] is True
            compare(raw.get(address), reading["calculated"], address)
            compare(live[row["id"]], reading["calculated"], address)
    print("BP-EXCEL-DATA", first["layout"], case, stage, original_count, new["changed"], new["equal"])
    if changed:
        print("BP-EXCEL-NOT-IDENTICAL", case, stage, "Only compare input data and results. Do not reuse the workbook.")
        if not data_only:
            raise ValueError(f"VBA package differs for {case} {stage}: {changed}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "after", "excel", "original", "transfer", "imported"):
        parser.add_argument(name, type=Path)
    parser.add_argument("stage", choices=("Restored", "Inputs"))
    parser.add_argument("--data-only", action="store_true",
                        help="report changes to VBA parts separately, never trust or open these copies")
    check(**vars(parser.parse_args()))
