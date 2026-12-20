import io
import json
import runpy
import tempfile
import unittest
import zipfile
from pathlib import Path

reader = runpy.run_path(str(Path(__file__).resolve().parents[1] / "KlimaHaus-Jahr.py"))


class AnnualImport(unittest.TestCase):
    def test_variant_and_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / "Launcher-A"
            folder.mkdir()
            plan = dict(Variante="A", Projekt="uid", SHA256="abcd", LauncherId="missing")
            for key, message in [("Variante", "Projektstand"), ("Projekt", "Projektstand"),
                                 ("SHA256", "Projektstand"), ("LauncherId", "Launcher-ID")]:
                with self.subTest(key=key):
                    (folder / "Uebertragen.json").write_text(json.dumps({**plan, key: "B"}))
                    with self.assertRaisesRegex(ValueError, message):
                        reader["extract"](root, root, "A", "abcd", "uid")

    def test_cached_formula(self):
        for cached in ['t="e"><f>1/0</f><v>#DIV/0!</v>', '><f>2+2</f>',
                       '><f>2+2</f><v>4</v>']:
            with self.subTest(cached=cached):
                buf = io.BytesIO()
                with zipfile.ZipFile(buf, "w") as z:
                    z.writestr("xl/workbook.xml", '<book xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="x" r:id="1"/></sheets></book>')
                    z.writestr("xl/_rels/workbook.xml.rels", '<rels><rel Id="1" Target="sheet.xml"/></rels>')
                    z.writestr("xl/sharedStrings.xml", "<strings/>")
                    z.writestr("xl/sheet.xml", f'<row xmlns="urn:test"><c r="J37" {cached}</c></row>')
                key = "x", "J37"
                if "<v>4" in cached:
                    self.assertEqual(reader["read_cells"](buf.getvalue(), {key})[key], (4., True))
                else:
                    with self.assertRaises(ValueError):
                        reader["read_cells"](buf.getvalue(), {key})


if __name__ == "__main__":
    unittest.main()
