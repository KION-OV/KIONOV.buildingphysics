"""Independently verify two locally audited ProCasaClima 1.3.7 file sets.

Run on the directory produced by --kh-check-roundtrip-pair. No macros,
project writes or software outside the standard library are required.
--sources checks hashes and reads input cells, assigned export cells and the
saved result values in both projects. --pdf additionally checks the output
using PyMuPDF. With --template and --sources the checker also compares each
original against the 1.3.7 template or its recorded station series.
"""
import argparse
import csv
from decimal import Decimal, ROUND_HALF_UP
import hashlib
import json
import math
from pathlib import Path


def require(ok, label):
    if not ok:
        raise ValueError(f"Round-trip pair: {label}")


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))


def number(cell):
    v = cell.get("value")
    if type(v) in (float, int) and math.isfinite(v) and not cell.get("error"):
        return v
    return None


def cents(x):
    return int(Decimal(str(x * 100)).quantize(Decimal(1), rounding=ROUND_HALF_UP))


def difference(a, b):
    if a is None or b is None or abs((b - a) * 100) >= 2 ** 53:
        return None
    return {"euros": b - a, "cents": cents(b - a)}


def checked_total(trip, key):
    if not trip.get("costs", {}).get("original"):
        return None
    found = [m for m in trip["results"] if m["id"] == "global_cost" and m["month"] is None]
    if len(found) != 1 or found[0]["unit"] != "€" or not found[0]["xlsm"].endswith("!R45"):
        return None
    r = found[0][key]
    saved, local = number(r["stored"]), number(r["calculated"])
    if saved is not None and local is not None and r["cache_matches"] is True:
        if cents(saved) == cents(local):
            return saved
    return None


def check_summary(data, side, report):
    trip = report["roundtrip"]
    check_trial(report)
    s = data[side]
    require(s["project"] == report["project"] and s["export_layout"] == report["layout"],
            f"{side} source")
    require(s["xlsx_errors"] == report["errors"], f"{side} XLSX errors")
    require(s.get("weather") == trip.get("weather"), f"{side} hourly climate")
    for key in ["template_sha256", "export_sha256", "import_sha256"]:
        require((data if key == "template_sha256" else s)[key] == report[key], key)
    for key in ["original_sha256", "changed", "different", "empty", "equal", "errors",
                "cache_missing", "cache_differences", "input_changes"]:
        require(s[key] == trip[key], f"{side} {key}")
    require(s["costs"] == trip.get("costs"), f"{side} costs")
    totals = {"original": checked_total(trip, "original"), "imported": checked_total(trip, "received")}
    require(s["totals"] == totals, f"{side} stored totals")
    changed = [m for m in trip["results"] if m["state"] == "different"]
    expected = {
        "energy_results": sum(m["unit"].startswith("kWh") for m in changed),
        "cost_results": sum(m["unit"] in ("€", "€/a") for m in changed),
        "pv_changed": any(m["id"] == "pv_verification" for m in changed),
        "missing_costs": trip.get("costs", {}).get("missing_in_import", 0),
        "unchecked": sum(any(m[k]["cache_matches"] is not True for k in ("original", "received"))
                         for m in trip["results"]),
    }
    for key, value in expected.items():
        require(s["impact"][key] == value, f"{side} {key}")
    return totals


def check_basis(data, reports):
    fields = [{f["xlsm"]: f for f in r["roundtrip"]["fields"]} for r in reports]
    keys = [20, 21, 22, *range(26, 33), *range(3, 13)]
    expected = []
    for row in keys:
        cell = f"Daten-Dati!D{row}"
        values = {"xlsm": cell}
        for tag, source in zip("ab", fields, strict=True):
            values[tag] = {}
            for role, name in [("original", "original"), ("imported", "received")]:
                n = number(source.get(cell, {}).get(name, {}))
                if row == 20 and n not in (5, 10, 15, 20, 25, 30):
                    n = None
                values[tag][role] = n
        expected.append(values)
    basis = data["basis"]
    require(expected == basis["parameters"], "basis fields")
    for key in ("original", "imported"):
        same = all(p["a"][key] is not None and p["a"][key] == p["b"][key] for p in expected)
        require(basis[f"{key}_same"] == same, f"same {key}")
    retained = all(p[k]["original"] is not None and p[k]["original"] == p[k]["imported"]
                   for k in "ab" for p in expected)
    require(basis["retained"] == retained, "basis preserved")


def check_effect(data, a, b):
    cost = data["cost"]
    if data["kind"] == "variants":
        before = difference(a["original"], b["original"])
        after = difference(a["imported"], b["imported"])
        require(cost["scope"] == "variants" and cost["original"] == before
                and cost["imported"] == after, "B minus A")
        if before is None or after is None:
            order = "unavailable"
        elif not (before["cents"] or after["cents"]):
            order = "tied"
        elif not (before["cents"] and after["cents"]):
            order = "tie_changed"
        else:
            order = "reversed" if before["cents"] * after["cents"] < 0 else "preserved"
        require(order == cost["order"], "order")
    else:
        require(cost["scope"] == "returns" and "order" not in cost, "independent returns")
        for key, item in zip("ab", (a, b), strict=True):
            require(cost[key] == difference(item["original"], item["imported"]), key)


def same_cell(a, b):
    if a.get("error") != b.get("error"):
        return False
    x, y = a.get("value"), b.get("value")
    if type(x) in (float, int) and type(y) in (float, int):
        return math.isclose(x, y, abs_tol=1e-8, rel_tol=1e-10)
    return type(x) is type(y) and x == y


def check_trial(document):
    """Tie cumulative local results to the reported inputs without trusting the labels."""
    trip = document["roundtrip"]
    trial = trip.get("preview")
    if trial is None:
        return
    require(trial["schema"] == "kionov.klimahaus.import-preview/1"
            and trial["written"] is False and trial["approved"] is False, "local trial")
    fields = {f["xlsm"]: f for f in trip["fields"]}
    slots = set()
    added = {}
    solar = "Solaranlage - Impianti solari!"
    declarations = {"xlsx_public_use": ("Objektdaten - dati dell'oggetto!J6", "Daten!E42"),
                    "xlsx_area": (solar + "J40", solar + "C19")}
    for change in trial["changes"]:
        key, src = change["xlsm"], change["source"]
        require(key in fields and key not in slots, f"trial field {key}")
        slots.add(key)
        f = fields[key]
        require(f["state"] == "different" and f["received"] == {"value": None}
                and f["xlsx"] == change["xlsx"], f"trial destination {key}")
        if src in declarations or src == "transfer":
            require(f["export_status"] == "equal" and f["sent"] is not None
                    and same_cell(f["original"], f["sent"]), f"trial export {key}")
            source = f["sent"]
            if src in declarations:
                value = source.get("value")
                valid = type(value) is bool if src == "xlsx_public_use" else (
                    number(source) is not None and value > 0)
                require(document["layout"] == "excel" and valid and f["original"] == source
                        and (key, f["xlsx"]) == declarations[src], f"trial declaration {key}")
            else:
                require(isinstance(f["xlsx"], str) and f["xlsx"].startswith("Costi-Benefici!"),
                        f"trial cost {key}")
        else:
            require(document["layout"] == "launcher" and src in {
                "area", "market_rate", "public_use", "renewable_factor", "efficient_district"
            }, f"original-only trial {key}")
            source = f["original"]
        value = change["value"]
        require(value is not None and not source.get("error")
                and same_cell({"value": value}, source) and value == source["value"],
                f"trial value {key}")
        added[src] = added.get(src, 0) + 1

    order = ("transfer", "market_rate", "area", "xlsx_area", "renewable_factor",
             "efficient_district", "public_use", "xlsx_public_use")
    sequence = [src for src in order if src in added]
    steps = trial["stages"]
    require([s["source"] for s in steps] == sequence[:len(steps)]
            and (len(steps) == len(sequence) or trial["blocked"]), "trial sequence")
    for step in steps:
        require(step["added"] == added[step["source"]], "trial changes")
        require(len(step["readings"]) == len(trip["results"]), "trial readings")
        counts = {"equal": 0, "different": 0, "errors": 0, "empty": 0}
        for row, metric in zip(step["readings"], trip["results"], strict=True):
            original = metric["original"]["calculated"]
            state = "different"
            if same_cell(original, row["value"]):
                if original.get("error"):
                    state = "error"
                elif original["value"] in ("", None):
                    state = "empty"
                else:
                    state = "equal"
            require(row["id"] == metric["id"] and row["state"] == state, f"trial {metric['id']}")
            counts["errors" if state == "error" else state] += 1
        require(all(step[key] == n for key, n in counts.items()), "trial counts")


def expected_cells(document, role):
    """Resolve report addresses before reading the matching workbook."""
    trip = document["roundtrip"]
    export = role == "sent"
    expected, formulas = {}, set()
    for field in trip["fields"]:
        key, value = field["xlsx" if export else "xlsm"], field[role]
        if export and key is None:
            require(value is None, "value without an export address")
            continue
        require(isinstance(key, str) and isinstance(value, dict) and "value" in value,
                "incomplete cell reference")
        # A few XLSX cells supply more than one project input.
        if key in expected:
            require(export and same_cell(expected[key], value), f"conflicting input {key}")
        expected[key] = value
    if export:
        name = {"value": document["project"]}
        require(same_cell(expected.get("Daten!C2", name), name), "project name")
        expected["Daten!C2"] = name
    else:
        for metric in trip["results"]:
            key = metric["xlsm"]
            require(key not in expected, f"duplicate result {key}")
            expected[key] = metric[role]["stored"]
            require("value" in expected[key], f"incomplete result {key}")
            formulas.add(key)
    return expected, formulas


def check_sheet_values(content, document, role):
    from io import BytesIO
    from xml.etree import ElementTree as ET
    from zipfile import ZipFile

    from check_klimahaus_saved_cells import manifest, stored

    expected, formulas = ({}, set()) if role == "template" else expected_cells(document, role)
    export = role == "sent"
    wanted = {}
    for key in expected:
        sheet, cell = key.rsplit("!", 1)
        wanted.setdefault(sheet, {})[cell] = key
    errors, found = {}, set()
    station = "Clima Provinz (h)"
    hourly = {}
    with ZipFile(BytesIO(content)) as book:
        sheets, strings = manifest(book)
        if not export and (role == "template" or station in sheets or "weather" in document["roundtrip"]):
            require(station in sheets, f"{role} hours sheet")
            wanted.setdefault(station, {})
        require(wanted.keys() <= sheets.keys(), f"{role} sheets")
        if export:
            layout = {16: "launcher", 17: "excel"}.get(len(sheets))
            require(layout is not None and layout == document["layout"], "XLSX layout")
        for sheet in sheets if export else wanted:
            keys = wanted.get(sheet, {})
            with book.open(sheets[sheet]) as stream:
                for _, el in ET.iterparse(stream):
                    if el.tag.endswith("}row"):
                        el.clear()
                        continue
                    if not el.tag.endswith("}c"):
                        continue
                    ref = el.get("r")
                    key = keys.get(ref)
                    if (not export and sheet == station and ref and ref[0] in "EF"
                            and ref[1:].isdigit() and 34 <= int(ref[1:]) <= 8793):
                        require(ref not in hourly and el.find("{*}f") is None, f"{role} hours {ref}")
                        kind, value = stored(el, strings)
                        require(kind == "n" and math.isfinite(value), f"{role} hours {ref}")
                        hourly[ref] = value
                    if export:
                        require(el.find("{*}f") is None, f"formula in XLSX {sheet}!{ref}")
                        if el.get("t") == "e":
                            errors[f"{sheet}!{ref}"] = el.findtext("{*}v")
                    if key is not None:
                        require(key not in found, f"{role} repeated cell {key}")
                        found.add(key)
                        require((el.find("{*}f") is not None) == (key in formulas),
                                f"{role} formula {key}")
                        kind, value = stored(el, strings)
                        actual = {"error": value} if kind == "e" else {"value": value}
                        require(same_cell(expected[key], actual), f"{role} value {key}")
                    el.clear()
    if export:
        require(errors == document["errors"], "XLSX error cells")
    # Office can omit a blank input entirely. A cached empty string is distinct.
    for key in expected.keys() - found:
        require(key not in formulas and same_cell(expected[key], {}), f"{role} missing {key}")
    if not export and station in wanted:
        require(len(hourly) == 17520 and all(f"{c}{n}" in hourly for n in range(34, 8794) for c in "EF"),
                f"{role} hours range")
    return hourly


def check_hours(before, after, data):
    """Count changed pairs from the two input files, independently of formula caches."""
    require(before.keys() == after.keys(), "hours missing")
    if not before:
        require(data is None, "hours missing")
        return
    changed = [n - 33 for n in range(34, 8794)
               if any(not math.isclose(before[f"{c}{n}"], after[f"{c}{n}"],
                                       abs_tol=1e-11, rel_tol=1e-13) for c in "EF")]
    if data is None:
        require(not changed, "hours omitted")
        return
    first = data["first_hour"]
    require(type(data["hours"]) is int and data["hours"] == 8760
            and type(data["changed"]) is int and data["changed"] == len(changed)
            and (first is None if not changed else type(first) is int and first == changed[0]),
            "hours count or first difference")


def station_hours(template, profile):
    """Read exactly the declared profile, including the 1.3.7 height correction."""
    from bisect import bisect_right
    require(isinstance(profile, dict) and isinstance(profile.get("source"), dict), "station source")
    source = profile["source"]
    name = source.get("station")
    require(isinstance(name, str) and 0 < len(name.encode()) <= 100
            and name == name.strip() and name.lower() != "user"
            and all(c.isalpha() or c in " -'" for c in name), "station name")
    offset = profile.get("correction_m")
    require(type(offset) in (float, int) and -19000 <= offset <= 19000, "station correction")
    path = template.parent/"clima"/f"clima_{name}.csv"
    require(not path.parent.is_symlink() and not path.is_symlink() and path.is_file()
            and path.stat().st_size <= 2 * 1024 * 1024, "station file")
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == source.get("sha256"), "station digest")
    lines = raw.decode("utf-8-sig").splitlines()
    require(len(lines) == 8760, "station hours")
    hours = {}
    # Serial months in the workbook include the 1900 leap day.
    cutoffs = (31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335)
    for h, row in enumerate(lines, start=1):
        col = row.split(";")
        require(len(col) == 26 and int(col[0]) == bisect_right(cutoffs, h // 24) + 1
                and int(col[1]) == h, f"station row {h}")
        temp, vapor = (float(v.replace(",", ".")) for v in col[2:4])
        require(-100 <= temp <= 100 and -0.01 <= vapor <= 0.1, f"station range {h}")
        hours[f"E{h+33}"] = temp - 0.0065 * offset
        hours[f"F{h+33}"] = vapor
    return hours


def check_origin(template, blank, original, weather):
    """A match between two workbooks alone cannot establish climate provenance."""
    profile = weather.get("profile") if weather is not None else None
    require(same_hours(blank, original) == (profile is None), "template hours")
    if profile is not None:
        require(same_hours(station_hours(template, profile), original), "station hours")


def same_hours(expected, actual):
    return len(expected) == 17520 and actual.keys() == expected.keys() and all(
        math.isclose(value, actual[key], abs_tol=1e-11, rel_tol=1e-13)
        for key, value in expected.items())


def check_sources(sources, reports, pins, template=None):
    if template is not None:
        raw = template.read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        require(all(r["template_sha256"] == digest for r in reports), "template digest")
        blank = check_sheet_values(raw, None, "template")
        del raw
    sources = list(sources)
    if len(sources) == 4:
        sources[3:3] = sources[:2]
    require(len(sources) == 6, "expected four or six files")
    roles = ["original", "sent", "received"] * 2
    for i, (path, role, pin) in enumerate(zip(sources, roles, pins, strict=True)):
        # Parse exactly the bytes whose digest was verified.
        content = path.read_bytes()
        require(hashlib.sha256(content).hexdigest() == pin, f"workbook {i + 1}")
        side = "AB"[i // 3]
        try:
            values = check_sheet_values(content, reports[i // 3], role)
            if role == "original":
                before = values
                if template is not None:
                    check_origin(template, blank, before, reports[i // 3]["roundtrip"].get("weather"))
            elif role == "received":
                check_hours(before, values, reports[i // 3]["roundtrip"].get("weather"))
        except ValueError as error:
            raise ValueError(f"{side} · {error}") from error


def check_returns(data, reports):
    if data["kind"] == "variants":
        require(data["return_changes"] is None, "no common original")
        return
    a, b = [report["roundtrip"] for report in reports]
    expected = {"calculated": 0, "stored": 0, "cells": [], "inputs": []}
    for x, y in zip(a["results"], b["results"], strict=True):
        require(all(x[k] == y[k] for k in ("id", "month", "xlsm", "unit")), "same metrics")
        changed = False
        for key in ("calculated", "stored"):
            if not same_cell(x["received"][key], y["received"][key]):
                expected[key] += 1
                changed = True
        if changed:
            expected["cells"].append(x["xlsm"])
    left, right = [{f["xlsm"]: f["received"] for f in t["fields"]} for t in (a, b)]
    for cell in sorted(left.keys() | right.keys()):
        if not same_cell(left.get(cell, {}), right.get(cell, {})):
            expected["inputs"].append(cell)
    require(expected == data["return_changes"], "independent returns and input differences")


def check_csv(folder, data, reports):
    table = rows(folder / "Rueckimporte.csv")
    require(len(table) == 155 and all(len(row) == 17 for row in table), "results CSV shape")
    for i, report in enumerate(reports):
        entries = report["roundtrip"]["results"]
        for line, item in zip(table[1:], entries, strict=True):
            month = "" if item["month"] is None else str(item["month"])
            require([line[0], line[1], line[2], line[4]]
                    == [item["id"], month, item["xlsm"], item["unit"]], "row key")
            matched = all(item[k]["cache_matches"] is True for k in ("original", "received"))
            require(line[10 + 6 * i] == str(matched).lower(), "Excel confirmation")
            for j, (role, typ) in enumerate([("original", "stored"), ("received", "stored"),
                                             ("original", "calculated"), ("received", "calculated")]):
                value = line[5 + 6 * i + j]
                cell = item[role][typ]
                if number(cell) is not None:
                    require(float(value.replace(",", ".")) == number(cell), "numeric CSV value")
                elif cell.get("error"):
                    require(value == cell["error"], "error CSV value")
    costs = rows(folder / "Kostenvergleich.csv")
    require(len(costs) == 3 + int(data["kind"] == "variants"), "costs CSV shape")
    require(all(len(row) == 9 for row in costs), "cost columns")
    same = all(data["basis"][key] for key in ("original_same", "imported_same", "retained"))
    require(all(row[-1] == str(same).lower() for row in costs[1:]), "cost basis in CSV")

    def amount(field):
        return float(field.replace(",", ".")) if field else None

    for tag, row in zip("ab", costs[1:3], strict=True):
        require(row[0].lower() == tag, "costs CSV role")
        totals = data[tag]["totals"]
        delta = difference(totals["original"], totals["imported"])
        expected = [totals["original"], totals["imported"], None if delta is None else delta["euros"]]
        require(list(map(amount, row[2:5])) == expected, "costs CSV total and change")
        block = data[tag]["costs"]
        require(row[5:8] == ([""] * 3 if block is None else
                [str(block[k]) for k in ("original", "missing_in_import", "missing_after_export")]),
                "cost counts")
    if data["kind"] == "variants":
        before, after = data["cost"]["original"], data["cost"]["imported"]
        require(costs[3][0] == "B − A"
                and amount(costs[3][2]) == (None if before is None else before["euros"])
                and amount(costs[3][3]) == (None if after is None else after["euros"]), "CSV gaps")


def check(folder, sources=None, pdf=False, template=None):
    data = read(folder / "Rueckimporte.json")
    require(data["schema"] == "kionov.klimahaus.roundtrip-pair/1"
            and data["version"] == "1.3.7" and data["approved"] is False, "schema")
    reports = [read(folder / tag / "Importvergleich.json") for tag in "AB"]
    totals = [check_summary(data, k, r) for k, r in zip("ab", reports, strict=True)]
    pins = [data[k][f"{role}_sha256"] for k in "ab" for role in ("original", "export", "import")]
    kind = "variants" if pins[0] != pins[3] else (
        "same_export" if pins[1] == pins[4] else "same_original")
    require(data["kind"] == kind and pins[2] != pins[5], "distinct imports")
    require(all(p not in (pins[0], pins[3]) for p in (pins[2], pins[5])), "roles")
    require(template is None or sources is not None, "--template requires --sources")
    if sources is not None:
        check_sources(sources, reports, pins, template)
    check_effect(data, *totals)
    check_returns(data, reports)
    check_basis(data, reports)
    check_csv(folder, data, reports)
    if pdf:
        import fitz
        with fitz.open(folder / "Rueckimporte.pdf") as doc:
            text = " ".join(page.get_text() for page in doc)
            require(all(pin in text for pin in pins + [data["template_sha256"]]), "PDF digests")
            require("D20" in text and "D22" in text and "R45" in text, "PDF cells")
            for r in reports:
                weather = r["roundtrip"].get("weather")
                if weather is not None:
                    require("Stundenklima" in text or "Clima orario" in text, "PDF hours")
                    if weather["first_hour"] is not None:
                        n = weather["first_hour"] + 33
                        require(f"E{n}:F{n}" in text, "PDF first hour")
            if template is not None:
                # The two originals may use different hourly sources. Confirm each
                # individual report, then count template-only notes in the pair.
                def template_notes(content):
                    body = " ".join(content.split())
                    return (body.count("Keine Stationsdatei geprüft.") +
                            body.count("Nessun file di stazione verificato."))

                expected = 0
                for tag, report in zip("AB", reports, strict=True):
                    observation = report["roundtrip"].get("weather")
                    expected += observation is None
                    with fitz.open(folder / tag / "Importpruefung.pdf") as one:
                        detail = " ".join(p.get_text() for p in one)
                    require(template_notes(detail) == int(observation is None), f"{tag} PDF template")
                    require("Stundenklima" in detail or "Clima orario" in detail, f"{tag} PDF hours")
                    if observation and observation.get("profile"):
                        name = observation["profile"]["source"]["station"]
                        require(name in detail and name in text, f"{tag} PDF station")
                require(template_notes(text) == expected, "PDF climate references")
            sources_in_trials = {step["source"] for report in reports
                                 for step in report["roundtrip"].get("preview", {}).get("stages", [])}
            if sources_in_trials & {"xlsx_area", "xlsx_public_use"}:
                require("Lokale Probe" in text or "Prova locale" in text, "local trial in PDF")
                for src, cells in (("xlsx_area", ("C19", "J40")), ("xlsx_public_use", ("E42", "J6"))):
                    if src in sources_in_trials:
                        require(all(cell in text for cell in cells), f"trial addresses {src}")
            require(("B − A" in text) == (kind == "variants"), "PDF comparison scope")
            marker = sum(cell["received"]["stored"].get("error") == "#NAME?"
                         for r in reports for cell in r["roundtrip"]["results"])
            require(text.count("#NAME?") >= marker, "Excel errors visible in PDF")
            if kind != "variants":
                count = len(data["return_changes"]["inputs"])
                require(f"{count} Eingaben" in " ".join(text.split())
                        or f"{count} dati" in " ".join(text.split()), "input changes in PDF")
            if data["cost"].get("order") == "reversed":
                require("kehrt sich" in text or "si inverte" in text, "PDF reversal warning")
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--sources", type=Path, nargs="+", metavar="FILE",
                        help="read two XLSM/XLSX/XLSM triplets or a shared XLSM/XLSX and two imports")
    parser.add_argument("--template", type=Path,
                        help="check the original hourly data against this template and its clima files")
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    try:
        pair = check(args.folder, args.sources, args.pdf, args.template)
    except ValueError as error:
        parser.error(str(error))
    print("BP-CHECK-RETURNS", pair["kind"], pair["a"]["different"], pair["b"]["different"], "OK")
