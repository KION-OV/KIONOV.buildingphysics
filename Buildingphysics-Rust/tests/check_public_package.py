"""Check public distribution rules and optionally verify the packed archives."""

import argparse
import json
import posixpath
from urllib.parse import unquote, urlsplit
from hashlib import sha256
from pathlib import Path, PurePosixPath
import re
import struct
import sys
import tarfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import Pakete
from release.bundle import check_payload, document, fix_links, project_licenses
from release.licenses import EXTERNAL, FALLBACK
from release.source import check_source_file, STUDY_HASHES

APP = "KIONOV-buildingphysics"


def check_linux_linkage(data):
    """The portable musl target is a static PIE. PT_DYNAMIC alone is valid for such files."""
    if len(data) < 64 or data[:6] != b"\x7fELF\x02\x01":
        raise ValueError("Expected a 64-bit little-endian ELF application")
    offset = struct.unpack_from("<Q", data, 32)[0]
    stride, count = struct.unpack_from("<HH", data, 54)
    if not count or stride != 56 or offset + count * stride > len(data):
        raise ValueError("Invalid program header table")
    executable = False
    for i in range(count):
        kind, flags, start, _, _, size, _, _ = struct.unpack_from("<IIQQQQQQ", data, offset + i * stride)
        if start + size > len(data):
            raise ValueError("Invalid segment size")
        if kind == 1 and flags & 1 and size:
            executable = True
        if kind == 3:
            raise ValueError("Portable build depends on an ELF interpreter")
        if kind == 2:
            if size % 16:
                raise ValueError("Incomplete ELF dynamic section")
            entries = struct.iter_unpack("<QQ", memoryview(data)[start:start+size])
            if any(key == 1 for key, _ in entries):
                raise ValueError("Portable build depends on a shared library")
    if not executable:
        raise ValueError("Executable segment missing")


def sample_files(windows):
    if windows:
        program = b"MZ" + bytes(58) + (64).to_bytes(4, "little") + b"PE\0\0\x64\x86"
        return {APP + ".exe": program}
    return {APP: b"\x7fELF\x02\x01" + bytes(12) + b"\x3e\x00"}


class PublicRelease(unittest.TestCase):
    def test_linux_build_has_no_interpreter_or_required_shared_libraries(self):
        data = bytearray(64 + 2 * 56 + 16)
        data[:6] = b"\x7fELF\x02\x01"
        struct.pack_into("<Q", data, 32, 64)
        struct.pack_into("<HH", data, 54, 56, 2)
        struct.pack_into("<IIQQQQQQ", data, 64, 1, 5, 0, 0, 0, 64, 64, 0)
        struct.pack_into("<IIQQQQQQ", data, 120, 2, 4, 176, 0, 0, 16, 16, 0)
        check_linux_linkage(data)
        struct.pack_into("<Q", data, 176, 1)
        with self.assertRaisesRegex(ValueError, "shared library"):
            check_linux_linkage(data)
        struct.pack_into("<I", data, 120, 3)
        with self.assertRaisesRegex(ValueError, "interpreter"):
            check_linux_linkage(data)

    def test_source_has_only_reviewed_studies_and_no_working_files(self):
        for name in STUDY_HASHES:
            data = (ROOT.parent / name).read_bytes()
            check_source_file(name, data)
            with self.assertRaises(ValueError):
                check_source_file(name, data + b"\n")
        for name in ("tmp/plan.kplan", "input.XLSX", ".env.local", "src/a.db", "src/plan.sqlite3",
                     "Study.kionovbp", "TARGET/log", "project.XLSM", "x.exe", "../outside", "C:/file"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                check_source_file(name, b"")
        for data in (b"MZ", b"PK\x03\x04", b"SQLite format 3\0", b"\x7fELF",
                     b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"):
            with self.assertRaises(ValueError):
                check_source_file("fixtures/fake.dat", data + b"...")
        check_source_file(".github/ISSUE_TEMPLATE/config.yml", b"")

    def test_license_boundaries(self):
        texts = project_licenses(Pakete.VERSION)
        self.assertIn(b"GNU AFFERO GENERAL PUBLIC LICENSE", texts["LICENSE"])
        self.assertIn(b"Apache License", texts["Bibliothek/LICENSE"])
        with self.assertRaisesRegex(ValueError, "version"):
            project_licenses("0.0.0-test")
        for path in ("LICENSE", "Bibliothek/LICENSE", "Buildingphysics-Rust/Rechenblatt/Cargo.toml",
                     "Buildingphysics-Rust/Solver64/Cargo.toml",
                     "Buildingphysics-Rust/module/ansicht3d/Cargo.toml",
                     "Buildingphysics-Rust/module/ansicht3d/LICENSE"):
            def altered(name):
                if name != path:
                    return document(name)
                if name.endswith("LICENSE"):
                    return document(name)[:-64]
                return document(name).replace(b"AGPL-3.0-only", b"Apache-2.0")

            with self.subTest(path=path), patch("release.bundle.document", altered), self.assertRaises(ValueError):
                project_licenses(Pakete.VERSION)

    def test_graphics_licenses(self):
        reviewed = {
            "gpu-alloc": "0a83fda2fe59e3b4956dcd258dffdb9dabcecb089ddb56472e6f27252d97d330",
            "gpu-descriptor": "c8ebc2c983ee66adb936c41f0ae1cfb3561518b278c6261e596c9a37e321e589",
            "hexf-parse": "eaeccf60174a17001d6e9c5605c85d4614088f367dc9ec4da8ea902556217df8",
            "naga": "c7fea58d1cfe49634cd92e54fc10a9d871f4b275321a4cd8c09e449122caaeb4",
            "egui": "95ca92f5f8ea5231f1580b3a2a799e8260af3114b900e1def5355a7f44bcf60c",
        }
        for crate, version, name in (
                ("egui-wgpu", "0.31.1", "egui"),
                ("gpu-alloc", "0.6.2", "gpu-alloc"),
                ("gpu-alloc-types", "0.3.1", "gpu-alloc"),
                ("gpu-descriptor", "0.3.2", "gpu-descriptor"),
                ("gpu-descriptor-types", "0.2.0", "gpu-descriptor"),
                ("hexf-parse", "0.2.1", "hexf-parse"),
                ("naga", "24.0.0", "naga")):
            with self.subTest(crate=crate):
                self.assertEqual(EXTERNAL[crate, version], name)
                data = (FALLBACK / (name + ".txt")).read_bytes().replace(b"\r\n", b"\n")
                self.assertEqual(sha256(data).hexdigest(), reviewed[name])

    def test_platform_and_hash(self):
        for windows in (True, False):
            files = sample_files(windows)
            check_payload(files, windows)
            name = APP + (".exe" if windows else "")
            self.assertEqual(
                files[name + ".sha256"],
                (sha256(files[name]).hexdigest() + "  " + name + "\n").encode(),
            )
            files[name] += b"modified"
            with self.assertRaises(ValueError):
                check_payload(files, windows)
            with self.assertRaises(ValueError):
                check_payload({name: next(iter(sample_files(not windows).values()))}, windows)

    def test_only_public_assets(self):
        for name in (
            "KIONOV-PlanReader.exe", "KIONOV-PlanWriter", "project.XLSM", "example.xlsx",
            "model.kplan", "hidden.sqlite", "../parent", "/root", "drive:C", "a\\b", ".env",
            "exec.dll", "folder/.token", "abc.exe", "project.kionovbp",
        ):
            with self.subTest(name=name), self.assertRaises((ValueError, KeyError)):
                check_payload({**sample_files(True), name: b"{}"}, True)
        with self.assertRaises(ValueError):
            check_payload({**sample_files(True), "x": b"1", "X": b"2"}, True)
        with self.assertRaises(ValueError):
            check_payload({**sample_files(True), "fake.png": b"MZ"}, True)
        for payload in (b"PK\x03\x04office", b"SQLite format 3\0"):
            with self.assertRaises(ValueError):
                check_payload({**sample_files(True), "fake.dat": payload}, True)
        for path in (b"C:\\Users\\Example", b"/home/example/.cargo/src",
                     "D:\\Users\\Example".encode("utf-16le")):
            files = sample_files(False)
            files[APP] += path
            with self.assertRaises(ValueError):
                check_payload(files, False)

    def test_only_original_synthetic_studies(self):
        name = "Beispiel/Bauteile.kionovbp"
        sample = json.loads((ROOT / name).read_bytes())
        check_payload({**sample_files(False), name: (ROOT / name).read_bytes()}, False)
        for field, value in (("sample", False), ("uid", "fictional-extra-case"),
                             ("title", "Locally edited copy of the demo")):
            edited = json.loads(json.dumps(sample))
            edited["data"]["project"][field] = value
            with self.assertRaises(ValueError):
                check_payload({**sample_files(False), name: json.dumps(edited).encode()}, False)
        sample["data"]["link"] = {"local": True}
        with self.assertRaises(ValueError):
            check_payload({**sample_files(False), name: json.dumps(sample).encode()}, False)

    def test_links_in_the_offline_manual(self):
        files = {
            "Hygro3D.md": b"[Legal](../THIRD_PARTY_NOTICES.md) [Code](src/store.rs#example)",
            "THIRD_PARTY_NOTICES.md": b"[Local](Buildingphysics-Rust/Hygro3D.md)",
        }
        fix_links(files, "v1.0")
        self.assertIn(b"](THIRD_PARTY_NOTICES.md)", files["Hygro3D.md"])
        self.assertIn(b"/blob/v1.0/Buildingphysics-Rust/src/store.rs#example", files["Hygro3D.md"])
        self.assertIn(b"](Hygro3D.md)", files["THIRD_PARTY_NOTICES.md"])
        for bad in (b"file:///private", b"../../private", b"//outside", b"absent.test"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                fix_links({"Hygro3D.md": b"[bad](" + bad + b")"}, "v1.0")

    def test_public_mode_never_uses_local_plan_executables(self):
        original = Pakete.read
        for windows in (True, False):
            def load(name):
                if "planreader" in name.lower() or "planwriter" in name.lower():
                    self.fail("attempted to read a private program")
                if name in (APP + ".exe", "Linux/" + APP):
                    return next(iter(sample_files(windows).values()))
                if name == "Linux/" + APP + ".sha256":
                    return (sha256(sample_files(False)[APP]).hexdigest() + "  " + APP + "\n").encode()
                return original(name)

            with patch.object(Pakete, "read", load), \
                    patch.object(Pakete, "include_writer", side_effect=AssertionError), \
                    patch("release.bundle.license_files", return_value={}):
                contents = Pakete.files_for(windows, public=True)
            self.assertEqual(contents["LICENSE"], document("LICENSE"))
            self.assertEqual(contents["Bibliothek/LICENSE"], document("Bibliothek/LICENSE"))
            self.assertIn("SOURCE.txt", contents)
            self.assertIn("Beispiel/Bauteile.kionovbp", contents)
            self.assertNotIn("Plan-und-Bauphysik.cmd", contents)
            self.assertNotIn("Beispiel/Plan/Bauteile.kplan", contents)
            self.assertNotIn(b"output", contents["KlimaHaus.cmd" if windows else "KlimaHaus.sh"])


def verify(path):
    if not __debug__:
        raise RuntimeError("Run checks without -O")
    windows = path.name.endswith(".zip")
    files = {}

    def add(name, data):
        prefix = Pakete.SUB + "/"
        assert name.startswith(prefix)
        rel = name.removeprefix(prefix)
        assert rel and rel not in files
        files[rel] = data

    if windows:
        with ZipFile(path) as archive:
            for info in archive.infolist():
                assert not info.is_dir() and info.create_system == 0
                add(info.filename, archive.read(info))
    else:
        with tarfile.open(path, "r:gz") as archive:
            for entry in archive:
                assert entry.isfile()
                name = PurePosixPath(entry.name)
                executable = name.name == APP or name.suffix == ".sh"
                assert entry.mode == (0o755 if executable else 0o644)
                add(entry.name, archive.extractfile(entry).read())
    checks = files.pop("Pruefsummen.sha256")
    assert checks == Pakete.checksum_list(files)
    program = APP + (".exe" if windows else "")
    assert program + ".sha256" in files
    assert Pakete.VERSION.encode("ascii") in files[program], "application version"
    assert Pakete.VERSION.encode("ascii") in files["SOURCE.txt"], "source version"
    assert f"/releases/download/v{Pakete.VERSION}/{Pakete.APP}-Source.tar.gz".encode() in files["SOURCE.txt"]
    check_payload(files, windows)
    if not windows:
        check_linux_linkage(files[program])
    for name in ("LICENSE", "Licenses/Rust.html", "Licenses/Cargo.txt", "THIRD_PARTY_NOTICES.md",
                 "SOURCE.txt", "README.md", "Leggimi.md", "SECURITY.md", "Beispiel/Bauteile.kionovbp"):
        assert files[name], name
    assert files["LICENSE"] == (ROOT.parent / "LICENSE").read_bytes()
    assert f"/tree/v{Pakete.VERSION}".encode() in files["SOURCE.txt"]
    assert b"epaint_default_fonts" in files["Licenses/Cargo.txt"]
    for doc in (name for name in files if name.endswith(".md")):
        for target in re.findall(r"\]\(([^)]+)\)", files[doc].decode("utf-8")):
            url = urlsplit(target)
            if url.scheme or url.netloc:
                assert url.scheme == "https" and url.hostname and not url.username and not url.password, target
            elif url.path:
                rel = posixpath.normpath(posixpath.join(posixpath.dirname(doc), unquote(url.path)))
                assert rel in files, (doc, target)
    assert sum(n.endswith(".kionovbp") for n in files) == 3
    assert all(b"\r" not in v for n, v in files.items() if n.endswith(".sh"))
    print(path.name, len(files) + 1, sha256(path.read_bytes()).hexdigest(), "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", nargs="*", type=Path)
    args = parser.parse_args()
    test = unittest.main(argv=[sys.argv[0]], exit=False)
    if not test.result.wasSuccessful():
        sys.exit(1)
    for item in args.archive:
        verify(item)
