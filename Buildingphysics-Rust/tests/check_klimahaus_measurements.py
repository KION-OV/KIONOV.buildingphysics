"""Independent check of the unchanged files, Excel data and KIONOV replays."""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
import math
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import check_klimahaus_saved_cells as xl


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def extract(path, inputs, results):
    wanted = defaultdict(dict)
    for k in inputs + results:
        sheet, cell = k.rsplit("!", 1)
        wanted[sheet][cell] = k
    found = {}
    with ZipFile(path) as book:
        sheets, strings = xl.manifest(book)
        for sheet, addresses in wanted.items():
            unmatched = dict(addresses)
            with book.open(sheets[sheet]) as stream:
                for _, el in ET.iterparse(stream):
                    if el.tag.endswith("}c"):
                        cell = el.get("r")
                        if cell in addresses:
                            full = unmatched.pop(cell)
                            assert (el.find("{*}f") is not None) == (full in results), full
                            found[full] = xl.stored(el, strings)
                        el.clear()
                    elif el.tag.endswith("}row"):
                        el.clear()
            for full in unmatched.values():
                assert full in inputs
                found[full] = ("missing", None)
    return found


def decoded(item):
    value = item["value"]
    if "error" in item:
        assert value is None
        return "e", item["error"]
    if value is None:
        return "missing", None
    if isinstance(value, bool):
        return "b", value
    if isinstance(value, str):
        return "str", value
    assert type(value) in (float, int) and math.isfinite(value)
    return "n", value


def same(x, y):
    if x[0] != y[0]:
        return False
    if x[0] == "n":
        return math.isclose(x[1], y[1], abs_tol=1e-8, rel_tol=1e-10)
    return x[1] == y[1]


def verify(root, original, export, imported, source=None, pdf=False, example=True, opened=False):
    form = root / "Messadressen.json"
    rec = source if source else root / "Messwerte.json"
    addr, record = read(form), read(rec)
    rep = read(root / "Excelvergleich.json")
    assert addr["schema"] == "kionov.klimahaus.measure/1"
    prefix = "kionov.klimahaus.excel-open-" if opened else "kionov.klimahaus.excel-"
    assert record["schema"] == prefix + "readings/1"
    assert rep["schema"] == prefix + "comparison/1"
    if opened:
        window = record["window"]
        assert rep["window"] == window and window["checked_inputs"] == 29752
        assert type(window["calculation_version"]) is int and window["calculation_version"] > 0
        assert all(type(window[k + "_saved"]) is bool for k in ("original", "imported"))
        if source is None:
            areas = read(root / "Eingabebereiche.json")
            assert 0 < len(areas) <= 93 and len(set(a["name"] for a in areas)) == len(areas)
            total = 0
            for area in areas:
                x, y = xl.coordinate(area["last"])
                assert len(area["cells"]) > 0 and x*y <= 2000000
                cells = [tuple(c) for c in area["cells"]]
                assert cells == sorted(set(cells))
                assert max(2, max(c[0] for c in cells)) == y and max(2, max(c[1] for c in cells)) == x
                assert all(1 <= row <= y and 1 <= col <= x for row, col in cells)
                total += len(cells)
            assert total == window["checked_inputs"]
    else:
        assert "window" not in record and "window" not in rep
    assert rep["live"] is (source is None)
    assert record["addresses_sha256"] == rep["addresses_sha256"] == sha(form)
    assert sha(rec) == rep["record_sha256"]
    assert rep["excel_build"] == record["excel_build"]
    assert re.fullmatch(r"\d+\.\d+\.\d+", rep["excel_build"])
    assert rep["version"] == addr["version"] == "1.3.7"
    assert rep["layout"] == addr["layout"] in ("launcher", "excel")
    assert rep["project"] == addr["project"]
    assert rep["template_sha256"] == addr["template_sha256"]
    assert rep["export_sha256"] == addr["export_sha256"] == sha(export)
    assert not list(root.glob("*.xls*")) and not list(root.glob("*.ps1"))
    inputs, results = addr["inputs"], addr["results"]
    keys = inputs + results
    assert len(inputs) == rep["inputs"] and len(results) == rep["results"] == 154
    assert len(keys) == len(set(keys)) == len(rep["rows"])
    assert all(type(k) is str and re.fullmatch(r".+![A-Z]{1,3}[1-9][0-9]{0,6}", k) for k in keys)
    assert set(addr) == {"schema", "project", "layout", "version", "inputs", "results",
                         "template_sha256", "export_sha256", "original_sha256", "import_sha256"}
    saved = {}
    obs = {}
    for key, file, field in (("original", original, "original_sha256"), ("imported", imported, "import_sha256")):
        data = record[key]
        assert data["role"] == key.capitalize()
        assert sha(file) == data["sha256"] == rep[field] == addr[field]
        assert [x["xlsm"] for x in data["inputs"]] == inputs
        assert [x["xlsm"] for x in data["results"]] == results
        saved[key] = extract(file, inputs, results)
        obs[key] = data["inputs"] + data["results"]
    counts = Counter()
    for i, (k, row) in enumerate(zip(keys, rep["rows"], strict=True)):
        assert row["xlsm"] == k and row["input"] is (i < len(inputs))
        cache, local = 0, 0
        for key, side in (("original", "before"), ("imported", "after")):
            v = obs[key][i]
            assert v == row[side]
            measured = decoded(v)
            actual = saved[key][k]
            assert same(actual, decoded(row[key]["saved"])), k
            cache += int(not same(actual, measured))
            if row["input"]:
                assert "calculated" not in row[key]
            else:
                local += int(not same(decoded(row[key]["calculated"]), measured))
        assert cache == row["saved_mismatches"] and local == row["calculation_mismatches"], k
        counts["saved_mismatches"] += cache
        counts["calculation_mismatches"] += local
        a, b = decoded(row["before"]), decoded(row["after"])
        state = ("different" if not same(a, b) else "error" if a[0] == "e" else
                 "empty" if a[0] == "missing" or a == ("str", "") else "equal")
        assert state == row["state"], k
        if row["input"]:
            counts["different_inputs"] += int(state == "different")
        else:
            counts[state] += 1
    for name in ("equal", "different", "empty", "errors", "saved_mismatches",
                 "calculation_mismatches", "different_inputs"):
        assert counts["error" if name == "errors" else name] == rep[name], (name, counts)
    if example:
        assert not counts["saved_mismatches"] and not counts["calculation_mismatches"], counts
        assert rep["different_inputs"] == len(inputs)
    with (root / "Excelvergleich.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        lines = list(csv.reader(stream, delimiter=";"))
    assert [r[0] for r in lines[1:]] == keys
    assert all(len(r) == 12 for r in lines)
    assert (root / "Excelvergleich.pdf").read_bytes()[:5] == b"%PDF-"
    if pdf:
        import fitz
        with fitz.open(root / "Excelvergleich.pdf") as file:
            body = "".join(p.get_text() for p in file)
            assert all(p.get_text().strip() for p in file)
            assert "Excelvergleich.csv" in body and rep["excel_build"] in body
            assert "Messwerte.json" in body
            if opened:
                body = " ".join(body.split())
                assert "CalculationVersion" in body and str(window["calculation_version"]) in body
                assert "29.752" in body and "getrennt neu berechnet" not in body
                if source is None:
                    assert "ohne Neuberechnung" in body or "senza ricalcolo" in body
                else:
                    assert "Herkunft offen" in body or "Provenienza non accertata" in body
            assert re.sub(r"\s+", "", rep["record_sha256"]) in re.sub(r"\s+", "", body)
    print("BP-MEASURE", rep["inputs"], rep["different"], rep["equal"], rep["errors"], rep["empty"],
          rep["saved_mismatches"], rep["calculation_mismatches"], "live" if rep["live"] else "record", "OK")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ["root", "original", "export", "imported"]:
        p.add_argument(name, type=Path)
    p.add_argument("--source", type=Path)
    p.add_argument("--pdf", action="store_true")
    p.add_argument("--compare-only", action="store_true")
    p.add_argument("--opened", action="store_true", help="Expect an observation of two already open workbooks")
    args = p.parse_args()
    verify(args.root, args.original, args.export, args.imported, args.source, args.pdf, not args.compare_only, args.opened)
