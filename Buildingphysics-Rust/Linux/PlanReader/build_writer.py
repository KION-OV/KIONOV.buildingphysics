"""Build either helper from an unmodified public KIONOV.plan checkout.

Use a temporary crate so that Rust resolves nested modules and visibility
exactly as in Plan. Only the entry point is replaced. The offline build needs no CAD project
or user profile. Only the optional cache preparation may contact Cargo registries.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DEFAULT_PLAN = "../../../../KIONOV-plan/Plan-Rust/"
ASSET = re.compile(r'((?:include(?:_str|_bytes)?!\(\s*|#\[path\s*=\s*)")([^"]+)"')


def plan_source():
    root = os.getenv("KIONOV_PLAN_ROOT")
    if not root:
        return (HERE / DEFAULT_PLAN).resolve()
    if not Path(root).is_absolute():
        raise ValueError("KIONOV_PLAN_ROOT · absolute path to KIONOV.plan")
    return Path(root).resolve() / "Plan-Rust"


def prepare(folder, *, reader=False):
    prepare_sources(folder, plan_source(), reader=reader)


def prepare_sources(folder, plan, *, reader=False, probe=None):
    """Use the same locked PLAN dependencies for the helpers and integration tests."""
    if reader and probe is not None:
        raise ValueError("A test driver cannot replace the original reader")
    main = plan / "src/main.rs"
    if not main.is_file() or plan.is_symlink() or main.is_symlink() or not main.resolve().is_relative_to(plan):
        raise FileNotFoundError("KIONOV.plan · src/main.rs")
    # Keep the dependency graph shared. The reader uses PLAN's original main.
    manifest = (HERE / "Cargo.toml").read_text("utf-8")
    top, sep, _ = manifest.partition("[[bin]]")
    if not sep or 'name = "kionov-plan"' not in top or DEFAULT_PLAN not in top:
        raise ValueError("KIONOV-PlanReader · Cargo.toml")
    if not reader:
        name = "kionov-planwriter" if probe is None else "kh-plan-io"
        manifest = top + f'[[bin]]\nname="{name}"\npath="src/main.rs"\n'
    escaped = json.dumps(plan.as_posix(), ensure_ascii=False)[1:-1]
    manifest = manifest.replace(DEFAULT_PLAN, escaped + "/")
    (folder / "Cargo.toml").write_text(manifest, "utf-8")
    for path in ("Cargo.lock", "build.rs"):
        (folder / path).write_bytes((HERE / path).read_bytes())
    if reader:
        return
    for item in (plan / "src").rglob("*.rs"):
        if item.is_symlink() or not item.resolve().is_relative_to(plan):
            raise ValueError(item.name)
        text = item.read_text("utf-8")
        if item == main:
            header, sep, _ = text.partition("fn main() {")
            if not sep or "mod modellkern;" not in header or "mod detail;" not in header:
                raise ValueError("KIONOV.plan · main")
            header = header.replace('#![cfg_attr(windows, windows_subsystem = "windows")]',
                                    '#![allow(dead_code, unused_imports)]')
            entry = (HERE / "Writer.rs").read_text("utf-8") if probe is None else probe
            text = header + '\npub(crate) use eframe::egui as library_egui;\n' + entry
        # Relative asset includes keep pointing into the read-only checkout.
        text = ASSET.sub(lambda m: m[1] + (item.parent / m[2]).resolve().as_posix() + '"', text)
        dest = folder / item.relative_to(plan)
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(text, "utf-8")


def build(target, jobs, linux=False, extra=(), *, reader=False, fetch_only=False):
    target = target.resolve()
    target.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=target, prefix="cad-") as work:
        folder = Path(work)
        # Both programs use the same lockfile and dependency graph.
        prepare(folder, reader=reader or fetch_only)
        if fetch_only:
            flags = ["--target", "x86_64-unknown-linux-musl"] if linux else []
            subprocess.run(["cargo", "fetch", "--locked", "--manifest-path",
                            str(folder / "Cargo.toml"), *flags], check=True)
            return
        binary = "kionov-plan" if reader else "kionov-planwriter"
        flags = ["--target", "x86_64-unknown-linux-musl"] if linux else [
            "--config", "profile.release.opt-level=2"]
        subprocess.run(["cargo", "build", "--release", "--locked", "--offline",
                        "--manifest-path", str(folder / "Cargo.toml"), "--target-dir", str(target),
                        "--bin", binary, "--jobs", str(jobs), "--message-format", "short",
                        *flags, *extra], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--linux", action="store_true")
    parser.add_argument("--reader", action="store_true", help="Build PLAN's original --bp-snapshot reader")
    parser.add_argument("--fetch-only", action="store_true", help="Download locked dependencies without building")
    args = parser.parse_args()
    build(args.target_dir, args.jobs, args.linux, reader=args.reader, fetch_only=args.fetch_only)
