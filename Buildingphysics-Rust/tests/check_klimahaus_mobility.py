"""Check independent parking, charging and cycling minima at the cutoffs."""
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
    data = rev["mobility"]
    spaces = 5 if a else 21
    assert fields["Mobilität - Mobilità!C5"] == spaces == data["parking"]
    assert data["eligible"] and data["legal"] and data["zone"] == "E"
    assert data["new"] == data["residence"] == a
    assert data["major"] == data["office"] == (not a)
    assert data["as_of"] == ("2026-11-25" if a else "2027-01-01")
    assert data["min_wired"] == (spaces+1)//2
    assert data["min_conduit"] == spaces//2
    assert data["min_chargers"] == (1 if a else 11)
    assert data["min_bikes"] == (6 if a else 11)
    if a:
        assert data["apartments"] == 3 and not data["alternative_chargers"]
    else:
        assert data["average_bikes"] == 14 and data["capacity_bikes"] == 11
        assert data["alternative_chargers"] == 3
        assert data["alternative_conduit"] == data["total_conduits"] == 11
    checks = {f["id"]: f["outcome"] for f in data["checks"]}
    trials = {f["id"]: f for f in rev["checks"]}
    expected = {"mobility-wiring", "mobility-duct", "mobility-bikes", "mobility-charging"}
    if not a:
        expected.add("mobility-alternative")
    assert set(checks) == expected
    for k in expected:
        outcome = "failed" if k == ("mobility-bikes" if a else "mobility-charging") else "met"
        assert trials[k]["source"] == "62025"
        assert trials[k]["outcome"] == checks[k] == outcome
    assert {row[0] for row in rows(p / "Stellplatzpruefung.csv")} == expected
    record, = rows(p / "Mobilitaet.csv")
    assert record[0] == data["as_of"] and int(record[3]) == spaces
    assert int(record[5]) == data["min_chargers"] and int(record[-2]) == data["min_bikes"]
    values = data["indicators"]
    if pdf:
        import fitz
        with fitz.open(p / "Berechnung.pdf") as book:
            text = " ".join(" ".join(page.get_text().split()) for page in book)
        assert "Mobilität" in text or "Mobilità" in text
        for key in ("Art. 5", data["as_of"], "5.6" if a else "5.4"):
            assert key in text, key
        proof = read(p / "ProCasaClima/Abgleich.json")
        measured = {f["id"]: f for f in proof["results"]}
        for k, val in values.items():
            ref = measured[f"mobility-{k}"]
            assert ref["equal"] and ref["cell"] == f"Mobilität - Mobilità!{k}" and ref["reference"] == val, ref
    print("BP-MOBILITY", p.name, spaces, data["min_chargers"], data["min_bikes"], len(values))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    for case in ("V01", "V02"):
        verify(args.folder / case, args.pdf)
