"""Cross-check a local reimport report against the files and a separate Excel run.

Run only on synthetic copies. All workbooks are opened as read-only ZIP files.
The Excel JSON must record results of a complete rebuild, not workbook caches.
"""
import argparse
import csv
from collections import Counter
from pathlib import Path

from check_klimahaus_dossier import digest, read, same
from check_klimahaus_import import check as check_transfer
from check_klimahaus_roundtrip import values


def atom(value):
    if value.get("error"):
        assert value["value"] is None
        return value["error"]
    return value["value"]


def check_table(root, name, columns, expected):
    path = root / (name + ".csv")
    assert path.read_bytes().startswith(bytes.fromhex("efbbbf"))
    with path.open(encoding="utf-8-sig", newline="") as stream:
        table = list(csv.reader(stream, delimiter=";"))
    assert all(len(row) == columns for row in table)
    assert [row[0] for row in table[1:]] == expected


def check(root, before, exported, returned, case, excel):
    check_transfer(root, exported, returned)
    data = read(root / "Importvergleich.json")
    audit = data["roundtrip"]
    assert audit["schema"] == "kionov.klimahaus.roundtrip/1"
    assert audit["original_sha256"] == digest(before)
    assert len({data["import_sha256"], data["template_sha256"], audit["original_sha256"]}) == 3
    fields, results = audit["fields"], audit["results"]
    addresses = [f["xlsm"] for f in fields]
    outputs = [m["xlsm"] for m in results]
    assert len(addresses) == len(set(addresses)) and len(addresses) > 2000
    assert len(results) == len(set(outputs)) == len({m["id"] for m in results}) == 154
    assert not set(outputs).intersection(addresses)
    assert Counter(m["month"] for m in results) == {None: 82, **{i: 6 for i in range(1, 13)}}
    sent, formulas = values(exported, [f["xlsx"] for f in fields if f["xlsx"]])
    assert not formulas
    expected = {"A": 26, "B": 27}[case]
    for key, path, title in [("original", before, "Original"), ("received", returned, "Import")]:
        raw, formulas = values(path, addresses + outputs)
        assert formulas == set(outputs)
        ref = read(excel / f"{case}-{title}.json")
        assert ref["variant"] == case and ref["file"] == title and ref["version"] == "1.3.7"
        assert ref["source_sha256"] == digest(path)
        assert set(ref["values"]).isdisjoint(ref["errors"])
        assert set(ref["values"]).union(ref["errors"]) == {m["id"] for m in results}
        for f in fields:
            address = f["xlsm"]
            assert same(raw.get(address), atom(f[key])), f
        for row in results:
            sample = row[key]
            cell = row["xlsm"]
            number = row["id"]
            cached = atom(sample["stored"])
            # Explicitly empty Excel strings are encoded as <v/> in the XML.
            assert same(raw.get(cell), cached) or (raw.get(cell) is None and cached == ""), row
            assert sample["cache_matches"] is True
            live = ref["errors"].get(number, ref["values"].get(number))
            assert same(live, atom(sample["calculated"])), (key, number, live, sample)
    changed = {}
    labels = 0
    for f in fields:
        if f["xlsx"]:
            assert same(sent.get(f["xlsx"]), atom(f["sent"])), f
        else:
            assert f["sent"] is None
        x, y = atom(f["original"]), atom(f["received"])
        if not same(x, y):
            changed[f["xlsm"]] = f
            assert f["state"] == "different"
        else:
            assert f["state"] != "different"
        if "type_label" in f:
            assert f["xlsm"].endswith("!P6") and f["xlsx"].startswith("Konstruktionen!")
            assert f["original"] == f["type_label"] and y is None
            assert 1 <= atom(f["sent"]) <= 50 and f["export_status"] == "equal"
            labels += 1
    assert labels == expected - 21
    assert len(changed) == audit["changed"] == expected
    assert sum(atom(f["received"]) == "#N/A" for f in changed.values()) == 14
    assert all(atom(changed[f"Fenster-finestre!{col}{r}"]["original"]) is False
               for col in ("AB", "AC") for r in (19, 34))
    assert audit["cache_missing"] == audit["cache_differences"] == audit["export_differences"] == 0
    assert Counter(m["state"] for m in results) == {"equal": 145, "error": 6, "empty": 3}
    assert (audit["equal"], audit["different"], audit["errors"], audit["empty"]) == (145, 0, 6, 3)
    assert all(m["state"] == "equal" for m in results if m["month"])
    check_table(root, "Projektfelder", 10, addresses)
    check_table(root, "Rechenvergleich", 13, [m["id"] for m in results])
    print("BP-EXCEL-RETURN", case, len(changed), len(fields), len(outputs), audit["equal"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("root", "before", "exported", "returned", "excel"):
        parser.add_argument(name, type=Path)
    parser.add_argument("case", choices=["A", "B"])
    args = parser.parse_args()
    check(args.root, args.before, args.exported, args.returned, args.case, args.excel)
