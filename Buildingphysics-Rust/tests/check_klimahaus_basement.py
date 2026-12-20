"""Checks for the two synthetic cases in examples/klimahaus_keller.rs."""
from collections import Counter
import json
import math
from pathlib import Path
import sys


def read(path):
    return json.loads(path.read_bytes())


def close(value, target):
    assert math.isclose(value, target, abs_tol=1e-8), (value, target)


def check(folder, plans=None):
    for case in ("V01", "V02"):
        warm = case == "V01"
        root = folder / case
        raw = read(root / "Statik.json")
        assert not any(key.startswith("ground-") or key == "bridge-ground" for key in raw["issues"])
        fields = read(root / "Eingabeplan.json")["Eingaben"]
        sheets = raw["review"]["ground"]
        row = 24 if warm else 29
        assert len(sheets) == 1 + warm and all(g["matched"] for g in sheets)
        for g in sheets:
            close(g["area"],g["link"]["area"])
            close(g["conductance"],g["area"] * g["u"] * g["factor"])
        floor = sheets[0]
        def value(c):
            return fields[f"calc boden-terr(det)!{c}{row}"]
        detail = floor["link"]
        assert detail["over_basement"] != warm and detail["detail"] == row
        area = 88 + 40 * .18 + 4 * .18**2
        close(floor["area"], area)
        close(value("C"), 41.44)
        close(value("K"), 1)
        close(floor["conductance_with_bridges"],floor["conductance"] + floor["uncorrected"])
        close(floor["characteristic"],2 * area / value("C"))
        close(floor["hg"],floor["hg_water"])
        assert floor["hg"] > 0 and 0 < floor["bridge_conductance"] < floor["uncorrected"]
        obj = "Objektdaten - dati dell'oggetto!"
        close(fields[obj+"F9"], (1 + warm) * area)
        close(fields[obj+"F12"], 215.3591 + (233.8536 if warm else 0))
        joints = raw["review"]["joints"]["rows"]
        below = [q for q in joints if q["ground"]]
        assert len(joints)==(87 if warm else 64)
        assert all(q["row"]==row and q["psi"]==1 for q in below)
        close(sum(q["metres"] for q in below), value("L"))
        close(floor["uncorrected"],value("L"))
        if warm:
            wall = sheets[1]
            assert wall["link"]["wall"] and len(wall["link"]["keys"]) == 6
            assert set(wall["link"]["keys"]) == set(detail["buried_walls"])
            close(wall["area"],41.44 * (3.33 + .496))
            close(wall["u"],value("F"))
            close(value("G") + value("H"), .13)
            close(value("L"),116.)
            assert Counter(q["kind"] for q in below)==dict(ground=11,corner=5,reentrant=1,slab=11,partition=6)
        else:
            assert all(any(i > 5 for i in q["zones"]) for q in joints)
            assert all(q["kind"]=="slab" and q["unheated"] for q in below)
            assert len(below)==11
            close(value("E"),233.8536)
            close(detail["basement_air"],value("E"))
            close(value("L"),40)
        path=root/"ProCasaClima/Abgleich.json"
        if path.exists():
            proof=read(path)
            readings=[v for v in proof["results"] if v["id"].startswith("ground-")]
            assert len(readings)==(16 if warm else 12) and all(v["equal"] for v in readings)
            assert proof["annual_complete"] and proof["deviations"]==0 and not proof["extra"]
        if plans:
            import fitz
            from check_klimahaus_nature_plans import sheet
            base=plans/case/"Erdreich"
            drawing,=read(base/"Erdreich.json")
            assert drawing["code"] == ("KH-21-0" if warm else "KH-21-1")
            with fitz.open(plans/case/"KlimaHaus.pdf") as pdf:
                page=next(pg for pg in pdf if drawing["code"] in pg.get_text())
                sheet(base,page,drawing)
            close(float(drawing["rows"][-1][3].replace(",", ".")),area)
            close(float(drawing["rows"][-1][4].replace(",", ".")),value("C"))
        print("BP-BASEMENT",case,detail["area"],len(below),value("L"),floor["hg"])


if __name__=="__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv)>2 else None)
