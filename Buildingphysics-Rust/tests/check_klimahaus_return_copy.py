"""Independently verify one local return-copy run using the OOXML values.

This test never starts Office. It checks every planned input and all saved
results of the static calculation in the source and the verification file.
No workbook, licensed content or caller path is written to a report.
"""
import argparse
from collections import Counter
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import struct
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import check_klimahaus_saved_cells as xl


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def typed(cell, value):
    kind, actual = cell
    if value is None:
        return kind == "missing" and actual is None
    if isinstance(value, bool):
        return kind == "b" and value is actual
    if isinstance(value, str):
        return kind == "str" and value == actual
    return kind == "n" and math.isfinite(value) and math.isclose(
        actual, value, rel_tol=1e-10, abs_tol=1e-8)


def inputs(book, keys):
    sheets, strings = xl.manifest(book)
    styles = ET.fromstring(book.read("xl/styles.xml")).find("{*}cellXfs")
    result = {}
    for page in {k.rsplit("!", 1)[0] for k in keys}:
        part = ET.fromstring(book.read(sheets[page]))
        cells = {c.get("r"): c for c in part.iterfind(".//{*}c")}
        for key in keys:
            name, addr = key.rsplit("!", 1)
            if name != page:
                continue
            c = cells[addr]
            assert c.find("{*}f") is None, key
            style = styles[int(c.get("s", 0))]
            assert style.find("{*}protection").get("locked") == "0", key
            result[key] = xl.stored(c, strings)
    return result


def entries(plan):
    assert plan["schema"] == "kionov.klimahaus.return-plan/1"
    assert not plan["written"] and not plan["approved"]
    data = {x["xlsm"]: x for x in plan["entries"]}
    assert len(data) == len(plan["entries"]) > 0
    ground = set()
    for k, item in data.items():
        v, action = item["value"], item["action"]
        if "results" in plan and type(v) in (float, int):
            assert item["bits"] == struct.pack(">d", v).hex().upper()
        else:
            assert "bits" not in item
        assert bool(re.fullmatch(r".+![A-Z]{1,3}[1-9][0-9]{0,6}", k))
        if type(v) is str and action != "empty_text":
            assert v.strip() and not re.search(r"^\s*[=@+'-]|[\x00-\x1f]", v)
        if action == "ground":
            assert v is None and item["xlsx"] is None
            ground.add(k)
        elif action == "auxiliary":
            assert v is None and k == "Elektr Ener - Ausil elettrici!E85"
            assert item["xlsx"] == "Elektr Ener - Ausil elettrici!C64"
        elif action == "windows":
            assert v is False and re.fullmatch(r"Fenster-finestre!A[BC](19|34)", k)
            assert item["xlsx"] == "Fenster-finestre!" + {
                "AB19": "L12", "AC19": "M12", "AB34": "N24", "AC34": "O24"
            }[k.split("!")[1]]
        elif action == "electric_off":
            assert plan["layout"] == "excel" and v is False
            assert k == "Heizanlagen - Riscaldamento!L197"
            assert item["xlsx"] == "Heizanlagen - Riscaldamento!C98"
        elif action == "clear_power":
            assert plan["layout"] == "excel" and v is None
            assert k == "Heizanlagen - Riscaldamento!J198"
            assert item["xlsx"] == "Heizanlagen - Riscaldamento!C99"
        elif action == "transfer":
            assert v is not None and re.fullmatch(
                r"(Daten-Dati|Betrieb-Esercizio|Investition-Investimento|Gesamtkosten-Costi globali)!.+", k)
            assert k != "Daten-Dati!D22" and item["xlsx"] != "Costi-Benefici!B546"
        elif action == "empty_text":
            assert plan["layout"] == "excel" and v == ""
            assert item["xlsx"] == {
                "Allg. Daten - dati generali!C12": "Daten!C406",
                "Allg. Daten - dati generali!F12": "Daten!C407",
            }[k]
        elif action == "types":
            assert type(v) is str and re.fullmatch(r"([1-9]|[12][0-9]|30)!P6", k)
        else:
            assert k == {
                "area": "Solaranlage - Impianti solari!J40",
                "market_rate": "Daten-Dati!D22",
                "renewable_factor": "Heizanlagen - Riscaldamento!K189",
                "efficient_district": "Heizanlagen - Riscaldamento!L191",
                "public_use": "Objektdaten - dati dell'oggetto!J6",
            }[action]
            if action in ("public_use", "efficient_district"):
                assert isinstance(v, bool)
            else:
                assert type(v) in (float, int) and math.isfinite(v)
    direct = [item["action"] for item in data.values() if item["action"] in ("electric_off", "clear_power")]
    assert not direct or direct == ["electric_off", "clear_power"]
    if ground:
        assert ground == {f"calc boden-terr(det)!{c}{r}" for c in "GHIJKLM" for r in (19, 20)}
    return data


def exported(book, data, selectors):
    sheets, strings = xl.manifest(book)
    mapped = {item["xlsx"]: item for item in data.values() if item["xlsx"]}
    assert len(mapped) == sum(bool(item["xlsx"]) for item in data.values())
    for name in {k.rsplit("!", 1)[0] for k in mapped}:
        part = ET.fromstring(book.read(sheets[name]))
        cells = {c.get("r"): c for c in part.iterfind(".//{*}c")}
        for key, entry in mapped.items():
            sh, addr = key.rsplit("!", 1)
            if sh != name:
                continue
            c = cells.get(addr)
            assert c is None or c.find("{*}f") is None
            raw = xl.stored(c, strings) if c is not None else ("missing", None)
            if entry["action"] in ("area", "auxiliary", "clear_power", "empty_text"):
                assert raw == ("missing", None)
            elif entry["action"] == "types":
                selection = entry["xlsm"].split("!")[0] + "!AG6"
                assert all(file[selection] == raw for file in selectors)
                assert raw[0] == "n" and raw[1].is_integer() and 1 <= raw[1] <= 50
            else:
                assert typed(raw, entry["value"]), key


def check_reopened(proof, plan, audit):
    if "results" not in plan:
        # Early local reports only contain the saved workbook comparison.
        assert "reopened" not in proof
        return
    assert plan["results"] == [x["xlsm"] for x in audit["results"]]
    if proof["excel_build"] is None:
        assert "reopened" not in proof
        return
    saved = proof["reopened"]
    assert isinstance(saved["vba_signed"], bool)
    assert saved["inputs"] == len(plan["entries"])
    assert len({x["xlsm"] for x in saved["results"]}) == 154
    for actual, row in zip(saved["results"], audit["results"], strict=True):
        assert actual["xlsm"] == row["xlsm"]
        for side in ("original", "received"):
            expected = row[side]["stored"]
            assert actual.get("error") == expected.get("error"), row["xlsm"]
            v, w = expected["value"], actual["value"]
            if type(v) in (float, int):
                assert type(w) in (float, int) and math.isclose(v, w, abs_tol=1e-8, rel_tol=1e-10), row["xlsm"]
            else:
                assert type(v) is type(w) and v == w, row["xlsm"]


def verify_pdf(root, proof):
    import fitz

    def compact(t):
        return "".join(t.split())

    def text(doc, summary=False):
        spans = []
        for page in doc:
            assert abs(page.rect.width - 595) < .1 and abs(page.rect.height - 842) < .1
            for block in page.get_text("dict")["blocks"]:
                for line in block.get("lines", []):
                    for span in line["spans"]:
                        left, top, right, bottom = span["bbox"]
                        assert 38 <= left < right <= 557 and 12 <= top < bottom <= 820, span
                        if top > 98:
                            assert "…" not in span["text"], span
                        spans.append(span["text"])
        printed = compact("".join(spans))
        for key in ["template", "original", "export", "copy"] + (["plan", "import"] if summary else []):
            assert proof[key + "_sha256"] in printed, key
        assert compact(proof["project"]) in printed
        return printed

    with fitz.open(root / "Pruefkopie.pdf") as doc:
        assert len(doc) == 1
        report = text(doc, True)
        it = compact("Copia di verifica della reimportazione") in report
        assert it or compact("Prüfkopie des Rückimports") in report
        assert str(proof["cells_evaluated"]) in report
        for key in ["fields", "results", "cells"]:
            assert str(proof[key + "_before"]) + "0" in report
        assert "Ergaenzungsplan.csv" in report and "Launcher" in report
        assert compact("Validità della firma non verificata" if it else "Signaturgültigkeit ungeprüft") in report
        assert str(proof["signature_parts_changed"]) + "/3" in report
        if proof["excel_build"]:
            assert "Excel" + proof["excel_build"] in report
            if "reopened" in proof:
                assert compact("Excel ha riaperto" if it else "Excel hat die Kopie erneut geöffnet") in report
        else:
            assert compact("provenienza della copia" if it else "Herkunft der Kopie") in report
    with fitz.open(root / "Abgleich" / "Importpruefung.pdf") as doc:
        details = text(doc)
        assert compact("Ricalcolo della copia" if it else "Prüfkopie nachrechnen") in details
        assert compact("Verifica della reimportazione" if it else "Rückimport prüfen") not in details


def check_filename_hint(report, original, export, copy):
    """Check the observed Excel metadata without resolving or disclosing a file name."""
    hint = report.get("file_name_check")
    if hint is None:
        return
    assert report["layout"] == "excel" and report["errors"]["Daten!B402"] == "#VALUE!"
    assert hint == dict(export_cell="Daten!B402", source_sheet="DB", info_type="nomefile",
                        original_formula_error=True, imported_formula_error=True, template_constant_error=True)

    def cells(path, sheet):
        with ZipFile(path) as book:
            sheets, strings = xl.manifest(book)
            tree = ET.fromstring(book.read(sheets[sheet]))
            return {c.get("r"): (c.findtext("{*}f"), xl.stored(c, strings))
                    for c in tree.iterfind(".//{*}c")}

    data = cells(export, "Daten")
    assert data["B402"] == (None, ("e", "#VALUE!"))
    for v in ("402", "403", "404"):
        assert data["A"+v] == (None, ("str", "DB"))
    for v in ("B403", "B404"):
        formula, (kind, date) = data[v]
        assert formula is None and kind == "n" and math.isfinite(date) and date > 0
    for v in (original, copy):
        assert cells(v, "DB")["A1"] == ('CELL("nomefile")', ("e", "#VALUE!"))


def check_package(imported, copy):
    """SaveCopyAs may renumber implicit relationships, never change their targets."""
    types = "[Content_Types].xml"
    rels = "xl/_rels/workbook.xml.rels"
    assert sorted(imported.read(types).split(b"><")) == sorted(copy.read(types).split(b"><"))
    for name in imported.namelist():
        if name != rels and name.endswith(".rels"):
            assert imported.read(name) == copy.read(name)
    if imported.read(rels) == copy.read(rels):
        return
    implicit = {f"rId{n}" for n in range(104, 111)}

    def relationships(book):
        ids = set()
        targets = []
        for element in ET.fromstring(book.read(rels)):
            attrs = dict(element.attrib)
            rid = attrs["Id"]
            assert rid not in ids
            ids.add(rid)
            if rid in implicit:
                assert "TargetMode" not in attrs
                del attrs["Id"]
            targets.append((element.tag, tuple(sorted(attrs.items()))))
        assert implicit <= ids
        workbook = ET.fromstring(book.read("xl/workbook.xml"))
        assert not any(v in implicit for n in workbook.iter() for v in n.attrib.values())
        return sorted(targets)

    assert relationships(imported) == relationships(copy)


def verify_files(root, original, export, imported, copy, check_saved=True, pdf=False):
    plan_path = root / "Ergaenzungsplan.json"
    plan = read(plan_path)
    proof = read(root / "Pruefkopie.json")
    detail = root / "Abgleich"
    report = read(detail / "Importvergleich.json")
    audit = report["roundtrip"]
    assert proof["schema"] == "kionov.klimahaus.return-copy/1"
    assert proof["approved"] is proof["registered"] is False
    assert proof["plan_sha256"] == sha(plan_path)
    assert proof["version"] == plan["version"] == "1.3.7"
    # Early 16-sheet records only stored the project version.
    layout = plan.get("layout", "launcher")
    assert proof.get("layout", "launcher") == layout == report["layout"]
    assert proof.get("export_version", proof["version"]) == plan.get("export_version", plan["version"]) == report["version"]
    if layout == "excel":
        assert report["version"] == "versione: 1.3.7"
        assert not report["errors"] or report["errors"] == {"Daten!B402": "#VALUE!"}
    else:
        assert layout == "launcher" and report["version"] == "1.3.7"
        assert not report["errors"] or report["errors"] == {"Costi-Benefici!B546": "#N/A"}
    assert proof["project"] == plan["project"] == report["project"]
    assert proof["template_sha256"] == plan["template_sha256"] == report["template_sha256"]
    assert proof["copy_sha256"] == report["import_sha256"] == sha(copy)
    assert proof["original_sha256"] == plan["original_sha256"] == audit["original_sha256"] == sha(original)
    assert proof["export_sha256"] == plan["export_sha256"] == report["export_sha256"] == sha(export)
    assert proof["import_sha256"] == plan["import_sha256"] == sha(imported)
    assert len({proof[k + "_sha256"] for k in ("original", "export", "import", "copy", "template")}) == 5
    assert proof["cells_before"] == plan["changed_formulas"]
    assert proof["results_before"] == plan["changed_results"]
    assert proof["cells_after"] == proof["fields_after"] == proof["results_after"] == 0
    assert proof["fields_before"] == len(plan["entries"])
    rows = list(csv.reader((root / "Ergaenzungsplan.csv").read_text("utf-8-sig").splitlines(), delimiter=";"))
    assert [r[:2] for r in rows[1:]] == [[x["xlsm"], x["xlsx"] or ""] for x in plan["entries"]]
    assert proof["identical_errors"] == audit["errors"]
    assert proof["empty_results"] == audit["empty"]
    assert proof["export_errors"] == len(report["errors"])
    assert proof["export_differences"] == audit["export_differences"]
    assert proof["usable_results"] == audit["equal"] > 0
    assert audit["equal"] + audit["errors"] + audit["empty"] == len(audit["results"]) == 154
    assert audit["changed"] == audit["different"] == audit["cache_differences"] == audit["cache_missing"] == 0
    for series in ("original", "received", "import_cache"):
        counts = audit["cells"][series]["total"]
        assert counts["evaluated"] == proof["cells_evaluated"]
        for key in ("changed", "engine_errors", "missing_formula", "additional_formula", "missing_cache"):
            assert counts[key] == 0
    check_reopened(proof, plan, audit)
    check_filename_hint(report, original, export, copy)
    data = entries(plan)
    with ZipFile(original) as a, ZipFile(imported) as b, ZipFile(copy) as c:
        keys = set(data) | {k.split("!")[0] + "!AG6" for k, v in data.items() if v["action"] == "types"}
        src, before, after = [inputs(file, keys) for file in (a, b, c)]
        assert src.keys() == before.keys() == after.keys() == keys
        with ZipFile(export) as sent:
            exported(sent, data, [src, before, after])
        for k, item in data.items():
            assert typed(src[k], item["value"]) and typed(after[k], item["value"]), k
            old = {"ground": ("e", "#N/A"), "auxiliary": ("n", 3.),
                   "clear_power": ("b", False)}.get(item["action"], ("missing", None))
            assert before[k] == old, k
        assert set(b.namelist()) == set(c.namelist())
        check_package(b, c)
        def part(book, key):
            with book.open("xl/" + key + ".bin") as stream:
                return hashlib.file_digest(stream, "sha256").digest()

        assert proof["signature_verified"] is False
        assert proof["vba_bytes_changed"] == (part(b, "vbaProject") != part(c, "vbaProject"))
        assert proof["signature_parts_changed"] == sum(
            part(b, "vbaProjectSignature" + suf) != part(c, "vbaProjectSignature" + suf)
            for suf in ("", "Agile", "V3"))
    if pdf:
        verify_pdf(root, proof)
    if check_saved:
        xl.check(detail, original, copy)
    print("BP-COPY", len(data), sorted(Counter(x["action"] for x in data.values()).items()),
          proof["cells_evaluated"], "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for item in ["root", "original", "export", "imported"]:
        parser.add_argument(item, type=Path)
    parser.add_argument("--copy", type=Path)
    parser.add_argument("--inputs-only", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--existing", action="store_true", help="Require a read-only check of an existing copy")
    args = parser.parse_args()
    if args.existing:
        assert args.copy and read(args.root / "Pruefkopie.json")["excel_build"] is None
        assert not (args.root / "Pruefkopie.xlsm").exists()
    verify_files(args.root, args.original, args.export, args.imported,
                 args.copy or args.root / "Pruefkopie.xlsm", not args.inputs_only, args.pdf)
