"""Independent accounting of the stored XLSM comparison and its public CSVs.

Only the counts in a local calculation directory are read. No template or
private workbook is needed to validate a report.
"""
import argparse
import csv
import json
import struct
from pathlib import Path


def table(path):
    with path.open(encoding="utf-8-sig", newline="") as fp:
        return list(csv.reader(fp, delimiter=";"))


def bits(value):
    return struct.pack(">d", value).hex().upper()


def check_numbers(plan):
    numbers = {k: v for k, v in plan["Eingaben"].items() if type(v) in (float, int)}
    assert plan["Zahlen64"] == {k: bits(v) for k, v in numbers.items()}
    return numbers


def legacy(value):
    token = str(value)
    if "e" in token.lower() or "." not in token:
        return value
    whole, fraction = token.split(".")
    return float(int(whole + fraction)) / float(10 ** len(fraction))


def check_precision(report, folder):
    trace = report.get("precision")
    if not trace:
        return False
    plan = json.loads((folder.parent / "Eingabeplan.json").read_bytes())
    numbers = check_numbers(plan)
    changes = {s["address"]: s for s in trace["inputs"]}
    assert len(changes) == len(trace["inputs"]) > 0
    if trace["windows_decimal"]:
        assert set(changes) == {k for k, v in numbers.items() if legacy(v) != v}
    rows = table(folder / "Zahlenuebergabe.csv")
    assert len(rows) == len(changes) + 1
    for row, (address, entry) in zip(rows[1:], changes.items(), strict=True):
        a, b = entry["local"], entry["saved"]
        assert a != b and numbers[address] == a
        assert row[0] == address or row[0] == "'" + address
        assert [float(x.replace(",", ".")) for x in row[1:3]] == [a, b]
        assert row[3:5] == ["0x" + bits(a), "0x" + bits(b)]
        assert row[5] == str(int(trace["windows_decimal"]))
        if trace["windows_decimal"]:
            assert abs(int(bits(a), 16) - int(bits(b), 16)) == 1 and b == legacy(a)
    if "control" not in trace:
        assert not trace["encoded"] and not (folder / "Rundungsprobe").exists()
        return False
    assert trace["windows_decimal"] and len(trace["control_input_sha256"]) == 64
    assert trace["control_input_sha256"] != report["input_sha256"]
    proof = report["cells"]
    entries = [s for s in proof["sheets"] if s["examples"]]
    assert len(entries) == 1 and entries[0]["sheet"] == "Radix" and entries[0]["complete_helper"]
    assert all(x["reason"] == "value" and x["address"].startswith("C")
               and x["difference"] is None for x in entries[0]["examples"])
    assert trace["encoded"] == ["Radix!" + x["address"] for x in entries[0]["examples"]]
    assert proof["total"]["changed"] == len(trace["encoded"]) > 0
    assert all(proof["total"][k] == 0 for k in ("engine_errors", "missing_cache",
                                                "missing_formula", "additional_formula"))
    control = check_table(trace["control"], folder / "Rundungsprobe", clean=False)
    assert control["evaluated"] == proof["total"]["evaluated"]
    scope = lambda audit: [(s["sheet"], s["expected"], s.get("complete_helper"), s["counts"]["evaluated"])
                           for s in audit["sheets"]]
    assert scope(trace["control"]) == scope(proof)
    agrees = all(control[k] == 0 for k in ("engine_errors", "missing_cache", "missing_formula",
                                           "additional_formula", "changed"))
    print("BP-PLAN-PRECISION", report["variant"], len(changes), proof["total"]["changed"],
          control["evaluated"], control["changed"], "MATCH" if agrees else "REVIEW", flush=True)
    return agrees


def check(variant, *, clean=True, allow_control=False):
    native = json.loads((variant / "Statik.json").read_bytes())
    folder = variant / "ProCasaClima"
    report = json.loads((folder / "Abgleich.json").read_bytes())
    for key in ("project", "variant", "template_sha256", "input_sha256", "model_sha256"):
        assert report[key] == native[key], (key, variant)
    assert report["source_sha256"] != native["template_sha256"]
    proof = report["cells"]
    explained = check_precision(report, folder)
    totals = check_table(proof, folder, clean=clean and not (allow_control and explained), native=native)
    size = len(native["sections"])
    print("BP-CELLS", native["variant"], size, len(proof["sheets"]) - size,
          totals["evaluated"], totals["numbers"] + totals["booleans"] + totals["texts"],
          totals["blank"], totals["same_errors"], totals["rounded"], "OK", flush=True)
    return totals


def check_table(proof, folder, *, clean=True, native=None):
    """Check all classified states and samples against the CSV files independently."""
    assert proof["schema"] == "kionov.klimahaus.cells/1"
    assert (proof["absolute"], proof["relative"]) == (1e-7, 1e-10)
    totals, sheets = proof["total"], proof["sheets"]
    names = {s["sheet"] for s in sheets if s["expected"] is not None}
    assert len(names) == 71
    complete = {s["sheet"] for s in sheets if s.get("complete_helper")}
    if complete:
        assert len(complete) == 15 and not (names & complete)
        assert {"Radix", "Home", "Report", "Konstruktionen"} <= complete
        assert not {"DB", "Bestimmung des Codes"} & complete
    if native is not None:
        sections = {s["sheet"]: s for s in native["sections"]}
        assert len(native["sections"]) == 71 and names == set(sections)
        assert totals["evaluated"] == native["evaluated"]
    assert len({s["sheet"] for s in sheets}) == len(sheets) > 71
    spill_fields = ("missing_spill", "additional_spill")
    for field in set(totals) | set(spill_fields):
        if field in spill_fields:
            assert sum(s["counts"].get(field, 0) for s in sheets) == totals.get(field, 0), field
        else:
            assert sum(s["counts"][field] for s in sheets) == totals[field], field
    spills = any(totals.get(field, 0) for field in spill_fields)
    assert totals["evaluated"] > 0
    assert 0 <= totals["rounded"] <= totals["numbers"]
    assert totals["same_errors"] and totals["blank"]
    rows = table(folder / "Zellvergleich.csv")
    samples = table(folder / "Zellabweichungen.csv")
    assert len(rows) == 1 + len(sheets) and len(rows[0]) == (19 if spills else 17)
    if spills:
        assert all("Matrixwerte" in h and "matrice" in h for h in rows[0][17:])
    assert len(samples) == 1 + sum(len(s["examples"]) for s in sheets)
    i = 1
    for s, row in zip(sheets, rows[1:], strict=True):
        c = s["counts"]
        assert all(type(v) is int and v >= 0 for v in c.values())
        assert c["rounded"] <= c["numbers"]
        matched = c["numbers"] + c["booleans"] + c["texts"]
        issues = sum(c[f] for f in ("changed", "missing_formula", "additional_formula",
                                     "missing_cache", "engine_errors"))
        assert c["evaluated"] + c["additional_formula"] == matched + c["blank"] + c["same_errors"] + issues
        if clean:
            assert issues == 0, (s["sheet"], c, s["examples"])
        if s.get("complete_helper"):
            assert s["expected"] is None
            assert c["evaluated"] == int(row[2]) > 0 and row[1].startswith("Hilfsblatt")
        elif s["expected"] is None:
            assert c["evaluated"] > 0 and not row[2] and row[1].startswith("Bezug")
        else:
            assert s["expected"] == c["evaluated"] == int(row[2])
            assert row[1].startswith("Statik")
            if native is not None:
                local = sections[s["sheet"]]
                assert local["formulas"] == s["expected"]
                if clean:
                    assert local["numeric"] == c["numbers"] and local["unavailable"] == c["same_errors"]
        assert row[0] == s["sheet"]
        assert len(row) == len(rows[0])
        assert c.get("missing_spill", 0) <= c["missing_formula"]
        assert c.get("additional_spill", 0) <= c["additional_formula"]
        if spills:
            assert list(map(int, row[17:])) == [c.get(key, 0) for key in spill_fields]
        assert list(map(int, row[3:17])) == [
            c["evaluated"], matched, c["numbers"], c["rounded"], c["texts"], c["booleans"],
            c["blank"], c["same_errors"], issues, c["changed"], c["missing_formula"],
            c["missing_cache"], c["additional_formula"], c["engine_errors"]]
        assert len(s["examples"]) == min(8, issues)
        for x in s["examples"]:
            assert set(x) == {"address", "reason", "difference"}
            assert samples[i][:2] == [s["sheet"], x["address"]] and all(samples[i][2:4])
            if x["reason"] in spill_fields:
                assert c[x["reason"]] > 0
                assert "Matrixwert" in samples[i][2] and "matrice" in samples[i][3]
            assert (float(samples[i][4].replace(",", ".")) if samples[i][4] else None) == x["difference"]
            i += 1
    return totals


def dossier(root, *, clean=True, allow_control=False):
    base = root / "Berechnung" if (root / "Berechnung").is_dir() else root
    status = root / "Pruefstand.json"
    manifest = json.loads(status.read_bytes()) if status.is_file() else None
    variants = sorted(p for p in base.glob("V[0-9][0-9]") if (p / "ProCasaClima").is_dir())
    assert variants, base
    for variant in variants:
        total = check(variant, clean=clean, allow_control=allow_control)
        if manifest:
            entry = next(v for v in manifest["variants"] if v["folder"] == variant.name)
            assert total == entry["comparison"]["cells"]
            if clean:
                if total["changed"]:
                    assert allow_control and entry["comparison"]["precision"]["control_agrees"]
                    assert not entry["comparison"]["matches_available"]
                else:
                    assert entry["comparison"]["matches_available"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directories", type=Path, nargs="+")
    parser.add_argument("--allow-differences", action="store_true")
    parser.add_argument("--allow-precision-control", action="store_true")
    args = parser.parse_args()
    for path in args.directories:
        dossier(path, clean=not args.allow_differences, allow_control=args.allow_precision_control)
