"""Collect notices for the public binary from checked Cargo archives, offline."""

from hashlib import sha256
from pathlib import Path, PurePosixPath
import json
import re
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
FALLBACK = Path(__file__).resolve().parent / "third-party"
NOTICE = re.compile(r"(?:unlicense|licen[sc]e|copying|copyright|notice|ofl|ufl|apache)(?:[-_ .\d].*)?", re.I)
EGUI = {"epaint_default_fonts", "epaint", "emath", "ecolor", "eframe", "egui", "egui-winit", "egui_glow", "egui-wgpu"}
# A few crates omit the workspace license. Only use the reviewed upstream
# versions. A new version needs its own review, even for the same SPDX name.
EXTERNAL = {
    ("alloc-stdlib", "0.2.4"): "alloc-stdlib",
    ("clipboard-win", "5.5.0"): "clipboard-win",
    ("gl_generator", "0.14.0"): "gl-rs",
    ("gpu-alloc", "0.6.2"): "gpu-alloc",
    ("gpu-alloc-types", "0.3.1"): "gpu-alloc",
    ("gpu-descriptor", "0.3.2"): "gpu-descriptor",
    ("gpu-descriptor-types", "0.2.0"): "gpu-descriptor",
    ("hexf-parse", "0.2.1"): "hexf-parse",
    ("naga", "24.0.0"): "naga",
    ("khronos_api", "3.1.0"): "gl-rs",
    ("i_key_sort", "0.12.0"): "i_key_sort",
    ("i_overlay", "9.3.0"): "i_overlay",
    ("profiling", "1.0.18"): "profiling",
    **{(name, "0.31.1"): "egui" for name in EGUI},
}


def dependencies(manifest, target):
    """Include compiled code and build dependencies, including proc macros."""
    lock = tomllib.loads(manifest.with_name("Cargo.lock").read_text(encoding="utf-8"))
    hashes = {(p["name"], p["version"]): p["checksum"] for p in lock["package"] if "checksum" in p}
    command = [
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--manifest-path", str(manifest), "--filter-platform", target,
    ]
    metadata = json.loads(subprocess.check_output(command))
    packages = {p["id"]: p for p in metadata["packages"]}
    graph = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    queue = [metadata["resolve"]["root"]]
    seen = set()
    while queue:
        key = queue.pop()
        if key in seen:
            continue
        seen.add(key)
        for edge in graph[key]["deps"]:
            if any(k["kind"] in (None, "build") for k in edge["dep_kinds"]):
                queue.append(edge["pkg"])
        pkg = packages[key]
        if pkg["source"] is None:
            continue
        if pkg["source"] != "registry+https://github.com/rust-lang/crates.io-index" or not pkg["license"]:
            raise ValueError(f"Unreviewed source or license for {pkg['name']}")
        ident = (pkg["name"], pkg["version"])
        yield ident, (pkg, hashes[ident])


def notices(package, expected_hash):
    """Read the published tarball, never arbitrary files from the developer's checkout."""
    key = (package["name"], package["version"])
    stem = "-".join(key)
    folder = Path(package["manifest_path"]).parent
    if folder.name != stem or folder.parents[1].name != "src":
        raise ValueError(f"Expected Cargo registry source for {stem}")
    archive = folder.parents[2] / "cache" / folder.parent.name / (stem + ".crate")
    texts = {}
    with archive.open("rb") as source:
        if sha256(source.read()).hexdigest() != expected_hash:
            raise ValueError(f"Cargo.lock checksum mismatch for {stem}")
        source.seek(0)
        with tarfile.open(fileobj=source, mode="r:gz") as crate:
            for entry in crate:
                if not entry.isfile():
                    continue
                part = PurePosixPath(entry.name).relative_to(stem)
                license_file = len(part.parts) == 1 and NOTICE.fullmatch(part.name)
                font = key[0] == "epaint_default_fonts" and part.parent.as_posix() == "fonts"
                if license_file or (font and part.suffix.lower() == ".txt"):
                    if entry.size > 512_000 or str(part) in texts:
                        raise ValueError(f"Unexpected license in {stem}")
                    texts[str(part)] = crate.extractfile(entry).read().decode("utf-8")
    if key in EXTERNAL:
        name = EXTERNAL[key] + ".txt"
        texts["upstream/" + name] = (FALLBACK / name).read_text(encoding="utf-8")
    if key in {("codespan-reporting", "0.11.1"), ("spirv", "0.3.0+sdk-1.3.268.0")}:
        # Both upstream repositories use the same unmodified Apache 2.0
        # text as Bibliothek. Keep a single reviewed copy in the tree.
        apache = (ROOT.parent / "Bibliothek/LICENSE").read_bytes().replace(b"\r\n", b"\n")
        if sha256(apache).hexdigest() != "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4":
            raise ValueError(f"Unexpected Apache 2.0 text for {stem}")
        texts["upstream/LICENSE"] = apache.decode("utf-8")
    if key[0] == "epaint_default_fonts":
        texts["fonts/credits"] = (
            "Noto Emoji Regular – Copyright 2013 Google Inc. All Rights Reserved. SIL OFL 1.1.\n"
            "Ubuntu Light – Copyright 2011 Canonical Ltd. Ubuntu Font Licence 1.0."
        )
    if not texts:
        raise ValueError(f"Missing notices for {stem}")
    return texts


def license_files(windows):
    target = "x86_64-pc-windows-gnu" if windows else "x86_64-unknown-linux-musl"
    app = ROOT if windows else ROOT / "Linux/Portable"
    packages = dict(dependencies(app / "Cargo.toml", target))
    for key, value in dependencies(ROOT / "Solver64/Cargo.toml", target):
        if key in packages and packages[key][1] != value[1]:
            raise ValueError(f"Conflicting Cargo.lock entries for {key}")
        packages[key] = value

    header = [
        "KIONOV.buildingphysics / " + target,
        "Third-party notices for the application, the embedded solver and their build dependencies.",
        "License identifiers follow Cargo metadata. Identical texts appear once in the appendix.",
        "",
    ]
    documents = {}
    for key, (pkg, checksum) in sorted(packages.items()):
        # This version packages MinGW import libraries separately from the winapi parent crate.
        origin = ("winapi", "0.3.9") if key == ("winapi-x86_64-pc-windows-gnu", "0.4.0") else key
        texts = notices(*packages[origin])
        header.extend((
            f"{key[0]} {key[1]} | {pkg['license']}",
            f"https://crates.io/crates/{key[0]}/{key[1]}",
            "SHA-256 " + checksum,
        ))
        for name, text in sorted(texts.items()):
            doc = documents.setdefault(text, len(documents) + 1)
            header.append(f"  [{doc}] {name}")
        header.append("")
    for text, number in documents.items():
        header.extend((f"---------- [{number}] ----------", text, ""))
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    std = sysroot / "share/doc/rust/COPYRIGHT-library.html"
    if not std.is_file():
        raise FileNotFoundError("Install the rust-docs component for the build toolchain.")
    return {
        "Licenses/Cargo.txt": "\n".join(header).encode("utf-8"),
        "Licenses/Rust.html": std.read_bytes(),
    }
