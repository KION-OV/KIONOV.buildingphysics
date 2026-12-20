"""Check results by product, placement and jurisdiction without Excel or GUI."""
import csv
import json
import math
from pathlib import Path
import sys


def read(file):
    return json.loads(file.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def same(text, value):
    assert math.isclose(float(text.replace(",", ".")), value, abs_tol=1e-8), (text, value)


def check(root, italy=False):
    for case, count in (("V01", 5), ("V02", 6)):
        folder = root / case
        raw = read(folder / "Statik.json")
        review = raw["review"]
        data = review["opaque"]
        plan = read(folder / "Eingabeplan.json")
        status = {j["id"]: j["outcome"] for j in review["checks"]}
        parts = data["assemblies"]
        assert len(parts) == count
        measured = ("u", "ki", "ke", "y12", "shift", "y11", "decrement")
        for a, record in zip(parts, rows(folder / "Aufbauten.csv"), strict=True):
            assert [str(a["sheet"]), a["name"], str(a["code"])] == record[:3]
            for metric, text in zip(measured, record[3:], strict=True):
                same(text, a[metric])
            assert math.isclose(a["y12"] / a["u"], a["decrement"], abs_tol=1e-7)
        assert len(data["rows"]) == 16 and len(review["sun"]["entries"]) == 15
        by_key = {q["key"]: q for q in data["rows"]}
        surfaces = rows(folder / "Sommerbauteile.csv")
        assert len(by_key) == len(surfaces) == 16
        for line in surfaces:
            q = by_key[line[1]]
            a = parts[q["sheet"] - 1]
            assert q["label"] == line[0] and line[3] == a["name"]
            assert data["zone"] == line[5]
            same(line[8], q["area"])
            for metric, text in zip(measured, line[16:23], strict=True):
                same(text, a[metric])
            same(line[23], data["min_shift"])
        if italy:
            assert raw["values"]["climate"] == "Agrigento"
            assert status == {"scope": "review"} and not data["checks_active"]
            assert data["detailed"] and data["zone"] == "B" and data["min_shift"] == 12
            assert by_key["W-1"]["parameters"] == [0.4, 0.86, 0.8, 0.65, 0.8]
            for col in "HIJKL":
                assert plan["Quellen"]["aussen-ext!" + col + "8"] == "opaque"
            for q in data["rows"]:
                assert q["requirement"] == "review"
            assert by_key["W-2"]["performance"] == "failed"
            if case == "V02":
                assert data["coverage_pct"] == 100
                roof = next(r for r in data["rows"] if r["sheet"] == 2)
                assert roof["performance"] == "failed"
                assert {"admittance", "shift"} <= set(roof["reasons"])
        else:
            assert data["checks_active"] and data["zone"] == "E" and data["min_shift"] == 9
            assert status["opaque-summer"] == "met" and not data["detailed"]
            assert all(q["performance"] == "met" for q in data["rows"])
        if (folder / "ProCasaClima/Abgleich.json").exists():
            cmp = read(folder / "ProCasaClima/Abgleich.json")
            assert not cmp["extra"] and not cmp["deviations"] and cmp["annual_complete"]
            metrics = {q["id"] for q in cmp["results"] if q["equal"]}
            assert sum(s.startswith("assembly-") for s in metrics) == count * 7
            assert sum(s.startswith("sun-f") for s in metrics) == 60
            assert len(metrics) >= 144 + count * 7 + 60
    print("BP-OPAQUE", "Agrigento" if italy else "Bolzano", "16 surfaces per case, 11 assemblies")


if __name__ == "__main__":
    check(Path(sys.argv[1]), "--italy" in sys.argv)
