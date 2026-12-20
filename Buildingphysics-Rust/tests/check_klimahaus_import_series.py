"""Cross-check a local ProCasaClima 1.3.7 return report against a second run.

The offline guest receives the same three files and a small reference. It
gets no paths, cell texts or executable commands from the host report.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path


def fingerprint(data):
    raw = json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(raw.encode("ascii")).hexdigest()


def require(condition, name):
    if not condition:
        raise ValueError(f"Different or incomplete import comparison: {name}")


def close(x, y):
    return (type(x) in (float, int) and type(y) in (float, int)
            and math.isfinite(x) and math.isfinite(y)
            and math.isclose(x, y, abs_tol=1e-8, rel_tol=1e-10))


def results(rows):
    require(len(rows) == len({row["id"] for row in rows}) == 154, "result IDs")
    stored, numbers = [], []
    for row in sorted(rows, key=lambda x: x["id"]):
        values = [row[key] for key in ("original", "received")]
        for item in values:
            require(item["cache_matches"] is True, "missing or different saved result")
            a, b = item["calculated"], item["stored"]
            if type(b["value"]) in (int, float):
                require(close(a["value"], b["value"]) and not a.get("error")
                        and not b.get("error"), "numeric result")
                numbers.append(a["value"])
            else:
                require(fingerprint(a) == fingerprint(b), "non-numeric result")
        stored.append([row[k] for k in ("id", "month", "xlsm", "unit", "state")]
                      + [x["stored"] for x in values])
    return fingerprint(stored), numbers


def coverage(block, own):
    # The number of last-bit differences can depend on the target math library.
    # Require all counts except that split to agree for each sheet.
    require(block["absolute"] == 1e-7 and block["relative"] == 1e-10, "tolerance")
    counts, sheets = Counter(), {}
    for entry in block["sheets"]:
        key, c = entry["sheet"], entry["counts"]
        require(key not in sheets and all(type(n) is int and n >= 0 for n in c.values()), "sheet")
        require(c["rounded"] <= c["numbers"], "rounding count")
        counts.update(c)
        sheets[key] = [entry["expected"], {k: v for k, v in c.items() if k != "rounded"}]
    require(len(sheets) == 87 and dict(counts) == block["total"], "accounting")
    require(counts["evaluated"] == 811598 and not any(counts[k] for k in
            ("missing_formula", "additional_formula", "missing_cache", "engine_errors")), "formulas")
    if own:
        require(counts["changed"] == 0, "disagreement with own workbook")
    return fingerprint(sheets)


def reference(data, pins, direct=False):
    """Build the same comparable observations on the host and in the guest."""
    rt = data["roundtrip"]
    require(data["schema"] == "kionov.klimahaus.import/1"
            and rt["schema"] == "kionov.klimahaus.roundtrip/1", "schema")
    require([rt["original_sha256"], data["export_sha256"], data["import_sha256"],
             data["template_sha256"]] == pins and len(set(pins)) == 4, "source files")
    require(all(len(s) == 64 and bytes.fromhex(s).hex() == s for s in pins), "hash")
    require(not rt["cache_missing"] and not rt["cache_differences"], "saved values")
    fields = rt["fields"]
    require(len({x["xlsm"] for x in fields}) == len(fields) > 0, "project entries")
    require(sum(x["state"] == "different" for x in fields) == rt["changed"]
            == sum(rt["input_changes"].values()), "changed inputs")
    values, numbers = results(rt["results"])
    require(Counter(x["state"] for x in rt["results"]) == Counter(
        equal=rt["equal"], different=rt["different"], empty=rt["empty"], error=rt["errors"]),
        "result categories")
    counts = {side: coverage(rt["cells"][side], side != "received")
              for side in ("original", "import_cache", "received")}
    costs = dict(rt.get("costs", {}))
    if costs:
        row, = [x for x in rt["results"] if x["id"] == "global_cost"]
        for name, side in (("original_total", "original"), ("imported_total", "received")):
            total = costs.pop(name)
            require(close(total, row[side]["calculated"]["value"]), "cost total")
    summary = [rt["changed"], rt["equal"], rt["different"], rt["errors"], rt["empty"],
               rt["cells"]["received"]["total"]["changed"], costs.get("missing_in_import", 0)]
    require(all(type(n) is int and n >= 0 for n in summary), "summary counts")
    if direct:
        require(data["layout"] == "excel" and costs["original"] == costs["exported_equal"] == 109
                and summary == [0, 154, 0, 0, 0, 0, 0], "saved ESPORTA / IMPORTA project")
    return {
        "pins": pins, "direct": direct, "summary": summary, "counts": counts,
        "project": fingerprint([data[k] for k in ("layout", "project", "version", "errors")]),
        "export": fingerprint(sorted(map(fingerprint, data["rows"]))),
        "fields": fingerprint(sorted(fields, key=lambda x: x["xlsm"])),
        "input_changes": fingerprint([rt["input_changes"], rt["export_differences"]]),
        "export_counts": fingerprint([data[k] for k in ("equal", "differences", "defaults", "unmapped")]),
        "costs": fingerprint(costs),
        "results": values, "calculated": numbers,
    }


def compare(expected, actual):
    require(expected.keys() == actual.keys(), "reference format")
    for key in expected:
        if key == "calculated":
            require(all(close(a, b) for a, b in zip(expected[key], actual[key], strict=True)),
                    "recalculated values")
        else:
            require(fingerprint(expected[key]) == fingerprint(actual[key]), key)


def marker(case, ref):
    return " ".join(["BP-SERIES", case, fingerprint(ref), *map(str, ref["summary"]), "OK"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case")
    parser.add_argument("reference", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    expected = json.loads(args.reference.read_bytes())
    report = json.loads((args.folder / "Importvergleich.json").read_bytes())
    compare(expected, reference(report, expected["pins"], expected["direct"]))
    print(marker(args.case, expected), flush=True)
