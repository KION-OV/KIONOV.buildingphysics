"""Independently verify Nature 2026 water inputs, case totals and evidence boundaries."""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile


def load(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def eq(x, y):
    if isinstance(y, str):
        assert x == y, (x, y)
    elif y is None:
        assert x in ("", None), x
    else:
        assert math.isclose(float(str(x).replace(",", ".")), y, abs_tol=1e-8), (x, y)


def reference(p, file, b):
    report = load(p/"ProCasaClima"/"Abgleich.json")
    assert hashlib.sha256(file.read_bytes()).hexdigest() == report["source_sha256"]
    assert report["annual_complete"] and not report["deviations"] and not report["extra"]
    names = Counter(r["cell"] for r in report["results"] if r["equal"])
    with ZipFile(file) as z:
        rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
        targets = {v.attrib["Id"]: v.attrib["Target"] for v in rels}
        book = ET.fromstring(z.read("xl/workbook.xml"))
        tab = next(v for v in book.findall(".//{*}sheet") if v.attrib["name"] == "Wkw-idrico")
        key = next(v for k, v in tab.attrib.items() if k.endswith("}id"))
        xml = ET.fromstring(z.read("xl/" + targets[key]))
        cells = {c.attrib["r"]: c for c in xml.iterfind(".//{*}c")}
        for addr, value in b["values"].items():
            assert names["Wkw-idrico!" + addr] == 1, addr
            assert cells[addr].find("{*}f") is not None, addr
            eq(cells[addr].findtext("{*}v"), value)


def check(root, index, mode, refs=None, pdf=False, parcel=False):
    key = f"V0{index+1}"
    p = root/"Berechnung"/key
    result = load(p/"Statik.json")
    review = result["review"]
    b = review["water"]
    values = b["values"]
    inputs = b["inputs"]
    checks = {q["id"]: q["outcome"] for q in review["checks"] if q["id"].startswith("nature-water")}
    assert not b["errors"] and not b["unused"]
    planning = mode == "planning"
    if planning:
        assert parcel and result["example"]
        plan = load(p/"Eingabeplan.json")["Eingaben"]
        assert plan["Allg. Daten - dati generali!E13"] == "KIONOV Hof Bilanz " + "AB"[index]
    assert b["dwelling"] and b["confirmed"] is (not planning) and b["use_kind"] == 4
    assert inputs["I41"] == 350 and inputs["I45"] == 783 and values["I40"] == 4
    assert checks["nature-water-days"] == checks["nature-water-use"] == "met"
    assert checks["nature-water-data"] == ("review" if parcel else "document")
    assert bool(b.get("parcel")) == parcel
    assert sum(c.get("from_parcel", False) for c in b["checks"]) == (6 if parcel else 0)
    assert len(b["checks"]) >= 39 and all(t["equal"] for t in b["checks"])
    assert checks["nature-water-balance"] == "met"
    assert len(values) >= 105
    if refs:
        reference(p, refs/key/"KIONOV-Entwurf.xlsm", b)
    totals = {r[0]:r[2:] for r in rows(p/"Wasserbilanz.csv")}
    for addr, value in (inputs | values).items():
        eq(totals[addr][0], value)
    for check in b["checks"]:
        eq(totals[check["cell"]][1], check["expected"])
        assert totals[check["cell"]][2] == "="
    near = mode == "boundary"
    shifted = near and index == 1
    paved = 27.0 if shifted else 32.0
    roof = 12.36 * 8.36 - 4.0 * 2.0
    patches = [420.0 - roof - 30.0 - paved, 30.0, roof, paved]
    runoff = [0.1, 0.1, 0.95, 0.8]
    surface = rows(p/"Befestigungen.csv")
    assert len(surface) == len(b["surfaces"]) == 4
    for n, (s, csv_row, area, factor) in enumerate(zip(b["surfaces"], surface, patches, runoff)):
        assert s["row"] == int(csv_row[0]) == n+14 and s["state"] == "met"
        eq(csv_row[3], area)
        eq(csv_row[4], factor)
        eq(csv_row[5], area * factor)
        eq(s["sealed"], area * factor)
    eq(values["I6"], 420.0)
    net = sum(a * f for a, f in zip(patches, runoff))
    eq(values["I7"], net)
    eq(values["I8"], net/420.0)
    domestic = not near and index == 1
    eq(values["Q47" if domestic else "Q46"], roof*.95*.783)
    eq(values["Q43" if domestic else "Q45"], paved*.8*.783)
    eq(values["I64"], 0 if domestic else paved*.8*.783)
    eq(values["I66" if domestic else "I65"], roof*.95*.783)
    eq(values["I67"], 33.6 if domestic else 0)
    eq(values["I68"], 16.8 if domestic else 0)

    fixtures = rows(p/"Sanitaer.csv")
    assert len(fixtures) == len(b["fixtures"]) == 5
    low = [6, 18 if near else 8, 6, 9, 6]
    standard = [12, 18, 12, 12, 12]
    for i, (q, entry) in enumerate(zip(b["fixtures"], fixtures)):
        row = 52+i
        assert int(entry[0]) == q["row"] == row and q["kind"] == i+1
        assert int(entry[2]) == q["count"] == [2,2,2,1,2][i]
        assert q["state"] == "met"
        assert entry[16] == f"nature-water-product-{row}"
        assert checks[entry[16]] == "document"
        eq(entry[7], low[i])
        eq(entry[8], low[i])
        eq(q["rate"], low[i])
        use = [1,5,2,2,4][i] * 4 * 350/1000
        eq(entry[9], use * low[i])
        eq(entry[10], use * standard[i])
        if near:
            assert not q["declaration"] and q["product"] == "missing"
        else:
            assert q["product"] == "review"
            eq(entry[13], low[i])
            assert entry[12] == q["declaration"]["name"]
            assert q["declaration"]["dual"] is (True if i == 4 else None)
    for col in "IJ":
        eq(values[col+"62"], sum(values[col+str(i)] for i in range(52,57)))
        total = sum(values[col+str(i)] for i in range(71,77))
        eq(values[col+"79"], total)
        eq(values[col+"80"], total*1000/(4*350))
    ratio = (1 - values["I79"]/values["J79"])*100
    eq(b["improvement_pct"], ratio)
    eq(b["displayed_pct"], ([31,30] if near else [53,63])[index])
    eq(values["B83"], b["displayed_pct"] / 100)
    assert (ratio < 30) == shifted
    assert checks["nature-water-ratio"] == ("review" if shifted else "met")
    assert checks["nature-water"] == ("review" if shifted or planning else "met")
    assert checks["nature-water-input"] == ("missing" if planning else "review")
    if pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as file:
            pages = [page.get_text() for page in file]
            first = next(t for t in pages if "Wkw-idrico I79" in t)
            assert f"{ratio:.4f}".replace(".", ",") in first
            assert ("Rundung" in first or "arrotondamento" in first) == shifted
            assert any("Wasserbilanz.csv" in t for t in pages)
            titles = ("Nature · Grundstück und Sanitärdaten", "Nature · Lotto e sanitari")
            details, = [t for t in pages if any(title in t.splitlines() for title in titles)]
            assert "95,3296" in details and "…" not in first+details
            assert "Bidet" in details and "WC" in details
    print("BP-WATER",key,mode,len(values),len(b["checks"]),round(ratio,5),b["displayed_pct"],checks["nature-water"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--mode", choices=["model", "boundary", "planning"], default="model")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--parcel", action="store_true")
    args = parser.parse_args()
    for i in range(2):
        check(args.folder, i, args.mode, args.reference, args.pdf, args.parcel)
