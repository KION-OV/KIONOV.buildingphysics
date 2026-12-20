"""Audit BDT input propagation, including an inadmissible test and a renovated house."""
import csv
import json
import math
from pathlib import Path
import sys


def read(path):
    return json.loads(path.read_bytes())


def num(v):
    return float(v.replace(",", "."))


def check(calc, plans=None):
    for case in ("V01", "V02"):
        root = calc / case
        review = read(root / "Statik.json")["review"]
        plan = read(root / "Eingabeplan.json")
        key = "Objektdaten - dati dell'oggetto!F28"
        status = {c["id"]: c["outcome"] for c in review["checks"]}
        data = review["pressure"]
        samples = data["measurements"]
        assert status["blower"] == status["bdt-appendix"] == "document"
        with (root / "Luftdichtheit.csv").open(newline="", encoding="utf-8-sig") as file:
            csv_rows = list(csv.reader(file, delimiter=";"))[1:]
        values = {}
        for q, row in zip(samples, csv_rows, strict=True):
            tag = f'B{q["id"]}'
            assert tag == row[0] and q["unit"] == row[1]
            assert row[2] == ", ".join(f"R{i}" for i in q["zones"])
            assert math.isclose(num(row[7]) / num(row[6]), q["calculated"], abs_tol=1e-6)
            assert num(row[11]) == q["n50"] != num(row[10])
            values[tag] = q
        if case == "V01":
            assert data["mean"] == sum(q["n50"] for q in samples) / len(samples) == 2.2
            assert data["entered"] == data["effective"] == data["mean"]
            assert data["count"] == data["minimum"] == 2 and data["applied"]
            assert plan["Eingaben"][key] == 2.2 and plan["Quellen"][key] == "pressure"
            assert status["n50"] == status["bdt-count"] == status["bdt-attic"] == "met"
            assert status["n50-data"] == status["n50-effective"] == "met"
            assert status["r-new-unit"] == status["bdt-u2"] == "failed"
            assert samples[1]["limit"] == 1.5 and samples[1]["n50"] == 1.6
        else:
            assert status["bdt-u1-procedure"] == "failed" and data["count"] == 0
            assert status["n50"] == "missing" and data["mean"] is None
            assert not data["applied"] and key not in plan["Eingaben"]
        if plans:
            import fitz
            from check_klimahaus_nature_plans import sheet
            base = plans / case
            assert not (base / "Nature").exists()
            folder = base / "Luftdichtheit"
            sheets = read(folder / "Luftdichtheit.json")
            assert [s["code"] for s in sheets] == ["KH-19-0", "KH-19-1"]
            all_rooms = []
            with fitz.open(base / "KlimaHaus.pdf") as doc:
                for s in sheets:
                    page = next(p for p in doc if s["code"] in p.get_text())
                    assert "BDT" in page.get_text()
                    sheet(folder, page, s)
                    (tag, name, rooms, volume, n50), = s["rows"]
                    q = values[tag]
                    assert q["unit"] == name
                    assert num(volume) == (200 if tag == "B1" else 100)
                    if q["procedure"] == "met":
                        assert num(n50) == q["n50"]
                    else:
                        assert n50 == "–"
                    labels = {q["label"] for q in s["shapes"] if q["layer"] == "KH-BDT"}
                    assert labels == {tag + "-" + key for key in rooms.split(", ")}
                    all_rooms.extend(rooms.split(", "))
            assert sorted(all_rooms) == [f"R{i}" for i in range(1, 10)]
            cmp = read(root / "ProCasaClima/Abgleich.json")
            assert not cmp["extra"] and not cmp.get("input_changes") and not cmp["deviations"]
            assert cmp["annual_complete"] and len(cmp["results"]) >= 144
    print("BP-BDT", "mean 2.2, new unit 1.6 fails, Method 3 excluded")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else None)
