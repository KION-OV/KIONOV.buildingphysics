"""Cross-check the synthetic summer cases, their worksheet rows and plan geometry."""
from pathlib import Path
import csv
import json
import math
import sys


def read(path):
    return json.loads(path.read_bytes())


def close(a, b):
    assert math.isclose(a, b, abs_tol=1e-8), (a, b)


def number(n):
    return float(n.replace(",", "."))


def check(calc, plans=None):
    for case in ("V01", "V02"):
        root = calc / case
        static = read(root / "Statik.json")
        assert static["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
        # Read-only Excel 1.3.7, J37 in HWB and KB and J45 in KB.
        heat, cool, specific = {
            "V01": (5199.16973780383, 3339.24433552047, 21),
            "V02": (4515.06098154875, 3605.55553517999, 23),
        }[case]
        close(static["values"]["heat"], heat)
        close(static["values"]["cool"], cool)
        audit = static["review"]
        data = audit["sun"]
        assert data["specific"] == static["values"]["summer_specific"] == specific
        state = {q["id"]: q["outcome"] for q in audit["checks"]}
        plan = read(root / "Eingabeplan.json")
        fields = plan["Eingaben"]
        window = "Fenster-finestre!"
        shade = "Verschattung-ombreggiatura!"
        assert data["official_hdd"] == data["site_hdd"] == 2736 and data["zone"] == "E"
        assert data["limit"] == 15 and data["applicable"] == 9
        entries = data["entries"]
        assert data["configured"] and len(entries) == 15
        by_id = {q["id"]: q for q in entries}
        assert len(by_id) == 15
        with (root / "Sonnenschutz.csv").open(newline="", encoding="utf-8-sig") as file:
            table = list(csv.reader(file, delimiter=";"))[1:]
        for e, line in zip(entries, table, strict=True):
            tag = f'F-{e["id"]}'
            assert tag == fields[window + "B" + str(e["row"])] == line[0]
            assert line[1] == f'R{e["zone"]}' and int(line[2]) == e["row"]
            assert round(e["azimuth"] / 45) % 8 == e["direction"]
            for i, key in enumerate(("g", "closed", "winter", "summer"), 8):
                close(e[key], number(line[i]))
            if e["direction"] == 0:
                assert e["requirement"] == "exception"
        same_frame = ["E", "F"]
        assert all(fields[window + col + "47"] == fields[window + col + "48"] for col in same_frame)
        assert state["sun-all"] == "failed"
        if case == "V01":
            assert data["qualified"] == 4
            assert state["r-cool"] == "failed" and state["sun-f54-m2"] == "document"
            assert fields[shade + "AL7"] == 2 and fields[shade + "L12"] == 3 and fields[shade + "M12"] == 0.1
            assert fields[window + "D47"] != fields[window + "D48"]
            assert fields[window + "K8"] == 0.52 and fields[window + "K9"] == 0.22
            close(by_id[20]["summer"], 0.31242577460799464)
            close(by_id[20]["winter"], 0.37707273702551564)
            close(by_id[56]["summer"], 0.33615355081265)
            for i in [24, 19, 18, 49]:
                q = by_id[i]
                assert q["outcome"] == "met" and q["limit"] == (q["g"] if i == 24 else q["closed"])
            assert by_id[60]["closed"] == 0.1001 and by_id[60]["outcome"] == "failed"
            assert by_id[54]["outcome"] == "failed" and state["sun-f54"] == "exception"
            assert by_id[55]["outcome"] == "failed" and state["sun-f55"] == "exception"
        else:
            assert data["qualified"] == 1
            assert state["summer-cooling"] == "failed" and fields[shade + "AL7"] == 1
            assert by_id[20]["winter_shade"] is False
            assert by_id[24]["winter_shade"] is True
            assert by_id[21]["winter_shade"] is False
            assert fields[shade + "K12"] == fields[shade + "K16"] != fields[shade + "K13"]
            assert by_id[24]["outcome"] == "missing" and "detailed" in by_id[24]["reasons"]
            assert set(by_id[18]["reasons"]) == {"coating", "reflection", "lab"}
            assert by_id[56]["outcome"] == "failed" and by_id[56]["reasons"] == ["outside"]
            assert by_id[49]["g"] == 0.2 and by_id[49]["winter_shade"]
        if plans:
            import fitz
            from check_klimahaus_nature_plans import sheet
            base = plans / case
            folder = base / "Sonnenschutz"
            sheets = read(folder / "Sonnenschutz.json")
            assert [s["code"] for s in sheets] == ["KH-20-0", "KH-20-1"]
            found = []
            projections = {}
            with fitz.open(base / "KlimaHaus.pdf") as doc:
                for s in sheets:
                    page = next(p for p in doc if s["code"] in p.get_text())
                    assert "A.12" in page.get_text()
                    sheet(folder, page, s)
                    for tag, room, *rest in s["rows"]:
                        key = int(tag.split("-")[1])
                        assert room.split()[0] == f'R{by_id[key]["zone"]}'
                        found.append(key)
                    for sh in s["shapes"]:
                        if sh["layer"] in ("KH-SUN", "KH-FIN"):
                            a, b = sh["points"][:2]
                            projections[sh["key"]] = math.hypot(a["x"] - b["x"], a["y"] - b["y"])
            assert sorted(found) == sorted(by_id)
            expected = {"F-20-H": 3, "F-56-L": 3} if case == "V01" else {"F-20-H": 1.25, "F-24-H": 1.71, "F-21-H": 4}
            assert projections.keys() == expected.keys()
            for k, depth in expected.items():
                close(projections[k], depth)
            cmp = read(root / "ProCasaClima/Abgleich.json")
            assert cmp["annual_complete"] and not cmp["extra"] and not cmp["deviations"]
            extra = {q["id"]: q for q in cmp["results"] if q["id"].startswith("sun-f")}
            assert len(extra) == 60 and all(q["equal"] for q in extra.values())
    print("BP-SUN", "15 windows each, detailed / simplified, 4 and 1 eligible systems")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else None)
