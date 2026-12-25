"""Regression tests for the disposable Grat desktop test, without a display."""

import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "Linux"))
from grat_frames import compare_desktops, desktop_pixels


class GratFrames(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.de = self.root / "Grat.png"
        self.it = self.root / "Italiano.png"

    @staticmethod
    def desktop(offset=0):
        picture = Image.new("RGB", (1024, 640), (247, 248, 250))
        canvas = ImageDraw.Draw(picture)
        canvas.rectangle((8, 84, 150, 626), (16, 27, 44))
        canvas.rectangle((180, 90, 960, 600), "white")
        for y in range(108, 590, 23):
            canvas.rectangle((200, y, 510 + offset, y + 4), (17, 32, 51))
            canvas.line((200, y + 8, 940, y + 8), (215, 223, 232))
        return picture

    def test_compression_is_not_a_measure_of_readiness(self):
        self.desktop().save(self.de, compress_level=9)
        self.desktop(12).save(self.it, compress_level=0)
        self.assertLess(self.de.stat().st_size, 120000)
        compare_desktops(self.de, self.it)

    def test_solid_or_incomplete_views_are_rejected_even_in_large_files(self):
        for color in ("white", (16, 27, 44), (247, 248, 250)):
            Image.new("RGB", (1280, 720), color).save(self.de, compress_level=0)
            self.assertGreater(self.de.stat().st_size, 120000)
            with self.assertRaises(ValueError):
                desktop_pixels(self.de)
        picture = self.desktop()
        ImageDraw.Draw(picture).rectangle((182, 91, 961, 626), "white")
        picture.save(self.de)
        with self.assertRaises(ValueError):
            desktop_pixels(self.de)

    def test_distinct_bytes_alone_do_not_prove_a_locale_change(self):
        self.desktop().save(self.de, compress_level=0)
        self.desktop().save(self.it, compress_level=9)
        self.assertNotEqual(self.de.read_bytes(), self.it.read_bytes())
        with self.assertRaises(ValueError):
            compare_desktops(self.de, self.it)

    def test_system_bar_or_pointer_alone_does_not_count(self):
        picture = self.desktop()
        picture.save(self.de)
        draw = ImageDraw.Draw(picture)
        draw.rectangle((0, 0, 1024, 20), "black")
        draw.point((590, 317), (16, 27, 44))
        picture.save(self.it)
        with self.assertRaises(ValueError):
            compare_desktops(self.de, self.it)

    def test_truncated_png_and_wrong_frame_size(self):
        self.desktop().save(self.de)
        self.de.write_bytes(self.de.read_bytes()[:100])
        with self.assertRaises(ValueError):
            desktop_pixels(self.de)
        self.desktop().save(self.de)
        self.desktop().crop((0, 0, 950, 620)).save(self.it)
        with self.assertRaises(ValueError):
            compare_desktops(self.de, self.it)


if __name__ == "__main__":
    unittest.main()
