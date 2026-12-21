"""Independent source checks using small in-memory XML fixtures, without Office."""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from unittest import TestCase, main
from zipfile import ZipFile

from check_klimahaus_return_pair import check_sheet_values, check_sources, check_trial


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


def project(change="", result='<f>NA()</f><v>#N/A</v>', weather=None):
    extra = {} if weather is None else {"Clima Provinz (h)": weather}
    return package({**extra, "Daten-Dati": f"""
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


class LocalTrial(TestCase):
    def setUp(self):
        project_cell = "Objektdaten - dati dell'oggetto!J6"
        export_cell = "Daten!E42"
        self.data = {"layout": "excel", "roundtrip": {
            "fields": [{"xlsm": project_cell, "xlsx": export_cell,
                        "original": {"value": False}, "sent": {"value": False},
                        "received": {"value": None}, "state": "different", "export_status": "equal"}],
            "results": [{"id": "test", "original": {"calculated": {"value": 20.0}}}],
            "preview": {"schema": "kionov.klimahaus.import-preview/1",
                        "written": False, "approved": False, "blocked": [],
                        "changes": [{"xlsm": project_cell, "xlsx": export_cell,
                                     "source": "xlsx_public_use", "value": False}],
                        "stages": [{"source": "xlsx_public_use", "added": 1,
                                    "equal": 1, "different": 0, "errors": 0, "empty": 0,
                                    "readings": [{"id": "test", "state": "equal", "value": {"value": 20}}]}]}
        }}

    def test_trial_does_not_replace_a_boolean_with_zero(self):
        check_trial(self.data)
        p = self.data["roundtrip"]["preview"]
        p["changes"][0]["value"] = 0
        with self.assertRaises(ValueError):
            check_trial(self.data)

    def test_source_address_is_not_interchangeable(self):
        for item in (self.data["roundtrip"]["fields"][0],
                     self.data["roundtrip"]["preview"]["changes"][0]):
            item["xlsx"] = "Daten!E43"
        with self.assertRaises(ValueError):
            check_trial(self.data)

    def test_trial_cannot_hide_a_difference_or_claim_a_write(self):
        for key, value in (("approved", True), ("written", True), ("stages", [])):
            other = deepcopy(self.data)
            other["roundtrip"]["preview"][key] = value
            with self.assertRaises(ValueError):
                check_trial(other)
        p = self.data["roundtrip"]["preview"]
        p["stages"][0]["readings"][0]["value"] = {"value": 19}
        with self.assertRaises(ValueError):
            check_trial(self.data)


class ClimateOrigin(TestCase):
    def test_equal_but_incorrect_hours_do_not_establish_a_station(self):
        import tempfile
        from pathlib import Path
        body = "".join(
            f'<row r="{n}"><c r="E{n}"><v>-3.50</v></c><c r="F{n}"><v>0.0021</v></c></row>'
            for n in range(34, 8794))
        source = project(weather=body)
        blank = project(weather=body.replace('r="F8793"><v>0.0021', 'r="F8793"><v>0.0028'))
        files = [source, export(), source, source]
        pins = [sha256(f).hexdigest() for f in [*files[:3], *files[:2], files[3]]]
        with tempfile.TemporaryDirectory() as work:
            template = Path(work)/"template.xlsm"
            template.write_bytes(blank)
            docs = [report(), report()]

            def check():
                check_sources(list(map(ReadOnly, files)), docs, pins, template)

            for doc in docs:
                doc["template_sha256"] = sha256(blank).hexdigest()
            with self.assertRaisesRegex(ValueError, "A .*template hours"):
                check()
            template.write_bytes(source)
            with self.assertRaisesRegex(ValueError, "template digest"):
                check()
            for doc in docs:
                doc["template_sha256"] = sha256(source).hexdigest()
            check()

            # An independently linked file, with a non-zero correction.
            template.write_bytes(blank)
            station = Path(work)/"clima"/"clima_Test.csv"
            station.parent.mkdir()
            cutoffs = (31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335)
            content = "".join(
                f"{1 + sum(day * 24 <= i for day in cutoffs)};{i};-4,15;0,0021" + ";0"*22 + "\n"
                for i in range(1, 8761)).encode()
            station.write_bytes(content)
            data = {"station": "Test", "sha256": sha256(content).hexdigest()}
            profile = {"source": data, "correction_m": -100}
            for doc in docs:
                doc["template_sha256"] = sha256(blank).hexdigest()
                doc["roundtrip"]["weather"] = {
                    "profile": profile, "hours": 8760, "changed": 0, "first_hour": None}
            check()
            profile["correction_m"] = 100
            with self.assertRaisesRegex(ValueError, "station hours"):
                check()
            profile["correction_m"] = -100
            data["station"] = "../Test"
            with self.assertRaisesRegex(ValueError, "station name"):
                check()
            data["station"] = "Test"
            changed = content.replace(b";8760;-4,15;", b";8760;-4,14;")
            station.write_bytes(changed)
            with self.assertRaisesRegex(ValueError, "station digest"):
                check()
            data["sha256"] = sha256(changed).hexdigest()
            with self.assertRaisesRegex(ValueError, "station hours"):
                check()
            self.assertEqual(station.read_bytes(), changed)
            self.assertEqual(template.read_bytes(), blank)


class SourceCells(TestCase):
    def test_return_must_account_for_every_hour_even_if_all_metrics_match(self):
        body = "".join(
            f'<row r="{n}"><c r="E{n}"><v>-3.5</v></c><c r="F{n}"><v>0.0021</v></c></row>'
            for n in range(34, 8794))
        original = project(weather=body)
        altered = body.replace('r="F8793"><v>0.0021', 'r="F8793"><v>0.0022')

        def verify(hourly, observation):
            docs = [report(), report()]
            if observation is not None:
                docs[1]["roundtrip"]["weather"] = observation
            files = [original, export(), original, project(weather=hourly)]
            pins = [sha256(f).hexdigest() for f in [*files[:3], *files[:2], files[3]]]
            check_sources(list(map(ReadOnly, files)), docs, pins)

        correct = {"hours": 8760, "changed": 1, "first_hour": 8760, "profile": None}
        verify(altered, correct)
        for bad in (None, dict(correct, changed=0, first_hour=None), dict(correct, first_hour=1)):
            with self.assertRaisesRegex(ValueError, "B .*hours"):
                verify(altered, bad)
        for bad in (body.replace('r="E35"', 'r="E34"'), body.replace('r="E35"><v>', 'r="E35"><f>0</f><v>')):
            with self.assertRaisesRegex(ValueError, "B .*hours"):
                verify(bad, None)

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
