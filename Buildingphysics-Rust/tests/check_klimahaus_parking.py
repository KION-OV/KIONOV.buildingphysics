"""Audit statutory parking and building areas without the rounded workbook target."""
import argparse
import csv
import json
import math
from pathlib import Path


def eq(x, y):
    assert math.isclose(float(x), y, abs_tol=1e-8, rel_tol=1e-10), (x, y)


def evaluate(cli, key):
    p = cli.folder/"Berechnung"/key
    review = json.loads((p/"Statik.json").read_bytes())["review"]
    data = review["solar"]
    r = data["parking"]
    a = key == "V01"
    assert r["year"] == 2030
    assert (r["scope"], r["outcome"]) == (("joint", "met") if a else ("separate", "failed"))
    assert not r["conflict"] and not r["exception"] and r["joint_permitted"]
    assert r["input"]["included"] == (not a)
    assert r["input"]["joint"] == a
    # Gross exterior polygon of the example minus its open corner.
    area = 95.3296
    parking = 20 if a else 14
    extra = 1.25 if a else .6
    model = data["inputs"]["G42"]
    only = model if a else model-extra
    total = only+extra
    density = 55 if a else 50
    building = area*density/1000
    target = parking*.05
    installed = total if a else extra
    due = (building if a else 0)+target
    gap = max(0, due-installed)
    expected = (area, density, building, parking, target, model, only, extra, total, due, installed, gap)
    fields = ("building_area", "density", "building_required", "input.area_m2", "parking_required",
              "model_kw", "building_kw", "input.kw", "total_kw", "required", "installed", "gap")
    with (p/"Parkplatz.csv").open(encoding="utf-8-sig", newline="") as stream:
        values = list(csv.reader(stream, delimiter=";"))[1:]
    assert len(values)==19 and all(len(row)==3 for row in values)
    assert [row[1] for row in values[1:6]] == ["1",str(int(not a)),str(int(a)),"1","1"]
    for field, row, number in zip(fields, values[6:-1], expected, strict=True):
        eq(r["input"][field.split(".")[1]] if "." in field else r[field], number)
        eq(row[1], number)
    assert values[-1][1]==""
    law = data["limits"][0]
    assert not law["nature"] and law["joint"] == a
    eq(law["peak"], total if a else only)
    eq(law["required"], due if a else building)
    assert law["outcome"] == "met"
    if not a:
        nature = data["limits"][1]
        assert nature["nature"] and not nature["joint"]
        eq(nature["peak"], total)
        eq(nature["required"], area*.06)
    states = {c["id"]:c["outcome"] for c in review["checks"]}
    assert states["pv"] == law["outcome"] and states["parking-power"] == r["outcome"]
    assert states["parking-roof"] == "document"
    if a:
        assert states["parking-energy"] == "document"
    if cli.pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as book:
            page, = [t for t in (p.get_text() for p in book)
                     if "Art. 4.4 d" in t and "ProCasaClima" in t and "G42" in t and "50 W" in t]
            assert ("6,243128" if a else "0,700000") in page
    print("BP-CARPORT", key, model, only, extra, installed, due, r["outcome"])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pdf", action="store_true")
    cli=parser.parse_args()
    for key in ("V01","V02"):
        evaluate(cli, key)


if __name__ == "__main__":
    main()
