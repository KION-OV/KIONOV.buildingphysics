"""Cross-check the detached four-person example and both methods, without Excel."""
import argparse
import csv
import json
import math
from pathlib import Path


def close(got, expected):
    assert math.isclose(got, expected, rel_tol=1e-10, abs_tol=1e-6), (got, expected)


def check(study, folder, year, references):
    saved = json.loads(study.read_bytes())["data"]
    project = saved["project"]
    assert project["sample"] and project["uid"] == "DEMO-HUELLE-6"
    assert project["site"]["city"] == "Bolzano" and not saved.get("link")
    assert len(project["cases"]) == 2 and saved["selected"] == 1
    assert len(saved["records"]) == 10
    expected = 8760 if year else 24
    assert len(project["weather"]["hours"]) == expected
    for i, case in enumerate(project["cases"]):
        label = "AB"[i]
        assert case["name"] == label and not case["per_zone"]
        use = case["usage"]
        assert len(case["model"]["zones"]) == 9
        close(use["occupancy"] * len(case["model"]["zones"]), 4)
        assert (use["start_hour"], use["end_hour"]) == (8, 18)
        cfg = case["kh_static"]
        assert cfg["example"] and bool(cfg.get("reference")) == references
        assert "vier Personen" in cfg["notes"] and "quattro persone" in cfg["notes"]
        assert not cfg["surfaces_confirmed"] and not cfg["north_confirmed"]
        records = {r["result"]["method"]: r["result"]["values"]
                   for r in saved["records"] if r["case"] == i}
        assert set(records) == {"Heat", "Bridge", "Energy", "Light", "Sound"}
        h = records["Energy"]
        assert h["hours"] == expected and abs(h["imbalance_wh"]) < 1e-3
        assert len(h["monthly"]) == (12 if year else 1)
        assert sum(m["hours"] for m in h["monthly"]) == expected
        for key in ("heat", "cool"):
            close(sum(m[key] for m in h["monthly"]), h[key])
        if year:
            close(h["heat"], (3658.811286294, 5517.059477761)[i])
            close(h["cool"], (4729.806782990, 1711.941180946)[i])
        else:
            close(h["heat"], (39.358771524, 40.416322426)[i])
            close(h["cool"], 0)
        dest = folder / f"V0{i + 1}"
        static = json.loads((dest / "Statik.json").read_bytes())
        exchange = json.loads((dest / "Eingabeplan.json").read_bytes())
        assert static["example"] and static["variant"] == label
        assert static["version"] == "1.3.7" and exchange["Modell"] == static["model_sha256"]
        assert static["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
        fields = exchange["Eingaben"]
        assert len(fields) == static["fields"] == (646, 789)[i]
        assert fields["Allg. Daten - dati generali!E13"] == "KIONOV Hof Wohnen " + label
        assert fields["Objektdaten - dati dell'oggetto!G18"] == 0
        assert fields["Objektdaten - dati dell'oggetto!F13"] == 4
        v = static["values"]
        close(v["heat"], (4178.700926178, 4378.179253307)[i])
        close(v["cool"], (4612.705946386, 2523.153969976)[i])
        close(v["hot_water"], 2237.526151810)
        assert v["rating"] == ("A0", "A")[i] and v["summer"] == ("Non soddisfatto", "Soddisfatto")[i]
        with (dest / "Methodenvergleich.csv").open(encoding="utf-8-sig", newline="") as f:
            heading, *rows = csv.reader(f, delimiter=";")
        assert len(heading) == 21 and len(rows) == 2
        for row, key in zip(rows, ("heat", "cool")):
            assert len(row) == len(heading) and row[0] == label
            close(float(row[3].replace(",", ".")), v[key])
            assert bool(row[4]) == references and row[9] == static["input_sha256"]
            if year:
                assert int(row[2]) == expected
                close(float(row[5].replace(",", ".")), h[key])
                close(float(row[19].replace(",", ".")), h[key] - v[key])
            else:
                assert all(not row[idx] for idx in (2, 5, 7, 8, 11, 16, 17, 18, 19, 20))
        print("BP-HOUSE", label, expected, "4 OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("study", type=Path)
    parser.add_argument("static", type=Path)
    parser.add_argument("--year", action="store_true")
    parser.add_argument("--references", action="store_true")
    opts = parser.parse_args()
    check(opts.study, opts.static, opts.year, opts.references)
