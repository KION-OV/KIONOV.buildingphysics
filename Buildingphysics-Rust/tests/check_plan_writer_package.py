"""The optional CAD writer must be complete, pinned and on the correct platform."""
from contextlib import contextmanager
import importlib.util
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

spec = importlib.util.spec_from_file_location("pakete", Path(__file__).resolve().parents[1] / "Pakete.py")
pakete = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pakete)


@contextmanager
def folder():
    before = pakete.ROOT
    try:
        with TemporaryDirectory(prefix="kh-test-paket-") as work:
            pakete.ROOT = Path(work).resolve()
            (pakete.ROOT / "Linux").mkdir()
            yield pakete.ROOT
    finally:
        pakete.ROOT = before


class WriterPackage(unittest.TestCase):
    def test_writer_pair(self):
        # Only header bytes are needed. Nothing from this test is executed.
        windows_header = b"MZ" + bytes(58) + (64).to_bytes(4, "little") + b"PE\0\0\x64\x86"
        linux_header = b"\x7fELF\x02\x01" + bytes(12) + b"\x3e\x00"
        for win in (True, False):
            with self.subTest(windows=win), folder() as root:
                files = {}
                base = root if win else root / "Linux"
                tool = base / ("KIONOV-PlanWriter.exe" if win else "KIONOV-PlanWriter")
                check = base / (tool.name + ".sha256")
                good, wrong = (windows_header, linux_header) if win else (linux_header, windows_header)

                def pin(data, name=tool.name):
                    check.write_text(f"{pakete.sha(data)}  {name}\n", encoding="ascii")

                pakete.include_writer(files, win)
                self.assertEqual(files, {})
                tool.write_bytes(good)
                with self.assertRaises(ValueError):
                    pakete.include_writer(files, win)
                pin(wrong)
                with self.assertRaises(ValueError):
                    pakete.include_writer(files, win)
                tool.write_bytes(wrong)
                with self.assertRaises(ValueError):
                    pakete.include_writer(files, win)
                tool.write_bytes(good)
                pin(good, "Other")
                with self.assertRaises(ValueError):
                    pakete.include_writer(files, win)
                tool.unlink()
                with self.assertRaises(ValueError):
                    pakete.include_writer(files, win)
                self.assertEqual(files, {})
                tool.write_bytes(good)
                pin(good)
                pakete.include_writer(files, win)
                self.assertEqual(files, {tool.name: good, check.name: check.read_bytes()})


if __name__ == "__main__":
    unittest.main()
