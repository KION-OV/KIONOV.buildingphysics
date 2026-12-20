"""Audit solar projections, module links, monthly and service balances.

The synthetic roof values are computed independently from the example's
dimensions. The optional Excel comparison uses the actual saved cells.
"""
import argparse
from collections import Counter
import csv
import hashlib
import json
import math
from pathlib import Path
import xml.etree.ElementTree as ET
from zipfile import ZipFile

SHEET = "Solaranlage - Impianti solari"


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def eq(x, y):
    assert math.isclose(float(x), y, rel_tol=1e-10, abs_tol=1e-7), (x, y)


def excel(path, report, data):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == report["source_sha256"]
    assert report["annual_complete"] and not report["deviations"] and not report["extra"]
    checks = Counter(r["cell"] for r in report["results"] if r["equal"])
    with ZipFile(path) as book:
        links = {e.attrib["Id"]: e.attrib["Target"] for e in ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))}
        sheet, = [e for e in ET.fromstring(book.read("xl/workbook.xml")).find("{*}sheets") if e.attrib["name"] == SHEET]
        link = links[sheet.attrib["{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"]]
        xml = ET.fromstring(book.read(link.lstrip("/") if link.startswith("/") else "xl/" + link))
        cells = {c.attrib["r"]: c for c in xml.findall(".//{*}c")}
        for addr, value in data["values"].items():
            node = cells[addr]
            assert node.find("{*}f") is not None, addr
            assert checks[SHEET+"!"+addr] == 1, (addr, checks[SHEET+"!"+addr])
            raw = node.findtext("{*}v")
            if isinstance(value, str):
                assert (raw or "") == value
            else:
                eq(raw, value)
        for addr, value in data["inputs"].items():
            if value is not None:
                eq(cells[addr].findtext("{*}v"), value)


def xy(p):
    return complex(p["x"], p["y"])


def drawing(t, layout, idx, pdf, pv_area=None):
    if pv_area is None:
        pv_area = [25., 27.5][idx]
    folder = t/"Solaranlagen"
    key = "KH-29-1"
    sheet, = read(folder/"Solaranlagen.json")
    assert sheet["code"] == key and sheet["rows"] == rows(folder/(key+".csv"))
    items = read(folder/"KIONOV.plan"/(key+".json"))["items"]
    links = read(folder/(key+"-IDs.json"))
    ids = {i["id"]: i for i in items}
    assert len(items) == len(ids) and all(i["kind"] == "line" for i in items)
    assert ids.keys() == {i["item"] for i in links}
    if pdf:
        import ezdxf
        doc = ezdxf.readfile(folder/(key+".dxf"))
        audit = doc.audit()
        assert not audit.errors and not audit.fixes
        assert {"PV-01", "ST-02"} <= {q.dxf.text for q in doc.modelspace().query("TEXT")}
        assert doc.layers.get("KH-RIDGE").dxf.linetype == "KH-DASH"
        with pdf.open(t/"KlimaHaus.pdf") as book:
            page, = [p.get_text() for p in book if key in p.get_text() and "PV-01" in p.get_text()]
            assert "ST-02" in page and "95,3296" in page
    assert len([r for r in sheet["shapes"] if r["layer"] == "KH-RIDGE"]) == 1
    counts = Counter()
    dimensions = Counter()
    rectangles = []
    for group in layout["fields"]:
        layer = "KH-"+group["id"][:2]
        assert any(q.get("text") == group["id"] and q.get("role") == layer for q in links)
        shapes = [r for r in sheet["shapes"] if r["layer"] == layer
                  and r["key"].startswith("solar/" + group["id"] + "/")]
        counts[layer] += len(shapes)
        if pdf:
            assert group["id"] in page
            assert group["id"] in {q.dxf.text for q in doc.modelspace().query("TEXT")}
        assert len(shapes) == group["count"]
        total = 0.
        for shape in shapes:
            ring = [xy(p) for p in shape["points"]]
            assert len(ring) == 4 and shape["closed"]
            assert all(-.16-1e-7 <= z.real <= 12.16+1e-7 and -.16-1e-7 <= z.imag <= 8.16+1e-7 for z in ring)
            assert all((z.real if idx else z.imag) <= (5.98 if idx else 3.98)+1e-7 for z in ring)
            assert all(z.real < 8.18 or z.imag >= 1.82 for z in ring)
            # Both synthetic roofs, modules and dormers are aligned with the axes.
            # Check the whole module rectangle, including its 20 mm roof setback.
            for other in rectangles:
                assert any(max(axes(z) for z in a) <= min(axes(z) for z in b) + 1e-7
                           for a, b in ((ring, other), (other, ring))
                           for axes in (lambda p: p.real, lambda p: p.imag))
            rectangles.append(ring)
            for hole in layout["roof"]["dormers"]:
                corners = [xy(p) for p in hole]
                assert any(max(axes(z) for z in a) + .02 <= min(axes(z) for z in b) + 1e-7
                           for a, b in ((ring, corners), (corners, ring))
                           for axes in (lambda p: p.real, lambda p: p.imag))
            total += abs(sum((a.conjugate()*b).imag for a, b in zip(ring, ring[1:]+ring[:1]))) / 2
            edges = [ids[i["item"]] for i in links if i["layer"] == layer and i["source"] == shape["key"]]
            assert len(edges) == 4
            for i, line in enumerate(edges):
                assert abs(xy(line["a"]).conjugate()-ring[i]) < 1e-7
                assert abs(xy(line["b"]).conjugate()-ring[(i+1) % len(ring)]) < 1e-7
            if pdf:
                lines = [q for q in doc.modelspace().query("POLYLINE") if q.dxf.layer == layer]
                assert any(q.is_closed and len(q.vertices) == 4
                           and all(abs(complex(v.x, v.y)-r) < 1e-6 for v, r in zip(q.points(), ring))
                           for q in lines)
        eq(total, group["projected_m2"])
        m = group["module"]
        eq(total, m["width"] * m["length"] * group["count"] * math.cos(math.radians(35)))
        dimensions[layer] += total
    assert counts == Counter(r["layer"] for r in sheet["shapes"] if r["layer"] in ("KH-PV", "KH-ST"))
    for layer, actual in dimensions.items():
        eq(actual, (pv_area if layer == "KH-PV" else 2*1.02*2.25)*math.cos(math.radians(35)))


def roof(p, t, idx, s, pdf):
    area = 12.36*8.36-4*2
    inputs = s["inputs"]
    eq(inputs["J40"], area)
    assert s["layout"] == read(t/"Modell.json")["solar"]
    assert s["confirmed"] and s["reference"]
    assert all(v["installation"] == "met" for v in s["layout"]["fields"])
    assert len(rows(p/"Solaranlagen.csv")) == 2
    sources = read(p/"Eingabeplan.json")["Quellen"]
    for cell in "L6 G7 G8 G9 G10 L35 G40 G41 G42 G43 G44 J40".split():
        assert sources[SHEET+"!"+cell] == "solar"
    assert inputs["G43"] == inputs["G9"] == idx*90
    assert inputs["G10"] == inputs["G44"] == 35
    eq(inputs["G40"], [25, 27.5][idx])
    eq(inputs["G42"], inputs["G40"]*inputs["G41"]/100.)
    assert s["values"]["J41"] == 5 and s["values"]["G45"] == "Soddisfatto"
    assert len(s["limits"]) == idx+1
    for rate, limit in zip([[55], [50, 60]][idx], s["limits"], strict=True):
        eq(limit["required"], area*rate/1000)
        eq(limit["gap"], max(0, area*rate/1000-inputs["G42"]))
        assert not limit["exception"] and limit["outcome"] == ("met" if rate == 50 else "failed")
    drawing(t, s["layout"], idx, pdf)


def monthly(p, data, ledger):
    assert not data["missing"] and not data["issues"]
    assert ledger["verified"]
    vals = data["values"]
    report = {r[0]:r[2] for r in rows(p/"Solarenergie.csv")}
    assert report["verified"] == "true"
    history = rows(p/"Solarmonate.csv")
    assert len(history) == len(data["months"]) == 12
    flows = {f["service"]:{c["index"]:c["kwh"] for c in f["carriers"]} for f in ledger["flows"]}
    solar, cooling, chilled = [], [], []
    details = rows(p/'Solarwaerme.csv') if data['thermal'] else []
    for i, (row, m) in enumerate(zip(history, data["months"], strict=True)):
        assert m["month"] == int(row[0]) == i+1 and row[-1] == "kWh"
        if data["pv"]:
            g, d, x, r, *services = [vals[c+str(51+i)] for c in "NOPQRSTUV"]
            direct = min(g, d)
            eq(sum(services), direct)
            eq(x, g-direct)
            assert -1e-7 <= r <= d-direct+1e-7
            for actual, expected in zip(row[1:12], [g, d, direct, d-direct, x, r, *services], strict=True):
                eq(actual, expected)
        else:
            assert not any(row[1:12])
        if data["thermal"]:
            a, b = [vals[c+str(23+i)] for c in "NO"]
            eq(row[12], a)
            eq(row[13], b)
            q = m["allocation"]
            eq(q["water"]+q["heating"], q["used"])
            assert 0 <= q["chiller"] <= q["requested"]+1e-7
            if not 4 <= i < 9:
                eq(q["chiller"], 0)
                eq(q["cold"], 0)
            solar.append(q["used"])
            cooling.append(q["chiller"])
            chilled.append(q["cold"])
            total = q["used"]+q["chiller"]
            assert total <= a+1e-7 and total <= q["demand"]+q["requested"]+1e-7
            eq(row[14], total)
            for x, y in zip(details[i][1:-1], [a,q["demand"],q["requested"],q["heating"],q["water"],q["chiller"],total,q["cold"]], strict=True):
                eq(x,y)
            if not q["requested"] and math.isclose(q["demand"], b):
                eq(q["used"], min(a,b))
        else:
            assert not any(row[12:15])
    if data["pv"]:
        for c in "NOPQRSTUV":
            eq(vals[c+"63"], sum(vals[c+str(i)] for i in range(51,63)))
        eq(vals["I48"], vals["N63"]-vals["P63"])
        eq(vals["I49"], vals["P63"]-vals["Q63"])
        eq(vals["Q63"], min(vals["P63"], vals["O63"]-vals["I48"]))
        eq(vals["N65"], vals["N63"]/data["inputs"]["G42"])
        for c, service in zip("RSTUV", ["heating", "water", "cooling", "auxiliary", "lighting"]):
            eq(vals[c+"63"], flows[service].get(1,0))
        eq(report["direct"], vals["I48"])
        eq(report["grid"], vals["O63"]-vals["I48"])
    if data["thermal"]:
        eq(vals["I22"], sum(solar))
        eq(vals["I20"], flows["water"].get(0,0))
        eq(vals["I21"], flows["heating"].get(0,0))
        eq(report["thermal"], sum(solar))
        eq(report["thermal_C"], sum(cooling))
        eq(report["chilled"], sum(chilled))
        eq(report["thermal_total"], sum(solar)+sum(cooling))
        eq(sum(cooling), flows["cooling"].get(0,0))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--excel", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--general", action="store_true")
    cli = parser.parse_args()
    pdf = None
    if cli.pdf:
        import fitz as pdf
    for idx, key in enumerate(("V01", "V02")):
        p = cli.folder/"Berechnung"/key
        stat = read(p/"Statik.json")
        data = stat["review"]["solar"]
        assert "solar-check" not in stat["issues"]
        monthly(p, data, stat["review"]["renewables"]["site"])
        if not cli.general:
            assert data["pv"] and data["thermal"] and len(data["values"]) == 174
            roof(p, cli.folder/"Plaene"/key, idx, data, pdf)
        if pdf and (data["pv"] or data["thermal"]):
            with pdf.open(p/"Berechnung.pdf") as book:
                text = " ".join(page.get_text() for page in book)
                assert "Monate in kWh" in text or "Mesi in kWh" in text
                if not cli.general:
                    assert "KH-29-1" in text and ["5,243128", "5,719776"][idx] in text
        if cli.excel:
            excel(cli.excel/key/"KIONOV-Entwurf.xlsm", read(p/"ProCasaClima/Abgleich.json"), data)
        print("BP-SOLAR", key, len(data["values"]), data["values"].get("N63"), data["values"].get("I22"))


if __name__ == "__main__":
    main()
