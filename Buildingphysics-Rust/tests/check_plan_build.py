"""Check both optional helpers with separate PLAN and BUILDINGPHYSICS checkouts."""
import importlib.util
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import tomllib
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parents[1] / "Linux/PlanReader"
SPEC = importlib.util.spec_from_file_location("build_writer", HERE / "build_writer.py")
builder = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(builder)


class HelperBuild(unittest.TestCase):
    def test_public_layout(self):
        with patch.dict(os.environ, {"KIONOV_PLAN_ROOT": ""}):
            self.assertEqual(builder.plan_source(), HERE.parents[3] / "KIONOV-plan" / "Plan-Rust")

    def test_prepare_cache_for_nonstandard_checkout(self):
        with TemporaryDirectory() as temp:
            root = Path(temp).resolve() / "Checkouts" / "KIONOV.plan"
            src = root / "Plan-Rust/src"
            src.mkdir(parents=True)
            (src / "main.rs").write_text("fn main() {}", "utf-8")
            cache = root.parent / "cache"

            def check(cmd, *, check):
                self.assertTrue(check)
                self.assertEqual(cmd[:3], ["cargo", "fetch", "--locked"])
                self.assertIn("x86_64-unknown-linux-musl", cmd)
                manifest = Path(cmd[cmd.index("--manifest-path") + 1])
                doc = tomllib.loads(manifest.read_text("utf-8"))
                self.assertEqual(Path(doc["bin"][0]["path"]), src / "main.rs")
                self.assertTrue(manifest.is_relative_to(cache))
                self.assertFalse((manifest.parent / "src").exists())

            with patch.dict(os.environ, {"KIONOV_PLAN_ROOT": str(root)}), \
                    patch.object(builder.subprocess, "run", side_effect=check) as cargo:
                builder.build(cache, 1, linux=True, fetch_only=True)
                cargo.assert_called_once()
            self.assertEqual(list(cache.iterdir()), [])

    def test_geometry_driver_never_replaces_the_installed_writer_or_reader(self):
        with TemporaryDirectory() as temp:
            folder = Path(temp).resolve()
            plan = folder / "KIONOV-plan" / "Plan-Rust"
            (plan / "src").mkdir(parents=True)
            helper = folder / "test"
            helper.mkdir()
            main = plan / "src/main.rs"
            raw = b'mod detail;\nmod modellkern;\nfn main() { panic!("PLAN"); }\n'
            main.write_bytes(raw)
            probe = 'fn main() { println!("PROBE"); }'
            with self.assertRaises(ValueError):
                builder.prepare_sources(helper, plan, probe=probe, reader=True)
            builder.prepare_sources(helper, plan, probe=probe)
            binary, = tomllib.loads((helper / "Cargo.toml").read_text("utf-8"))["bin"]
            self.assertEqual(binary["name"], "kh-plan-io")
            copy = (helper / binary["path"]).read_text("utf-8")
            self.assertIn(probe, copy)
            self.assertNotIn("mod series", copy)
            self.assertEqual(main.read_bytes(), raw)

    def test_relative_checkout_is_rejected(self):
        with patch.dict(os.environ, {"KIONOV_PLAN_ROOT": "../other"}):
            with self.assertRaises(ValueError):
                builder.plan_source()

    def test_explicit_checkout(self):
        with TemporaryDirectory() as temp:
            root = Path(temp).resolve() / "Working copies" / "KIONOV.plan"
            plan = root / "Plan-Rust"
            src = plan / "src"
            src.mkdir(parents=True)
            main = src / "main.rs"
            original = ('#[path="../../Bibliothek/bibliothek.rs"]\nmod bibliothek;\n'
                        'mod modellkern;\nmod detail;\nfn main() { panic!("PLAN"); }\n')
            main.write_text(original, "utf-8")
            for reader in (True, False):
                with self.subTest(reader=reader), patch.dict(os.environ, {"KIONOV_PLAN_ROOT": str(root)}):
                    folder = root.parent / ("reader" if reader else "writer")
                    folder.mkdir()
                    builder.prepare(folder, reader=reader)
                    manifest = tomllib.loads((folder / "Cargo.toml").read_text("utf-8"))
                    binary, = manifest["bin"]
                    self.assertEqual(binary["name"], "kionov-plan" if reader else "kionov-planwriter")
                    for lib, directory in (("ansicht3d", "module/ansicht3d"), ("aufmasskern", "Aufmasskern"),
                                           ("bildkern", "Bildkern"), ("geometriekern", "Geometriekern")):
                        self.assertEqual(Path(manifest["dependencies"][lib]["path"]), plan / directory)
                    self.assertEqual((folder / "Cargo.lock").read_bytes(), (HERE / "Cargo.lock").read_bytes())
                    if reader:
                        self.assertEqual(Path(binary["path"]), main)
                        self.assertFalse((folder / "src").exists())
                    else:
                        generated = (folder / binary["path"]).read_text("utf-8")
                        self.assertIn((root / "Bibliothek/bibliothek.rs").as_posix(), generated)
                        self.assertIn("mod series", generated)
                        self.assertNotIn('panic!("PLAN")', generated)
                    self.assertEqual(main.read_text("utf-8"), original)


if __name__ == "__main__":
    unittest.main()
