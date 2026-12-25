"""Check the PLAN room stamps, roof solids and phase quantities of exported sheets.

Use the current public PLAN checkout via KIONOV_PLAN_ROOT or pass its Plan-Rust/src
directory as the second argument. No project, CAD source or binary is modified.
"""
import argparse
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from check_klimahaus_plan_return import builder, driver


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phase-check", type=Path, help="Compare the selected project to Bilanz.json")
    parser.add_argument("--strict-areas", action="store_true", help="Check standalone floor drawings too")
    parser.add_argument("--target", type=Path, default=Path("target"))
    parser.add_argument("plans", type=Path)
    parser.add_argument("src", type=Path, nargs="?", help="Plan-Rust/src directory")
    args = parser.parse_args()
    files = sorted(args.plans.resolve().glob("**/KIONOV.plan/KH-*.json"))
    if not files:
        parser.error(f"No KIONOV.plan files found in {args.plans}")
    plan = args.src.resolve().parent if args.src else builder.plan_source()
    if args.src and (plan / "src") != args.src.resolve():
        parser.error("Expected the PLAN source directory ending in Plan-Rust/src")
    env = dict(os.environ)
    env.pop("KH_PHASE_CHECK", None)
    if args.phase_check:
        env["KH_PHASE_CHECK"] = str(args.phase_check.resolve(strict=True))
    if args.strict_areas:
        env["KH_STRICT_AREA"] = "1"
    with TemporaryDirectory(prefix="kh-plan-core-") as temp:
        probe = driver(plan, Path(temp), args.target.resolve())
        # Keep each Windows command below the UTF-16 argument limit.
        verified = 0
        for start in range(0, len(files), 60):
            result = subprocess.run([probe, "--geometry", *files[start:start+60]], env=env,
                                    check=True, stdout=subprocess.PIPE, encoding="utf-8")
            print(result.stdout, end="")
            summary = result.stdout.splitlines()[-1]
            verified += int(summary.split(", ")[-1].split()[0])
        if args.phase_check and not verified:
            raise ValueError("No sheet contained a phase comparison")


if __name__ == "__main__":
    main()
