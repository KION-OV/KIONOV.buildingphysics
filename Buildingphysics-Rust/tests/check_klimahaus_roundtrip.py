"""Cross-check a real launcher import using only the two local synthetic projects.

Arguments are the new dossier and the imported A and B files. Never writes back
to the XLSM, never runs Excel or macros. Requires the official XLSX attachments.
"""
from collections import defaultdict
import csv
from pathlib import Path
import math
import sys
from xml.etree import ElementTree as ET
import zipfile

from check_klimahaus_dossier import read, digest, same


def values(path, names):
    # Read the saved values directly. A shared, array or ordinary formula
    # is not an acceptable replacement for an input field.
    wanted = defaultdict(dict)
    for name in names:
        sheet, cell = name.rsplit("!", 1)
        wanted[sheet][cell] = name
    got = {}
    formulas = set()
    with zipfile.ZipFile(path) as book:
        links = {e.attrib["Id"]: e.attrib["Target"]
                 for e in ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))}
        wb = ET.fromstring(book.read("xl/workbook.xml"))
        rel = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"
        sheets = {e.get("name"): "xl/" + links[e.attrib[rel]].removeprefix("/xl/") for e in wb.find("{*}sheets")}
        strings = ["".join(s.itertext()) for s in ET.fromstring(book.read("xl/sharedStrings.xml"))] \
            if "xl/sharedStrings.xml" in book.namelist() else []
        for sheet, cells in wanted.items():
            with book.open(sheets[sheet]) as stream:
                for _, el in ET.iterparse(stream):
                    if el.tag.endswith("}c"):
                        addr = cells.get(el.get("r"))
                        if addr:
                            if el.find("{*}f") is not None:
                                formulas.add(addr)
                            value = el.findtext("{*}v")
                            kind = el.get("t")
                            if kind == "inlineStr":
                                value = "".join(el.find("{*}is").itertext())
                            elif value in (None, ""):
                                value = None
                            elif kind == "s":
                                value = strings[int(value)]
                            elif kind == "b":
                                value = bool(int(value))
                            elif kind not in ("str", "e"):
                                value = float(value)
                            got[addr] = value
                        el.clear()
                    elif el.tag.endswith("}row"):
                        el.clear()
    return got, formulas


def check(root, imported):
    variants = read(root / "Pruefstand.json")["variants"]
    for case, source in zip(variants, imported, strict=True):
        folder = case["folder"]
        base = root / "Berechnung" / folder
        attach, = (root / "Belege" / folder).glob("*.xlsx.json")
        export = read(attach)
        plan = read(base / "Eingabeplan.json")["Eingaben"]
        proof = read(base / "ProCasaClima/Abgleich.json")
        assert proof["source_sha256"] == digest(source)
        assert not case["comparison"]["matches_available"]
        assert proof["deviations"] == 0 and proof["annual_complete"]
        assert not export["different"] and not export["unmapped"]
        results = {r["cell"]: r["local"] for r in proof["results"]}
        changes = proof["input_changes"]
        assert changes == case["comparison"]["input_changes"]
        assert set(changes) == set(export["type_labels"]) | set(proof["extra"])
        checks = set(plan) | set(results) | set(changes)
        actual, formulas = values(source, checks)
        assert formulas == set(results)
        absent = {k for k, v in plan.items() if not same(actual.get(k), v)}
        assert absent == set(export["type_labels"]) and absent
        for key in absent:
            flag = changes[key]
            assert flag["kind"] == "label_missing" and actual.get(key) is None
            selector = flag["selector"]
            assert flag["code"] == actual[selector] == plan[selector]
            assert export["cells"][selector] == export["type_labels"][key]
        for key in proof["extra"]:
            kind = changes[key]["kind"]
            if kind == "cleared_false":
                assert actual.get(key) is None
            elif kind == "inserted_false":
                assert actual[key] is False
            elif kind == "cell_error":
                assert actual[key] == changes[key]["error"]
            elif kind == "inserted_number":
                assert actual[key] == float(changes[key]["value"])
        for key, value in results.items():
            if type(value) in (float, int):
                assert math.isclose(value, actual[key], abs_tol=1e-7, rel_tol=1e-9), key
            else:
                assert value == actual[key]
        with (base / "ProCasaClima/Eingabeabweichungen.csv").open(newline="", encoding="utf-8-sig") as file:
            table = list(csv.reader(file, delimiter=";"))[1:]
        assert {v[0] for v in table} == set(changes)
        print(case["name"], len(plan) - len(absent), "direct inputs,", len(absent), "type labels,",
              len(proof["extra"]), "extra changes,", len(results), "confirmed results")


if __name__ == "__main__":
    check(Path(sys.argv[1]), list(map(Path, sys.argv[2:])))
