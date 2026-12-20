"""Cross-check two saved sets of formula results in local synthetic projects.

This does not use a calculation engine. Read only the saved cell values and
the ranges of array results, separately from the native XLSM importer.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import posixpath
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

ID = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"


def manifest(book):
    links = {e.attrib["Id"]: e.attrib["Target"]
             for e in ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))}
    root = ET.fromstring(book.read("xl/workbook.xml"))
    sheets = {e.get("name"): posixpath.normpath(posixpath.join("xl", links[e.attrib[ID]])).lstrip("/")
              for e in root.find("{*}sheets")}
    strings = []
    if "xl/sharedStrings.xml" in book.namelist():
        strings = ["".join(el.itertext()) for el in ET.fromstring(book.read("xl/sharedStrings.xml"))]
    return sheets, strings


def coordinate(address):
    letters, y = re.fullmatch(r"([A-Z]{1,3})([1-9][0-9]{0,6})", address.replace("$", "")).groups()
    x = 0
    for ch in letters:
        x = x * 26 + ord(ch) - 64
    assert 1 <= x <= 16384 and 1 <= int(y) <= 1048576
    return x, int(y)


def extent(text):
    first, *end = text.split(":")
    if not end:
        yield first.replace("$", "")
        return
    assert len(end) == 1
    x1, y1 = coordinate(first)
    x2, y2 = coordinate(end[0])
    assert x1 <= x2 and y1 <= y2 and (x2-x1+1)*(y2-y1+1) <= 500000
    for col in range(x1, x2+1):
        letters = ""
        while col:
            col, mod = divmod(col-1, 26)
            letters = chr(65+mod) + letters
        for row in range(y1, y2+1):
            yield letters + str(row)


def stored(cell, strings):
    kind = cell.get("t", "n")
    value = cell.findtext("{*}v")
    if kind == "inlineStr":
        return "str", "".join(cell.find("{*}is").itertext())
    if kind == "str":
        return kind, value or ""
    if not value:
        return "missing", None
    if kind == "s":
        return "str", strings[int(value)]
    if kind == "n":
        return kind, float(value)
    if kind == "b":
        return kind, bool(int(value))
    assert kind == "e", kind
    return kind, value


def results(book, location, strings):
    # A member of a shared formula has its own f tag. A matrix result
    # can instead have only a value. Include the whole declared extent.
    cells, addresses = {}, set()
    with book.open(location) as stream:
        for _, el in ET.iterparse(stream):
            if el.tag.endswith("}c"):
                key = el.attrib["r"]
                f = el.find("{*}f")
                if f is not None:
                    addresses.add(key)
                    if f.get("t") == "array" and f.get("ref"):
                        addresses.update(extent(f.get("ref")))
                if key in addresses:
                    cells[key] = stored(el, strings)
                el.clear()
            elif el.tag.endswith("}row"):
                el.clear()
    return {k: cells.get(k, ("missing", None)) for k in addresses}


def equal(a, b):
    if a[0] == b[0] == "n":
        return math.isclose(a[1], b[1], abs_tol=1e-7, rel_tol=1e-10)
    return a == b


def check_random_code(book, sheet, values):
    """The launcher code can change on each Excel recalculation."""
    cells = ET.fromstring(book.read(sheet)).findall(".//{*}c[@r='A1']")
    assert len(cells) == 1
    assert [f.text for f in cells[0].findall("{*}f")] == ["ROUNDDOWN(RAND()*10000,0)"]
    kind, value = values["A1"]
    assert kind == "n" and value.is_integer() and 0 <= value < 10000


def check(directory, source, back, only_random_code=False):
    r = json.loads((directory / "Importvergleich.json").read_bytes())
    rt = r["roundtrip"]
    for path, digest in [(source, rt["original_sha256"]), (back, r["import_sha256"])]:
        assert hashlib.sha256(path.read_bytes()).hexdigest().lower() == digest.lower()
    audits = rt["cells"]
    for name in ("original", "import_cache"):
        c = audits[name]["total"]
        for reason in ("changed", "engine_errors", "missing_formula", "additional_formula", "missing_cache"):
            assert c[reason] == 0, (name, reason, c[reason])
    used = {s["sheet"]: s for s in audits["received"]["sheets"]}
    assert sum(s["expected"] is not None for s in used.values()) == 71
    changed = formulas = helpers = outside = 0
    with ZipFile(source) as a, ZipFile(back) as b:
        m, s = manifest(a)
        n, t = manifest(b)
        if only_random_code:
            assert "Bestimmung des Codes" in used and m.keys() == n.keys()
            assert audits["received"]["total"]["changed"] == 0
        if any(s.get("complete_helper") for s in used.values()):
            assert m.keys() == n.keys()
            # No unaccounted sheets with formula outputs, except administration.
            for key in m.keys() - used.keys() - {"DB", "Bestimmung des Codes"}:
                assert not results(a, m[key], s) and not results(b, n[key], t), key
        for key, sheet in used.items():
            first = results(a, m[key], s)
            second = results(b, n[key], t)
            differences = {k for k in first.keys() & second.keys() if not equal(first[k], second[k])}
            if only_random_code:
                assert first.keys() == second.keys(), key
                if key == "Bestimmung des Codes":
                    check_random_code(a, m[key], first)
                    check_random_code(b, n[key], second)
                    assert differences <= {"A1"}, differences
                else:
                    assert not differences, (key, sorted(differences)[:5])
            counts = sheet["counts"]
            if sheet["expected"] is not None or sheet.get("complete_helper"):
                assert len(second) == counts["evaluated"], (key, len(second), counts["evaluated"])
                assert len(first.keys() - second.keys()) == counts["additional_formula"], key
                assert len(second.keys() - first.keys()) == counts["missing_formula"], key
                assert len(differences) == counts["changed"], (key, len(differences), counts["changed"])
                if sheet["expected"] is not None:
                    assert len(second) == sheet["expected"], key
                    formulas += len(second)
                else:
                    helpers += len(second)
            else:
                # Earlier reports covered only dependencies used by that case.
                assert counts["changed"] <= len(differences), (key, counts["changed"], len(differences))
                helpers += len(second)
                outside += len(differences) - counts["changed"]
            changed += len(differences)
            for x in sheet["examples"]:
                if x["reason"] == "value":
                    assert x["address"] in differences, (key, x["address"])
    assert changed - outside == audits["received"]["total"]["changed"]
    print("BP-SAVED-CELLS", directory.name, formulas, helpers, changed, outside, "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("source", type=Path)
    parser.add_argument("back", type=Path)
    parser.add_argument("--only-random-code", action="store_true",
                        help="Require agreement on all compared sheets except the RAND() result in Bestimmung des Codes!A1")
    args = parser.parse_args()
    check(args.directory, args.source, args.back, args.only_random_code)
