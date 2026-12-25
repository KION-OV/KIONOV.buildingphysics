"""Compare two local dossiers from the same saved study, version, references and language.

Run the app's --kh-verify-dossier on each platform first. This comparison checks
the manifests again, including PDF integrity in each folder. Use --pdf with
PyMuPDF to compare text, page size and rendered content too. No files are
written or sent. The folders may contain project-specific information.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path, PurePosixPath
import re

if not __debug__:
    raise RuntimeError("Run with Python assertions enabled")


def parse_json(raw):
    """Reject ambiguous objects and non-finite numbers, even in identical files."""
    def unique(pairs):
        obj = dict(pairs)
        if len(pairs) != len(obj):
            raise ValueError("Repeated key in JSON")
        return obj

    def finite(text):
        value = float(text)
        if not math.isfinite(value):
            raise ValueError("Non-finite number in JSON")
        return value

    return json.loads(raw, object_pairs_hook=unique, parse_float=finite, parse_constant=finite)


def difference(a, b, where=""):
    """Return one differing path without printing project values."""
    if type(a) is not type(b):
        return where or "<type>"
    if isinstance(a, dict):
        if a.keys() != b.keys():
            return where + ".keys"
        for key in a:
            error = difference(a[key], b[key], f"{where}.{key}")
            if error:
                return error
    elif isinstance(a, list):
        if len(a) != len(b):
            return where + ".length"
        for i, (x, y) in enumerate(zip(a, b)):
            error = difference(x, y, f"{where}[{i}]")
            if error:
                return error
    elif isinstance(a, float):
        if not math.isfinite(a) or not math.isfinite(b) or not math.isclose(a, b, abs_tol=1e-8, rel_tol=1e-10):
            return where or "<number>"
    elif a != b:
        return where or "<value>"
    return None


def inspect(root):
    assert root.is_dir() and not root.is_symlink()
    files = set()
    for path in root.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(root.resolve())
        if path.is_file():
            files.add(path.relative_to(root).as_posix())
    files.remove("Pruefsummen.json")
    hashes = parse_json((root / "Pruefsummen.json").read_bytes())
    assert set(hashes) == files
    for name in sorted(files):
        path = PurePosixPath(name)
        assert not path.is_absolute() and ".." not in path.parts and ":" not in name
    state = parse_json(verified(root, "Pruefstand.json", hashes))
    assert state["schema"] == "kionov.klimahaus.dossier/1" and state["approved"] is False
    assert state["variants"] and any(f.endswith(".dxf") for f in files)
    for i, case in enumerate(state["variants"], 1):
        variant = case["folder"]
        assert re.fullmatch(r"V[0-9]{2,}", variant) and variant == f"V{i:02}"
        folder = f"Berechnung/{variant}/"
        for required in ("Statik.json", "Methodenvergleich.csv"):
            assert folder + required in files
        if case["comparison"] is not None:
            assert folder + "ProCasaClima/Abgleich.json" in files
    return hashes, state


def verified(root, name, hashes):
    raw = (root / name).read_bytes()
    assert hashlib.sha256(raw).hexdigest() == hashes[name], name
    return raw


def compare_pdf(name, first, second):
    """Compare page geometry, searchable text and rendered RGB, independent of file metadata."""
    import fitz

    def pixels(page):
        raster = page.get_pixmap(dpi=96, colorspace=fitz.csRGB, alpha=False, annots=True)
        return raster.width, raster.height, hashlib.sha256(raster.samples_mv).digest()

    with fitz.open(stream=first, filetype="pdf") as a, fitz.open(stream=second, filetype="pdf") as b:
        assert a.is_pdf and b.is_pdf and not a.needs_pass and not b.needs_pass, name
        assert a.page_count == b.page_count > 0, f"{name} · page count"
        for index in range(a.page_count):
            left, right = a[index], b[index]
            marker = f"{name} · page {index + 1}"
            assert (left.mediabox, left.cropbox, left.rotation) == (
                right.mediabox, right.cropbox, right.rotation
            ), marker + " · geometry"
            assert left.get_text() == right.get_text(), marker + " · text"
            assert pixels(left) == pixels(right), marker + " · rendered page"
        return a.page_count


def compare(first, second, *, pdf=False):
    a, status = inspect(first)
    b, _ = inspect(second)
    assert a.keys() == b.keys(), "Different file lists"
    types = Counter()
    pages = 0
    errors = []
    for name in sorted(a):
        extension = PurePosixPath(name).suffix
        types[extension] += 1
        x, y = verified(first, name, a), verified(second, name, b)
        if extension == ".pdf":
            if pdf:
                pages += compare_pdf(name, x, y)
            continue
        if extension == ".json":
            data = parse_json(x)
            if x == y:
                continue
            error = difference(data, parse_json(y))
            if error:
                errors.append(name + error)
        elif x == y:
            continue
        elif extension in {".csv", ".tsv", ".md", ".dxf", ".html", ".txt"}:
            if x.replace(b"\r\n", b"\n") != y.replace(b"\r\n", b"\n"):
                errors.append(name)
        else:
            errors.append(name)
    assert not errors, (len(errors), errors[:10])
    fields = sum((v["comparison"] or {}).get("evaluated", 0) for v in status["variants"])
    if pdf:
        assert pages > 0, "No PDF pages compared"
        print("BP-PLATFORM-PAGES", pages, "format, text and pixels at 96 dpi OK")
    print("BP-DOSSIER-PLATFORMS", len(status["variants"]), "variants", fields, "compared fields",
          types[".json"], "JSON", types[".csv"], "CSV", types[".dxf"], "DXF",
          types[".pdf"], "PDFs checked locally", "OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("first", type=Path)
    cli.add_argument("second", type=Path)
    cli.add_argument("--pdf", action="store_true", help="Compare each PDF page with PyMuPDF")
    args = cli.parse_args()
    compare(args.first, args.second, pdf=args.pdf)
