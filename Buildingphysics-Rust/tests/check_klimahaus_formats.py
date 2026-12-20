"""Negative exchange tests. Only use the two controlled, synthetic Haus am Hof exports.

All edits are confined to newly serialized copies of XLSX in an empty scratch
directory. The originals and the separately saved XLSM are read-only.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import openpyxl


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


def run(args, temp):
    def invoke(tag, *argv, expected=None):
        out = temp / tag
        home = temp / ("home-" + tag)
        process = subprocess.run([args.app, *argv, out], env={**os.environ, "KIONOV_BP_HOME": str(home)},
                                 capture_output=True, timeout=180)
        if expected is not None:
            assert process.returncode != 0 and not out.exists(), tag
            message = (home / "Fehler.txt").read_text(encoding="utf-8-sig")
            assert expected in message, (tag, message[:180])
        else:
            assert process.returncode == 0, (tag, process.stderr[:200])
            return json.loads((out / "Importvergleich.json").read_bytes())

    def work(export, layout, change, error):
        fixture = temp / (layout + ".xlsx")
        w = openpyxl.load_workbook(export, data_only=False)
        try:
            assert w["Daten"]["C2"].value.startswith("KIONOV ")
            if change:
                change(w)
            w.save(fixture)
        finally:
            w.close()
        target = args.excel_import if layout.startswith("excel") else args.launcher_import
        report = invoke(layout, "--kh-check-import", fixture, target, expected=error)
        if not error:
            assert report["layout"] == layout and report["differences"] == (21 if layout == "excel" else 127)
            switch, = [r for r in report["rows"] if r["xlsm"] == "Heizanlagen - Riscaldamento!L197"]
            addr = "C98" if layout == "excel" else "C97"
            assert switch["xlsx"] == "Heizanlagen - Riscaldamento!" + addr
            assert switch["sent"] is False and switch["status"] == ("missing" if layout == "excel" else "equal")

    # Re-serialization alone must not trigger the negative checks.
    work(args.excel, "excel", None, None)
    work(args.launcher, "launcher", None, None)
    for book, layout, change, msg in (
        (args.excel, "excel-short", lambda w: w.remove(w["Dati gen_DLH6"]), "Aufbau"),
        (args.launcher, "added-page", lambda w: w.create_sheet("Dati gen_DLH6"), "Aufbau"),
        (args.launcher, "no-marker", lambda w: setattr(w["Export Vers."]["C3"], "value", None), "Aufbau"),
        (args.launcher, "old-version", lambda w: setattr(w["Export Vers."]["C2"], "value", "1.3.6"), "1.3.7"),
        (args.launcher, "wrong-name", lambda w: setattr(w["Daten"]["C2"], "value", "KIONOV Beispiel C"), "E13"),
        (args.launcher, "formula", lambda w: setattr(w["Costi-Benefici"]["D400"], "value", "=1+2"), "D400"),
        (args.launcher, "no-page", lambda w: w.remove(w["BACS"]), "BACS"),
    ):
        work(book, layout, change, msg)
    invoke("same", "--kh-check-roundtrip", args.launcher_import, args.launcher, args.launcher_import,
           expected="Verschiedene Projektdateien")
    invoke("mixed", "--kh-check-import", args.excel, args.launcher_import, expected="E13")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("app", "excel", "excel_import", "launcher", "launcher_import"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.app = args.app.resolve(strict=True)
    inputs = (args.excel, args.excel_import, args.launcher, args.launcher_import)
    initial = list(map(digest, inputs))
    with TemporaryDirectory(prefix="kh-exchange-") as directory:
        run(args, Path(directory))
    assert list(map(digest, inputs)) == initial
    print("BP-EXCHANGE-GUARDS 2 controls, 9 rejected, 4 source hashes unchanged")
