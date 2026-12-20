"""Independently check the detached ProCasaClima XLSM report.

Read only the synthetic fixtures provided to the test. The XML comparison
does not run Excel, read VBA or apply spreadsheet formulas. The optional
round-trip report was produced by the separate native comparison workflow.
"""
import argparse
from collections import defaultdict
import csv
import hashlib
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from check_klimahaus_cells import check_table
from check_klimahaus_saved_cells import manifest, stored, equal

GENERAL = "Allg. Daten - dati generali"
EXPECTED = {"Nachrechnung.json", "Nachrechnung.pdf", "Kennwerte.csv",
            "Zellvergleich.csv", "Zellabweichungen.csv"}
MONTHS = ["heating", "cooling", "heating_ref", "cooling_ref", "hot_water", "pv"]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def expression_layout(source):
    """Count physical f tags and inspect the definitions of the signed fixtures."""
    with ZipFile(source) as book:
        props = ET.fromstring(book.read("xl/workbook.xml"))
        flags = props.find("{*}workbookPr")
        epoch = flags is not None and flags.get("date1904", "0") in ("1", "true")
        sheets = [s.get("name") for s in props.find("{*}sheets")]
        names = {(s.get("localSheetId"), s.get("name").upper()): s.text
                 for s in props.findall(".//{*}definedName") if s.text
                 and not s.get("name").startswith(("_xlnm.", "_xleta."))}
        tables = {}
        forms = 0
        controls = []
        for path in book.namelist():
            if re.fullmatch(r"xl/worksheets/sheet[0-9]+\.xml", path):
                xml = book.read(path)
                forms += xml.count(b"<f>") + xml.count(b"<f ") + xml.count(b"<f/>")
                # Parse only the XML tail containing list definitions. A
                # self-closing rule can precede a list on the same sheet.
                if b"dataValidation" in xml:
                    start = xml.index(b"<worksheet")
                    header = xml[start:xml.index(b">", start)+1]
                    tail = xml.split(b"</sheetData>", 1)[1]
                    props = ET.fromstring(header + tail)
                    for rule in props.findall(".//{*}dataValidation"):
                        if rule.get("type") != "list":
                            continue
                        target = rule.get("sqref") or rule.findtext("{*}sqref")
                        body = "".join(rule.find("{*}formula1").itertext())
                        for cell in target.split():
                            controls.append((path, cell, body))
            elif re.fullmatch(r"xl/ctrlProps/ctrlProp[0-9]+\.xml", path):
                ctrl = ET.fromstring(book.read(path))
                kind = ctrl.get("objectType")
                if kind in ("Drop", "CheckBox", "Radio") and ctrl.get("fmlaLink"):
                    controls.append((path, ctrl.get("fmlaLink"), kind, ctrl.get("fmlaRange")))
            elif re.fullmatch(r"xl/tables/table[0-9]+\.xml", path):
                table = ET.fromstring(book.read(path))
                tables[table.get("name")] = (table.get("ref"), table.get("headerRowCount", "1"),
                                             table.get("totalsRowCount", "0"),
                                             [c.get("name") for c in table.findall(".//{*}tableColumn")])
    return epoch, sheets, names, tables, forms, sorted(controls)


def check_structure(data, source, template):
    audit = data["structure"]
    assert audit["schema"] == "kionov.klimahaus.formulas/1"
    assert audit["sheets_equal"] and audit["date_system_equal"]
    assert audit["overlaps"] == 0 and not audit["examples"]
    original = expression_layout(template)
    project = expression_layout(source)
    assert len(original[1]) == 98 and original[:4] == project[:4]
    assert audit["template_spill"] == 0 and audit["project_spill"] == 5
    assert project[4] - audit["project_spill"] == original[4] == 811612
    assert project[5] == original[5] and len(original[5]) == 8692
    if "controls" in audit:
        assert audit["controls"] == dict(expected=8692, changed=0, missing=0, additional=0)
    for key, count in (("formulas", original[4]), ("definitions", len(original[2])),
                       ("tables", len(original[3]))):
        assert audit[key] == {"expected": count, "changed": 0, "missing": 0, "additional": 0}
    assert sorted(data["inputs"]["cleared_cells"]) == data["inputs"]["cleared_cells"]


def typed(entry):
    if "error" in entry:
        assert entry["value"] is None
        return "e", entry["error"]
    v = entry["value"]
    return {str: "str", type(None): "missing", bool: "b", int: "n", float: "n"}[type(v)], v


def exported(text, v):
    kind, value = v
    if kind == "n":
        return float(text.replace(",", ".")) == value
    if kind == "b":
        return text.lower() == str(value).lower()
    if kind == "missing":
        return not text
    if str(value).lstrip()[:1] in ("=", "+", "-", "@"):
        value = "'" + value
    return text == value


def xml_values(source, cells, *, missing=False):
    wanted = defaultdict(set)
    for address in cells:
        sheet, pos = address.rsplit("!", 1)
        wanted[sheet].add(pos)
    values = {}
    with ZipFile(source) as book:
        sheets, strings = manifest(book)
        for sheet, positions in wanted.items():
            left = set(positions)
            with book.open(sheets[sheet]) as f:
                for _, el in ET.iterparse(f):
                    if el.tag.endswith("}c"):
                        addr = el.get("r")
                        if addr in left:
                            left.remove(addr)
                            values[sheet + "!" + addr] = stored(el, strings)
                        el.clear()
                    if el.tag.endswith("}row"):
                        el.clear()
                    if not left:
                        break
            if missing:
                for pos in left:
                    values[sheet + "!" + pos] = ("missing", None)
            assert not left or missing, (sheet, left)
    return values


def compare_roundtrip(fixture, report):
    data = json.loads((fixture / "Importvergleich.json").read_bytes())
    rt = data["roundtrip"]
    side = {rt["original_sha256"]: "original", data["import_sha256"]: "received"}[report["source_sha256"]]
    assert len(rt["results"]) == len(report["readings"])
    for item, x in zip(report["readings"], rt["results"], strict=True):
        assert (item["id"], item["month"], item["cell"], item["unit"]) == (
            x["id"], x["month"], x["xlsm"], x["unit"])
        assert typed(item["local"]) == typed(x[side]["calculated"]), item["id"]
        assert typed(item["saved"]) == typed(x[side]["stored"]), item["id"]


def audit_rows(folder, report, source):
    entries = report["readings"]
    ids = {x["id"]: x for x in entries}
    assert len(ids) == len(entries) == 154
    assert {x["id"] for x in entries if x["month"]} == {
        f"{col}-{m}" for m in range(1, 13) for col in MONTHS}
    csv_data = (folder / "Kennwerte.csv").read_bytes()
    assert csv_data.startswith(b"\xef\xbb\xbf")
    with (folder / "Kennwerte.csv").open("r", encoding="utf-8-sig", newline="") as f:
        header, *rows = csv.reader(f, delimiter=";")
    assert len(header) == 10 and header[0] == "ID" and header[8:] == ["Status", "SHA-256 XLSM"]
    lang = {"Monat": "de", "Mese": "it"}[header[1]]
    raw = xml_values(source, {x["cell"] for x in entries} | set(report["inputs"]["errors"])
                     | {GENERAL + "!K4", GENERAL + "!E13"})
    assert raw[GENERAL + "!K4"] == ("str", report["version"])
    assert raw[GENERAL + "!E13"] == ("str", report["project"])
    for k, err in report["inputs"]["errors"].items():
        assert raw[k] == ("e", err)
    for x, row in zip(entries, rows, strict=True):
        name = x["cell"]
        local, saved = typed(x["local"]), typed(x["saved"])
        assert raw[name] == saved, (name, raw[name], saved)
        assert equal(local, saved), (name, local, saved)
        kind, val = saved
        if kind == "e":
            status = "same_error"
        elif kind == "str" and not val:
            status = "blank"
        elif local == saved:
            status = "equal"
        else:
            status = "within_tolerance"
        assert status == x["status"] == row[8], (name, status, x["status"])
        assert row[:5] == [x["id"], str(x["month"] or ""), x[lang], x["unit"], name], row
        assert exported(row[5], local) and exported(row[6], saved), (name, row, local, saved)
        assert row[7] and row[9] == report["source_sha256"]
    return lang


def printed(v):
    kind, x = typed(v)
    if kind == "n":
        if x and (abs(x) < 1.e-4 or abs(x) >= 1.e9):
            return re.sub(r"e\+?(-?)0*", r"e\1", f"{x:.4e}").replace(".", ",")
        return f"{x:.4f}".rstrip("0").rstrip(".").replace(".", ",")
    return str(x or "–")


def check_pdf(folder, report, lang):
    import fitz
    with fitz.open(folder / "Nachrechnung.pdf") as pdf:
        assert len(pdf) >= 6
        pages = []
        for page in pdf:
            text = page.get_text()
            assert "\ufffd" not in text
            pages.append("".join(text.split()))
            spans = []
            for block in page.get_text("dict")["blocks"]:
                for line in block.get("lines", []):
                    for span in line["spans"]:
                        if not span["text"].strip():
                            continue
                        x, y, right, bottom = span["bbox"]
                        assert 0 < x < right < page.rect.width and 0 < y < bottom < page.rect.height
                        spans.append(span)
            for i, a in enumerate(spans):
                for b in spans[:i]:
                    common = fitz.Rect(a["bbox"]) & fitz.Rect(b["bbox"])
                    assert common.width < 1 or common.height < 3, (
                        page.number + 1, common, a["text"], b["text"])
        first = pages[0]
        assert ("Projektmappenachgerechnet" if lang == "de" else "Ricalcolodelprogetto") in first
        assert "154" in first and "811598" in first and "G16" in first
        if report["inputs"]["errors"]:
            assert ("FehlerinEingaben" if lang == "de" else "Errorineidati") + str(len(report["inputs"]["errors"])) in first
        if report["inputs"]["cleared_defaults"]:
            assert ("GeleerteVorgaben" if lang == "de" else "Valoripredefiniticancellati") + str(report["inputs"]["cleared_defaults"]) in first
        whole = "".join(pages)
        assert ("811612Formelpositionen" if lang == "de" else "811612posizioniconformula") in whole
        assert ("0Strukturabweichungen" if lang == "de" else "0differenzestrutturali") in whole
        assert all(report[k] in whole for k in ("template_sha256", "source_sha256"))
        for r in report["readings"]:
            addr = "".join(r["cell"].split())
            v = printed(r["local"])
            saved = printed(r["saved"])
            assert addr + "".join(v.split()) + "".join(saved.split()) in whole, (addr, v, saved)
            if r["id"] in {"heat", "cool", "hot_water", "primary", "pv", "co2"}:
                assert v + saved in first, r["id"]
        # The six values in each monthly summary row have to be local results.
        ids = {x["id"]: x for x in report["readings"]}
        for m in range(1, 13):
            row = f"{m:02}" + "".join(printed(ids[f"{key}-{m}"]["local"]) for key in MONTHS)
            assert row in pages[1], row


def verify(folder, source, template, pdf=False, roundtrip=None):
    assert set(p.name for p in folder.iterdir()) == EXPECTED
    data = json.loads((folder / "Nachrechnung.json").read_bytes())
    assert data["schema"] == "kionov.klimahaus.workbook/1" and data["version"] == "1.3.7"
    assert "variant" not in data and "project_uid" not in data
    assert data["source_sha256"] == sha(source) != sha(template) == data["template_sha256"]
    check_structure(data, source, template)
    assert data["seasonal_sum_ok"] and data["primary_sum_ok"] and not data["issues"], data["issues"]
    assert 0 < data["inputs"]["populated"] <= data["inputs"]["allowed"]
    cleared = set(data["inputs"]["cleared_cells"])
    assert len(cleared) == len(data["inputs"]["cleared_cells"]) == data["inputs"]["cleared_defaults"]
    if cleared:
        assert all(v[0] == "missing" for v in xml_values(source, cleared, missing=True).values())
        assert all(v[0] != "missing" for v in xml_values(template, cleared).values())
    totals = check_table(data["cells"], folder)
    assert totals["evaluated"] == 811598
    lang = audit_rows(folder, data, source)
    if roundtrip:
        compare_roundtrip(roundtrip, data)
    if pdf:
        check_pdf(folder, data, lang)
    print("BP-XLSM", lang, len(data["readings"]), totals["evaluated"],
          len(data["inputs"]["errors"]), data["inputs"]["cleared_defaults"], "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("source", type=Path)
    parser.add_argument("--template", type=Path, required=True)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--roundtrip", type=Path)
    args = parser.parse_args()
    verify(**vars(args))
