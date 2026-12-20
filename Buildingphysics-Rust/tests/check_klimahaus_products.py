"""Check product-level evidence, linked bonus fields and Nature totals independently."""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

def eq(x, y):
    if y is None:
        assert x is None or x == "", (x, y)
    else:
        assert math.isclose(float(str(x).replace(",", ".")), y, abs_tol=1e-6, rel_tol=1e-9), (x, y)


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def load(path):
    return json.loads(path.read_bytes())


def reference(p, file, checks):
    report = load(p/"ProCasaClima"/"Abgleich.json")
    assert hashlib.sha256(file.read_bytes()).hexdigest() == report["source_sha256"]
    assert report["annual_complete"] and not report["deviations"] and not report["extra"]
    names = Counter(r["cell"] for r in report["results"] if r["equal"])
    with ZipFile(file) as z:
        rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
        targets = {v.attrib["Id"]: v.attrib["Target"] for v in rels}
        book = ET.fromstring(z.read("xl/workbook.xml"))
        tab = next(v for v in book.findall(".//{*}sheet") if v.attrib["name"] == "Nature")
        key = next(v for k, v in tab.attrib.items() if k.endswith("}id"))
        xml = ET.fromstring(z.read("xl/" + targets[key]))
        cells = {c.attrib["r"]: c for c in xml.iterfind(".//{*}c")}
        for check in checks:
            addr = check["cell"]
            assert names["Nature!" + addr] == 1, addr
            assert cells[addr].find("{*}f") is not None, addr
            eq(cells[addr].findtext("{*}v"), check["expected"])



def check(p, args, index):
    m = load(p/"Statik.json")
    review = m["review"]
    b = review["products"]
    f = load(p/"Eingabeplan.json")["Eingaben"]
    items = {q["key"]: q for q in b["positions"]}
    product_rows = rows(p/"Nature-Produkte.csv")
    files = rows(p/"Nature-Belege.csv")
    pts = dict(rows(p/"Nature-Punkte.csv"))
    extras = {key for key in items if "/material/KH-" in key}
    assert len(items) == len(product_rows) == len(b["positions"]) == (34, 45)[index] + len(extras)
    assert len(b["tests"]) == 9
    assert len(pts) == len(b["values"]) == 15
    values = b["values"]
    def point(k):
        eq(pts[k], values[k])
        return values[k]

    for key in values:
        point(key)
    assert b["reconciled"]
    assert bool(b["capped"]) == (point("K43") + point("K47") < -100)
    assert point("K43") <= 0 and point("K47") <= 0
    eq(point("K49"), max(-100, point("K43") + point("K47")))
    eq(point("K53"), point("K34") + point("K49"))
    eq(point("K34"), sum(point(k) for k in ("K26", "K28", "K30")) / 3)
    eq(point("L34"), math.trunc(sum(point(k) for k in ("L26", "L28", "L30")) / 3))
    eq(point("L53"), math.trunc(point("L34") + point("K49")))
    assert not b["unmapped"]
    claimed, documents = {}, {}
    for row in product_rows:
        key = row[0]
        q = items[key]
        for field in q["certificate"] + q["regional"]:
            assert field not in claimed and f[field] is True, field
            claimed[field] = key
        for i, t in zip((10, 11), ("certificate", "regional")):
            assert row[i] == ", ".join(q[t])
        for doc in q["documents"]:
            key_tag = {"certificate": "cert", "epd": "epd", "delivery": "region", "photo": "photo"}[doc["kind"]]
            expected = "nat-" + key_tag + "-" + hashlib.sha256(json.dumps(key).encode()).hexdigest()
            assert doc["id"] == expected, doc
            assert expected not in documents
            documents[expected] = (key, doc["current"], doc["previous"])
    assert len(files) == len(documents)
    assert {row[4]: (row[0], int(row[2]), int(row[3])) for row in files} == documents
    result = {v["id"]: v["outcome"] for v in review["checks"]}
    assert "nature-products" in result and "nature-product-bonus" in result
    if claimed:
        t = b["tally"]
        use_rows = {row[1]: row for row in rows(p/"Nature-Bonusflaechen.csv")}
        assert t["equal"], t
        assert set(use_rows) == set(claimed)
        assert len(t["uses"]) == len(claimed)
        inventory = review["materials"]
        eq(t["envelope"], sum(q["gross"] for q in inventory["surfaces"]))
        areas = Counter()
        counts = Counter()
        for item in t["uses"]:
            field = item["field"]
            key = claimed[field]
            row = use_rows[field]
            assert item["key"] == row[0] == key
            assert row[3] == str(item["count"])
            assert row[5] == str(item["secondary"])
            eq(row[4], item["area"])
            eq(row[6], t["envelope"])
            eq(row[7], -100*item["area"]/t["envelope"])
            sheet, address = field.rsplit("!", 1)
            assert item["regional"] == (address[:2] in ("AS", "AC"))
            if sheet.isdigit():
                surfaces = [q for q in inventory["surfaces"] if q["assembly"] == f[sheet + "!B6"]]
                if item["secondary"]:
                    assert item["count"] == 0 and item["area"] == 0
                    assert item["secondary"] % len(surfaces) == 0
                else:
                    assert item["count"] == len(surfaces)
                    eq(item["area"], sum(q["gross"]-q["openings"] for q in surfaces))
            else:
                assert sheet == "Fenster-finestre"
                parts = [q for q in inventory["entries"] if q["key"] == key]
                assert item["count"] == len(parts)
                eq(item["area"], sum(q["quantity"] for q in parts))
            name = "regional" if item["regional"] else "certified"
            counts[name] += item["count"]
            areas[name] += item["area"]
        for name, count, value in (("certified", "K41", "K43"), ("regional", "K45", "K47")):
            eq(point(count), counts[name])
            eq(point(value), max(-100, -100*areas[name]/t["envelope"]))
            eq(t[name]["points"], point(value))
            eq(t[name]["count"], counts[name])
            eq(t[name]["area"], areas[name])
        eq(t["total"], point("K49"))
        assert result["nature-product-areas"] == "met"
    if not args.general:
        assert not b["unused"]
        expected = (
            {"3!AR18", "3!AR24", "4!AS16"},
            {"2!AR21", "2!AS21", "3!AS24", "6!AR18", "6!AR24",
             "Fenster-finestre!AB23", "Fenster-finestre!AC23"},
        )[index]
        assert set(claimed) == expected
        assert len(files) == (5, 11)[index]
        assert all(current == previous == 0 for _, current, previous in documents.values())
        secondary = {r["field"] for r in t["uses"] if r["secondary"]}
        assert secondary == ({"3!AR24"}, {"2!AR21", "2!AS21", "3!AS24", "6!AR24"})[index]
        for q in items.values():
            expected = {"attachment": "document"} if q["documents"] else {}
            if secondary.intersection(q["certificate"] + q["regional"]):
                expected["secondary"] = "review"
            assert q["issues"] == expected, q
        assert result["nature-products"] == result["nature-product-bonus"] == "document"
        assert result["nature-product-concrete"] == "missing"
        assert result["nature-program"] == result["nature-icc"] == "failed"
        eq(point("K41"), (3, 8)[index])
        eq(point("K45"), (7, 6)[index])
        eq(point("K43"), (-13.18418514342324, -7.897422258635229)[index])
        eq(point("K47"), (-25.465084442530898, -0.9833340822615819)[index])
        eq(point("L53"), (268, 391)[index])
    if args.pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as doc:
            text = " ".join(page.get_text() for page in doc)
            for name in ("Nature-Punkte.csv", "Nature-Produkte.csv", "Nature-Belege.csv", "K41", "K45"):
                assert name in text, name
            assert f'{point("L53"):.2f}'.replace(".", ",") in text
    if args.excel:
        reference(p, args.excel/p.name/"KIONOV-Entwurf.xlsm",
                  [dict(cell=k, expected=v) for k, v in values.items()])
    print("BP-PRODUCTS", p.name, len(items), len(claimed), len(files), point("K49"), point("L53"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--general", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", type=Path)
    options = parser.parse_args()
    base = options.folder
    if (base/"Berechnung").is_dir():
        base /= "Berechnung"
    for idx, code in enumerate(("V01", "V02")):
        check(base/code, options, idx)
