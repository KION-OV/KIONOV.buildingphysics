"""Independently compare two real ESPORTA exports of each synthetic R variant.

Use local copies only. Never invoke Excel, open an XLSM for writing, change
the supplied exports or accept a mocked result as a reference.
"""
import argparse
from collections import Counter
from datetime import datetime, timedelta
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from check_klimahaus_saved_cells import manifest, stored


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def typed(path):
    with ZipFile(path) as book:
        assert book.testzip() is None
        sheets, strings = manifest(book)
        assert len(sheets) == 17
        cells = {}
        for page, file in sheets.items():
            source = ET.fromstring(book.read(file))
            for cell in source.iterfind(".//{*}c"):
                label = page + "!" + cell.attrib["r"]
                assert label not in cells and cell.find("{*}f") is None
                kind, value = stored(cell, strings)
                if kind != "missing":
                    cells[label] = kind, value
        return cells


def pdf_text(report, data):
    import fitz

    with fitz.open(report / "Exportvergleich.pdf") as document:
        pages = []
        for page in document:
            assert (page.rect.width, page.rect.height) == (595, 842)
            assert not page.get_links()
            for x0, y0, x1, y1, *_ in page.get_text("words"):
                assert 37 <= x0 < x1 <= 558 and 25 <= y0 < y1 <= 815, (x0, y0, x1, y1)
            pages.append(" ".join(page.get_text().split()))
    text = "\n".join(pages)
    assert data["first"]["project"] in text and "1.3.7" in text
    assert "XLSX 1" in text and "XLSX 2" in text
    for role in ("first", "second"):
        assert data[role]["export_sha256"] in text
    assert data["first"]["template_sha256"] in text
    for label in data["sheets"]:
        assert label in text, label
    return pages


def verify_pdf(report, data, it):
    pages = pdf_text(report, data)
    assert len(pages) == 2, len(pages)
    heading = "Confronto di due esportazioni Excel" if it else "Zwei Excel-Exporte vergleichen"
    assert heading in pages[0]
    assert ("Risultati per foglio" if it else "Auswertung je Tabellenblatt") in pages[1]
    for s in ("Daten!B402", "#VALUE!", "Daten!B403", "Daten!B404", "109", "3,9 %", "95,3296 m²",
              str(data["equal"] // 1000) + "." + str(data["equal"] % 1000).zfill(3)):
        assert s in pages[0], s
    assert "…" not in "".join(pages)
    for d in data["differences"]:
        for side in ("first", "second"):
            value = datetime.fromisoformat(d[side]["timestamp"])
            date = value.strftime("%d/%m/%Y" if it else "%d.%m.%Y")
            clock = value.strftime("%H:%M:%S,%f")[:-3]
            assert date + " " + clock in pages[0]
    print("BP-EXCEL-EXPORTS-PDF", "IT" if it else "DE", len(pages), "OK", flush=True)


def verify(report, first, second, variant, template):
    a, b = typed(first), typed(second)
    assert a["Daten!C2"] == b["Daten!C2"] == ("str", "KIONOV Hof R Solar " + variant)
    assert a["Daten!B402"] == b["Daten!B402"] == ("e", "#VALUE!")
    assert a["Costi-Benefici!B26"] == b["Costi-Benefici!B26"] == ("n", 0.039)
    assert len(a) == len(b) == (30491 if variant == "A" else 30724)
    assert a.keys() == b.keys()
    different = {key for key in a if a[key] != b[key]}
    assert different == {"Daten!B403", "Daten!B404"}, different
    for sheet in a, b:
        assert sheet["Daten!A403"] == sheet["Daten!A404"] == ("str", "DB")
        assert abs(sheet["Daten!B403"][1] - sheet["Daten!B404"][1]) * 86400 < 1
        assert sum(label.startswith("Costi-Benefici!B") for label in sheet) == 109
    data = read(report / "Exportvergleich.json")
    pdf = report / "Exportvergleich.pdf"
    assert sha(pdf) == data["pdf_sha256"] and pdf.read_bytes().startswith(b"%PDF-")
    assert data["schema"] == "kionov.klimahaus.exports/1" and data["approved"] is False
    assert data["direct_changes"] == data["cost_changes"] == 0
    assert data["compared"] == len(a) == data["equal"] + data["times"] and data["times"] == 2
    assert len(data["sheets"]) == 17
    counts = Counter(k.rsplit("!", 1)[0] for k in a)
    for sheet, row in data["sheets"].items():
        assert row["equal"] + row["changed"] == counts[sheet]
        assert row["changed"] == (2 if sheet == "Daten" else 0)
        assert row["added"] == row["removed"] == 0
    for role, f in (("first", first), ("second", second)):
        side = data[role]
        assert side["project"] == a["Daten!C2"][1] and side["export_sha256"] == sha(f)
        assert side["template_sha256"] == sha(template)
        assert side["layout"] == "excel" and side["costs"] == 109
        assert side["errors"] == {"Daten!B402": "#VALUE!"}
    with (report / "Unterschiede.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        table = list(csv.reader(stream, delimiter=";"))[1:]
    assert len(table) == len(data["differences"]) == len(different)
    assert {r[0] for r in table} == different
    for row, item in zip(table, data["differences"], strict=True):
        assert item["time"] and item["xlsm"] is None and item["xlsx"] == row[0]
        assert len(row) == 7 and row[3] == row[5] == item["first"]["kind"] == item["second"]["kind"] == "number"
        for label, source in (("first", a), ("second", b)):
            clock = datetime.fromisoformat(item[label]["timestamp"])
            expected = datetime(1899, 12, 30) + timedelta(days=source[row[0]][1])
            assert abs((clock - expected).total_seconds()) <= 0.000501
        assert float(row[4]) == float(item["first"]["text"]) == a[row[0]][1]
        assert float(row[6]) == float(item["second"]["text"]) == b[row[0]][1]
    print("BP-EXCEL-EXPORTS", variant, len(a), data["equal"], data["times"], "OK", flush=True)


def exercise(program, template, a, ra, b, rb, launcher, quick, pdf=False):
    from check_klimahaus_export_cases import altered
    files = (template, a, ra, b, rb, launcher)
    pins = list(map(sha, files))
    with TemporaryDirectory(prefix="kh-exports-") as directory:
        root = Path(directory)
        env = dict(os.environ, KIONOV_BP_HOME=str(root / "Home"))

        def check(first, second, name, accepted=True, it=False):
            folder = root / name
            result = subprocess.run([program, "--kh-compare-exports", first, second, folder, "--kh-template",
                                     template, "--it" if it else "--de"],
                                    capture_output=True, timeout=420, env=env)
            if accepted:
                assert result.returncode == 0 and folder.is_dir(), (name, result.stderr[-400:])
            else:
                assert result.returncode and not folder.exists(), name
            return folder

        for variant, first, second in (("A", a, ra), ("B", b, rb)):
            folder = check(first, second, variant, it=variant == "B")
            verify(folder, first, second, variant, template)
            if pdf:
                verify_pdf(folder, read(folder / "Exportvergleich.json"), variant == "B")
        if not quick:
            check(a, rb, "other-variant", False)
            check(a, a, "same-file", False)
            check(a, launcher, "other-layout", False)
            copy = root / "equal.xlsx"
            copy.write_bytes(ra.read_bytes())
            check(ra, copy, "same-content", False)
            # Even small financial differences are material to an exact export audit.
            changed = root / "changed.xlsx"
            altered(ra, changed, {"Costi-Benefici": {"B26": ("n", "0.039000000001")},
                                  "Daten": {"D402": ("str", "=1+1")}})
            folder = check(a, changed, "cost")
            result = read(folder / "Exportvergleich.json")
            assert result["direct_changes"] == result["cost_changes"] == 1
            assert result["times"] == 2 and len(result["differences"]) == 4
            rows = {r["xlsx"]: r for r in result["differences"]}
            assert rows["Costi-Benefici!B26"]["xlsm"] == "Daten-Dati!D22"
            assert rows["Daten!D402"]["first"]["kind"] == "missing"
            assert rows["Daten!D402"]["second"] == {"kind": "text", "text": "=1+1"}
            assert result["sheets"]["Daten"]["added"] == 1
            if pdf:
                pages = pdf_text(folder, result)
                assert len(pages) == 3 and "Änderungen ohne Zeitfelder" in pages[-1]
                for s in ("Daten-Dati!D22", "Costi-Benefici!B26", "0.039000000001", "Daten!D402", "=1+1"):
                    assert s in pages[-1], s
            with (folder / "Unterschiede.csv").open("r", encoding="utf-8-sig", newline="") as f:
                item, = (r for r in csv.reader(f, delimiter=";") if r[0] == "Daten!D402")
                assert item[6] == "'=1+1"
            for name, changes in [
                ("text-time", {"B403": ("str", "46373")}),
                ("missing-time", {"B404": (None, "")}),
                ("isolated", {"B404": ("n", "7")}),
                ("other-block", {"A403": ("str", "Other")}),
            ]:
                other = root / (name + ".xlsx")
                altered(ra, other, {"Daten": changes})
                data = read(check(a, other, name) / "Exportvergleich.json")
                assert data["times"] == 0 and len(data["differences"]) >= 2
                assert not any(row["time"] for row in data["differences"])
            for name, change in [("formula", ("f", "42")), ("error", ("e", "#N/A"))]:
                bad = root / (name + ".xlsx")
                altered(ra, bad, {"Daten": {"B403": change}})
                check(a, bad, name, False)
            # A bounded printed extract must not drop rows in the machine-readable output.
            many = root / "many.xlsx"
            fields = {f"D{n}": ("str", " A  B  " + str(n) + "b" * 280) for n in range(500, 603)}
            altered(ra, many, {"Daten": fields})
            folder = check(a, many, "many", it=True)
            data = read(folder / "Exportvergleich.json")
            assert data["sheets"]["Daten"]["added"] == len(fields)
            assert len(data["differences"]) == len(fields) + 2
            for row in data["differences"]:
                if not row["time"]:
                    assert row["second"]["text"] == fields[row["xlsx"].split("!")[1]][1]
            if pdf:
                pages = pdf_text(folder, data)
                assert len(pages) > 3 and "100 / 103" in pages[2]
                for page in pages[2:]:
                    assert "Differenze esclusi gli orari" in page and "XLSX 2" in page
                assert "Daten!D599" in pages[-1] and "Daten!D600" not in "\n".join(pages)
                print("BP-EXCEL-EXPORTS-PDF-MANY", len(pages), "OK", flush=True)
            print("BP-EXCEL-EXPORT-CONTROLS OK", flush=True)
    assert list(map(sha, files)) == pins


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("program", "template", "a", "ra", "b", "rb", "launcher"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--pdf", action="store_true", help="Check PDF content and layout with PyMuPDF")
    exercise(**vars(parser.parse_args()))
