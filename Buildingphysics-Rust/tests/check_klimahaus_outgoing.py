"""Cross-check the pre-export table with the plan and an optional real XLSX.

Uses only the Python standard library. The XLSX comparison reuses the XML
reader in check_klimahaus_export. No Excel session or network access.
"""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import struct


HEADER = ["XLSM", "Belegt / Compilato", "Kosten / Costi", "Excel 17",
          "XLSX 17", "Launcher 16", "XLSX 16", "Typ / Tipo"]
COSTS = ("Daten-Dati", "Investition-Investimento", "Betrieb-Esercizio", "Gesamtkosten-Costi globali")
HEAT = "Heizanlagen - Riscaldamento!"
PV = "Solaranlage - Impianti solari!"
USE = "Objektdaten - dati dell'oggetto!"
RATE = "Daten-Dati!D22"
GROUND = "calc boden-terr(det)!"
SPACES = "Mobilität - Mobilità!C5"
# Sample addresses where a shift, gap or different meaning would be consequential.
SLOTS = {
    "Allg. Daten - dati generali!E13": ("Daten!C2", "Daten!C2"),
    USE + "J6": ("Daten!E42", ""),
    USE + "G18": ("Daten!C53", "Daten!C53"),
    SPACES: ("Dati gen_DLH6!C13", ""),
    **{GROUND + c + "14": (GROUND + c + "3", "") for c in "BCDEFGKL"},
    **{GROUND + addr: ("", "") for addr in ("G6", "G7", "M14")},
    PV + "J40": (PV + "C19", PV + "C19"),
    "Daten-Dati!D20": ("Costi-Benefici!B24", "Costi-Benefici!B24"),
    RATE: ("Costi-Benefici!B26", ""),
    COSTS[1] + "!E7": ("Costi-Benefici!B27", "Costi-Benefici!B26"),
    COSTS[1] + "!I158": ("Costi-Benefici!B67", "Costi-Benefici!B66"),
    COSTS[1] + "!G158": ("Costi-Benefici!B546", "Costi-Benefici!B545"),
    HEAT + "K189": ("", ""),
    HEAT + "L191": (HEAT + "C97", ""),
    HEAT + "H197": (HEAT + "D98", ""),
    HEAT + "L197": (HEAT + "C98", HEAT + "C97"),
    HEAT + "J198": (HEAT + "C99", HEAT + "C98"),
}


def kind(x):
    if x is None:
        return "blank"
    if isinstance(x, str):
        return "text" if x else "empty_text"
    return {bool: "boolean", int: "number", float: "number"}[type(x)]


def label_slot(key, fields):
    page, addr = key.rsplit("!", 1)
    if addr == "P6" and page.isdecimal() and 1 <= int(page) <= 30:
        code = fields.get(page + "!AG6")
        if (kind(fields[key]) == "text" and kind(code) == "number"
                and 1 <= code <= 50 and code == int(code)):
            return f"Konstruktionen!C{20 * (int(page) - 1) + 1}"
    return None


def read_plan(source):
    meta = json.loads((source / "Statik.json").read_bytes())
    plan = json.loads((source / "Eingabeplan.json").read_bytes())
    assert meta["schema"] == "kionov.klimahaus.static/1" and meta["version"] == "1.3.7"
    for a, b in (("Version", "version"), ("Variante", "variant"), ("Projekt", "project"),
                 ("Modell", "model_sha256"), ("Vorlage", "template_sha256")):
        assert plan[a] == meta[b], a
    fields = plan["Eingaben"]
    assert fields and len(fields) == meta["fields"]
    assert plan["Zahlen64"] == {k: struct.pack(">d", v).hex().upper()
                                for k, v in fields.items() if kind(v) == "number"}
    return meta["variant"], fields


def table(source, fields):
    path = source / "XLSX-Zuordnung.csv"
    assert path.read_bytes().startswith(b"\xef\xbb\xbf")
    with path.open(encoding="utf-8-sig", newline="") as file:
        reader = csv.reader(file, delimiter=";", strict=True)
        assert next(reader) == HEADER
        rows = list(reader)
    assert len(rows) == len(fields) and {r[0] for r in rows} == fields.keys()
    filled = set()
    costs = set()
    layouts = {"excel": {}, "launcher": {}}
    for key, used, money, x, dest_x, l, dest_l, typ in rows:
        assert typ == kind(fields[key]), key
        assert used == str(int(typ not in ("blank", "empty_text"))), key
        assert money == str(int(key.rsplit("!", 1)[0] in COSTS)), key
        if used == "1":
            filled.add(key)
            if money == "1":
                costs.add(key)
        if key in SLOTS:
            assert (dest_x, dest_l) == SLOTS[key], key
        code = label_slot(key, fields)
        for layout, tag, dest in (("excel", x, dest_x), ("launcher", l, dest_l)):
            assert tag == ("code" if code else "direct" if dest else "unmapped"), key
            if code:
                assert dest == code, key
            if dest:
                assert re.fullmatch(r"[^!\r\n]+![A-Z]{1,3}[1-9][0-9]*", dest), key
            layouts[layout][key] = tag, dest
    for slots in layouts.values():
        addresses = [d for tag, d in slots.values() if tag == "direct"]
        assert len(addresses) == len(set(addresses))
        for key, (tag, dest) in slots.items():
            if tag == "code":
                assert slots[key[:-2] + "AG6"] == ("direct", dest), key
    return layouts, filled, costs


def check_actual(source, report, xlsx, layouts):
    from check_klimahaus_export import check
    check(report, xlsx, source)
    audit = json.loads((report / "Exportvergleich.json").read_bytes())["audit"]
    slots = layouts[audit["layout"]]
    assert audit["cells"] == {k: d for k, (tag, d) in slots.items() if tag == "direct"}
    # A missing type code in the real export can turn a predicted label into
    # an unmapped field. It must never turn it into a direct text match.
    for key, dest in audit["type_labels"].items():
        assert slots[key] == ("code", dest), key
    assert set(audit["unmapped"]) == slots.keys() - audit["cells"].keys() - audit["type_labels"].keys()


def check(source, nature_details=False, report=None, xlsx=None):
    variant, fields = read_plan(source)
    layouts, filled, costs = table(source, fields)
    if report is not None:
        check_actual(source, report, xlsx, layouts)
    counts = []
    for name, slots in layouts.items():
        total = Counter(slots[k][0] for k in filled)
        counts.append(tuple(total[k] for k in ("direct", "code", "unmapped")))
        if nature_details:
            missing = {GROUND + a for a in ("G6", "G7", "M14")}
            if name == "launcher":
                missing.update((RATE, SPACES))
                missing.update(GROUND + c + "14" for c in ("BCDKL" if variant == "A" else "BCDEFGKL"))
            assert {k for k in filled if slots[k][0] == "unmapped"} == missing
    if nature_details:
        assert (len(filled), len(costs), *counts) == {
            "A": (1025, 107, (1017, 5, 3), (1010, 5, 10)),
            "B": (1257, 111, (1248, 6, 3), (1238, 6, 13)),
        }[variant]
    print("BP-OUTGOING", variant, len(filled), len(costs), *counts, "OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path, help="directory with Eingabeplan.json, Statik.json and CSV")
    cli.add_argument("--nature-details", action="store_true", help="check the synthetic A.11 study")
    cli.add_argument("--report", type=Path, help="directory produced by --kh-check-export")
    cli.add_argument("--xlsx", type=Path, help="the actual Excel or launcher export")
    args = cli.parse_args()
    if (args.report is None) != (args.xlsx is None):
        cli.error("--report and --xlsx must be supplied together")
    check(args.source, args.nature_details, args.report, args.xlsx)
