"""Cross-check a local project/XLSX report using the original XML data."""
import argparse
import csv
import hashlib
import json
import math
import posixpath
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path


def values(path):
    docs = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    with zipfile.ZipFile(path) as book:
        def xml(name):
            return ET.fromstring(book.read(name))

        strings = []
        if "xl/sharedStrings.xml" in book.namelist():
            strings = ["".join(t.text or "" for t in s.iterfind(".//{*}t"))
                       for s in xml("xl/sharedStrings.xml")]
        files = {r.attrib["Id"]: r.attrib["Target"] for r in xml("xl/_rels/workbook.xml.rels")}
        data, faults = {}, {}
        tabs = xml("xl/workbook.xml").findall(".//{*}sheet")
        for tab in tabs:
            name = tab.attrib["name"]
            source = files[tab.attrib[f"{{{docs}}}id"]]
            root = xml(posixpath.normpath(posixpath.join("xl", source)).lstrip("/"))
            for c in root.iterfind(".//{*}c"):
                assert c.find("{*}f") is None
                address = name + "!" + c.attrib["r"]
                kind = c.get("t", "n")
                raw = c.findtext("{*}v")
                if kind == "inlineStr":
                    raw = "".join(t.text or "" for t in c.iterfind(".//{*}t"))
                if raw is None:
                    continue
                if kind == "e":
                    faults[address] = raw
                elif kind == "s":
                    data[address] = strings[int(raw)]
                elif kind == "n":
                    data[address] = float(raw)
                elif kind == "b":
                    data[address] = raw in ("1", "true")
                else:
                    data[address] = raw
        return len(tabs), data, faults


def same(x, y):
    if isinstance(x, bool) or isinstance(y, bool):
        return x is y
    if isinstance(x, (int, float)) and isinstance(y, (int, float)):
        return math.isclose(x, y, rel_tol=1e-10, abs_tol=1e-8)
    return x == y


def check(directory, xlsx, source=None, fixture=None):
    info = json.loads((directory / "Exportvergleich.json").read_bytes())
    audit = info["audit"]
    rows = info["rows"]
    assert info["schema"] == "kionov.klimahaus.export-check/1"
    assert all(len(info[k]) == 64 for k in ("input_sha256", "template_sha256", "model_sha256"))
    assert hashlib.sha256(xlsx.read_bytes()).hexdigest() == audit["sha256"]
    tabs, data, faults = values(xlsx)
    assert tabs == {"launcher": 16, "excel": 17}[audit["layout"]]
    assert data["Daten!C2"] == audit["project"]
    assert faults == audit["errors"]
    assert {r["xlsx"]: r["error"] for r in rows if r["status"] == "error"} == faults
    by_id = {r["model"]: r for r in rows if r["model"] is not None}
    assert sorted(by_id) == sorted(list(audit["cells"]) + list(audit["type_labels"]) + audit["unmapped"])
    assert len(by_id) == audit["fields"] and len(audit["cells"]) == audit["compared"]
    assert sum(r["model"] is not None for r in rows) == len(by_id)
    if source:
        plan = json.loads((source / "Eingabeplan.json").read_bytes())
        assert set(plan["Eingaben"]) == set(by_id)
        for key, value in plan["Eingaben"].items():
            assert same(value, by_id[key]["original"]), key
        static = json.loads((source / "Statik.json").read_bytes())
        for key in ["variant", "template_sha256", "input_sha256", "model_sha256"]:
            assert static[key] == info[key], key
    with (directory / "Exportvergleich.csv").open("r", encoding="utf-8-sig", newline="") as f:
        csv_rows = list(csv.reader(f, delimiter=";"))[1:]
    assert len(csv_rows) == len(rows)
    different = set()
    for r, line in zip(rows, csv_rows, strict=True):
        key, loc, status = r["model"], r["xlsx"], r["status"]
        assert len(line) == 10 and line[0] == (key or "") and line[1] == (loc or "")
        assert line[2] and line[3] and line[7] == r.get("error", "")
        if loc is None:
            assert status == "unmapped" and key in audit["unmapped"]
            continue
        if status != "error":
            assert same(data.get(loc), r["sent"]), (loc, r["sent"], data.get(loc))
        if key is None:
            assert status in ("additional", "error")
            if status == "additional":
                different.add("+" + loc)
            continue
        if status == "error":
            assert loc in faults
            different.add(key)
            continue
        if key in audit["type_labels"]:
            assert key.endswith("!P6") and loc == audit["type_labels"][key] and r.get("decoded")
            assert isinstance(r["sent"], (int, float))
            equal = same(r["original"], r["decoded"])
            assert status == ("decoded" if equal else "different")
        else:
            assert loc == audit["cells"][key]
            equal = same(r["original"], r["sent"])
            assert status == ("equal" if equal else "missing" if r["sent"] is None else "different")
        if not equal:
            different.add(key)
    assert different == set(audit["different"])
    if fixture == "home":
        assert tabs == 16 and faults == {"Costi-Benefici!B546": "#N/A"}
        assert data["Daten!C2"] == f"KIONOV Hof Wohnen {info['variant']}"
        assert type(data["Daten!C53"]) in (int, float) and data["Daten!C53"] == 0
        assert by_id["Objektdaten - dati dell'oggetto!G18"]["xlsx"] == "Daten!C53"
        assert not different and not audit["unmapped"]
        assert len(by_id) == (646 if info["variant"] == "A" else 789)
    if fixture in ("kwk", "costs", "network", "electric", "nature", "r"):
        area = by_id["Solaranlage - Impianti solari!J40"]
        assert area["xlsx"] == "Solaranlage - Impianti solari!C19"
        assert area["status"] == "missing" and same(area["original"], 95.3296)
        assert faults == {"Costi-Benefici!B546": "#N/A"}
        assert by_id["Daten-Dati!D22"]["status"] == "unmapped"
    if fixture in ("nature", "r"):
        first = info["variant"] == "A"
        use = "Objektdaten - dati dell'oggetto!J6"
        assert tabs == 16 and same(data["Wkw-idrico!E3"], 95.3296)
        assert set(audit["unmapped"]) == {"Daten-Dati!D22", use}
        assert set(audit["different"]) == {"Solaranlage - Impianti solari!J40"}
        assert by_id[use]["original"] is first and same(by_id["Daten-Dati!D22"]["original"], 0.039)
        assert type(data["Daten!C53"]) is float and data["Daten!C53"] == 0
        assert len(by_id) == (1034 if first else 1283) + (17 if fixture == "r" else 0)
        intervention = by_id["Objektdaten - dati dell'oggetto!J8"]
        assert intervention["status"] == "equal" and intervention["sent"] == (3 if fixture == "r" else 1)
    if fixture in ("kwk", "network", "electric"):
        assert tabs == 16 and same(data["Wkw-idrico!E3"], 95.3296)
        heat = "Heizanlagen - Riscaldamento!"
        use = "Objektdaten - dati dell'oggetto!J6"
        omitted = {"Daten-Dati!D22", use}
        assert by_id[use]["original"] is (fixture == "electric")
        assert data[heat + "C97"] is (fixture == "electric")
        if fixture == "network":
            omitted.update({heat + "K189", heat + "L191"})
            office = info["variant"] == "A"
            assert same(by_id[heat + "K189"]["original"], 0.161 if office else 0)
            assert by_id[heat + "L191"]["original"] is office
            assert data[heat + "C92"] is True
            assert data[heat + "C93"] == (10 if office else 8)
            assert data[heat + "C94"] == (12 if office else 20)
            assert same(data[heat + "C95"], 0.212 if office else 1.5)
            assert same(data[heat + "C96"], 0.0675 if office else 0.12)
        if fixture == "electric":
            assert info["variant"] == "A"
            for addr, target, v in (("L197", "C97", True), ("J198", "C98", 7.875)):
                entry = by_id[heat + addr]
                assert entry["status"] == "equal" and entry["xlsx"] == heat + target
                assert type(entry["sent"]) is type(v) and same(entry["sent"], v)
        assert set(audit["unmapped"]) == omitted
        assert set(audit["different"]) == {"Solaranlage - Impianti solari!J40"}
    if fixture == "kwk":
        for label, target in [("Fenster-finestre!N8", "F1"), ("Fenster-finestre!R23", "K13"),
                              ("Fenster-finestre!P38", "H25"), ("Türen-porte!O7", "I366")]:
            assert by_id[label]["xlsx"] == "Fenster-finestre!" + target
            assert by_id[label]["status"] == "equal"
        if info["variant"] == "B":
            for label, target in [("2!AR21", "Konstruktionen!O28"), ("3!AS24", "Konstruktionen!P51"),
                                  ("Fenster-finestre!AB23", "Fenster-finestre!N13"),
                                  ("Fenster-finestre!AC23", "Fenster-finestre!O13")]:
                assert by_id[label]["xlsx"] == target
                assert by_id[label]["sent"] is True and by_id[label]["status"] == "equal"
        if info["variant"] == "B":
            assert data["Daten!C42"] == 6 and data["Wasseranlagen-ACS!C2"] == 3
            values_pct = [55, 80, 80, 40, 70, 80, 95, 95, 90, 65, 0, 85]
            for i, pct in enumerate(values_pct):
                for key, target, expected in (("F", "D", 12), ("G", "E", pct / 100)):
                    r = by_id[f"Objektdaten - dati dell'oggetto!{key}{39+i}"]
                    assert r["xlsx"] == f"Daten!{target}{63+i}" and r["status"] == "equal"
                    assert same(r["sent"], expected)
        else:
            assert data["Daten!C42"] == 1
    if fixture == "excel":
        assert faults == {"Daten!B402": "#VALUE!"}
    print("BP-EXPORT", info["variant"], tabs, len(by_id), audit["compared"],
          len(different), len(audit["unmapped"]), len(faults))


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("directory", type=Path)
    cli.add_argument("xlsx", type=Path)
    cli.add_argument("--source", type=Path)
    cli.add_argument("--fixture", choices=("kwk", "costs", "excel", "network", "electric", "home", "nature", "r"))
    args = cli.parse_args()
    check(args.directory, args.xlsx, args.source, args.fixture)
