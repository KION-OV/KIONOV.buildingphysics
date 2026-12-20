"""Exercise defensive checks on temporary copies of two synthetic XLSX exports."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import posixpath
import re
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
import zipfile

from check_klimahaus_export import check, values


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def altered(source, target, changes):
    ns = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
    docs = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"
    ET.register_namespace("", ns[1:-1])
    with zipfile.ZipFile(source) as book, zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED) as out:
        rels = ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))
        files = {r.attrib["Id"]: r.attrib["Target"] for r in rels}
        tabs = ET.fromstring(book.read("xl/workbook.xml")).findall(".//{*}sheet")
        locations = {t.attrib["name"]: posixpath.normpath(
            posixpath.join("xl", files[t.attrib[docs + "id"]])).lstrip("/") for t in tabs}
        edits = {locations[k]: v for k, v in changes.items()}
        for name in book.namelist():
            content = book.read(name)
            if name in edits:
                root = ET.fromstring(content)
                data = root.find(ns + "sheetData")
                for address, (kind, raw) in edits.pop(name).items():
                    row_num = re.fullmatch(r"[A-Z]+([0-9]+)", address)[1]
                    row = data.find(f"{ns}row[@r='{row_num}']")
                    if row is None:
                        row = ET.SubElement(data, ns + "row", r=row_num)
                        data[:] = sorted(data, key=lambda x: int(x.get("r")))
                    cell = row.find(f"{ns}c[@r='{address}']")
                    if cell is not None:
                        row.remove(cell)
                    if kind is None:
                        continue
                    cell = ET.SubElement(row, ns + "c", r=address, t="n" if kind == "f" else kind)
                    if kind == "f":
                        ET.SubElement(cell, ns + "f").text = "1+1"
                    ET.SubElement(cell, ns + "v").text = raw
                    row[:] = sorted(row, key=lambda x: x.get("r"))
                content = ET.tostring(root, encoding="utf-8", xml_declaration=True)
            out.writestr(name, content)
        assert not edits


def cases(exe, study, a, b):
    project = json.loads(study.read_bytes())["data"]["project"]
    assert project.get("sample") and project["uid"] == "DEMO-HUELLE-6"
    for variant, path in zip("AB", (a, b)):
        size, data, errors = values(path)
        assert size == 16 and data["Daten!C2"] == f"KIONOV Hof KWK Solar {variant}"
        assert errors == {"Costi-Benefici!B546": "#N/A"}
    hashes = [sha(f) for f in (study, a, b)]
    with TemporaryDirectory(prefix="kh-exchange-") as temp:
        base = Path(temp)
        env = dict(os.environ, KIONOV_BP_HOME=str(base / "local"))
        (base / "local").mkdir()

        def run(variant, file, name, succeeds=True, extra=()):
            report = base / name
            result = subprocess.run([exe, study, "--kh-check-export", variant, file, report, *extra],
                                    env=env, timeout=180, capture_output=True)
            assert (result.returncode == 0) == succeeds, (name, result.stderr[:250])
            if not succeeds:
                assert not report.exists()
                return
            check(report, file)
            return json.loads((report / "Exportvergleich.json").read_bytes())

        office = base / "office.xlsx"
        altered(a, office, {"Daten": {"C63": ("n", "0"), "D64": ("b", "0"), "E74": ("n", "0.5")}})
        audit = run("A", office, "additional")["audit"]
        assert {k for k in audit["different"] if k.startswith("+")} == {
            "+Daten!C63", "+Daten!D64", "+Daten!E74"}

        heating = base / "heating.xlsx"
        page = "Heizanlagen - Riscaldamento"
        altered(a, heating, {page: {"C94": ("n", "0"), "C97": ("b", "1"), "C98": ("n", "7.875")}})
        result = run("A", heating, "heating")
        for addr, expected in (("C94", 0), ("C97", True), ("C98", 7.875)):
            entry, = [r for r in result["rows"] if r["xlsx"] == page + "!" + addr]
            assert entry["status"] in {"different", "additional"} and entry["sent"] == expected
            if addr == "C97":
                assert entry["model"] in (None, page + "!L197")

        hotel = base / "hotel.xlsx"
        altered(b, hotel, {"Daten": {"E73": (None, ""), "D64": ("n", "11")},
                           "Fenster-finestre": {"N13": ("b", "0"), "F1": ("e", "#N/A"),
                                               "C1": ("str", "=1+2")}})
        result = run("B", hotel, "changed")
        items = {r["xlsx"]: r for r in result["rows"] if r["xlsx"]}
        assert items["Daten!E73"]["status"] == "missing" and items["Daten!E73"]["original"] == 0
        assert items["Daten!D64"]["status"] == "different"
        assert items["Fenster-finestre!N13"]["status"] == "different"
        assert items["Fenster-finestre!F1"]["status"] == "error"
        assert items["Fenster-finestre!C1"]["sent"] == "=1+2"
        with (base / "changed/Exportvergleich.csv").open(encoding="utf-8-sig", newline="") as stream:
            record, = (r for r in csv.reader(stream, delimiter=";") if r[1] == "Fenster-finestre!C1")
            assert record[5] == "'=1+2"
        for name, changes in [
            ("layout", {"Export Vers.": {"C3": ("n", "99")}}),
            ("formula", {"Daten": {"C63": ("f", "2")}}),
            ("heat-formula", {page: {"C98": ("f", "2")}}),
        ]:
            file = base / (name + ".xlsx")
            altered(a, file, changes)
            run("A", file, name, False)
        run("A", b, "swapped", False)
        dest = base / "unexpected.kionovbp"
        run("B", b, "conflict", False, ("--save", dest))
        assert not dest.exists()
        assert [sha(f) for f in (study, a, b)] == hashes
    print("BP-EXPORT-CASES OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ["exe", "study", "a", "b"]:
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    cases(args.exe.resolve(), args.study.resolve(), args.a.resolve(), args.b.resolve())
