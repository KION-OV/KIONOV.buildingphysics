"""Independent checks for Annex B and the outputs of the two ventilation examples."""
import argparse
import csv
import json
import math
from pathlib import Path


def data(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as file:
        return list(csv.reader(file, delimiter=";"))[1:]


def verify(p, pump, pdf):
    a = p.name == "V01"
    result = data(p / "Statik.json")
    fields = data(p / "Eingabeplan.json")["Eingaben"]
    rev = result["review"]
    group = rev["mechanical"]
    assert group["new"] == a and group["dwelling"]
    assert len(group["rows"]) == 1
    v = group["rows"][0]
    number = 4 if pump else 1
    addr = "Lüftung - ventilazione!"
    assert v["number"] == number
    expected = "pump" if pump else ("central" if a else "alternating")
    assert v["kind"] == expected
    assert v["source"] == ("laboratory" if pump and not a else "default_values")
    volume = 439.6031
    raw = 180 if a or pump else 360
    assert v["flow"] == raw * (.5 if expected == "alternating" else 1.)
    assert math.isclose(v["volume"], volume)
    assert math.isclose(v["volume"], fields[addr+("G64" if pump else "G18")])
    assert v["flow"] == fields[addr+("G54" if pump else "G13")]
    assert v["flow"] / v["volume"] >= .4
    hours = 24 if a or pump else 12
    assert v["hours"] == v["expected"] == hours
    assert v["hours"] == fields[addr+("G65" if pump else "G19")]
    assert v["specific"] == .4
    assert v["recovery"] == (70 if pump or a else 20)
    assert v["count"] == (1 if pump or a else 6)
    if pump:
        factor = .9 if a else 1
        for index, (cell, heat, power) in enumerate(v["stations"]):
            assert cell == f"E{index+60}"
            assert math.isclose(heat, (.9, 1.2, 1.55)[index] * factor)
            assert heat == fields[addr+cell]
            assert power == fields[addr+f"G{index+60}"] == (.34, .37, .42)[index]
        assert len(v["stations"]) == 3
        assert set(v["indicators"]) == {"G67", "G68"}
    else:
        assert v["latent"] == (0 if a else 20)
        assert set(v["indicators"]) == {"G20", "G21"}
    checks = {f["id"]: f["outcome"] for f in v["checks"] + group["checks"]}
    actual = {f["id"]: f["outcome"] for f in rev["checks"]}
    assert set(checks) == {r[0] for r in rows(p / "Lueftungspruefung.csv")}
    for key, status in checks.items():
        if status is None:
            assert key not in actual
        else:
            assert actual[key] == status
    failed = {"vmc-1-levels"} if not pump and not a else set()
    assert {key for key, status in checks.items() if status == "failed"} == failed
    csv_row, = rows(p / "Lueftungsgeraete.csv")
    assert csv_row[0] == f"V{number}"
    assert math.isclose(float(csv_row[7].replace(",", ".")), volume)
    assert float(csv_row[6].replace(",", ".")) == 180
    if pdf:
        import fitz
        with fitz.open(p / "Berechnung.pdf") as book:
            text = " ".join(" ".join(page.get_text().split()) for page in book)
        assert "Mechanische Lüftung" in text or "Ventilazione meccanica" in text
        for key in ("439,603", "0,409", "SFP"):
            assert key in text, key
        if pump and a:
            assert "10 %" in text and "1,395" in text
        ref = data(p / "ProCasaClima/Abgleich.json")
        results = {r["id"]: r for r in ref["results"]}
        for k, value in v["indicators"].items():
            one = results[f"ventilation-{number}-{k}"]
            assert one["equal"] and one["cell"] == addr+k
            assert math.isclose(value, one["reference"], abs_tol=1e-8)
    print("BP-MECHANICAL", p.name, v["kind"], len(checks), result["values"]["heat"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--pump", action="store_true")
    args = parser.parse_args()
    for case in ("V01", "V02"):
        verify(args.folder / case, args.pump, args.pdf)
