"""Cross-check Nature 7 readings, thresholds, placement and required coverage."""
import csv
import json
from pathlib import Path
import sys


def load(path):
    return json.loads(path.read_bytes())


def check(results, plans=None):
    total = 0
    for case, n in [("V01", 1), ("V02", 11)]:
        path = results / case
        review = load(path / "Statik.json")["review"]
        readings = review["sound"]
        checks = [x for x in review["checks"] if x["id"].startswith("nature-sound")]
        assert all(q["source"] == "1367" for q in checks)
        status = {x["id"].removeprefix("nature-sound"): x["outcome"] for x in checks}
        assert len(checks) == len(status)
        assert status[""] == "document" and status["-survey"] == "missing"
        assert status["-facades"] == "met"
        assert len(readings) == n
        with (path / "Schallmessungen.csv").open(newline="", encoding="utf-8-sig") as file:
            table = list(csv.reader(file, delimiter=";"))[1:]
        for row, q in zip(table, readings, strict=True):
            i = q["id"]
            assert row[0] == f"M{i}" and row[2:6] == [str(q["floor"]), f'R{q["zone"]}', q["room"], q["unit"]]
            assert row[7] == q["source"] and bool(row[8]) == q["common"]
            assert float(row[13].replace(",", ".")) == q["db"]
            assert row[14] == q["limit"] and bool(row[18]) == bool(q["reasons"])
            assert status[f"-m{i}"] == q["result"] == ("failed" if i == 3 else "met")
            assert status[f"-m{i}-site"] == q["placement"] == ("missing" if i == 8 else "met")
            total += 1
        if n == 1:
            assert "-floor-0" not in status and "-floor-1" not in status
            assert status["-detached"] == "review"
            assert readings[0]["db"] == 40 and readings[0]["limit"] == "≥ 40"
        else:
            assert status["-floor-0"] == status["-source-1"] == "met"
            assert status["-floor-1"] == "missing" and readings[7]["reasons"] == ["exposed"]
            assert readings[2]["limit"] == "≤ 35" and readings[2]["db"] == 36
        if plans:
            from check_klimahaus_nature_plans import sheet
            import fitz
            base = plans / case
            nature = base / "Nature"
            sheets = [q for q in load(nature / "Nature.json") if q["subject"] == "sound"]
            assert [q["code"] for q in sheets] == ["KH-18-0", "KH-18-1"]
            with fitz.open(base / "KlimaHaus.pdf") as pdf:
                for s in sheets:
                    expected = [q for q in readings if q["floor"] == s["floor"]]
                    assert {q["label"] for q in s["shapes"] if q["layer"] == "KH-SOUND"} == {
                        f'R{q["zone"]}' for q in expected}
                    for q, row in zip(expected, s["rows"], strict=True):
                        assert row[:2] == [f'M{q["id"]}', f'R{q["zone"]}']
                        assert row[3] == q["source"]
                        assert float(row[4].split()[0].replace(",", ".")) == q["db"]
                    page = next(page for page in pdf if s["code"] in page.get_text())
                    sheet(nature, page, s)
    print("BP-NATURE-SOUND", total, "readings verified in 2 cases")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else None)
