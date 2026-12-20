"""End-to-end check of the two deliberately contrasting supply examples."""
import argparse
import csv
import json
import math
from pathlib import Path


def data(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        return list(csv.reader(f, delimiter=";"))[1:]


def verify(p, pdf):
    a = p.name == "V01"
    result = data(p / "Statik.json")
    fields = data(p / "Eingabeplan.json")["Eingaben"]
    rev = result["review"]
    group = rev["supply"]
    assert group["new"] == a and group["repair"] != a
    assert group["detailed"] and group["circulation"] and group["air"]
    powers = {18: 25, 30: 40, 59: 20, 91: 30, 94: 10}
    devices = {m["row"]: m for m in group["machines"]}
    assert set(powers) == set(devices)
    line = {r[0]: r for r in rows(p / "Hilfsgeraete.csv")}
    assert len(line) == len(devices)
    sheet = "Elektr Ener - Ausil elettrici!"
    for r, watts in powers.items():
        one = devices[r]
        key = f"E{r}"
        assert one["active"] and one["watts"] == fields[sheet+key] == watts
        assert one["automatic"] == (fields[sheet+f"L{r}"] == 2)
        assert one["fan"] == (r == 30)
        assert float(line[key][2].replace(",", ".")) == watts
        assert line[key][3] == str(int(one["automatic"]))
    hours = 6 if a else 24
    assert devices[91]["hours"] == hours == fields[sheet+"J91"]
    assert line["E91"][10] == "1"
    assert group["thickness"] == {"heat": 40 if a else 70, "water": 80 if a else 40}
    for use, addr in (("heat", "Heizanlagen - Riscaldamento!F12"), ("water", "Wasseranlagen-ACS!F17")):
        assert group["thickness"][use] == 10 * fields[addr]
    core = {c["id"]: c for c in rev["checks"]}
    checks = {f["id"]: f["outcome"] for f in group["checks"]}
    assert set(checks) == {r[0] for r in rows(p / "Verteilung.csv")}
    for k, v in checks.items():
        if v is not None:
            assert v == core[k]["outcome"], k
        else:
            assert k not in core
    failed = {"services-E18-eei", "services-E30-rpm"} if a else {"services-tank-H", "services-E91-timer"}
    assert {k for k, v in checks.items() if v == "failed"} == failed, checks
    assert checks["services-tank-W"] == "met"
    if not a:
        assert checks["services-E18-eei"] == "met"
    kwh = group["indicators"]
    aux = rows(p / "Hilfsenergie.csv")
    assert len(kwh) == len(aux) == 10
    for name, addr, value, method in aux:
        assert math.isclose(kwh[addr], float(value.replace(",", ".")), abs_tol=1e-8)
        assert name.startswith("aux-") and method in ("Detailliert", "Dettagliato")
    for col in "IJ":
        water = (10 * 24 + 30 * .6 * hours) * 365 / 1000
        assert math.isclose(kwh[col+"103"], water)
        assert kwh[col+"108"] == 0
        assert math.isclose(kwh[col+"125"], 441.504)
    if pdf:
        import fitz
        with fitz.open(p / "Berechnung.pdf") as book:
            text = " ".join(" ".join(page.get_text().split()) for page in book)
        assert "Verteilung und Hilfsenergie" in text or "Distribuzione ed energia ausiliaria" in text
        for key in ("E18", "E91", "EEI", f'{kwh["J103"]:.3f}'.replace(".", ",")):
            assert key in text, key
        reference = data(p / "ProCasaClima/Abgleich.json")
        values = {r["id"]: r for r in reference["results"]}
        for name, addr, _, _ in aux:
            entry = values[name]
            assert entry["equal"] and entry["cell"] == sheet + addr
            assert math.isclose(kwh[addr], entry["reference"], abs_tol=1e-8)
    print("BP-SUPPLY", p.name, len(devices), len(checks), kwh["J103"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    for case in ("V01", "V02"):
        verify(args.folder / case, args.pdf)
