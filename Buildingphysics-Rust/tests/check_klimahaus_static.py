"""Independent check of locally calculated results against registered XLSM files."""
import argparse
import csv
import hashlib
import json
import runpy
from pathlib import Path

reader = runpy.run_path(str(Path(__file__).resolve().parents[1] / "KlimaHaus-Jahr.py"))
require = reader["require"]
same = reader["same"]
read_json = reader["read_json"]


def check(study, run, projects, template, dest=None):
    raw = study.read_bytes()
    data = json.loads(raw)
    digest = data["sha256"].lower()
    require(hashlib.sha256(raw.split(b'"data":', 1)[1][:-1]).hexdigest() == digest, "Studie")
    project = data["data"]["project"]
    table = []
    schema = {}
    with (run / "Jahreswerte.csv").open(encoding="utf-8-sig", newline="") as stream:
        for record in list(csv.reader(stream, delimiter=";"))[1:]:
            variant, name, _, _, _, source, _ = record
            key = tuple(source.rsplit("!", 1))
            require(key == reader["METRICS"].get(name, key), f"{name} Quelle")
            require(name not in schema.setdefault(variant, {}), f"Doppelt {name}")
            schema[variant][name] = key
    cases = [v["name"] for v in project["cases"]]
    require(set(cases) == set(schema) and len(cases) == len(schema), "Varianten")
    template_sha = hashlib.sha256(template.read_bytes()).hexdigest()
    for i, v in enumerate(cases, 1):
        ref = reader["extract"](study.parent, projects, v, digest, project["uid"])
        log = read_json(study.parent / f"Launcher-{v}" / "Uebertragen.json")
        root = run / f"V{i:02}"
        calc = read_json(root / "Statik.json")
        plan = read_json(root / "Eingabeplan.json")
        require(calc["version"] == plan["Version"] == "1.3.7", "Version")
        require(calc["project"] == plan["Projekt"] == project["uid"], "Projekt")
        require(calc["variant"] == plan["Variante"] == v, "Variante")
        require(calc["template_sha256"] == plan["Vorlage"] == template_sha, "Vorlage")
        require(plan["SHA256"] == digest, "Studienstand")
        require(len(calc["months"]) == 12 and calc["seasonal_sum_ok"], "Monatsbilanz")
        require(calc["sections"] and not any(s["engine_errors"] for s in calc["sections"]), "Rechenkern")
        require(plan["Eingaben"].keys() == log["Eingaben"].keys(), f"{v} Felder")
        for key, value in log["Eingaben"].items():
            require(same(plan["Eingaben"][key], value), f"{v} Eingabe {key}")
        require(set(reader["METRICS"]) <= schema[v].keys(), f"{v} Kennwerte")
        require(schema[v].keys() == calc["values"].keys() | calc["errors"].keys(), "Schema")
        requested = {name: key for name, key in schema[v].items() if name not in calc["errors"]}
        results = dict(calc["values"])
        for j, month in enumerate(calc["months"]):
            require(month["month"] == j + 1, "Monatsindex")
            for name, col, start in [("heating", "BB", 17), ("cooling", "BJ", 68),
                                     ("heating_ref", "BB", 35), ("cooling_ref", "BJ", 86),
                                     ("hot_water", "H", 158), ("pv", "QU", 158)]:
                label = f"{name}_{j+1:02}"
                requested[label] = ("monatliche Berechnung", f"{col}{start+j}")
                results[label] = month[name]
        # An empty optional assessment is not a measured zero or a completed proof.
        requested = {name: k for name, k in requested.items() if results[name] not in (None, "")}
        require(set(reader["METRICS"]) <= requested.keys(), "Jahresergebnis fehlt")
        source = Path(ref["source"]).read_bytes()
        require(hashlib.sha256(source).hexdigest() == ref["sha256"], "Quelle geändert")
        values = reader["read_cells"](source, set(requested.values()))
        for name, k in requested.items():
            value, formula = values[k]
            require(formula and same(results[name], value), f"{v} {name} {k} {results[name]} / {value}")
            fmt = lambda x: str(x).replace(".", ",") if type(x) is float else str(x)
            diff = fmt(results[name] - value) if type(value) is float else ""
            table.append([v, name, fmt(results[name]), fmt(value), diff, "!".join(k), ref["sha256"], template_sha])
        print(f"{v} · {len(plan['Eingaben'])} Eingaben · {len(requested)} Werte · {len(schema[v])+72-len(requested)} offen")
    if dest is not None:
        with dest.open("x", encoding="utf-8-sig", newline="") as output:
            writer = csv.writer(output, delimiter=";")
            writer.writerow(["Variante", "ID", "KIONOV", "ProCasaClima", "KIONOV minus Excel", "Zelle", "Excel SHA256", "Vorlage SHA256"])
            writer.writerows(table)
    return table


if __name__ == "__main__":
    root = Path.home() / "Documents/CasaClima/ProCasaClima"
    ap = argparse.ArgumentParser()
    ap.add_argument("study", type=Path)
    ap.add_argument("run", type=Path)
    ap.add_argument("--projects", type=Path, default=root / "project")
    ap.add_argument("--template", type=Path, default=root / "template/ProCasaClima 2022 V.1.3.7.xlsm")
    ap.add_argument("--csv", type=Path)
    args = ap.parse_args()
    check(args.study, args.run, args.projects, args.template, args.csv)
