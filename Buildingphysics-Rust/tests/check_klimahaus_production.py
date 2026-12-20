"""Cross-check illumination, cogeneration and cooling directly against static reports and optional Excel drafts."""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter, defaultdict
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

LIGHT = "Beleu-Illumin"
COOL = "Kühlanlagen - Raffrescamento"
HEAT = "Heizanlagen - Riscaldamento"
MONTHS = "monatliche Berechnung"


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
    supplement = data.get("limits", {})
    for addr, value in supplement.items():
        assert addr not in groups[MONTHS]
        groups[MONTHS][addr] = (True, value)
    with ZipFile(path) as book:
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
                    if title == MONTHS and addr in supplement:
                        assert report["cells"]["total"]["changed"] == 0
                    else:
                        assert checks[key] == 1, (key, checks[key])
                if isinstance(value, bool):
                    value = int(value)
                eq(node.findtext("{*}v"), value)
        assert not groups


def limits(p, b, require_pdf=False):
    """Check all summer limits against the exact operands in both monthly series."""
    mode = b["cooling"]
    power, factor, bound, main = {
        1: ("J42", "OX", "OY", "OZ"), 2: ("J51", "PB", "PC", "PD"),
        3: ("J61", "PF", "PG", "PH"), 4: ("J80", "PQ", "PR", "PW"),
        5: ("J95", "QD", "QE", "QF"),
    }[mode]
    source = b.get("limits", {})
    assert source, "Missing monthly capacity operands"
    history = rows(p/"Kaelteleistung.csv")
    assert len(history) == 10
    assert {f"{col}{row}" for col in ("N", factor, bound)
            for start in (162, 180) for row in range(start, start + 5)} == set(source)
    kw = b["inputs"].get(f"{COOL}!{power}")
    for index, row in enumerate(history):
        cell = (162 if index < 5 else 180) + index % 5
        assert len(row) == 16, 'Monthly demand missing'
        assert row[:3] == ["I" if index < 5 else "J", str(index % 5 + 5), str(mode)]
        hours = source[f"N{cell}"]
        coefficient = source[f"{factor}{cell}"]
        cap = source[f"{bound}{cell}"]
        if not kw or coefficient <= 0:
            assert row[-1] == "unavailable" and not any(row[3:-1])
            continue
        assert row[3:5] == [str(cell), power] and row[-1] == "ok"
        assert row[7] == factor and row[9] == bound
        eq(row[5], kw)
        eq(row[6], hours)
        eq(row[8], coefficient)
        eq(row[10], cap)
        eq(cap, kw * coefficient * hours)
        demand, output, gap = [b["values"][f"{MONTHS}!{col}{cell}"] for col in ("OV", main, "QH")]
        eq(row[11], output)
        eq(row[12], gap)
        eq(row[14], demand)
        assert cap >= output - 1e-7
        if mode in (1, 2):
            eq(output, min(cap, demand))
        if mode == 1 and gap > 1e-6 and hours > 0:
            trial = float(row[13])
            assert trial > kw
            eq(trial * 100, round(trial * 100))
            assert trial * hours * coefficient >= demand - 1e-9
            assert (trial - 0.01) * hours * coefficient < demand
        else:
            assert not row[13]
    if require_pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as book:
            content = " ".join(page.get_text() for page in book)
            assert "Kaelteleistung.csv" in content
            if any(row[13] for row in history):
                assert "Rechenprobe J42" in content or "Prova J42" in content


def audit(p, x, flags, idx):
    b = x["review"]["production"]
    assert "production-check" not in x["issues"] and not b["missing"], b["missing"][:3]
    assert all(c["status"] in ("ok", "review") for c in b["checks"]), b["checks"][:9]
    l = b["lighting"]
    def val(sheet, addr):
        k = sheet + "!" + addr
        return b["values"].get(k, b["inputs"].get(k))
    def month(c, r):
        return val(MONTHS, f"{c}{r}")
    def heat(a):
        return val(HEAT, a)
    def cold(a):
        return val(COOL, a)
    def curve(a):
        return val("BHKW", a)
    history = rows(p/"Beleuchtung.csv")
    assert len(history) == 13
    assert len(rows(p/"Erzeugungspruefung.csv")) == len(b["checks"])
    profile = val(LIGHT, "M7")
    source = "AQ" if profile in (1, 2) else "AG"
    standard = [val(LIGHT, f"{source}{m}") for m in range(3, 15)]
    for i, row in enumerate(history):
        k = sum(standard) if i == 12 else standard[i]
        for j, c in enumerate(["M7", "M8", "M11"]):
            eq(row[j+1], val(LIGHT, c))
        eq(row[5], k)
        eq(row[6], k*l["area"])
        eq(row[11], month("QS", 158+i))
    eq(l["leni"], sum(standard))
    eq(l["annual"], sum(month("QS", m) for m in range(158, 170)))
    eq(l["annual"], x["values"]["lighting"])
    eq(l["annual"], l["leni"]*l["area"] if l["manual"] is None else l["manual"])
    eq(history[12][9], l["annual"]/l["area"])
    eq(history[12][8], l["annual"])
    eq(history[12][7], l["manual"])
    if l["carrier"] is not None:
        eq(l["annual"], l["carrier"])
    if b["heating"]:
        profile_data = rows(p/"BHKW.csv")
        assert len(profile_data) == 49
        for n, row in enumerate(profile_data, 14):
            assert int(row[0]) == n and len(row) == 16
            for j, c in enumerate("CDEFGHIJKLMNOPQ"):
                eq(row[j+1], curve(f"{c}{n}"))
        for c in "EFJMNQ":
            eq(curve(c+"63"), sum(curve(c+str(n)) for n in range(14, 63)))
        eq(curve("C7"), heat("J88")*heat("J90")/heat("J89"))
        eq(curve("J63"), heat("I94")+heat("I95"))
        for k in "IJ":
            eq(heat(k+"93"), (heat(k+"94")+heat(k+"95"))*heat("J89")/heat("J90"))
        if not flags.general:
            eq((heat("J94")+heat("J95"))/curve("K10"), curve("J63")/curve("C10"))
    else:
        assert not (p/"BHKW.csv").exists()
    mode = b["cooling"]
    if mode:
        limits(p, b, flags.pdf)
        history = rows(p/"Kaeltemonate.csv")
        assert len(history) == 26
        mapping = {
            1: ("OZ", None, None, "PA", None, None),
            2: ("PD", None, None, "PE", None, None),
            3: ("PH", "PN", "PJ", "PK", "PP", "PI"),
            4: ("PW", "QA", None, None, "QC", "PV"),
            5: ("QF", None, None, "QG", None, None),
        }
        main, backup, electricity, demand, extra, thermal = mapping[mode]
        holes = []
        for k, start, table in (("I", 158, history[:13]), ("J", 176, history[13:])):
            for i, row in enumerate(table):
                assert row[0] == k and int(row[2]) == mode and row[-1] == "kWh"
                if i < 12:
                    assert int(row[1]) == i+1 and int(row[-2]) == int(4 <= i < 9)
                for col, cell in zip(["OV", main, backup, "QH", electricity, demand, extra, thermal], row[3:11], strict=True):
                    eq(cell, month(col, start+i) if col else None)
                    if i == 12 and col:
                        eq(cell, sum(month(col, start+j) for j in range(4, 9)))
                eq(row[3], float(row[4])+float(row[5] or 0)+float(row[6]))
            holes.append(float(table[-1][6]))
            if mode == 3:
                eq(cold(k+"72"), cold(k+"71")/cold(k+"69")*cold("J62")/cold("J63"))
            if mode == 4:
                eq(cold(k+"88"), month("PW", start+12))
                eq(cold(k+"89"), month("QA", start+12))
        assert (max(holes) > 1e-6) == ("cooling-unmet" in x["issues"])
    if not flags.general:
        assert (l["usage"],l["profile"],l["manual"],mode) == [(1,4,None,1),(6,3,3987,3)][idx]
        assert l["profile"] == l["suggested"]
        assert bool(b["heating"]) == (idx == 0)
        assert x["errors"].keys() <= {"gwp_lifecycle"}, x["errors"]
        eq(heat("J89") if idx == 0 else cold("J62"), [32,0.32][idx])
        eq(heat("J90") if idx == 0 else cold("J63"), [56,0.56][idx])
        if idx:
            assert l["leni"]*l["area"] > 2*l["annual"]
    if flags.pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as book:
            content = " ".join(page.get_text() for page in book)
            assert "LENI kWh" in content and "N13" in content
            if mode:
                assert "Kaeltemonate.csv" in content
            if b["heating"]:
                assert "BHKW.csv" in content
    return b


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--general", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", type=Path)
    args = parser.parse_args()
    base = args.folder
    if (base/"Berechnung").is_dir():
        base /= "Berechnung"
    for idx, key in enumerate(("V01", "V02")):
        p = base/key
        b = audit(p, read(p/"Statik.json"), args, idx)
        if args.excel:
            excel(args.excel/key/"KIONOV-Entwurf.xlsm", read(p/"ProCasaClima/Abgleich.json"), b)
        print("BP-PRODUCTION",key,b["heating"],b["cooling"],len(b["values"]),b["lighting"]["annual"])


if __name__ == "__main__":
    main()
