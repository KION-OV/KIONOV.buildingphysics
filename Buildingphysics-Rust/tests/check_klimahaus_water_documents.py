"""Exercise water plan and fixture attachments on a disposable two-variant model."""
import argparse
import csv
import json
import os
import subprocess
import tempfile
from pathlib import Path

import fitz


def read(path):
    return json.loads(path.read_bytes())


def check(exe, study, root):
    fixture = Path("Beispiel/KlimaHaus-Wassermanagement.json")
    project = read(fixture)
    a = project["variants"]["A"]["audit"]
    env = dict(os.environ, KIONOV_BP_HOME=str(root / "private"))
    command = [str(exe.resolve()), str(study.resolve()), "--de", "--kh-settings"]

    def run(*extra, preset=fixture, ok=True):
        result = subprocess.run([*command, str(preset), *map(str, extra)], env=env,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=360)
        assert (result.returncode == 0) == ok, (extra, result.returncode, result.stderr[-350:])

    ids = ["nature-water-data", "nature-water-product-53", "nature-water-product-56"]
    extra = []
    for i, identifier in enumerate(ids):
        test = root/f"Muster-{i}.pdf"
        with fitz.open() as pdf:
            page = pdf.new_page()
            page.insert_text((55, 85), f"TEST {i} / Kein Nachweis / Nessun valore probatorio")
            pdf.save(test)
        extra.extend(("--kh-attachment", "A", identifier, test))

    def verify(path, state, prefix):
        def checks(name):
            r = read(path/name/"Statik.json")["review"]
            return {q["id"]: q["outcome"] for q in r["checks"] if q["id"].startswith("nature-water")}
        states = checks("V01")
        for code in ids:
            assert states[code] == state, (code, states[code])
            assert checks("V02")[code] == "document"
        assert states["nature-water-product-54"] == "document"
        with (path/"V01/Belege.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            docs = list(csv.reader(stream, delimiter=";"))[1:]
        assert {r[0] for r in docs} == set(ids) and all(r[3].startswith(prefix) for r in docs)
        return states

    run(*extra, "--kh-dossier", root/"current")
    folder = root/"current/Berechnung"
    assert verify(folder, "review", "Datei geprüft")["nature-water-rate-53"] == "review"
    evidence = read(folder/"V01/Pruefdaten.json")["evidence"]
    a["evidence"] = evidence
    original = root/"used.json"
    original.write_text(json.dumps(project), encoding="utf-8")
    a["water"]["fixtures"]["53"]["rate"] = 10
    a["water"]["fixtures"]["56"]["dual"] = False
    revised = root/"changed.json"
    revised.write_text(json.dumps(project), encoding="utf-8")
    run("--kh-static", root/"stale", preset=revised)
    states = verify(root/"stale", "document", "Stand geändert")
    assert states["nature-water-rate-53"] == states["nature-water-rate-56"] == "failed"
    assert states["nature-water"] == "review"
    env["KIONOV_BP_HOME"] = str(root/"other")
    run("--kh-static", root/"absent", preset=original)
    verify(root/"absent", "document", "Datei fehlt")
    fail = root/"invalid.kionovbp"
    for subset in [extra[:4]*2, ["--kh-attachment", "A", "nature-water-product-57", extra[3]],
                   ["--kh-attachment", "A", "nature-water-product-053", extra[3]],
                   ["--kh-attachment", "A", "nature-water-product-53", fixture]]:
        run(*subset, "--save", fail, ok=False)
        assert not fail.exists()
    print("BP-WATER-DOCUMENTS", len(ids), "current, stale, unavailable, 2 rate mismatches, 4 rejected")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("study", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as path:
        check(args.exe, args.study, Path(path))
