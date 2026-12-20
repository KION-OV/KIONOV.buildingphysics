"""Check global costs, dated renewal events and eligibility for cost comparison.
Only the optional reference check uses the user's external Excel results.
"""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter, defaultdict
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

PRICES = "Daten-Dati"
CAPITAL = "Investition-Investimento"
OPERATING = "Betrieb-Esercizio"
COST = "Gesamtkosten-Costi globali"


def eq(a, b):
    if b is None:
        assert a in (None, ""), (a, b)
    else:
        assert math.isclose(float(a), float(b), rel_tol=1e-9, abs_tol=1e-7), (a, b)


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def excel(path, report, data):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == report["source_sha256"]
    assert report["annual_complete"] and not report["deviations"] and not report["extra"]
    checks = Counter(r["cell"] for r in report["results"] if r["equal"])
    groups = defaultdict(dict)
    for name in ("values", "inputs"):
        for key, value in data[name].items():
            sheet, addr = key.split("!")
            groups[sheet][addr] = (name == "values", value)
    with ZipFile(path) as book:
        strings = [''.join(t.text or '' for t in s.findall('.//{*}t'))
                   for s in ET.fromstring(book.read('xl/sharedStrings.xml'))]
        rels = ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))
        links = {e.attrib["Id"]: e.attrib["Target"] for e in rels}
        sheets = ET.fromstring(book.read("xl/workbook.xml")).find("{*}sheets")
        for sheet in sheets:
            title = sheet.attrib["name"]
            if title not in groups:
                continue
            link = links[sheet.attrib["{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"]]
            xml = ET.fromstring(book.read(link.lstrip("/") if link.startswith("/") else "xl/" + link))
            cells = {c.attrib["r"]: c for c in xml.findall(".//{*}c") if c.get("r")}
            for addr, (formula, value) in groups.pop(title).items():
                key = title + "!" + addr
                if addr not in cells:
                    assert value is None and not formula, key
                    continue
                node = cells[addr]
                if formula:
                    assert node.find("{*}f") is not None, key
                    assert checks[key] == 1, (key, checks[key])
                val = node.findtext("{*}v")
                if isinstance(value, str):
                    if node.get("t") == "s":
                        val = strings[int(val)]
                    assert val == value, (key, val, value)
                else:
                    eq(val, value)
        assert not groups


def ledger(b):
    capital = {v["row"]: v for v in b["items"]}
    prices = b["inputs"] | b["values"]

    def get(addr):
        return prices[f"{PRICES}!{addr}"]

    horizon = int(get("E20"))
    assert horizon == b["years"] and horizon in [5, 10, 15, 20, 25, 30]
    discount = (1 + get("E21")) / (1 + get("E22"))
    change = 1 + get("E26")
    eq(b["real_rate"], 1 / discount - 1)
    events = defaultdict(list)
    terminal = []
    for row, item in capital.items():
        sheet = lambda col: prices[f"{CAPITAL}!{col}{row}"]
        amount, years = sheet("F") * sheet("G"), int(sheet("I"))
        assert years == item["years"] and years in (10, 15, 20, 25, 30, 40, 50, 75, 100)
        eq(item["total"], amount)
        for year in range(0, horizon + 1, years):
            events[year].append((row, amount, amount*change**year))
        # Last purchase at or before the horizon, not the next replacement.
        terminal.append(-amount*change**year * (1-(horizon-year)/years))
    paid = carried = 0.
    assert len(b["calendar"]) == horizon + 1
    for yr, event in enumerate(b["calendar"]):
        assert event["year"] == yr
        assert sorted(event["positions"]) == sorted(v[0] for v in events[yr])
        purchases = sum(v[2] for v in events[yr])
        residual = sum(terminal) if yr == horizon else 0
        eq(event["base"], sum(v[1] for v in events[yr]))
        eq(event["purchases"], purchases)
        eq(event["residual"], residual)
        eq(event["discount"], discount**yr)
        eq(event["present"], (purchases+residual)*discount**yr)
        if yr:
            paid += purchases*discount**yr
        else:
            eq(purchases, b["initial"])
        carried += event["present"]
    eq(b["owner"], carried)
    eq(b["replacements"], paid)
    eq(b["residual"], sum(terminal)*discount**horizon)
    for it in b["running"]:
        cols = [prices.get(f"{OPERATING}!{c}{it['row']}") for c in "FGHIJKLMN"]
        assert it["inputs"] == cols
        eq(it["labour"], (cols[5] or 0)*(cols[6] or 0))
        direct = sum((v or 0) for v in cols[:5]+cols[-2:])
        labour_only = it["row"] in (11, 15, 20, 23, 26)
        eq(it["annual"], (0 if labour_only else direct)+it["labour"])
    cash = {v["row"]: v for v in b["lines"]}
    eq(sum(i["annual"] for i in b["running"]),
       sum(cash[j]["base"] for j in [26,27,28,29,30,31,33,34]))
    for j in CASH:
        v = cash[j]
        duration = min(horizon, int(prices.get(f"{PRICES}!E{14 if j == 36 else 17}", 0))) if j in (36,37) else horizon
        series = sum(discount**year for year in range(1, duration+1))
        eq(v["factor"], series)
        eq(v["discount"], discount**horizon)
        growth = 1 if j in (36,37) else v["growth"]
        eq(v["present"], v["base"]*growth*discount**horizon*series)
    eq(b["user"], sum(cash[k]["present"] for k in CASH))
    eq(b["annuity"], b["total"]/sum(discount**y for y in range(1, horizon+1)))
    eq(b["specific"], b["total"]/b["area"])


CASH = (26,27,28,29,30,31,33,34,36,37,39,40,41,42,43)


def check(p, b, summary, flags):
    assert not b["errors"] and len(b["values"]) >= 460
    assert all(c["ok"] for c in b["checks"]), [c for c in b["checks"] if not c["ok"]][:3]
    assert len(b["checks"]) == len(rows(p/"Kostenpruefung.csv")) >= 170
    assert len(b["lines"]) == 29
    params = {r[0]:r[1:] for r in rows(p/"Kostenannahmen.csv")}
    assert set(params) == ({"D"+str(n) for n in [*range(3,13),14,15,17,20,21,22,*range(26,33)]}
                           | {"E14","E17"})
    eq(params["D20"][3], b["years"])
    for row in rows(p/"Kostenstaende.csv"):
        assert len(row) == 8
        key = f"{COST}!K{row[0]}"
        eq(row[-2], b["inputs"].get(key))
    assert len(rows(p/"Gesamtkosten.csv")) == 32
    assert len(rows(p/"Investitionen.csv")) == len(b["items"])
    operating = rows(p/"Betriebskosten.csv")
    assert len(operating) == len(b["running"])
    skipped = set()
    for r, entry in zip(operating, b["running"]):
        assert len(r) == 15 and int(r[0]) == entry["row"]
        if entry["annual"] is not None:
            eq(r[-1], entry["annual"])
        cols = entry["inputs"]
        direct = cols[:5]+cols[-2:]
        if entry["row"] in (11, 15, 20, 23, 26) and any(direct):
            skipped.add(entry["row"])
            eq(r[-2], sum(v or 0 for v in direct))
        else:
            assert r[-2] == ""
    assert {s for s in b["issues"] if s.startswith("excluded-")} == {f"excluded-{r}" for r in skipped}
    lines = rows(p/"Ersatzkalender.csv")
    assert len(lines) == len(b["calendar"])
    for row, year in zip(lines, b["calendar"]):
        eq(row[-1], year["present"])
        assert [int(r) for r in row[1].split()] == year["positions"]
    power = rows(p/"Stromkosten.csv")
    assert len(power) == 65
    for _, _, need, covered, grid, price, cost in power:
        eq(float(need)-float(covered), grid)
        eq(float(price)*float(grid), cost)
    eq(b["total"], b["owner"]+b["user"])
    for key, value in (("N41","owner"), ("O41","user"), ("R45","total")):
        eq(b["values"][f"{COST}!{key}"], b[value])
    if all(s.startswith("excluded-") for s in b["issues"]):
        ledger(b)
    if summary:
        assert len(summary) == 23
        assert summary[2] == str(not b["issues"]).lower()
        eq(summary[16], b["total"])
        if summary[2] == "false" or summary[4] == "false":
            assert summary[-4:] == [""]*4
    if flags.pdf and b["items"]:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as document:
            content = " ".join(page.get_text() for page in document)
            if skipped:
                assert "Ausgelassene Kosten" in content or "Costi esclusi" in content
            for name in ("Kostenvergleich.csv","Ersatzkalender.csv", "Gesamtkosten.csv", "Stromkosten.csv"):
                assert name in content, name


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--general", action="store_true")
    parser.add_argument("--partial", action="store_true")
    parser.add_argument("--all-rows", action="store_true", help="Exercise a filled 135-row operating sheet in A")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", type=Path)
    args = parser.parse_args()
    base = args.folder
    if (base/"Berechnung").is_dir():
        base /= "Berechnung"
    comparison = rows(base/"Kostenvergleich.csv")
    assert len(comparison) == 2
    for idx, key in enumerate(("V01", "V02")):
        p = base/key
        report = read(p/"Statik.json")
        b = report["review"]["economics"]
        assert "economic-check" not in report["issues"], report["issues"]
        check(p,b,comparison[idx],args)
        if args.excel:
            excel(args.excel/key/"KIONOV-Entwurf.xlsm", read(p/"ProCasaClima/Abgleich.json"), b)
            assert comparison[idx][3] == "true"
        if args.partial and idx:
            assert set(b["issues"]) == {"invest-9", "running-56", "duration-14", "duration-17", "calendar"}
            assert "economic-data" in report["issues"] and not b["calendar"]
        if args.all_rows and idx == 0:
            assert len(b["running"]) == 135 and len(b["items"]) == 130
            assert set(b["issues"]) == {f"excluded-{r}" for r in (11, 15, 20, 23, 26)}
            assert "economic-data" in report["issues"]
        if not (args.general or args.partial or args.all_rows):
            assert not b["issues"] and b["years"] == 30
            assert len(b["items"]) == 11 and len(b["running"]) == 4
            assert report["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
            eq(b["total"], (99857.45460745576,116022.52700228101)[idx])
            eq(comparison[idx][21], (0,16165.07239482525)[idx])
        print("BP-COSTS",key,b["years"],len(b["checks"]),b["owner"],b["user"],b["total"])


if __name__ == "__main__":
    main()
