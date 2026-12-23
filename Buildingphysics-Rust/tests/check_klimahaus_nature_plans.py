"""Cross-check Nature tables, drawings and identifiers for the two-storey test house."""
from collections import Counter
import csv
import math
from pathlib import Path
import sys

import ezdxf
import fitz

from check_klimahaus_plans import check_native, read


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))


def num(s):
    return float(s.split()[0].replace(",", "."))


def sheet(root, page, data):
    code = data["code"]
    shapes = data["shapes"]
    assert {q["floor"] for q in shapes} == {data["floor"]}
    assert rows(root / (code + ".csv")) == [data["header"], *data["rows"]]
    text = " ".join(page.get_text().split())
    assert code in text and data["title"] in text
    for row in data["rows"]:
        assert all(cell in text for cell in row), (code, row)
    labels = Counter(q["label"] for q in shapes if q["label"])
    assert all(k in text for k in labels), (code, labels, text)
    doc = ezdxf.readfile(root / (code + ".dxf"))
    audit = doc.audit()
    assert not audit.errors and not audit.fixes
    drawing = doc.modelspace()
    assert Counter(t.dxf.text for t in drawing.query("TEXT")) == labels
    for line, shape in zip(drawing.query("POLYLINE"), shapes, strict=True):
        assert line.is_closed == shape["closed"] and line.dxf.layer == shape["layer"]
        for p, q in zip(line.points(), shape["points"], strict=True):
            assert math.hypot(p.x - q["x"], p.y - q["y"]) < 1e-6
    items = read(root / "KIONOV.plan" / (code + ".json"))["items"]
    links = read(root / (code + "-IDs.json"))
    check_native(items, links, shapes, False)
    ink = {(r["text"], r["source"], r["role"]) for r in links if r["layer"] == "KH-ID"}
    expected = {(q["label"], q["key"], q["layer"]) for q in shapes if q["label"]}
    assert ink == expected, (code, ink ^ expected)


def check(folder, dop=False, details=False):
    if not details:
        assert not (folder / "Plaene/V01/Nature").exists()
    if details:
        assert not dop
        variant(folder, "V01", False, True)
    variant(folder, "V02", dop, details)


def variant(folder, code, dop, details):
    base = folder / "Plaene" / code
    result = folder / "Berechnung" / code
    root = base / "Nature"
    data = read(root / "Nature.json")
    assert [s["code"] for s in data] == ["KH-15-0", "KH-15-1", "KH-16-0", "KH-16-1", "KH-17-0"]
    with fitz.open(base / "KlimaHaus.pdf") as doc:
        assert len(doc) == (37 if details else 22)
        for index, value in enumerate(data, 25 if details else 17):
            sheet(root, doc[index], value)
        if dop:
            assert "TEST-DOP-23" in doc[17].get_text()
    report = read(result / "Statik.json")["review"]
    model = read(base / "Modell.json")
    areas = {s["id"]: s for s in model["surfaces"] if s["boundary"] == "ground"}
    soil = {q["label"]: q["key"] for q in data[4]["shapes"] if q["layer"] == "KH-SOIL"}
    assert len(soil) == len(areas) == len(data[4]["rows"]) == 5
    for zone, _, key, _, area in data[4]["rows"]:
        assert areas[key]["zone"] == soil[zone]
        assert abs(num(area) - areas[key]["area_m2"]) < 0.000501
    unit, = report["flows"]
    assert unit["outcome"] == ("met" if details and code == "V02" else "failed")
    if details:
        expected = 160.0 if code == "V01" else 176.0
        assert math.isclose(unit["volume_m3"], 439.6031)
        assert math.isclose(unit["demand_m3h"], 0.4 * unit["volume_m3"])
        assert unit["design_m3h"] == expected
        assert unit["devices"] == {"1": expected}
        assert math.isclose(unit["air_change"], expected / unit["volume_m3"])
        states = {c["id"]: c["outcome"] for c in report["checks"]}
        assert states["nature-light-3"] == states["nature-light-u1"] == "met"
        assert states["nature-light-report"] == states["nature-vent-report"] == "document"
        assert states["nature-radon-zone"] == states["nature-radon-contact"] == "met"
        assert states["nature-radon-project"] == "document"
    rooms = []
    for plan in data[2:4]:
        (key, names, vol, demand, design), = plan["rows"]
        assert key == "U1"
        for cell, field in zip((vol, demand, design), ("volume_m3", "demand_m3h", "design_m3h")):
            assert abs(num(cell) - unit[field]) < 0.00501
        ids = names.split(", ")
        rooms.extend(ids)
        assert sorted("U1-" + z for z in ids) == sorted(
            q["label"] for q in plan["shapes"] if q["layer"] == "KH-AIR")
    assert sorted(rooms) == ["R" + str(z) for z in unit["zones"]] and len(rooms) == 9
    room, = report["light_rooms"]
    assert [(q["key"], q["label"]) for plan in data[:2] for q in plan["shapes"]
            if q["layer"] == "KH-DAY"] == [(room["id"], "R3")]
    assert not data[1]["rows"] and len(data[0]["rows"]) == 3
    assert sum(q["layer"] == "KH-WINDOW" for plan in data[:2] for q in plan["shapes"]) == 15
    parts = rows(result / "Tageslichtfenster.csv")[1:]
    area = 0.
    for values, pane, entry in zip(parts, room["windows"], data[0]["rows"], strict=True):
        assert values[:3] == ["0", room["room"], f'F-{pane["window"]}']
        assert entry[:2] == ["R3", values[2]]
        for k, prop in [(3, "width_m"), (4, "height_m"), (5, "sill_m"), (6, "leaves"),
                        (7, "frame_mm"), (8, "geometric_m2"), (10, "applied_m2")]:
            assert math.isclose(num(values[k]), pane[prop], abs_tol=0.000001)
        assert abs(num(entry[-1]) - num(values[10])) < 0.000501
        if dop and pane["window"] == 23:
            assert values[11] == "TEST-DOP-23" and values[6] == "2" and "DoP" in entry[-1]
            assert num(values[10]) == num(values[9]) == 5.85
        else:
            assert not values[9] and not values[11] and values[8] == values[10]
        area += num(values[10])
    assert math.isclose(area, room["glass_m2"])
    assert math.isclose(area, 9.5442 if dop else 9.8948)
    print("Nature verified across 5 sheets, 9 rooms, 15 windows, 5 ground surfaces", round(area, 4))


if __name__ == "__main__":
    check(Path(sys.argv[1]), "--dop" in sys.argv, "--details" in sys.argv)
