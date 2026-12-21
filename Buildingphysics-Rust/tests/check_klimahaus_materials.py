"""Independently verify areas, material orders, replacement cycles and Nature results."""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

WINDOWS = "Fenster-finestre"
DOORS = "Türen-porte"
OUTSIDE = "aussen-ext"
FLOOR = "T-diff"
GROUND = "boden-terr"
KEYS = ("gwp", "process", "ap", "penrt")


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


def takeoff(fields, b):
    # Derive material masses using heat-flow paths in the input, without
    # using the Rust component inventory, parallel branches or CSV totals.
    def table(name):
        return {k.split("!", 1)[1]: v for k, v in fields.items() if k.startswith(name + "!")}

    openings = Counter()
    quantities = Counter()
    cycles = {}
    t = table(DOORS)
    for start, stop, base, sheet in [(15, 45, 6, OUTSIDE), (62, 92, 53, FLOOR)]:
        for i in range(start, stop + 1):
            if f"D{i}" not in t:
                continue
            idx = base + int(t[f"D{i}"][1:])
            area = t[f"C{i}"] * t[f"F{i}"] * t[f"G{i}"]
            openings[sheet, t[f"E{i}"]] += area
            key = f"{DOORS}!K{idx}"
            quantities[key] += area
            cycles[key] = fields[key]

    t = table(WINDOWS)
    for i in range(47, 198):
        if f"D{i}" not in t:
            continue
        glass, frame, spacer = [int(t[f"{k}{i}"][1:]) + j
                                 for k, j in zip("DEF", (7, 22, 37))]
        n, width, height = (t[f"{k}{i}"] for k in "CHI")
        openings[OUTSIDE, t[f"G{i}"]] += n * width * height
        trim = 2 * t[f"J{frame}"] / 100
        a, h = width - trim, height - trim
        assert min(a, h) > 0
        for idx, q in [(glass, a*h), (frame, width*height-a*h), (spacer, 2*(a+h))]:
            key = f"{WINDOWS}!N{idx}"
            quantities[key] += n*q
            cycles[key] = t[f"N{glass}"]

    surfaces = {v["field"]: v for v in b["surfaces"]}
    net = Counter()
    for source, last in [(OUTSIDE, 107), (FLOOR, 38), (GROUND, 38)]:
        t = table(source)
        for i in range(8, last + 1):
            if f"D{i}" not in t:
                continue
            row = surfaces.pop(f"{source}!E{i}")
            host, assembly, gross = (t[f"{k}{i}"] for k in "CDE")
            cut = openings.pop((source, host), 0)
            assert row["assembly"] == assembly and row["id"] == host
            eq(row["gross"], gross)
            eq(row["openings"], cut)
            eq(row["net"], gross-cut)
            net[assembly] += gross-cut
    assert not surfaces and not openings
    eq(sum(net.values()), b["opaque"])
    for sheet in range(1, 31):
        t = table(str(sheet))
        if "B6" not in t or t["B6"] not in net:
            continue
        area = net.pop(t["B6"])
        for layer in "EFGHIJKLMNOP":
            if f"{layer}43" not in t:
                continue
            for r in (35, 37, 39, 41):
                if f"{layer}{r}" not in t:
                    continue
                idx = int(t[f"{layer}{r}"]) + 14
                volume = area*t[f"{layer}43"]/100*t.get(f"S{r}", 100)/100
                key = f"{sheet}!P{idx}"
                quantities[key] += volume*t[f"L{idx}"]
                cycles[key] = fields[key]
    assert not net
    actual = Counter()
    for entry in b["entries"]:
        key, *rest = entry["fields"]
        actual[key] += entry["quantity"]
        eq(entry["applied_years"], cycles[key])
        eq(entry["declared_years"], fields[key])
        for col, field in zip(KEYS, rest):
            eq(entry["factors"][col], fields[field])
    assert set(actual) == set(quantities)
    for key in quantities:
        eq(actual[key], quantities[key])
    return len(quantities)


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


def contributions(p, review):
    b = review["materials"]
    products = review.get("products")
    filename = p/"Umweltbeitraege.csv"
    if not (b["entries"] and b["lifecycle"] and products and products["reconciled"]
            and all(c["equal"] for c in b["checks"])):
        assert not filename.exists(), filename
        return None
    h = b["heated"]
    scores = products["values"]

    def variable(x):
        return (x["penrt"]/20 + x["gwp"] + 200*x["ap"])/(3*h)

    def phase(stage, column):
        x = b[stage]
        norm = (x["penrt"]/h - 1000)/20, x["gwp"]/h + 50, (x["ap"]/h - .3)*200
        for line, v in zip(("26", "28", "30"), norm):
            eq(scores[column+line], v)
        return sum(norm)/3

    def whole(x):
        return math.trunc(round(x, 10))

    first = phase("production", "K")
    raw = phase("lifecycle", "L")
    bonus = max(-100, scores["K43"]+scores["K47"])
    eq(scores["K49"], bonus)
    eq(scores["K34"], first)
    eq(scores["K53"], first+bonus)
    eq(scores["L34"], whole(raw))
    eq(scores["L53"], whole(whole(raw)+bonus))
    groups = {}
    for i, e in enumerate(b["entries"], start=1):
        groups.setdefault(e["product"], []).append(i)
    records = rows(filename)
    assert len(records) == len(groups)
    amounts = []
    for rank, record in enumerate(records, start=1):
        product = record[1]
        members = groups.pop(product)
        assert len(record) == 16 and record[0] == str(rank)
        assert record[2] == str(len(members))
        assert record[15].split(" · ") == list(map(str, members))
        eq(record[3], h)
        stages = []
        for j, stage in enumerate(("production", "lifecycle")):
            totals = {k: math.fsum(b["entries"][i-1][stage][k] for i in members) for k in KEYS}
            for offset, k in enumerate(KEYS):
                eq(record[4+4*j+offset], totals[k])
            stages.append(variable(totals))
        for v, target in zip(record[12:15], (stages[0], stages[1]-stages[0], stages[1])):
            eq(v, target)
        amounts.append(stages[1])
    assert not groups
    assert all(x+1e-8 >= y for x, y in zip(amounts, amounts[1:]))
    eq(math.fsum(amounts)-20, raw)
    return scores["L53"]


def check(p, args, index):
    m = load(p/"Statik.json")
    b = m["review"]["materials"]
    f = load(p/"Eingabeplan.json")["Eingaben"]
    assert b["period"] == 100
    assert "materials-check" not in m["issues"]
    assert not b["problems"], b["problems"]
    eq(b["envelope"], b["opaque"] + b["openings"])
    eq(b["heated"], f["Objektdaten - dati dell'oggetto!F10"])
    detail = rows(p/"Umweltbilanz.csv")
    sites = rows(p/"Umweltflaechen.csv")
    tests = rows(p/"Umweltvergleich.csv")
    assert len(sites) == len(b["surfaces"])
    assert len(detail) == len(b["entries"])
    assert len(tests) == len(b["checks"]) == 10
    for a, record in zip(b["surfaces"], sites):
        assert record[:3] == [a["field"], a["id"], a["assembly"]]
        for x, key in zip(record[3:], ["gross", "openings", "net"]):
            eq(x, a[key])
    icc = contributions(p, m["review"])
    if args.general and not b["lifecycle"]:
        assert b["specific"] is None and b["separate"] is None
        assert not all(q["equal"] for q in b["checks"])
        assert any(not item["lifecycle"] for item in b["entries"])
        print("BP-MATERIALS", p.name, "partial", len(detail))
        return
    total = {k: Counter() for k in ("production", "lifecycle", "separate")}
    count = takeoff(f, b)
    for e, row in zip(b["entries"], detail):
        assert e["key"] == row[0] and e["location"] == row[4] and e["unit"] == row[10]
        eq(row[9], e["quantity"])
        assert row[31] == e["source"] and row[32].split(" · ") == e["fields"]
        for phase, offset, years, mult in [
                ("production", 19, None, None),
                ("lifecycle", 23, "applied_years", "replacements"),
                ("separate", 27, "declared_years", "separate_replacements")]:
            times = 0 if mult is None else math.ceil(100 / e[years])-1
            if mult:
                assert times == e[mult]
            for j, k in enumerate(KEYS):
                first = e["factors"][k]
                repeat = e["factors"]["process"] if k == "gwp" and e["part"] == "layer" else first
                product = e["quantity"]*(first + times*repeat)
                eq(e[phase][k], product)
                eq(row[offset+j], product)
                total[phase][k] += product
    for phase in total:
        for k in KEYS:
            eq(total[phase][k], b[phase][k])
    eq(b["specific"], total["lifecycle"]["gwp"]/b["heated"])
    eq(b["separate_specific"], total["separate"]["gwp"]/b["heated"])
    for c, row in zip(b["checks"], tests):
        assert c["equal"] and c["cell"] == row[0] and row[-1] == "OK", c
        eq(row[3], c["expected"])
        eq(row[4], c["actual"])
        eq(row[5], 0.)
    if not args.general:
        eq(b["envelope"], 382.7692)
        eq(b["specific"], [328.23598263943256, 426.45664756220475][index])
        eq(b["separate_specific"], [335.27862343351933, 408.97523067974436][index])
        groups = [q for q in m["review"]["checks"] if q["id"].startswith("nature-")]
        assert len(groups) == len({v["id"] for v in groups})
        result = {v["id"]: v["outcome"] for v in groups}
        assert result["nature-quantities"] == "met" and result["nature-cycles"] == "review"
        assert result["nature-materials"] == "document" and result["nature-icc"] == "missing"
    if args.pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as doc:
            text = " ".join(page.get_text() for page in doc)
            for name in ("Umweltvergleich.csv", "Umweltbilanz.csv", "Umweltflaechen.csv"):
                assert name in text, name
            assert f'{b["specific"]:.2f}'.replace(".", ",") in text
            if icc is not None:
                assert "Umweltbeitraege.csv" in text and f"ICC {icc:.0f}" in text
                assert ("Größte Einzelbeiträge" in text or "Contributi principali" in text)
                assert f'{b["heated"]:.4f}'.replace(".", ",") in text
                for e in sorted(b["entries"], key=lambda a: a["lifecycle"]["penrt"]/20
                                + a["lifecycle"]["gwp"] + 200*a["lifecycle"]["ap"], reverse=True)[:3]:
                    x = e["lifecycle"]
                    pts = (x["penrt"]/20 + x["gwp"] + 200*x["ap"])/(3*b["heated"])
                    assert f'{pts:.2f}'.replace(".", ",") in text
    if args.excel:
        reference(p, args.excel/p.name/"KIONOV-Entwurf.xlsm", b["checks"])
    print("BP-MATERIALS", p.name, len(sites), len(detail), count, b["specific"], b["separate_specific"])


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
