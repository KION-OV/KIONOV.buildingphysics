"""Independently reconstruct the demonstration wood takeoff from room surfaces.

The original agency ZIP stays local. Only the displayed densities from the
verified unmodified template are read. Excel, VBA and cached totals are unused.
"""
import argparse
from collections import defaultdict
import csv
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from check_klimahaus_layers import close, inventory, rows

ARCHIVE = "96b81d57e17a798ef7e0c2a0bacab44ca85c98b3894e70f389e0337d4590a7b2"
WORKBOOK = "c251e181ca5ea8ce8c0c4a58daf74d19377560a6a9c6a3c2e1016dfa45a7280f"


def densities(path):
    raw = path.read_bytes()
    if sha256(raw).hexdigest() == ARCHIVE:
        with ZipFile(BytesIO(raw)) as z:
            name, = [name for name in z.namelist() if name.endswith(".xlsm")]
            raw = z.read(name)
    assert sha256(raw).hexdigest() == WORKBOOK
    with ZipFile(BytesIO(raw)) as z:
        page = ET.fromstring(z.read("xl/worksheets/sheet2.xml"))
    numbers = {v.attrib["r"]: v.findtext("{*}v") for v in page.iterfind(".//{*}c")}
    return {i: float(numbers["F"+str(i)]) for i in [17, 21, 34]}


def source(case):
    areas, floors = inventory(case["model"])
    assigned = case["parts"]["assignments"]
    scope = defaultdict(float)
    count = defaultdict(int)
    for position, area in areas.items():
        key = assigned[position], floors[position]
        scope[key] += area
        count[key] += 1
    for (product, floor), area in scope.items():
        obj = case["parts"]["products"][product]
        for no, layer in enumerate(obj["part"]["layers"], 1):
            branches = [(layer["material"], 1.)]
            if other := layer.get("parallel"):
                branches = [(layer["material"], 1.-other["fraction"]),
                            (other["material"], other["fraction"])]
            for path, (mat, fraction) in enumerate(branches, 1):
                key = f"{product}/{floor}/{no}/{path}"
                density = obj["materials"][mat]["rho"]
                thickness = layer["mm"] / 1000
                yield key, (product, floor, mat, no, path, count[product, floor],
                            area, fraction, thickness, density)


def sample_use(product, layer, path):
    # Explicit assumptions for these examples only. Do not select by name.
    if product in ("AW02@1", "AW05@1"):
        return {(2, 1): 34, (3, 1): None, (4, 2): 17,
                (6, 1 if product == "AW02@1" else 2): None}.get((layer, path), 0)
    if product == "IW01@1" and (layer, path) == (3, 2):
        return 17
    if product == "GD02@2":
        return {4: None, 5: 21}.get(layer, 0)
    if product == "DA02@2":
        return {(2, 1): 34, (3, 1): None, (4, 2): 17}.get((layer, path), 0)
    return 0


def check_pdf(folder, name, totals):
    import fitz
    with fitz.open(folder / "Berechnung.pdf") as doc:
        pages = [p for p in doc if name in p.get_text()]
        assert pages, name
        text = " ".join(p.get_text() for p in pages)
        if totals:
            assert all(x in text for x in ("E11", "I48", WORKBOOK, "I45", "I41"))
        for page in pages:
            assert all(page.rect.contains(fitz.Rect(w[:4])) for w in page.get_text("words"))


def check(folder, case, rho, lang, pdf, missing=False):
    data = json.loads((folder/"Statik.json").read_bytes())
    report = data["review"]["wood"]
    assert report["status"] == ("file" if missing else "partial"), report["status"]
    assert not report["confirmed_area"] and report["area_from_model"]
    assert report["entered_kg"] is None and report["delta_kg"] is None
    assert report["unknown"] == [] and report["unassigned"] == []
    a = case["kh_static"]["audit"]
    assert set(a.get("measures", {})).isdisjoint({"wood_kg", "wood_region", "wood_area"})
    area = 2*95.3296
    close(report["area_m2"], area)
    table = rows(folder, "CO2-Tool-Positionen.csv", lambda v: v["key"])
    lookup = dict(source(case))
    assert set(table) == lookup.keys() and len(report["entries"]) == len(lookup)
    total, model, selected, todo, n = 0., 0., 0, 0, 0
    by_product = defaultdict(float)
    volumes = defaultdict(float)
    for e in report["entries"]:
        v = e["line"]
        key = v["key"]
        product, floor, mat, layer, branch, count, m2, fraction, d, density = lookup.pop(key)
        volume = m2 * fraction * d
        assert [v[k] for k in ("product", "floor", "material", "layer", "path", "positions")] == [
            product, floor, mat, layer, branch, count]
        assert v["digest"] == table[key]["digest"] and len(v["digest"]) == 64
        close(v["area_m2"], m2)
        close(v["fraction"], fraction)
        close(v["thickness_m"], d)
        close(v["model_kg"], volume*density)
        for col, value in (("input_m2", m2*fraction), ("volume_m3", volume), ("model_kg", volume*density)):
            close(table[key][col], value)
        row = sample_use(product, layer, branch)
        if row is None:
            todo += 1
            assert key not in a["wood"] and e["state"] == "open"
        elif not row:
            assert a["wood"][key]["treatment"] is None and e["state"] == "omitted"
        else:
            assert v["digest"] == a["wood"][key]["digest"] and e["state"] == "selected"
            selected += 1
            if not missing:
                assert e["row"] == selected+3 == int(table[key]["input_row"])
                volumes[row] += volume
                by_product[row] += volume*density
                total += volume*rho[row]
                model += volume*density
        if not row or missing:
            assert e["row"] is None and e["fields"] is None
            assert not table[key]["input_row"]
        n += 1
    assert not lookup
    assert selected == report["selected"] and todo == report["open"]
    assert n-selected-todo == report["omitted"]
    assert (n, selected, todo) == {"A": (71, 6, 4), "B": (75, 9, 6)}[case["name"]]
    title = {"de": "Holzmengen aus dem Gebäudemodell", "it": "Quantità di legno dal modello"}[lang]
    if pdf:
        check_pdf(folder, title, report["totals"])
    summary, = rows(folder, "CO2-Tool-Wood.csv", lambda v: v["version"]).values()
    tsv = folder / "CO2-Tool-Input-B4.tsv"
    if missing:
        assert not tsv.exists() and not (folder/"CO2-Tool-Materialien.csv").exists()
        assert report["totals"] is None and not summary["installed_kg"]
        print("BP-WOOD-MISSING", case["name"], n, "OK")
        return
    totals = report["totals"]
    assert totals["source"] == summary["sha256"] == WORKBOOK
    close(totals["model_kg"], model)
    close(totals["kg"], total)
    close(totals["kg_m2"], total / area)
    close(summary["installed_kg"], total)
    close(summary["I48_kg_m2"], total/area)
    assert 0 < totals["dry_kg"] < total and totals["co2_t"] > 0
    close(totals["co2_t_m2"], totals["co2_t"] / area)
    batches = rows(folder, "CO2-Tool-Materialien.csv", lambda v: int(v["sheet_row"]))
    assert set(batches) == volumes.keys()
    for m in totals["materials"]:
        row = m["row"]
        close(m["kg"], volumes[row]*rho[row])
        close(m["model_kg"], by_product[row])
        close(batches[row]["E_m3"], volumes[row])
        close(batches[row]["G_kg"], volumes[row]*rho[row])
    with tsv.open("r", encoding="utf-8", newline="") as f:
        lines = list(csv.reader(f, delimiter="\t"))
    assert len(lines) == selected
    for line, entry in zip(lines, (e for e in report["entries"] if e["row"]), strict=True):
        assert len(line) == 7
        v, fields = entry["line"], entry["fields"]
        assert line[1] == v["product"] and int(line[2]) == v["floor"]
        assert [line[i] for i in (0, 3, 4)] == [f[lang] for f in fields]
        close(float(line[5].replace(",", ".")), v["area_m2"]*v["fraction"])
        close(float(line[6].replace(",", ".")), v["thickness_m"])
    print("BP-WOOD", case["name"], n, selected, todo, round(total, 4), round(total/area, 6), "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("study", type=Path)
    parser.add_argument("result", type=Path)
    parser.add_argument("tool", type=Path)
    parser.add_argument("--lang", choices=["de", "it"], default="de")
    parser.add_argument("--missing", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    root = args.result
    if (root / "Berechnung").is_dir():
        root /= "Berechnung"
    body = json.loads(args.study.read_bytes())["data"]
    if isinstance(body, str):
        body = json.loads(body)
    cases = body["project"]["cases"]
    assert [x["name"] for x in cases] == ["A", "B"]
    rho = densities(args.tool)
    for i, case in enumerate(cases, 1):
        check(root/f"V{i:02}", case, rho, args.lang, args.pdf, args.missing)
