"""Cross-check ventilated build-ups, using paths from the input table alone."""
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


def reference(p, file, rows):
    report = load(p/"ProCasaClima"/"Abgleich.json")
    assert hashlib.sha256(file.read_bytes()).hexdigest() == report["source_sha256"]
    assert report["annual_complete"] and not report["deviations"] and not report["extra"]
    names = Counter(r["cell"] for r in report["results"] if r["equal"])
    with ZipFile(file) as z:
        rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
        targets = {v.attrib["Id"]: v.attrib["Target"] for v in rels}
        book = ET.fromstring(z.read("xl/workbook.xml"))
        tabs = {v.attrib["name"]: v for v in book.findall(".//{*}sheet")}
        for q in rows:
            sheet = q["sheet"]
            tab = tabs[sheet]
            key = next(v for k, v in tab.attrib.items() if k.endswith("}id"))
            xml = ET.fromstring(z.read("xl/" + targets[key]))
            cells = {c.attrib["r"]: c for c in xml.iterfind(".//{*}c")}
            assert names[sheet+"!Z19"] == 1, sheet
            assert cells["Z19"].find("{*}f") is not None
            eq(cells["Z19"].findtext("{*}v"), q["program"])
            for part in q["layers"]:
                a = part["field"].split("!")[1]
                flag = a in cells and cells[a].findtext("{*}v") == "1"
                assert flag == part["excluded"], (sheet, a, part)
                t = part["thickness"].split("!")[1]
                eq(cells[t].findtext("{*}v"), part["mm"]/10)


def test_row(fields, q, table, products):
    sheet = q["sheet"]
    d = {k.split("!")[1]: v for k, v in fields.items() if k.startswith(sheet+"!")}
    code = d["AG6"]
    assert q["code"] == code and q["equal"]
    rsi = {1: .13, 2: .13, 3: .1, 4: .1, 5: .17, 6: .17, 7: .1, 8: .1}[code]
    rse = .04 if code % 2 else rsi
    paths = [(j, d.get(f"S{j}", 100)/100) for j in (35, 37, 39, 41)
             if j == 35 or f"S{j}" in d]
    eq(sum(x for _, x in paths), 1)
    cols = [c for c in "EFGHIJKLMNOP" if c+"43" in d]
    active = [c for c in cols if not d.get(f"BA{ord(c) - ord('E') + 15}")]
    def value(c, j, name):
        return d[name+str(int(14+d[f"{c}{j}"]))]
    def thickness(c):
        return d[c+"43"]/100
    def series(j):
        return rsi + rse + sum(thickness(c)/value(c, j, "K") for c in active)
    upper = 1/sum(x/series(j) for j, x in paths)
    lower = rsi+rse+sum(thickness(c)/sum(value(c, j, "K")*x for j, x in paths) for c in active)
    u = 2/(upper+lower)
    error = 100*abs(upper-lower)/(upper+lower)
    program = math.floor(u*1000 + .5)/1000
    eq(q["program"], program)
    r = q["resistance"]
    expected = dict(rsi=rsi, rse=rse, upper=upper, lower=lower, u=u, error_percent=error)
    for k, v in expected.items():
        eq(r[k], v)
    assert q["contiguous"] == (active == cols[:len(active)] and bool(active))
    assert len(q["layers"]) == len(cols)
    mm = sum(thickness(c)*1000 for c in active)
    for i, (c, a) in enumerate(zip(reversed(cols), q["layers"]), 1):
        field = f"{sheet}!BA{15+len(cols)-i}"
        t = f"{sheet}!{c}43"
        assert a["field"] == field and a["thickness"] == t
        assert a["excluded"] == (c not in active)
        assert a["extra"] == ("/material/KH-" in a["key"])
        assert a["key"] in products
        assert not a["extra"] or a["excluded"]
        mass = thickness(c)*sum(value(c, j, "L")*x for j, x in paths)
        eq(a["kg_m2"], mass)
        eq(a["mm"], thickness(c)*1000)
        row = table.pop(field)
        assert row[:7] == [q["key"], str(int(code)), sheet, str(i), t, field, a["name"]]
        for x, y in zip(row[7:20], [thickness(c)*1000, mass, int(a["excluded"]), int(a["extra"]),
                                     mm, rsi, rse, upper, lower, u, program, u-program, error]):
            eq(x, y)
        assert row[20] == a["key"]
    return len(cols) - len(active)



def check(p, args, index):
    m = load(p/"Statik.json")
    s = m["review"]["cladding"]
    assert not m["errors"]
    fields = load(p/"Eingabeplan.json")["Eingaben"]
    items = rows(p/"Schichtgrenzen.csv")
    table = {r[5]: r for r in items}
    assert len(items) == len(table) and all(len(r) == 21 for r in items)
    products = {r["key"] for r in m["review"]["products"]["positions"]}
    assert len(s["rows"]) == (4, 5)[index]
    out = extra = 0
    manual = False
    for q in s["rows"]:
        out += test_row(fields, q, table, products)
        extra += sum(r["extra"] for r in q["layers"])
        manual |= q["manual"]
    assert not table and manual == args.manual
    if args.manual:
        assert "cladding-manual" in s["problems"]
    else:
        assert not s["problems"] and all(q["contiguous"] for q in s["rows"])
        assert "bonus-score" not in m["issues"]
        assert extra == ((2, 1)[index] if args.extra else 0)
        assert out == (2, 4)[index]+extra
        assert m["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
        eq(fields["Objektdaten - dati dell'oggetto!G18"], 0)
        eq(m["values"]["heat"], (3856.902926160074, 4469.902270156509)[index])
        eq(m["values"]["cool"], (5100.280322910286, 2827.3657082253817)[index])
        specific = ((334.2710032522262, 434.8639094893472) if args.extra else
                    (328.23598263943256, 426.45664756220475))
        eq(m["review"]["materials"]["specific"], specific[index])
    if args.excel:
        reference(p, args.excel/p.name/"KIONOV-Entwurf.xlsm", s["rows"])
    if args.pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as doc:
            text = " ".join(page.get_text() for page in doc)
            assert "Schichtgrenzen.csv" in text
            for q in s["rows"]:
                if q["code"] % 2 == 0 or q["manual"]:
                    assert q["key"] in text
                    assert f'{q["resistance"]["u"]:.5f}'.replace(".", ",") in text
    print("BP-CLADDING", p.name, len(s["rows"]), len(items), out, extra, manual)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--extra", action="store_true")
    parser.add_argument("--manual", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", type=Path)
    options = parser.parse_args()
    base = options.folder
    if (base/"Berechnung").is_dir():
        base /= "Berechnung"
    for idx, code in enumerate(("V01", "V02")):
        check(base/code, options, idx)
