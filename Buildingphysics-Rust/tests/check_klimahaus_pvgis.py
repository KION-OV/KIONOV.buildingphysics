"""Cross-check the synthetic roof with both fixed-plane JRC PVcalc JSONs.

Use the original Bozen test files. The expected fingerprints prevent an
accidental test against a file from a different run, place or API revision.
"""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path

CASES = (
    ("V01", "su", "579d5d923501e1b33025f809998be0bedc64ccf9eedee5b555da894c0ecf66ab"),
    ("V02", "we", "b0fbbd33b69875900e89d6afac2ee607c56b4d907069ea5a16df13f7dc601ce2"),
)


def eq(x, y):
    assert math.isclose(float(x), y, abs_tol=1e-8, rel_tol=1e-10), (x, y)


def evaluate(cli, key, direction, expected):
    folder = cli.folder/"Berechnung"/key
    review = json.loads((folder/"Statik.json").read_bytes())["review"]
    data = review["solar"]
    raw = (cli.files/f"pvgis-test-{direction}.json").read_bytes()
    source = json.loads(raw)
    c = data["pvgis"]
    assert c["source"]["sha256"] == hashlib.sha256(raw).hexdigest() == expected
    assert c["station"] and c["coordinates"] and c["orientation"] and not c["conflict"]
    eq(c["distance_m"], 0)
    q = c["report"]
    i = source["inputs"]
    o = source["outputs"]
    t = i["location"]
    a = i["mounting_system"]["fixed"]
    d = i["meteo_data"]
    b = i["pv_module"]
    for field in ("kw", "loss", "technology"):
        name = {"kw": "peak_power", "loss": "system_loss"}.get(field, field)
        assert q[field] == b[name]
    assert (q["database"], q["first"], q["last"]) == (d["radiation_db"], d["year_min"], d["year_max"])
    assert q["horizon"] == d["use_horizon"]
    assert (q["mounting"], q["azimuth"], q["tilt"]) == (a["type"], a["azimuth"]["value"], a["slope"]["value"])
    assert (q["lat"], q["lon"], q["elevation"]) == (t["latitude"], t["longitude"], t["elevation"])
    eq(data["inputs"]["G43"], q["azimuth"])
    eq(data["inputs"]["G44"], q["tilt"])
    months = o["monthly"]["fixed"]
    assert [r["month"] for r in months] == list(range(1,13))
    energies = [r["E_m"] for r in months]
    assert energies == q["months"]
    annual = o["totals"]["fixed"]["E_y"]
    assert abs(math.fsum(energies)-annual) <= .0650001
    eq(q["annual"], annual)
    kw = b["peak_power"]
    specific = annual/kw
    eq(q["specific"], specific)
    checks = [r for r in review["checks"] if r["id"] == "pv-resource"]
    assert len(checks) == 1 and checks[0]["outcome"] == "met" and checks[0]["source"] == "pvgis", checks
    assert specific > 900 and all(not r["exception"] for r in data["limits"])
    assert [(r["nature"], r["outcome"]) for r in data["limits"]] == (
        [(False, "failed")] if key == "V01" else [(False, "met"), (True, "failed")]
    )
    v = data["values"]
    if key == "V02":
        assert v["N65"] < 900
    with (folder/"PVGIS.csv").open(encoding="utf-8-sig", newline="") as stream:
        values = list(csv.reader(stream, delimiter=";"))[1:]
    assert len(values) == 13
    for pos, (row, energy) in enumerate(zip(values, energies+[annual], strict=True)):
        if pos < 12:
            assert int(row[0]) == pos + 1
        else:
            assert row[0] in ("Jahr", "Anno")
        local = v["N"+str(51+pos)]/data["inputs"]["G42"]
        ref = energy/kw
        for found, wanted in zip(row[1:11], (energy, kw, ref, local, local-ref, q["lat"], q["lon"],
                                             q["azimuth"], q["tilt"], 0.), strict=True):
            eq(found, wanted)
        assert row[12] == expected and row[11]
    if cli.pdf:
        import fitz
        with fitz.open(folder/"Berechnung.pdf") as book:
            page, = [p.get_text() for p in book if "PVGIS kWh/kWp" in p.get_text() and "1.3.7 kWh/kWp" in p.get_text()]
            assert expected in "".join(page.split())
            assert q["database"] in page and str(round(specific, 2)).replace(".", ",") in page.replace(".", "").replace(" ", "")
    print("BP-PVGIS", key, q["database"], specific, v["N65"])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("files", type=Path)
    parser.add_argument("--pdf", action="store_true")
    cli = parser.parse_args()
    for case in CASES:
        evaluate(cli, *case)


if __name__ == "__main__":
    main()
