"""Roundtrip portable drawings through the public KIONOV.plan codecs and revision store.

Only a temporary copy receives the test entry point. The original PLAN checkout
is read-only. Project files and generated programs stay local.
"""
import argparse
import importlib.util
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("build_writer", HERE.parent / "Linux/PlanReader/build_writer.py")
builder = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(builder)


def driver(root, temp, target):
    """Reuse the pinned dependencies and the same PLAN sources as the installed writer."""
    sources = HERE / "plan_kernel"
    builder.prepare_sources(temp, root, probe=(sources / "Probe.rs").read_text("utf-8"))
    # Report::compare is private to phasen. Extend the copy with a read-only
    # assertion in that module so that its data structures need no replicas.
    phases = temp / "src/phasen.rs"
    if not phases.is_file():
        raise FileNotFoundError("KIONOV.plan · src/phasen.rs")
    with phases.open("a", encoding="utf-8") as f:
        f.write("\n" + (sources / "Phases.rs").read_text("utf-8"))
    subprocess.run([
        "cargo", "build", "--bin", "kh-plan-io", "--release", "--offline", "--locked", "--jobs", "2",
        "--config", "profile.release.opt-level=2",
        "--config", "profile.release.package.kionov-plan.opt-level=0",
        "--manifest-path", str(temp / "Cargo.toml"), "--target-dir", str(target),
    ], check=True)
    return target / "release" / ("kh-plan-io.exe" if os.name == "nt" else "kh-plan-io")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path)
    parser.add_argument("--root", type=Path, help="Plan-Rust directory")
    parser.add_argument("--target", type=Path, default=Path("target"))
    parser.add_argument("--dest", type=Path, required=True)
    args = parser.parse_args()
    root = args.root.resolve() if args.root else builder.plan_source()
    args.dest.mkdir(parents=True, exist_ok=False)
    with TemporaryDirectory(prefix="kh-plan-io-") as temp:
        probe = driver(root, Path(temp), args.target.resolve())
        for n, file in enumerate(args.sources, 1):
            new = args.dest / f"P{n:02}"
            subprocess.run([probe, "--roundtrip", file, new.with_suffix(".kplan"),
                            new.with_suffix(".json")], check=True)


if __name__ == "__main__":
    main()
