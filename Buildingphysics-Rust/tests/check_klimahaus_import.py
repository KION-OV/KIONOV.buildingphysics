"""Independently read both saved workbooks in a local import diagnostic.

No macros run. Use the same synthetic input and the actual launcher project.
The deliberately varied field test exercises inputs absent in the two studies.
"""
import argparse
import csv
from collections import Counter
from pathlib import Path

from check_klimahaus_dossier import digest, read, same
from check_klimahaus_roundtrip import values


def check(root, source, target, sample=False):
    data = read(root / "Importvergleich.json")
    assert data["schema"] == "kionov.klimahaus.import/1"
    assert data["export_sha256"] == digest(source)
    assert data["import_sha256"] == digest(target) != data["template_sha256"]
    assert data["errors"] == {"Daten!B402": "#VALUE!"}
    rows = data["rows"]
    xlsx = [row["xlsx"] for row in rows if row["xlsx"]]
    xlsm = [row["xlsm"] for row in rows]
    assert len(set(xlsx)) == len(xlsx) and len(set(xlsm)) == len(xlsm)
    before, src_formulas = values(source, xlsx + ["Daten!B402"])
    after, formulas = values(target, xlsm)
    assert not src_formulas and not formulas
    assert before["Daten!C2"] == after["Allg. Daten - dati generali!E13"] == data["project"]
    assert before["Daten!B402"] == "#VALUE!"
    counter = Counter()
    for row in rows:
        a, b = before.get(row["xlsx"]), after.get(row["xlsm"])
        status = row["status"]
        if status == "error":
            assert row["error"] in (a, b) and row["error"].startswith("#")
        else:
            assert same(row["sent"], a) and same(row["received"], b), row
            if row["xlsx"] is None:
                assert status == "unmapped"
            elif same(a, b):
                assert status == "equal"
            elif a is None:
                assert status in {"inserted", "default"}
            elif b is None:
                assert status == "missing"
            else:
                assert status == "different"
        counter[status] += 1
    assert counter["error"] == 14
    assert counter["equal"] == data["equal"] >= 940
    assert counter["unmapped"] == data["unmapped"]
    assert counter["default"] == data["defaults"]
    assert data["differences"] == sum(counter[k] for k in ("inserted", "missing", "different", "error"))
    with (root / "Importvergleich.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        table = list(csv.reader(stream, delimiter=";"))[1:]
        assert [(r[0], r[1]) for r in table] == [(r["xlsx"] or "", r["xlsm"]) for r in rows]
        assert all(len(r) == 7 for r in table)
    by_address = {row["xlsm"]: row for row in rows}
    for source, target in [("AB19", "L12"), ("AC19", "M12"), ("AB34", "N24"), ("AC34", "O24")]:
        item = by_address["Fenster-finestre!" + source]
        assert item["xlsx"] == "Fenster-finestre!" + target
        assert item["status"] == "missing" and item["sent"] is False and item["received"] is None
    if sample:
        for key in ["Fenster-finestre!A47", "Türen-porte!F62", "Verschattung-ombreggiatura!S12",
                    "Lüftung - ventilazione!G61", "Lüftung - ventilazione!G186",
                    "Wkw-idrico!G16", "BACS!V51", "Elektr Ener - Ausil elettrici!H101"]:
            assert by_address[key]["status"] == "equal", key
        for key, sent, received in [
            ("Wasseranlagen-ACS!J46", 3.2, 8),
            ("Heizanlagen - Riscaldamento!L191", 2, None),
            ("Heizanlagen - Riscaldamento!L197", False, 2),
            ("Heizanlagen - Riscaldamento!J198", 2.84, False),
            ("Elektr Ener - Ausil elettrici!E85", 19.87, 3),
            ("Wkw-idrico!N38", 1, 2),
        ]:
            item = by_address[key]
            assert same(item["sent"], sent) and same(item["received"], received), item
        assert data["differences"] == 24
    else:
        assert data["differences"] == 21 and not counter["different"]
    print(root.name, data["equal"], "equal,", data["differences"], "differences,", data["unmapped"], "unmapped")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for tag in ("root", "xlsx", "xlsm"):
        parser.add_argument(tag, type=Path)
    parser.add_argument("--sample", action="store_true")
    args = parser.parse_args()
    check(args.root, args.xlsx, args.xlsm, args.sample)
