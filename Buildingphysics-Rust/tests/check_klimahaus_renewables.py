"""Audit annual service/carrier balances and the asymmetric FER examples.

The optional local Excel files supply saved results only. The reported
percentages under Annex III are checked independently of their display.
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


def close(x, y):
    assert math.isclose(x, y, rel_tol=1e-10, abs_tol=1e-7), (x, y)


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def excel(path, report, read):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == report["source_sha256"]
    assert report["annual_complete"] and not report["deviations"] and not report["extra"]
    keys = Counter(r["cell"] for r in report["results"] if r["equal"])
    assert len(read) == 826
    with ZipFile(path) as book:
        links = {e.attrib["Id"]: e.attrib["Target"] for e in ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))}
        for sheet in ET.fromstring(book.read("xl/workbook.xml")).find("{*}sheets"):
            name = sheet.attrib["name"]
            if name not in ("CO2", "Energieträger"):
                continue
            relation = sheet.attrib["{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"]
            path = links[relation]
            by_id = ET.fromstring(book.read(path.lstrip("/") if path.startswith("/") else "xl/" + path))
            cells = {c.attrib["r"]: c for c in by_id.findall(".//{*}c")}
            for key, local in read.items():
                tab, addr = key.split("!")
                if tab != name:
                    continue
                assert keys[key] == 1, (key, keys[key])
                cell = cells[addr]
                assert cell.find("{*}f") is not None, key
                raw = cell.findtext("{*}v")
                if isinstance(local, str):
                    assert local == (raw or ""), (key, local, raw)
                elif isinstance(local, bool):
                    assert local == (raw == "1"), key
                else:
                    close(local, float(raw))


def ledger(p, summary):
    flows = rows(p/"Energiedienste.csv")
    carriers = rows(p/"Energietraeger.csv")
    recovery = rows(p/"Rueckgewinnung.csv")
    assert len(flows) == 10 and len(recovery) == 16
    assert [r[1] for r in flows] == list("HCWLA"*2)
    raw = summary["values"]
    assert not summary["missing"]
    count = 0
    for offset, (key, group, rec) in enumerate([("site", "I", 192), ("comparison", "K", 208)]):
        station = summary[key]
        assert station["verified"]
        charges = recovery[8*offset:8*(offset+1)]
        assert [x[4] for x in charges] == ["false"] + ["true"]*7
        assert [x[1] for x in charges] == [f"Energieträger!{k}{rec}" for k in "CDEFGHIJ"]
        v = [float(x[3]) for x in charges]
        close(sum(v[1:]), raw[f"CO2!{group}30"])
        close(v[0], station["recovery"]["exported"])
        nren = ren = kg = 0
        for i, f in enumerate(flows[offset*5:(offset+1)*5]):
            assert f[13] == "true"
            thermal, electric, nr, r, extra, total, pv, grid, co2 = (float(x) for x in f[4:13])
            pieces = [x for x in carriers if x[:2] == f[:2]]
            count += len(pieces)
            for x in pieces:
                assert x[13] == "true"
                end, fn, fr, a, b, t, fc, carbon = (float(y) for y in x[5:13])
                close(end*fn, a)
                close(end*fr, b)
                close(a+b, t)
                close(end*fc, carbon)
                close(end, raw["Energieträger!P"+x[3]])
            solar = sum(float(c[5]) for c in pieces if int(c[3])+12 == int(f[3]))
            if len(f) == 15:
                close(solar, float(f[14]))
            else:
                assert len(f) == 14 and solar == 0
            for col, value in [(5, thermal+electric+solar), (8, nr), (9, r), (12, co2)]:
                close(sum(float(c[col]) for c in pieces), value)
            close(extra, [v[1]+v[4]+v[5], 0, v[2]+v[3]+v[6]+v[7], 0, 0][i])
            close(nr+r+extra, total)
            close(nr, raw[f"CO2!{group}{17+i}"])
            close(r, raw[f"CO2!{group}{25+i}"])
            close(pv, sum(float(c[5]) for c in pieces if int(c[3])+11 == int(f[3])))
            close(grid, sum(float(c[9]) for c in pieces if int(c[3])+1 == int(f[3])))
            nren += nr
            ren += r+extra
            kg += co2
        close(nren, raw[f"CO2!{group}22"])
        close(ren, raw[f"CO2!{group}31"])
        close(nren+ren, raw[f"CO2!{group}34"])
        close(kg+raw[f"CO2!{group}59"], raw[f"CO2!{group}60"])
    assert count == len(carriers)
    return flows


def sample(summary, flows, variant, audit):
    limits = {q["basis"]: q["requirement"] for q in summary["quotas"] if q["requirement"]}
    assert set(limits) == {"thermal", "water"}
    assert summary["public"] and summary["tyrol"]
    assert summary["issues"] == ["program"]
    raw = summary["values"]
    close(raw["CO2!J36"], .80 if variant == "V01" else .81)
    if variant == "V01":
        close(raw["CO2!U29"], .66)
        close(raw["CO2!T29"], .66)
        close(raw["CO2!J39"], .75)
        aux = [audit["indicators"][f"I{row}"] for row in (46, 87, 103, 108, 125)]
        close(sum(aux), float(flows[4][5]))
        allocated = sum(aux[:3])/sum(aux)
        total = sum(float(r[9]) for r in flows[:3]) + allocated*float(flows[4][9])
        entitled = sum(float(r[7])+float(r[8])-float(r[11]) for r in flows[:3])
        entitled += allocated*(float(flows[4][7])-float(flows[4][11]))
        entitled -= raw["Energieträger!H192"]
        water = 100*(raw["CO2!P38"]-float(flows[2][11]))/raw["CO2!P39"]
        joint = 100*entitled/total
        assert water > 65 > joint
        limit = 65
    else:
        close(raw["CO2!U29"], 0)
        close(raw["CO2!T29"], .44)
        close(raw["CO2!J39"], .77)
        assert summary["suggestion"] == "first"
        water = 100*899.98/2000
        joint = 100*(1900+1600+899.98)/(4800+2000+2000)
        assert water < 45 < joint and round(water, 2) == 45
        limit = 45
    for name, result in [("water", water), ("thermal", joint)]:
        close(limits[name]["value"], result)
        assert limits[name]["minimum"] == limit
        assert limits[name]["state"] == ("met" if result >= limit else "failed")
    return water, joint

def check(path, local=None, pdf=False, example=True):
    if (path/"Berechnung").is_dir():
        path /= "Berechnung"
    for variant in ["V01", "V02"]:
        p = path/variant
        result = json.loads((p/"Statik.json").read_bytes())
        audit = result["review"]
        summary = audit["renewables"]
        flows = ledger(p, summary)
        rates = rows(p/"Erneuerbare.csv")
        assert [x[0] for x in rates] == ["W", "H+C+W", "H+C", "H+C+W+L+A"]
        for q, x in zip(summary["quotas"], rates):
            if float(x[5]) > 0:
                close(float(x[6]), float(x[4])*100/float(x[5]))
            if x[10]:
                close(float(x[10]), float(x[9])*100/(float(x[7])+float(x[8])))
            if q["requirement"]:
                close(float(x[13]), q["requirement"]["minimum"])
        if local:
            comparison = json.loads((p/"ProCasaClima"/"Abgleich.json").read_bytes())
            excel(local/variant/"KIONOV-Entwurf.xlsm", comparison, summary["values"])
        checked = []
        if example:
            assert result["example"]
            assert result["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
            checked = sample(summary, flows, variant, audit["supply"])
            for index, value in enumerate(checked):
                close(value, float(rates[index][12]))
                wanted = summary["quotas"][index]["requirement"]["state"]
                check_id = ("national-dhw", "national-all")[index]
                assert next(x["outcome"] for x in audit["checks"] if x["id"] == check_id) == wanted
        if pdf:
            import fitz
            with fitz.open(p/"Berechnung.pdf") as document:
                pages = [page.get_text() for page in document]
            part = next(text for text in pages if "Rueckgewinnung.csv" in text)
            assert "Energiedienste.csv" in part
            part = next(text for text in pages if "Erneuerbare.csv" in text)
            assert "H+C+W" in part and "CO2!J36" in part
            for value in checked:
                assert f"{value:.4f}".replace(".", ",") in part
        print("BP-RENEWABLES", variant, len(summary["values"]), *(round(n, 6) for n in checked))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("path", type=Path)
    parser.add_argument("--excel", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--general", action="store_true")
    args = parser.parse_args()
    check(args.path, args.excel, args.pdf, not args.general)
