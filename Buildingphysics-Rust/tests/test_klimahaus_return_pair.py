"""Independent source checks using small in-memory XML fixtures, without Office."""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from unittest import TestCase, main
from zipfile import ZipFile

from check_klimahaus_return_pair import check_sheet_values, check_sources


def package(sheets):
    stream = BytesIO()
    with ZipFile(stream, "w") as archive:
        tabs, links = [], []
        for i, (name, body) in enumerate(sheets.items(), start=1):
            tabs.append(f'<sheet name="{name}" r:id="r{i}"/>')
            links.append(f'<Relationship Id="r{i}" Target="worksheets/sheet{i}.xml"/>')
            archive.writestr(f"xl/worksheets/sheet{i}.xml",
                             '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
                             f"<sheetData>{body}</sheetData></worksheet>")
        archive.writestr("xl/_rels/workbook.xml.rels",
                         "<Relationships>" + "".join(links) + "</Relationships>")
        archive.writestr("xl/workbook.xml",
                         '<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/'
                         '2006/relationships"><sheets>' + "".join(tabs) + "</sheets></workbook>")
    return stream.getvalue()


def project(change="", result='<f>NA()</f><v>#N/A</v>'):
    return package({"Daten-Dati": f"""
      <row r="20"><c r="D20">{change}<v>30</v></c>
        <c r="E20" t="b"><v>0</v></c><c r="F20" t="inlineStr"><is><t/></is></c>
        <c r="H20" t="e">{result}</c></row>"""})


def export(total=17, extra=""):
    return package({
        "Daten": '<row r="2"><c r="C2" t="str"><v>Test</v></c></row>'
                 '<row r="402"><c r="B402" t="e"><v>#VALUE!</v></c></row>' + extra,
        "Costi-Benefici": '<row r="24"><c r="B24"><v>30</v></c></row>',
        **{f"Page{i}": "" for i in range(total - 2)},
    })


def report():
    def item(col, value):
        sent = col == "D"
        return {"xlsm": f"Daten-Dati!{col}20", "original": {"value": value},
                "received": {"value": value}, "xlsx": "Costi-Benefici!B24" if sent else None,
                "sent": {"value": value} if sent else None}

    result = {"stored": {"value": None, "error": "#N/A"}}
    return {
        "project": "Test", "errors": {"Daten!B402": "#VALUE!"}, "layout": "excel",
        "roundtrip": {
            "fields": [item("D", 30), item("E", False), item("F", ""), item("G", None)],
            "results": [{"xlsm": "Daten-Dati!H20", "original": result, "received": result}],
        },
    }


class ReadOnly:
    def __init__(self, content):
        self.content = content

    def read_bytes(self):
        return self.content


class SourceCells(TestCase):
    def test_six_files_and_four_file_shorthand(self):
        triplet = [ReadOnly(project()), ReadOnly(export()), ReadOnly(project())]
        pins = [sha256(f.content).hexdigest() for f in triplet] * 2
        for files in (triplet * 2, triplet + [triplet[-1]]):
            check_sources(files, [report(), report()], pins)
        with self.assertRaisesRegex(ValueError, "workbook 2"):
            check_sources(triplet * 2, [report(), report()], [pins[0]] * 6)
        with self.assertRaisesRegex(ValueError, "four or six"):
            check_sources(triplet, [report(), report()], pins)

    def test_export_value_cannot_be_changed_in_the_report(self):
        doc = report()
        doc["roundtrip"]["fields"][0]["sent"]["value"] = 10
        with self.assertRaisesRegex(ValueError, "Costi-Benefici!B24"):
            check_sheet_values(export(), doc, "sent")

    def test_mismatch_locates_the_affected_side(self):
        files = [ReadOnly(project()), ReadOnly(export()), ReadOnly(project())] * 2
        pins = [sha256(f.content).hexdigest() for f in files]
        a, b = report(), report()
        b["roundtrip"]["fields"][0]["received"]["value"] = 10
        with self.assertRaisesRegex(ValueError, "B .*received value Daten-Dati!D20"):
            check_sources(files, [a, b], pins)

    def test_shared_export_references_must_agree(self):
        doc = report()
        fields = doc["roundtrip"]["fields"]
        alias = deepcopy(fields[0])
        alias["xlsm"] = "Daten-Dati!D21"
        fields.append(alias)
        check_sheet_values(export(), doc, "sent")
        alias["sent"]["value"] = None
        with self.assertRaisesRegex(ValueError, "conflicting"):
            check_sheet_values(export(), doc, "sent")

    def test_boolean_zero_empty_string_and_absence_are_distinct(self):
        for i, value in [(1, 0), (2, None), (3, ""), (3, False)]:
            with self.subTest(field=i, value=value):
                doc = report()
                doc["roundtrip"]["fields"][i]["received"]["value"] = value
                with self.assertRaisesRegex(ValueError, "received"):
                    check_sheet_values(project(), doc, "received")

    def test_error_literal_does_not_confirm_a_stored_formula_error(self):
        doc = report()
        result = doc["roundtrip"]["results"][0]["original"]
        result["stored"] = {"value": "#N/A"}
        with self.assertRaisesRegex(ValueError, "original value"):
            check_sheet_values(project(), doc, "original")

    def test_formula_roles(self):
        for raw in [project(change="<f>30</f>"), project(result="<v>#N/A</v>")]:
            with self.assertRaisesRegex(ValueError, "formula"):
                check_sheet_values(raw, report(), "original")
        extra = '<row r="500"><c r="A500"><f>30</f><v>30</v></c></row>'
        with self.assertRaisesRegex(ValueError, "formula in XLSX"):
            check_sheet_values(export(extra=extra), report(), "sent")

    def test_all_export_errors_and_layout(self):
        doc = report()
        with self.assertRaisesRegex(ValueError, "layout"):
            check_sheet_values(export(16), doc, "sent")
        doc["layout"] = "launcher"
        check_sheet_values(export(16), doc, "sent")
        doc["errors"] = {}
        with self.assertRaisesRegex(ValueError, "error cells"):
            check_sheet_values(export(16), doc, "sent")


if __name__ == "__main__":
    main()
