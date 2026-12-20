"""Exercise all auxiliary inputs while holding the primary plan unchanged."""
from pathlib import Path
import argparse
import csv
import json
import math

PREFIX = "Konstruktionen!"


def fixture(case):
    values = {f"E{n}": f"Tür {n - 192}" for n in range(193, 199)}
    for j in range(4):
        row = 204 + j
        values[f"E{row}"] = f"Balkon {1 + j}"
        values[f"G{row}"] = 3 + j % 2
        values[f"H{row}"] = 4 - j % 2
        values[f"I{row}"] = 2.25 + j
        values[f"AM{row}"] = 1 + j // 2
    if case == "B":
        # A partial fourth row must remain identifiable as incomplete.
        del values["I207"]
    return {PREFIX + key: value for key, value in values.items()}


def prepare(output):
    cfg = {"version": "1.3.7", "project": "DEMO-HUELLE-6", "variants": {}}
    for letter in "AB":
        fields = fixture(letter)
        fields["Objektdaten - dati dell'oggetto!G18"] = 0
        fields["Allg. Daten - dati generali!E13"] = "KIONOV Hof Wohnen " + letter
        cfg["variants"][letter] = {
            "example": True, "fields": fields,
            "notes": "Synthetische Hilfswerte / Dati ausiliari sintetici",
        }
    with output.open("x", encoding="utf-8") as f:
        json.dump(cfg, f, ensure_ascii=False, indent=2)


def read(path, name):
    return json.loads((path / (name + ".json")).read_bytes())


def close(x, y):
    assert math.isclose(x, y, rel_tol=1e-10, abs_tol=1e-9), (x, y)


def value(reading):
    return reading["number"]


def check(base, test):
    for idx, letter in enumerate("AB", 1):
        a, b = [root / f"V{idx:02}" for root in (base, test)]
        original = read(a, "Statik")
        probe = read(b, "Statik")
        assert "balconies" not in original and not (a / "Balkone.csv").exists()
        for key in ("version", "template_sha256", "variant", "values", "errors", "months", "sections"):
            assert original[key] == probe[key], (letter, key)
        assert original["version"] == "1.3.7" and original["variant"] == letter
        expected = fixture(letter)
        assert probe["fields"] - original["fields"] == len(expected)
        assert read(a, "Eingabeplan")["Eingaben"] | expected == read(b, "Eingabeplan")["Eingaben"]
        assert original["input_sha256"] != probe["input_sha256"]
        assert "balcony-helper" in probe["issues"]
        assert (a / "Waermebrueckenbilanz.csv").read_bytes() == (b / "Waermebrueckenbilanz.csv").read_bytes()
        table = probe["balconies"]
        assert len(table["rows"]) == 4
        with (b / "Balkone.csv").open(encoding="utf-8-sig", newline="") as fp:
            header, *data = csv.reader(fp, delimiter=";")
        assert len(header) == 13 and len(data) == 5 and data[-1][0] == "208"
        for j, entry in enumerate(table["rows"]):
            n = 204 + j
            assert entry["row"] == n and entry["source_row"] == 10 + j % 2
            assert entry["selection"] == expected[f"{PREFIX}G{n}"]
            assert entry["material"] == expected[f"{PREFIX}AM{n}"]
            assert entry["length_m"] == expected.get(f"{PREFIX}I{n}")
            close(value(entry["lookup"]), round(value(entry["capacity"]), 2))
            assert value(entry["capacity"]) > 1 and 0 < value(entry["u_value"]) < 0.3
            if n == 204:
                close(value(entry["u_value"]), (0.155, 0.142)[idx - 1])
                close(value(entry["capacity"]), (13.058876459034263, 11.075256848310582)[idx - 1])
            row = data[j]
            assert len(row) == len(header) and row[0] == str(n)
            assert (row[10] in ("Ja", "Sì")) == (entry["length_m"] is not None)
            assert row[11] in ("Ja", "Sì") and row[12] == data[-1][12] and row[12]
            for k, prop in enumerate(("u_value", "capacity", "lookup", "psi", "product"), 5):
                x = entry[prop]
                if value(x) is None:
                    assert x["error"].startswith("#") and row[k] == x["error"]
                else:
                    close(float(row[k].replace(",", ".")), value(x))
            if value(entry["psi"]) is not None:
                close(value(entry["product"]), value(entry["psi"]) * (entry["length_m"] or 0))
        if value(table["total"]) is not None:
            close(value(table["total"]), sum(value(e["product"]) for e in table["rows"]))
            close(value(table["total"]), float(data[-1][9].replace(",", ".")))
        else:
            assert table["total"]["error"] == data[-1][9]
        print("BP-BALCONY", letter, len(expected), len(data) - 1, "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--preset", type=Path, help="write a new synthetic test preset")
    mode.add_argument("--compare", type=Path, nargs=2, metavar=("BASE", "WITH_HELPER"))
    args = parser.parse_args()
    if args.preset:
        prepare(args.preset)
    else:
        check(*args.compare)
