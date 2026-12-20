"""Count all stored export literals directly in the workbook, including unused sheets."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import check_klimahaus_saved_cells as xl
from check_klimahaus_measurements import decoded, read, sha


def export_cells(path):
    cells = {}
    with ZipFile(path) as book:
        sheets, strings = xl.manifest(book)
        for sheet, location in sheets.items():
            with book.open(location) as stream:
                for _, el in ET.iterparse(stream):
                    if el.tag.endswith("}c"):
                        assert el.find("{*}f") is None
                        v = xl.stored(el, strings)
                        if v[0] != "missing":
                            k = f"{sheet}!{el.get('r')}"
                            assert k not in cells
                            cells[k] = v
                        el.clear()
                    elif el.tag.endswith("}row"):
                        el.clear()
    return sheets, cells


def spreadsheet_text(s):
    if s.lstrip().startswith(("=", "+", "-", "@")) or s.startswith(("\r", "\t", "\n")):
        return "'" + s
    return s


def inspect(report, path):
    assert report["export_sha256"] == sha(path)
    sheets, cells = export_cells(path)
    direct = {p["xlsx"]: p for p in report["positions"] if p["origin"] == "export"}
    assert len(direct) == report["supplied"] and direct.keys() <= cells.keys()
    for name, position in direct.items():
        assert decoded(position) == cells[name], name
    unused = {k: v for k, v in cells.items() if k not in direct}
    labels = {"n": "numbers", "b": "flags", "str": "texts", "e": "errors"}
    by_sheet = {name: dict(assigned=0, numbers=0, flags=0, texts=0, errors=0)
                for name in sheets}
    occurrences = defaultdict(list)
    for k, value in cells.items():
        name = k.rsplit("!", 1)[0]
        field = "assigned" if k in direct else labels[value[0]]
        by_sheet[name][field] += 1
        occurrences[value].append(k)
    total = sum(sum(t.values()) for t in by_sheet.values())
    assert total == len(cells) == len(unused) + report["supplied"]
    assert {k: v for k, (t, v) in unused.items() if t == "e"} == report["errors"]
    inventory = dict(populated=total, assigned=len(direct), unassigned=len(unused),
                     by_sheet=by_sheet, supplements={})
    for p in report["positions"]:
        if p["origin"] != "companion" or p["value"] is None:
            continue
        atom = decoded(p)
        found = occurrences[atom]
        used = sum(k in direct for k in found)
        example = found[0] if len(found) == 1 else None
        rain = (p["xlsm"] == "Solaranlage - Impianti solari!J40"
                and atom[0] == "n" and atom[1] > 0 and example == "Wkw-idrico!E3"
                and direct.get(example, {}).get("xlsm") == "Wkw-idrico!I16")
        inventory["supplements"][p["xlsm"]] = dict(assigned=used, unassigned=len(found)-used,
                                                    example=example, rain_area=rain)
    types = {"n": "number", "b": "bool", "str": "text", "e": "error"}
    rows = [[spreadsheet_text(k), types[t], spreadsheet_text(direct.get(k, {}).get("xlsm", ""))]
            for k, (t, _) in sorted(cells.items())]
    return inventory, rows, unused


def verify_inventory(report, folder, export):
    counts, expected, _ = inspect(report, export)
    assert counts == report["inventory"]
    with (folder / "XLSX-Zellen.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        header, *rows = csv.reader(stream, delimiter=";")
    assert len(header) == 3 and header[0] == "XLSX"
    assert rows == expected
    print("BP-XLSX-CELLS", counts["populated"], counts["assigned"], counts["unassigned"], "OK")


def compare(samples):
    """Report changed unused addresses, without treating repetition as evidence of a mapping."""
    seen, groups = set(), defaultdict(list)
    for folder, export in samples:
        report = read(folder / "Nachrechnung.json")
        key = report["export_sha256"]
        assert key not in seen
        seen.add(key)
        inv, _, unused = inspect(report, export)
        if "inventory" in report or (folder / "XLSX-Zellen.csv").exists():
            verify_inventory(report, folder, export)
        print("BP-XLSX-INPUTS", key[:12], inv["populated"], inv["assigned"], inv["unassigned"],
              dict(Counter(v[0] for v in unused.values())))
        groups[report["layout"]].append(unused)
    for layout, items in groups.items():
        union = set().union(*items)
        changed = sorted(k for k in union if len({x.get(k) for x in items}) > 1)
        print("BP-XLSX-GROUP", layout, len(items), len(union), len(changed), *changed[:10])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", required=True, type=Path, nargs=2,
                        metavar=("PAIR_REPORT_FOLDER", "EXPORT"))
    compare(parser.parse_args().case)
