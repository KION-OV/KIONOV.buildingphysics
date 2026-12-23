"""Regression cases for independently generated static dossiers."""
from pathlib import Path
import tempfile
import json
import hashlib
import unittest

from check_klimahaus_platforms import compare, difference


class Results(unittest.TestCase):
    def test_numeric_tolerance_applies_only_to_real_values(self):
        same = {"annual": [22950.932031164528, None, False], "errors": 41}
        other = {"annual": [22950.93203116452, None, False], "errors": 41}
        self.assertIsNone(difference(same, other))
        for value in (22950.94, None, float("inf"), float("nan")):
            other["annual"][0] = value
            self.assertIn("annual[0]", difference(same, other))
        self.assertEqual(
            difference({"fine": {"iterations": 298}}, {"fine": {"iterations": 299}}),
            ".fine.iterations",
        )
        self.assertIn("errors", difference({"errors": 1}, {"errors": True}))
        self.assertIsNotNone(difference({"in": []}, {"out": []}))
        self.assertIsNotNone(difference(["A", "B"], ["B", "A"]))

    def test_pdf_metadata_is_ignored_but_text_format_and_ink_are_checked(self):
        try:
            import fitz
        except ModuleNotFoundError:
            self.skipTest("PDF comparison requires PyMuPDF")
        from check_klimahaus_platforms import compare_pdf

        def document(title, *, height=300, text="KH-02", x=10, sheets=1):
            with fitz.open() as doc:
                for _ in range(sheets):
                    page = doc.new_page(width=400, height=height)
                    page.insert_text((25, 30), text)
                    page.draw_line((x, 43), (150, 43))
                doc.set_metadata({"title": title})
                return doc.tobytes()

        a = document("First")
        b = document("Second")
        self.assertNotEqual(a, b)
        self.assertEqual(compare_pdf("Plan.pdf", a, b), 1)
        for change in ({"x": 20}, {"height": 301}, {"text": "KH-03"}, {"sheets": 2}):
            with self.subTest(change=change):
                with self.assertRaisesRegex(AssertionError, "Plan.pdf"):
                    compare_pdf("Plan.pdf", a, document("Second", **change))

    def test_changed_drawing_or_result_fails_even_with_updated_manifest(self):
        with tempfile.TemporaryDirectory() as work:
            folders = [Path(work) / s for s in ("win", "linux")]
            data = {
                "Pruefstand.json": b'{"schema":"kionov.klimahaus.dossier/1","approved":false,'
                                   b'"variants":[{"folder":"V01","name":"A","comparison":null}]}',
                "Berechnung/V01/Statik.json": b'{"values":{"heat":172.7},"months":[]}',
                "Berechnung/V01/Methodenvergleich.csv": b'A;Heat;8760;172,7',
                "Plaene/V01/Einreichplan/KH-00-01.dxf": b"0\nEOF\n",
            }

            def write(folder, files):
                hashes = {}
                for name, contents in files.items():
                    path = folder / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(contents)
                    hashes[name] = hashlib.sha256(contents).hexdigest()
                (folder / "Pruefsummen.json").write_text(json.dumps(hashes), encoding="utf-8")

            for folder in folders:
                write(folder, data)
            compare(*folders)
            for name, value in list(data.items())[1:]:
                changed = value.replace(b"172.7", b"173.7") if name.endswith(".json") else value + b"0"
                write(folders[1], {**data, name: changed})
                with self.assertRaises(AssertionError):
                    compare(*folders)
            write(folders[1], data)
            for invalid in (b'{"v":NaN}', b'{"v":1e9999}', b'{"v":1,"v":2}'):
                with self.subTest(invalid=invalid):
                    for folder in folders:
                        write(folder, {**data, "Berechnung/V01/Statik.json": invalid})
                    with self.assertRaises((ValueError, AssertionError)):
                        compare(*folders)
            for folder in folders:
                write(folder, data)
            (folders[1] / "Pruefstand.json").write_bytes(b"{}")
            with self.assertRaises(AssertionError):
                compare(*folders)


if __name__ == "__main__":
    unittest.main()
