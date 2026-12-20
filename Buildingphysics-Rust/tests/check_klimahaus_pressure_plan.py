"""Cross-check measured and drawn volumes in the two-storey BDT fixture."""
import csv
from math import isclose
from pathlib import Path
import sys
import json


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def verify(actual, expected):
    if isinstance(actual, str):
        actual = float(actual.replace(",", "."))
    assert isclose(actual, expected, abs_tol=0.000001), (actual, expected)


def check(base, plans=None):
    # Axes 12 x 8 m with a recessed 4 x 2 m corner. Wall thickness 0.36 m.
    # The recess keeps its dimensions when all edges are offset equally.
    footprint = (12 - .36) * (8 - .36) - 4 * 2
    for case in ("V01", "V02"):
        result = base / case
        review = read(result / "Statik.json")["review"]
        measurements = review["pressure"]["measurements"]
        schedule = rows(result / "Luftdichtheit-Plan.csv")
        assert all(len(r) == 11 and r[-1] == "1045 · 2.1" for r in schedule)
        assert len(schedule) == len(measurements) + 2
        seen = {}
        for reading in measurements:
            key = "B" + str(reading["id"])
            plan = reading["plan"]
            floors = plan["floors"]
            assert len(floors) == (1 if case == "V01" else 2)
            volume = 0.
            for f in floors:
                level = f["floor"]
                sheet_id = f"KH-19-{level}"
                assert level not in seen
                seen[level] = (key, f)
                height = (3, 2.75)[level]
                assert f["rooms"] == (list(range(1, 6)) if level == 0 else list(range(6, 10)))
                verify(f["height_m"], height)
                points = f["outline"]
                p = [(v["x"], v["y"]) for v in points]
                area = sum(x*w-y*z for (x,y),(z,w) in zip(p,p[1:]+p[:1])) * .5
                verify(area, footprint)
                verify(f["area_m2"], footprint)
                verify(f["volume_m3"], height * footprint)
                volume += height * footprint
                row, = [v for v in schedule if v[:2] == [key, sheet_id]]
                assert row[2] == ", ".join(f"R{i}" for i in f["rooms"])
                for cell, value in zip(row[3:6], (footprint, height, height*footprint), strict=True):
                    verify(cell, value)
                assert not any(row[6:10])
            verify(plan["total_m3"], volume)
            measured = 200 if key == "B1" else 100
            verify(plan["difference_m3"], measured - volume)
            row, = [v for v in schedule if v[0] == key and not v[1]]
            assert not any(row[2:6]) and row[9]
            for cell, value in zip(row[6:9], (volume, measured, measured-volume), strict=True):
                verify(cell, value)
            record, = [v for v in rows(result / "Luftdichtheit.csv") if v[0] == key]
            verify(record[6], measured)
            verify(record[8], float(record[7].replace(",", ".")) / measured)
        assert set(seen) == {0, 1}
        if plans:
            import fitz
            from check_klimahaus_nature_plans import sheet
            root = plans / case / "Luftdichtheit"
            sheets = read(root / "Luftdichtheit.json")
            with fitz.open(plans / case / "KlimaHaus.pdf") as doc:
                for s in sheets:
                    page = next(p for p in doc if s["code"] in p.get_text())
                    sheet(root, page, s)
                    level = s["floor"]
                    key, f = seen[level]
                    boundary, = [x for x in s["shapes"] if x["layer"] == "KH-BDT-IN"]
                    assert boundary["closed"] and boundary["points"] == f["outline"]
                    assert boundary["key"] == f"{key}-IN-{level}"
                    assert "80,9296" in page.get_text()
                    assert any(word in page.get_text() for word in ("Installationsebenen", "cavedi"))
        print("BP-BDT-PLAN", case, len(measurements), "units", round(footprint*5.75, 4), "m³ OK")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv)>2 else None)
