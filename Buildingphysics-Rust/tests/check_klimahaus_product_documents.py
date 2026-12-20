"""Exercise scoped Nature attachments in an isolated local study, including stale data."""
from pathlib import Path
import argparse
import csv
import hashlib
import json
import os
import subprocess
import tempfile

import fitz


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def check(args, root):
    fixture = Path("Beispiel/KlimaHaus-Nature-Produkte.json")
    project = read(fixture)
    cfg = project["variants"]["A"]["audit"]
    env = dict(os.environ, KIONOV_BP_HOME=str(root / "private"))
    command = [str(args.exe.resolve()), str(args.study.resolve()), "--de", "--kh-settings"]
    if os.name == "nt":
        command[0] = os.path.normpath(command[0])

    def run(*extra, ok=True, preset=fixture):
        result = subprocess.run([*command, str(preset), *map(str, extra)], env=env,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=360)
        assert (result.returncode == 0) == ok, (extra, result.returncode, result.stderr[-350:])

    def verify(folder, state):
        p = folder / "V01"
        review = read(p / "Statik.json")["review"]
        report = review["products"]
        assert report["tally"]["equal"]
        assert report["values"]["L53"] == 268
        data = rows(p / "Nature-Belege.csv")
        assert len(data) == 5
        assert {(int(r[2]), int(r[3]), int(r[5])) for r in data} == {state}
        assert len(rows(p / "Belege.csv")) == 5
        for position in report["positions"]:
            for doc in position["documents"]:
                assert (doc["current"], doc["previous"], doc["unavailable"]) == state
                assert ("inspect" if state[0] else "attachment") in position["issues"]
                assert ("file" in position["issues"]) == bool(state[2])
        return read(p / "Pruefdaten.json")["evidence"], review["scope"]

    def key(tag, product):
        digest = hashlib.sha256(json.dumps(product).encode()).hexdigest()
        return f"nat-{tag}-{digest}"

    brick = "AW01@1/material/Z"
    wood = "AW02@1/material/T"
    ids = [key("epd", brick), key("region", brick), key("photo", brick),
           key("cert", wood), key("photo", wood)]
    extra = []
    for i, identifier in enumerate(ids):
        test = root/f"Muster-{i}.pdf"
        # Clearly marked dummies, never valid declarations or photographs.
        with fitz.open() as pdf:
            page = pdf.new_page()
            page.insert_text((50, 90), f"TEST {i} / Kein Nachweis / Nessun valore probatorio")
            pdf.save(test)
        extra.extend(("--kh-attachment", "A", identifier, test))

    first = root/"first"
    run(*extra, "--kh-dossier", first)
    first /= "Berechnung"
    evidence, scope = verify(first, (1, 0, 0))
    assert set(evidence) == set(ids)
    assert all(v[0]["scope"] == scope for v in evidence.values())
    assert all(record[3].startswith("Datei geprüft") for record in rows(first/"V01/Belege.csv"))
    assert not rows(first/"V02/Belege.csv")
    cfg["evidence"] = evidence
    original = root/"used.json"
    original.write_text(json.dumps(project), encoding="utf-8")
    # Changed technical data must invalidate only matching earlier documents.
    cfg["products"]["products"][brick]["distances"][0] += 1
    changed = root/"changed.json"
    changed.write_text(json.dumps(project), encoding="utf-8")
    second = root/"second"
    run("--kh-static", second, preset=changed)
    assert verify(second, (0, 1, 0))[1] != scope
    assert all(r[3] == "Stand geändert" for r in rows(second/"V01/Belege.csv"))
    # Missing files on a second machine are not valid current attachments.
    env["KIONOV_BP_HOME"] = str(root/"other")
    third = root/"third"
    run("--kh-static", third, preset=original)
    assert verify(third, (0, 0, 1))[1] == scope
    assert all("fehlt" in r[3] for r in rows(third/"V01/Belege.csv"))
    failed = root/"rejected.kionovbp"
    for subset in [extra[:4]*2, ["--kh-attachment", "B", ids[0], extra[3]],
                   ["--kh-attachment", "A", key("epd", wood), extra[3]],
                   ["--kh-attachment", "A", ids[0], fixture]]:
        run(*subset, "--save", failed, ok=False)
        assert not failed.exists()
    print("BP-PRODUCT-DOCUMENTS", len(ids), "current, obsolete, unavailable, 4 rejected")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("study", type=Path)
    with tempfile.TemporaryDirectory(prefix="bp-products-") as tmp:
        check(parser.parse_args(), Path(tmp))
