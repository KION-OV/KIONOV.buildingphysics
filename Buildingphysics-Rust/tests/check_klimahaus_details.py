"""Independent connection-to-plan check of the synthetic 1.3.7 details study."""
import csv
import json
import math
import sys
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def check(root, plans=None):
    for case, count in (("V01", 43), ("V02", 48)):
        folder = root / case
        raw = read(folder / "Statik.json")
        review = raw["review"]
        data = review["joints"]
        fields = read(folder / "Eingabeplan.json")["Eingaben"]
        assigned = {q["id"]: q for q in data["rows"]}
        assert len(assigned) == 120
        assert raw["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
        assert data["zone"] == "E" and math.isclose(data["coldest"], -0.5)
        assert len(set(q["place"] for q in data["rows"])) == 120
        assert len(set(q["token"] for q in data["rows"])) == count
        report = rows(folder / "Anschlusspruefung.csv")
        assert len(report) == len(assigned)
        by_id = {q[0]: q for q in report}
        assert len(by_id) == 120
        exterior = {}
        for key, q in assigned.items():
            row = by_id[key]
            assert row[1] == q["detail"] and row[-2:] == [q["token"], q["place"]]
            assert math.isclose(float(row[5].replace(",", ".")), q["metres"], abs_tol=1e-8)
            if q["ground"]:
                assert q["row"] is None and not row[10]
                if case == "V02":
                    assert "ground" in q["reasons"] and q["psi"] == 1
                continue
            assert row[10] == "WB-PT" and int(row[11]) == q["row"]
            assert q["origin"] == ("demo" if case == "V01" else "fallback")
            assert q["psi"] == (0.035 if case == "V01" else 1)
            assert fields["WB-PT!E%d" % q["row"]] == q["psi"]
            exterior[q["row"]] = exterior.get(q["row"], 0) + q["metres"]
        assert len(exterior) == 11
        for line, length in exterior.items():
            assert math.isclose(fields["WB-PT!D%d" % line], length, abs_tol=1e-9)
        assert math.isclose(sum(exterior.values()), 254.55 if case == "V01" else 254.95)
        assert math.isclose(assigned["J-0106"]["minimum"], 12.6)
        assert assigned["J-0106"]["outcome"] == "met"
        assert assigned["J-0120"]["outcome"] == "failed"
        assert len(rows(folder / "Bestandsoeffnungen.csv")) == 16
        window = {q["key"]: q for q in review["openings"]}
        assert {"T-13", "F-23"} <= set(window) and len(window) == 16
        checks = {q["id"]: q["outcome"] for q in review["checks"]}
        assert checks["joint-temperature"] == "failed"
        assert "joint-stale" not in checks
        if case == "V01":
            assert window["F-20"]["retrofit"] and window["F-20"]["outcome"] == "failed"
            assert window["F-18"]["outcome"] == "met"
            assert window["T-13"]["outcome"] == "failed"
            assert assigned["J-0001"]["minimum"] == 9.5
            assert assigned["J-0001"]["outcome"] == "exception"
            assert assigned["J-0001"]["token"] == assigned["J-0010"]["token"]
            assert assigned["J-0010"]["outcome"] == "failed"
            assert assigned["J-0002"]["outcome"] == "failed"
            assert assigned["J-0003"]["outcome"] == "exception"
            assert assigned["J-0004"]["minimum"] is None
        else:
            assert not any(key.startswith("r-seal-") for key in checks)
            assert assigned["J-0001"]["outcome"] == "met"
            assert assigned["J-0002"]["outcome"] == "failed"
            assert assigned["J-0003"]["outcome"] == "review"
            assert "boundaries" in assigned["J-0003"]["reasons"]
            assert assigned["J-0004"]["outcome"] == "review"
        if plans:
            plan = read(plans / case / "Anschluesse" / "Anschluesse.json")
            types = {x["code"]: x for x in plan["details"]}
            assert len(plan["lines"]) == len(assigned)
            assert len(types) == count
            for line in plan["lines"]:
                q = assigned[line["id"]]
                assert line["detail"] == q["detail"]
                assert line["type_hash"] == q["token"] and line["location_hash"] == q["place"]
                assert types[q["detail"]]["psi"] == q["psi"]
                assert line["line"]["metres"] == q["metres"]
        print("BP-DETAILS", case, len(assigned), count, len(window))


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else None)
