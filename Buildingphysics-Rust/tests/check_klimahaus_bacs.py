"""Cross-check class selection, individual controls, and South Tyrol cutoffs."""
from pathlib import Path
import argparse
import csv
import json


def read(file):
    return json.loads(file.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def verify(p, pdf):
    a = p.name == "V01"
    result = read(p / "Statik.json")
    fields = read(p / "Eingabeplan.json")["Eingaben"]
    rev = result["review"]
    data = rev["automation"]
    values = data["values"]
    assert fields["BACS!V8"] == (1 if a else 2)
    assert data["detailed"] == (not a) and data["legal"]
    assert data["new"] == a == data["residence"]
    assert data["major"] == (not a)
    assert data["as_of"] == ("2026-05-29" if a else "2027-12-31")
    assert data["explicit_date"] == (not a)
    assert data["deadline"] == (None if a else "2027-12-31")
    effective = [values[k] for k in ("Z12", "AD12", "AH12", "AL12", "AP12")]
    details = [values[f"AA{n}"] for n in range(21, 26)]
    assert effective == (["C"] if a else ["B"]) * 5
    assert details == (["A", "D", "A", "A", "C"] if a else ["B"] * 5)
    assert values["V27"] == (1 if a else 3)
    records = rows(p / "Gebaeudeautomation.csv")
    sequence = [n for x, y in ((18, 25), (28, 32), (35, 42), (45, 51), (54, 55)) for n in range(x, y+1)]
    assert len(records) == len(sequence) == 30
    for row, n in zip(records, sequence):
        assert row[2] == f"V{n}"
        assert int(row[3]) == data["choices"][str(n)]
        assert row[4] == values[f"W{n}"]
        assert row[5] == str(values[f"X{n}"]).removesuffix(".0")
        assert row[7] == effective[0]
    checks = {f["id"]: f["outcome"] for f in data["checks"]}
    trials = {f["id"]: f for f in rev["checks"]}
    assert len(checks) == (4 if a else 8)
    for k, outcome in checks.items():
        assert trials[k]["source"] == "62025"
        assert trials[k]["outcome"] == outcome
    failed = {k for k, v in checks.items() if v == "failed"}
    assert failed == ({"automation-response"} if a else {"automation-interoperability", "automation-quality"})
    assert {row[0] for row in rows(p / "Automationspruefung.csv")} == set(checks)
    if a:
        assert trials["monitor"]["outcome"] == "document" and "bacs" not in trials
    else:
        assert trials["bacs"]["outcome"] == trials["iaq"]["outcome"] == "document"
    if pdf:
        import fitz
        with fitz.open(p / "Berechnung.pdf") as book:
            text = " ".join(" ".join(page.get_text().split()) for page in book)
        assert "Gebäudeautomation" in text or "Automazione edificio" in text
        for key in ("BACS", "AD12", "AA25", data["as_of"]):
            assert key in text, key
        proof = read(p / "ProCasaClima/Abgleich.json")
        measured = {f["id"]: f for f in proof["results"]}
        for k, val in values.items():
            ref = measured[f"bacs-{k}"]
            assert ref["equal"] and ref["cell"] == f"BACS!{k}" and ref["reference"] == val, ref
    print("BP-BACS", p.name, "".join(effective), "".join(details), len(checks), len(values))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    for case in ("V01", "V02"):
        verify(args.folder / case, args.pdf)
