"""Cross-check CAD levels, assigned assemblies and normalized exterior dimensions."""
import argparse
import csv
import json
import math
from pathlib import Path


def eq(a, b):
    if b is None:
        assert a in (None, ""), (a, b)
    else:
        assert math.isclose(float(str(a).replace(",", ".")), b, abs_tol=.000001), (a, b)


def read(path):
    return json.loads(path.read_bytes())


def check(folder, variant, mode, pdf=False):
    key = f"V0{variant+1}"
    p = folder / "Berechnung" / key
    t = folder / "Plaene" / key
    report = read(p/"Statik.json")
    model = read(t/"Modell.json")
    dims = report["review"]["dimensions"]["rows"]
    check_state, = [c for c in report["review"]["checks"] if c["id"] == "plan-dimensions"]
    assert check_state["source"] == "1327" and check_state["section"] == "A.3 / A.4"
    with (p/"Planmasse.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        header, *table = list(csv.reader(stream, delimiter=";"))
    assert len(header) == 15
    columns = ["base_mm", "added_mm", "full_mm", "model_mm", "used_mm", "pitch_deg",
               "vertical_mm", "model_delta_mm", "used_delta_mm"]
    by_id = {(int(r[0]), r[1]): r for r in table}
    assert len(by_id) == len(table)
    states = {}
    for q in dims:
        assert q["elements"] and q["base_mm"] is not None
        eq(q["full_mm"], q["base_mm"] + q["added_mm"])
        if q["model_mm"] is not None:
            eq(q["model_delta_mm"], q["full_mm"] - q["model_mm"])
        if q["used_mm"] is not None and not (q["manual"] and q["kind"] == "foundation"):
            eq(q["used_delta_mm"], q["full_mm"] - q["used_mm"])
        if q["kind"] not in ("wall", "partition"):
            eq(q["vertical_mm"], q["used_mm"]/math.cos(math.radians(q["pitch_deg"])))
        for item in q["elements"]:
            row = by_id.pop((q["floor"], item))
            assert row[3] == q["product"] and row[9] == str(int(q["manual"]))
            for index, name in zip([4,5,6,7,8,10,11,12,13], columns, strict=True):
                eq(row[index], None if index == 10 and q["kind"] != "roof" else q[name])
            assert states.setdefault(q["state"], row[14]) == row[14]
    assert not by_id
    original = mode != "aligned"
    assert (check_state["outcome"] == "review") == original
    assert (check_state["outcome"] == "met") == (not original)
    assert ("slab-difference" in model["exterior"]["issues"]) == original
    slab, = [q for q in dims if q["kind"] == "slab"]
    assert slab["product"] == f"GD0{variant+1}@" + ("1" if original else "2")
    eq(slab["model_mm"], 330)
    eq(slab["used_mm"], 330)
    eq(slab["base_mm"], [340., 325.][variant] if original else 330.)
    eq(slab["model_delta_mm"], [10., -5.][variant] if original else 0.)
    assert slab["state"] == ("difference" if original else "model")
    roof, = [q for q in dims if q["kind"] == "roof"]
    actual = [486., 330.2][variant]
    extra = 22. if mode == "ventilated" else 0.
    model_depth = 360 if original else actual
    eq(roof["pitch_deg"], 35.)
    eq(roof["base_mm"], actual)
    eq(roof["added_mm"], extra)
    eq(roof["model_mm"], model_depth)
    eq(roof["used_mm"], model_depth)
    eq(roof["used_delta_mm"], actual+extra-model_depth)
    assert roof["manual"] == original
    assert roof["state"] == ("difference" if original else "model")
    body, = read(t/"KIONOV.plan"/"KH-02-1.json")["cad_ng"]["volumes"]["bodies"]
    eq(1000*body["depth"], model_depth)
    eq(1000*(body["z"]-6.08), roof["vertical_mm"])
    for piece in model["exterior"]["roofs"].values():
        eq(1000*piece["slope"]["top_shift_m"], roof["vertical_mm"])
    for wall in (q for q in dims if q["kind"] == "wall"):
        expected = 18.8 if mode == "ventilated" and wall["product"] == "AW02@1" else 0.
        eq(wall["model_mm"], 360.)
        eq(wall["model_delta_mm"], expected)
    if pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as doc:
            pages = [page.get_text() for page in doc]
            text = " ".join(page for page in pages if "Planmasse.csv" in page or "Planmaße und Aufbauten" in page
                            or "Quote di progetto e stratigrafie" in page)
            assert "Planmasse.csv" in text and "…" not in text
            for q in [slab, roof]:
                assert q["product"] in text
            assert f'{roof["vertical_mm"]:.2f}'.replace(".", ",") in text
    print("BP-MEASURES", mode, key, len(dims), len(table), slab["model_delta_mm"], roof["used_delta_mm"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--mode", choices=["original","aligned","ventilated"], required=True)
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    for v in range(2):
        check(args.folder, v, args.mode, args.pdf)
