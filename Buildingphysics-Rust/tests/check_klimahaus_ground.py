"""Verify the synthetic analytical slab against independent geometry and WB-PT."""
from pathlib import Path
import math
import csv
import json
import sys


def close(got, expected):
    assert isinstance(got, (int, float)) and math.isclose(got, expected, abs_tol=1e-8), (got, expected)


def read(path):
    return json.loads(path.read_bytes())


def check(folder, plans=None):
    for case in ("V01", "V02"):
        p = folder / case
        raw = read(p / "Statik.json")
        data = read(p / "Eingabeplan.json")
        fields = data["Eingaben"]
        table = "boden-terr!"
        sheet = "calc boden-terr(det)!"
        assert len(raw["review"]["ground"]) == 1
        g = raw["review"]["ground"][0]
        link = g["link"]
        vent = any(k.endswith("!E19") and k.startswith(sheet) for k in fields)
        row = 19 if vent else 14
        def value(letter):
            return fields[sheet + letter + str(row)]
        if vent:
            close(value("H"), .0015)
            close(value("I"), 2.4)
            close(value("J"), .05 if case=="V01" else .02)
        assert link["row"] == 8 and link["detail"] == row and len(link["keys"]) == 5
        assert set(k for k in fields if k.startswith(table)) == {table + x for x in ["C8", "D8", "E8"]}
        assert fields[table + "D8"] == link["assembly"] == value("B") == "BP BP01@1"
        assert not any(key.startswith("ground-") or key == "bridge-ground" for key in raw["issues"]), raw["issues"]
        assert g["matched"]
        area = 88 + 40 * .18 + 4 * .18**2
        perimeter = 40 + 8 * .18
        for actual in [link["area"], fields[table+"E8"], g["effective_area"]]:
            close(actual, area)
        close(value("C"), perimeter)
        close(value("D"), .36)
        close(value("K"), 1.)
        # The threshold is counted once in WB-PT. The entrance interrupts
        # the slab-edge line, not the footprint perimeter.
        threshold, = [v for v in raw["review"]["joints"]["rows"] if v["kind"] == "threshold"]
        assert threshold["row"] is not None and not threshold["ground"]
        close(threshold["metres"], 1.1)
        close(value("L") + threshold["metres"], 40.)
        close(g["uncorrected"], 38.9)
        close(g["area"],area)
        close(g["conductance"], g["u"] * g["factor"] * area)
        close(g["conductance_with_bridges"], g["conductance"] + 38.9)
        close(g["characteristic"], 2 * area / perimeter)
        assert g["hg"] > 0 and g["hg_water"] > 0
        close(g["depth"], 12.)
        close(g["speed"], 0 if case == "V01" else .00001)
        assert 0 < g["bridge_conductance"] < 40.
        joints = [q for q in raw["review"]["joints"]["rows"] if q["ground"]]
        assert len(joints) == 12 and all(q["row"] == row for q in joints)
        close(sum(q["metres"] * q["psi"] for q in joints), g["uncorrected"])
        for q in joints:
            assert len(set(q["parts"]) & set(link["keys"])) == 1
        if plans:
            model = read(plans / case / "Modell.json")
            envelope = model["exterior"]
            close(sum(envelope["deck_m2"][k] for k in link["keys"]), area)
            close(envelope["bands"]["0"]["gross_m2"], area)
            import fitz
            from check_klimahaus_nature_plans import sheet as verify_plan
            base = plans / case / "Erdreich"
            drawing, = read(base / "Erdreich.json")
            assert drawing["code"] == "KH-21-0"
            with fitz.open(plans / case / "KlimaHaus.pdf") as pdf:
                page = next(pg for pg in pdf if drawing["code"] in pg.get_text())
                verify_plan(base, page, drawing)
            segments = [q for q in drawing["shapes"] if q["layer"] == "KH-PERIM"]
            assert len(segments) == 11
            close(sum(math.dist(*[(p["x"], p["y"]) for p in segment["points"]]) for segment in segments), perimeter)
            assert len(drawing["rows"]) == 6
            close(float(drawing["rows"][-1][3].replace(",", ".")), area)
            close(float(drawing["rows"][-1][4].replace(",", ".")), perimeter)
        with (p / "Erdreich.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            header, data = list(csv.reader(stream, delimiter=";"))
            assert len(header) == len(data) == 26 and data[-1] == "OK"
            close(float(data[6].replace(",", ".")), area)
            close(float(data[15].replace(",", ".")), g["bridge_conductance"])
        path = p / "ProCasaClima" / "Abgleich.json"
        if path.exists():
            proof = read(path)
            readings = [x for x in proof["results"] if x["id"].startswith("ground-")]
            assert len(readings) == 12 and all(x["equal"] for x in readings)
            assert proof["annual_complete"] and proof["deviations"] == 0
        print("BP-GROUND", case, g["effective_area"], g["perimeter"], g["bridge_conductance"])


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv)>2 else None)
