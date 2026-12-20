"""Run the real import-source check against two local Solar R ESPORTA files.

No Office process is required or started. All deliberately broken XLSX packages
are generated from the caller's example, used in a temporary directory only,
and never submitted to Excel or a launcher.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

from check_klimahaus_excel_layout import COST, digest
from check_klimahaus_saved_cells import manifest

WORKBOOK = "xl/workbook.xml"
RELATIONS = "xl/_rels/workbook.xml.rels"


def change(data, pattern, repl):
    value, count = re.subn(pattern, repl, data)
    assert count == 1 and value != data, (pattern, count)
    return value


def damaged(source, target, page, pattern, replacement):
    with ZipFile(source) as book, ZipFile(target, "x", ZIP_DEFLATED) as result:
        parts, _ = manifest(book)
        filename = parts.get(page, page)
        assert filename in book.namelist()
        for name in book.namelist():
            data = book.read(name)
            if filename == name:
                data = change(data, pattern, replacement)
            result.writestr(name, data)


def mutations():
    # Keep both the records and the workbook metadata authentic except
    # for the single defect that this test is designed to detect.
    rate = rb'(<c r="B26"[^>]*><v>[^<]+</v></c>)'
    insert = rb'(<c r="A%d"[^>]*><v>\d+</v></c>)'
    public = rb'<c r="E42" t="b"><v>1</v></c>'
    target = rb'(<Relationship [^>]+Target="worksheets/sheet1.xml"/>)'
    end = rb'</Relationships>'
    yield "label", COST, insert % 27, b'<c r="A27"><v>0</v></c>'
    yield "gap", COST, insert % 13, rb'\1<c r="B13"><v>1</v></c>'
    yield "outside", COST, insert % 1977, rb'\1<c r="B1977"><v>1</v></c>'
    yield "column", COST, rate, rb'\1<c r="C26"><v>1</v></c>'
    yield "conflict", COST, rate, rb'<c r="B26"><v>5</v></c>\1'
    yield "formula-shadow", COST, rate, rb'<c r="B26"><f>1+1</f><v>2</v></c>\1'
    yield "formula", COST, rate, b'<c r="B26"><f>1+1</f><v>2</v></c>'
    yield "double-value", COST, rate, b'<c r="B26"><v>5</v><v>0.039</v></c>'
    yield "row", COST, rate, rb'</row><row r="27">\1'
    yield "typed", "Daten", public, b'<c r="E42"><v>1</v></c>'
    yield "boolean", "Daten", public, b'<c r="E42" t="b"><v>2</v></c>'
    yield "version", "Export Vers.", rb'<c r="C2" t="s"><v>\d+</v></c>', b'<c r="C2"><v>1.2</v></c>'
    yield "names", WORKBOOK, rb'</sheets>', (
        b'</sheets><definedNames><definedName name="sample">1</definedName></definedNames>')
    yield "link", RELATIONS, end, (
        b'<Relationship Id="rId551" Type="sample" TargetMode="External" '
        b'Target="https://example.invalid/"/></Relationships>')
    yield "duplicate-binding", RELATIONS, target, rb'\1\1'
    yield "repeated-target", RELATIONS, target, (
        rb'\1<Relationship Id="rId551" Type="http://schemas.openxmlformats.org/officeDocument/'
        rb'2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>')
    yield "alias", RELATIONS, rb'Target="worksheets/sheet5.xml"', b'Target="worksheets/sheet4.xml"'
    yield "duplicate-name", WORKBOOK, rb'name="WB-PT"', b'name="Daten"'
    yield "wrong-type", RELATIONS, rb'worksheet" Target="worksheets/sheet5.xml"', (
        b'styles" Target="worksheets/sheet5.xml"')


def check_source(data, path, template, variant, excel):
    assert data["schema"] == "kionov.klimahaus.import-source/1"
    assert data["project"] == "KIONOV Hof R Solar " + variant
    assert data["export_sha256"].upper() == digest(path)
    assert data["template_sha256"].upper() == digest(template)
    assert data["approved"] is False
    assert data["layout"] == ("excel" if excel else "launcher")
    assert data["excel_import"] is excel
    assert data["direct"] > 1000 and data["decoded"] > 0
    assert data["costs"] == (109 if excel else 108)
    assert data["public_use"] is ((variant == "A") if excel else None)
    assert data["market_rate"] == (0.039 if excel else None)
    assert data["solar_area"] == (95.3296 if excel else None)
    assert "IMPORTA" in data["guidance"]
    if not excel:
        assert "ESPORTA" in data["guidance"]


def run(exe, template, excel_a, excel_b, launcher_a, original_a):
    protected = {p: digest(p) for p in (exe, template, excel_a, excel_b, launcher_a, original_a) if p}
    failures = []
    with TemporaryDirectory(prefix="kh-source-") as directory:
        root = Path(directory)

        def invoke(name, path, original=None, lang="--de", reject=True):
            where = root / name
            command = ["--kh-prepare-xlsx", original] if original else ["--kh-check-import-source"]
            result = subprocess.run(
                [exe, *command, path, where, "--kh-template", template, lang],
                env={**os.environ, "KIONOV_BP_HOME": str(root / "home")},
                capture_output=True, timeout=300, check=False,
            )
            if reject:
                if result.returncode != 1 or where.exists():
                    failures.append((name, result.returncode, where.exists()))
                else:
                    print("BP-REFUSED", name, flush=True)
                return
            assert result.returncode == 0, (name, result.stderr[-350:], result.stdout[-350:])
            path = where / "Importquelle.json"
            assert {p.name for p in where.iterdir()} == {path.name}
            return json.loads(path.read_bytes())

        for name, path, variant, excel, lang in (
                ("excel-a", excel_a, "A", True, "--de"), ("excel-b", excel_b, "B", True, "--it"),
                ("launcher-a", launcher_a, "A", False, "--de")):
            check_source(invoke(name, path, lang=lang, reject=False), path, template, variant, excel)
            print("BP-ACCEPTED", name, flush=True)

        for name, page, pattern, replacement in mutations():
            bad = root / (name + ".xlsx")
            damaged(excel_a, bad, page, pattern, replacement)
            invoke(name, bad)
            if original_a and name in ("conflict", "outside", "boolean", "formula-shadow", "link"):
                invoke(name + "-prepare", bad, original_a)
        if original_a:
            invoke("different-project", excel_b, original_a)
        extra = root / "extra.xlsx"
        extra.write_bytes(excel_a.read_bytes())
        with ZipFile(extra, "a") as out:
            out.writestr("xl/extra.xml", b"<extra/>")
        invoke("extra", extra)
        assert protected == {p: digest(p) for p in protected}
    assert not failures, failures
    print("BP-IMPORT-SOURCE OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("exe", "template", "excel_a", "excel_b", "launcher_a"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--original-a", type=Path)
    run(**vars(parser.parse_args()))
