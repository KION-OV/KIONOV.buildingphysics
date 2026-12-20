"""Verify two existing public packages, then export HEAD and the combined SHA256SUMS."""

import argparse
import gzip
from hashlib import sha256
import io
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
import tarfile

APP_ROOT = Path(__file__).resolve().parents[1]
ROOT = APP_ROOT.parent
sys.path.insert(0, str(APP_ROOT))
import Pakete
from release.bundle import FORBIDDEN_SUFFIXES, STUDIES

# Only these reviewed raw studies belong in the repository. The two
# detailed junction fixtures are source-only regression examples.
STUDY_HASHES = {"Buildingphysics-Rust/" + k: v[1] for k, v in STUDIES.items()}
STUDY_HASHES.update({
    "Buildingphysics-Rust/Beispiel/Details11/Full.kionovbp":
        "7eb4c3c34ed09735c632c98a72a2a1e07c23bf3eca90c4049f5c312f5773abdc",
    "Buildingphysics-Rust/Beispiel/Details12/Installed.kionovbp":
        "c5712cb3e793003907fd430d98c1ffba468dfb7ed0688def33ae6b17cb13b4e5",
})


def check_source_file(name, blob):
    path = PurePosixPath(name)
    blocked = {".git", "target", "lokal", "testlaeufe", "pakete", "arbeit", "__pycache__"}
    if (path.is_absolute() or ".." in path.parts or path.as_posix() != name
            or not path.name or any(c in name for c in ("\\", ":", "\n", "\r", "\0"))
            or any(p.casefold() in blocked or p.lower().startswith(".env") for p in path.parts)
            or path.suffix.lower() in FORBIDDEN_SUFFIXES | {
                ".exe", ".dll", ".so", ".dylib", ".pfx", ".p12", ".zip", ".gz", ".7z",
            }):
        raise ValueError(f"Disallowed source path {name}")
    if blob.startswith((b"MZ", b"\x7fELF", b"SQLite format 3\0", b"PK\x03\x04",
                        b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1", b"\x1f\x8b")):
        raise ValueError(f"Unexpected binary in source tree {name}")
    if path.suffix.lower() == ".kionovbp" and sha256(blob).hexdigest() != STUDY_HASHES.get(name):
        raise ValueError(f"Unexpected study in source tree {name}")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def clean_commit(expected):
    if not re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", expected):
        raise ValueError("Supply the full commit ID")
    if git("rev-parse", "HEAD").decode().strip() != expected:
        raise ValueError("Wrong HEAD")
    if git("status", "--porcelain=v1", "--untracked-files=normal"):
        raise ValueError("Use a clean checkout of the reviewed commit")


def source(commit):
    """Export the tracked tree, with no Git history or untracked working files."""
    prefix = Pakete.APP + "/"
    paths = set(git("ls-tree", "-r", "--name-only", "-z", commit).decode().split("\0")[:-1])
    required = {"LICENSE", "Bibliothek/LICENSE", "README.md", "THIRD_PARTY_NOTICES.md",
                "Buildingphysics-Rust/Cargo.toml", "Buildingphysics-Rust/release/README.md"}
    if not (required | STUDY_HASHES.keys()) <= paths:
        raise ValueError("Incomplete source tree")
    raw = git("archive", "--format=tar", "--prefix=" + prefix, commit)
    exported = set()
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as archive:
        if archive.pax_headers.get("comment") != commit:
            raise ValueError("Unexpected revision in source archive")
        for entry in archive:
            if entry.isdir():
                continue
            path = PurePosixPath(entry.name)
            if not entry.isfile() or path.is_absolute() or ".." in path.parts:
                raise ValueError(f"Unexpected source entry {entry.name}")
            name = path.relative_to(Pakete.APP).as_posix()
            if name in exported or name not in paths:
                raise ValueError(f"Unexpected source path {name}")
            blob = archive.extractfile(entry).read()
            check_source_file(name, blob)
            if blob != (ROOT / name).read_bytes():
                raise ValueError(f"Unexpected source contents {name}")
            exported.add(name)
    if paths != exported:
        raise ValueError("Incomplete source archive")
    print(commit, len(exported), "source files")
    return gzip.compress(raw, compresslevel=9, mtime=0)


def write_once(path, data):
    if path.is_symlink():
        raise ValueError(f"Unexpected link {path.name}")
    if path.exists():
        if path.read_bytes() != data:
            raise FileExistsError(path)
    else:
        with path.open("xb") as file:
            file.write(data)
    if path.read_bytes() != data:
        raise ValueError(f"Write failed for {path.name}")


def assemble(commit, directory):
    if not __debug__:
        raise RuntimeError("Run checks without -O")
    clean_commit(commit)
    inputs = [directory / (Pakete.APP + suffix) for suffix in (
        "-Windows-x86_64.zip", "-Linux-x86_64.tar.gz",
    )]
    if any(p.is_symlink() or not p.is_file() for p in inputs):
        raise ValueError("Expected both previously tested packages in the output directory")
    # Rebuild in memory and require identical existing archives. Neither is overwritten.
    for windows in (True, False):
        Pakete.package(windows, directory, public=True)
    subprocess.run([sys.executable, "-B", APP_ROOT / "tests/check_public_package.py", *inputs],
                   cwd=APP_ROOT, check=True)
    clean_commit(commit)
    path = directory / (Pakete.APP + "-Source.tar.gz")
    data = source(commit)
    write_once(path, data)
    inputs.append(path)
    checksums = "".join(
        f"{sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in sorted(inputs)
    )
    write_once(directory / "SHA256SUMS", checksums.encode("ascii"))
    print(checksums, end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("commit", help="Full source commit ID, identical to HEAD")
    parser.add_argument("--directory", type=Path, default=APP_ROOT / "Pakete")
    opts = parser.parse_args()
    assemble(opts.commit, opts.directory.resolve(strict=True))
