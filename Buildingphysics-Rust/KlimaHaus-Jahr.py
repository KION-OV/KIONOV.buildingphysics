"""Read the saved Excel results for registered variants. Never runs macros."""
import argparse
import csv
import hashlib
import io
import json
import math
import posixpath
import re
import sys
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

METRICS = {
    "heat": ("HWB-Qh", "J37"), "cool": ("KB+Entf-Qc+deum", "J37"),
    "hot_water": ("Wasseranlagen-ACS", "I10"), "primary": ("CO2", "I34"),
    "nonrenewable": ("CO2", "I22"), "renewable": ("CO2", "I31"),
    "co2": ("CO2", "I60"), "pv": ("CO2", "G43"),
    "summer": ("Zusamm-riepilogo", "G16"), "rating": ("Klasse-Classe", "AL24"),
    "climate": ("Objektdaten - dati dell'oggetto", "J17"),
    "winter_reference": ("HWB-Qh", "K45"), "summer_specific": ("KB+Entf-Qc+deum", "J45"),
    "transmission": ("HWB-Qh", "J17"), "bridges": ("HWB-Qh", "J15"),
    "lighting": ("Beleu-Illumin", "J12"), "scop": ("Heizanlagen - Riscaldamento", "J129"),
}
TEXT = {"summer", "rating", "climate"}


def require(test, message):
    if not test:
        raise ValueError(message)


def read_json(path):
    return json.loads(path.read_bytes())


def same(a, b):
    if type(b) in (float, int):
        return type(a) in (float, int) and math.isclose(a, b, abs_tol=1e-8, rel_tol=1e-12)
    return type(a) is type(b) and a == b


def read_cells(raw, required):
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        wb = ET.fromstring(z.read("xl/workbook.xml"))
        links = {e.attrib["Id"]: e.attrib["Target"] for e in
                 ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))}
        sheets = {e.attrib["name"]: posixpath.normpath(posixpath.join("xl", links[
            e.attrib["{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"]
        ])).lstrip("/") for e in wb.find("{*}sheets")}
        strings = ["".join(e.itertext()) for e in ET.fromstring(z.read("xl/sharedStrings.xml"))]
        found = {}
        for name in {name for name, _ in required}:
            for _, cell in ET.iterparse(z.open(sheets[name])):
                if cell.tag.endswith("}row"):
                    cell.clear()
                if not cell.tag.endswith("}c"):
                    continue
                key = name, cell.get("r")
                if key not in required:
                    continue
                typ = cell.get("t", "n")
                value = cell.findtext("{*}v")
                require(typ != "e" and value not in (None, ""), f"{key}: {value}")
                if typ == "s":
                    value = strings[int(value)]
                elif typ == "b":
                    value = bool(int(value))
                elif typ == "n":
                    value = float(value)
                    require(math.isfinite(value), str(key))
                found[key] = (value, cell.find("{*}f") is not None)
        require(required == found.keys(), f"Fehlende Zellen {required - found.keys()}")
        return found


def extract(folder, projects, variant, digest, uid):
    log = folder / ("Launcher-" + variant) / "Uebertragen.json"
    plan = read_json(log)
    require(plan["SHA256"].lower() == digest and plan["Variante"] == variant and
            plan["Projekt"] == uid, f"Projektstand {variant}")
    matches = [f for f in projects.glob("*/info.json")
               if f.parent.name.endswith("_" + plan["LauncherId"])]
    require(len(matches) == 1, f"Launcher-ID {variant}")
    meta = read_json(matches[0])
    path = Path(meta["excelFile"])
    require(meta["id"] == plan["LauncherId"] and not meta["isArchived"] and
            meta["proVersion"] == "1.3.7" and path.parent.resolve() == matches[0].parent.resolve()
            and path.suffix.lower() == ".xlsm", f"Launcher-Projekt {variant}")
    raw = path.read_bytes()
    inputs = {tuple(k.split("!")): v for k, v in plan["Eingaben"].items()}
    general = "Allg. Daten - dati generali"
    require(inputs[general, "E13"] == meta["name"] and meta["name"].endswith(" " + variant),
            "Projektname und Variante")
    needed = set(inputs) | set(METRICS.values()) | {(general, "K4")}
    values = read_cells(raw, needed)
    require(values[general, "K4"][0] == "1.3.7", "Excel-Version")
    for key, expected in inputs.items():
        value, formula = values[key]
        require(not formula and same(value, expected), f"{variant} {key} {value!r} != {expected!r}")
    result = {}
    for label, key in METRICS.items():
        value, formula = values[key]
        require(formula and (isinstance(value, str) if label in TEXT else type(value) is float),
                f"{label} {key}")
        result[label] = value
    require(same(result["primary"], result["nonrenewable"] + result["renewable"]), "Primärenergie")
    return dict(result, name=meta["name"], variant=variant, version=meta["proVersion"],
                id=meta["id"], source=str(path), sha256=hashlib.sha256(raw).hexdigest(),
                checked=len(inputs), plan_hash=hashlib.sha256(log.read_bytes()).hexdigest())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("study", type=Path)
    parser.add_argument("--projects", type=Path, default=Path.home() / "Documents/CasaClima/ProCasaClima/project")
    parser.add_argument("--portable", action="store_true", help="Excel-Quellen für Linux mitkopieren")
    args = parser.parse_args()
    folder = args.study.parent
    raw = args.study.read_bytes()
    study = json.loads(raw)
    digest = study["sha256"].lower()
    require(hashlib.sha256(raw.split(b'"data":', 1)[1][:-1]).hexdigest() == digest, "Studienprüfsumme")
    data = study["data"]
    project = data["project"]
    variants = [c["name"] for c in project["cases"]]
    require(len(variants) >= 2 and len(set(variants)) == len(variants) and
            all(re.fullmatch(r"[A-Z]|V[0-9]+", v) for v in variants), "Variantenkennungen")
    pair = [extract(folder, args.projects, v, digest, project["uid"]) for v in variants]
    require(len({item["id"] for item in pair}) == len(pair), "Gleiche Projektkennung")
    output = {"study": digest, "uid": project["uid"], "results": pair,
              "cells": {k: "!".join(v) for k, v in METRICS.items()}}
    for i, item in enumerate(pair):
        energy = next(r["result"]["values"] for r in reversed(data["records"])
                      if r["case"] == i and r["result"]["method"] == "Energy")
        require(energy["hours"] in (8760, 8784) and len(project["weather"]["hours"]) == energy["hours"], "Jahreszeitraum")
        for field in ("heat", "cool"):
            item["local_" + field] = energy[field]
    out = args.study.with_suffix(".klimahaus")
    out.mkdir(exist_ok=True)
    if args.portable:
        for item in pair:
            source = Path(item["source"])
            dest = out / "ProCasaClima" / item["variant"]
            dest.mkdir(parents=True, exist_ok=True)
            blob = source.read_bytes()
            require(hashlib.sha256(blob).hexdigest() == item["sha256"], "Excel-Datei geändert")
            for name, content in [(source.name, blob), ("info.json", (source.parent / "info.json").read_bytes())]:
                target = dest / name
                temp = target.with_suffix(".tmp")
                temp.write_bytes(content)
                temp.replace(target)
    with (out / "Jahresvergleich.csv").open("w", encoding="utf-8-sig", newline="") as file:
        rows = csv.writer(file, delimiter=";")
        rows.writerow(["Variante", "Bedarf", "buildingphysics kWh", "ProCasaClima kWh",
                       "Excel minus buildingphysics kWh", "Excel-Zelle"])
        for item in pair:
            for key, title in [("heat", "Heizwärme"), ("cool", "Sensible Kühlung")]:
                local, official = item["local_" + key], item[key]
                rows.writerow([item["variant"], title, *(f"{v:.2f}".replace(".", ",")
                              for v in (local, official, official-local)), output["cells"][key]])
    target = out / "Jahresbilanz.json"
    target.with_suffix(".tmp").write_text(json.dumps(output, indent=2, ensure_ascii=False,
                                                     allow_nan=False), encoding="utf-8")
    target.with_suffix(".tmp").replace(target)
    print(target)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        sys.exit(str(error))
