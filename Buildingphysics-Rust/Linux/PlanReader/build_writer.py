"""Build the optional writer from the adjacent unmodified KIONOV.plan checkout.

Use a temporary crate so that Rust resolves nested modules and visibility
exactly as in Plan. Only the entry point is replaced. No CAD project, user
profile or network access is needed for the build.
"""
import argparse
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = HERE.parents[2] / "Plan-Rust"
ASSET = re.compile(r'((?:include(?:_str|_bytes)?!\(\s*|#\[path\s*=\s*)")([^"]+)"')


def prepare(folder):
    main = PLAN / "src/main.rs"
    if not main.is_file() or PLAN.is_symlink() or main.is_symlink():
        raise FileNotFoundError("KIONOV.plan · src/main.rs")
    # Keep compiler features, external dependencies and locked versions shared
    # with the existing portable reader. Only the binary name and path change.
    manifest = (HERE / "Cargo.toml").read_text("utf-8")
    top, sep, _ = manifest.partition("[[bin]]")
    if not sep or 'name = "kionov-plan"' not in top:
        raise ValueError("KIONOV-PlanReader · Cargo.toml")
    top = top.replace("../../../Plan-Rust/", PLAN.as_posix() + "/")
    manifest = top + '[[bin]]\nname="kionov-planwriter"\npath="src/main.rs"\n'
    (folder / "Cargo.toml").write_text(manifest, "utf-8")
    for path in ("Cargo.lock", "build.rs"):
        (folder / path).write_bytes((HERE / path).read_bytes())
    for item in (PLAN / "src").rglob("*.rs"):
        if item.is_symlink() or not item.resolve().is_relative_to(PLAN):
            raise ValueError(item.name)
        text = item.read_text("utf-8")
        if item == main:
            header, sep, _ = text.partition("fn main() {")
            if not sep or "mod modellkern;" not in header or "mod detail;" not in header:
                raise ValueError("KIONOV.plan · main")
            header = header.replace('#![cfg_attr(windows, windows_subsystem = "windows")]',
                                    '#![allow(dead_code, unused_imports)]')
            text = (header + '\npub(crate) use eframe::egui as library_egui;\n'
                    + (HERE / "Writer.rs").read_text("utf-8"))
        # Relative asset includes keep pointing into the read-only checkout.
        text = ASSET.sub(lambda m: m[1] + (item.parent / m[2]).resolve().as_posix() + '"', text)
        dest = folder / item.relative_to(PLAN)
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(text, "utf-8")


def build(target, jobs, linux=False, extra=()):
    target = target.resolve()
    target.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=target, prefix="cad-") as work:
        folder = Path(work)
        prepare(folder)
        flags = ["--target", "x86_64-unknown-linux-musl"] if linux else [
            "--config", "profile.release.opt-level=2"]
        subprocess.run(["cargo", "build", "--release", "--locked", "--offline",
                        "--manifest-path", str(folder / "Cargo.toml"), "--target-dir", str(target),
                        "--bin", "kionov-planwriter", "--jobs", str(jobs), "--message-format", "short",
                        *flags, *extra], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--linux", action="store_true")
    args = parser.parse_args()
    build(args.target_dir, args.jobs, args.linux)
