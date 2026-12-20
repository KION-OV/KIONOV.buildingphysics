"""Audit the read-only paired-import report without relying on the original project."""
from collections import Counter
import argparse
import csv
from pathlib import Path
import re

from check_klimahaus_measurements import decoded, extract, read, same, sha
from check_klimahaus_study_pair import state


def table(folder, name, cols):
    with (folder / f"{name}.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        lines = list(csv.reader(stream, delimiter=";"))
    assert lines and all(len(line) == cols for line in lines)
    return lines[1:]


def audit(folder, a):
    assert a["absolute"] == 1e-7 and a["relative"] == 1e-10
    lines = table(folder, "Zellvergleich", 17)
    assert [row[0].removeprefix("'") for row in lines] == [s["sheet"] for s in a["sheets"]]
    total = a["total"]
    for field in total:
        assert sum(s["counts"][field] for s in a["sheets"]) == total[field], field
    assert total["evaluated"] == 811598 and not total["engine_errors"]
    assert sum(int(row[3]) for row in lines) == total["evaluated"]
    assert sum(int(row[6]) for row in lines) == total["rounded"]
    n = sum(total[x] for x in ("changed", "missing_formula", "additional_formula", "missing_cache"))
    assert sum(int(row[11]) for row in lines) == n
    assert bool(table(folder, "Zellabweichungen", 5)) == bool(n)
    return n


def by_name(items):
    result = {x["xlsm"]: x for x in items}
    assert len(result) == len(items)
    return result


def verify(folder, export, companion, imported, template, reference=None, measurement=None, copy=None, pdf=False, expect_equal=False):
    r = read(folder / "Importkontrolle.json")
    c = read(companion)
    pins = r["binding"]
    assert r["schema"] == "kionov.klimahaus.paired-import/1"
    assert c["schema"] == "kionov.klimahaus.companion/1"
    assert r["version"] == c["version"] == "1.3.7"
    assert r["project"] == c["project"] and r["layout"] == c["layout"]
    assert not r["original_checked"] and not r["approved"]
    assert r["absolute"] == 1e-8 and r["relative"] == 1e-10
    assert sha(export) == pins["export_sha256"] == c["export_sha256"]
    assert sha(companion) == pins["companion_sha256"]
    assert sha(template) == pins["template_sha256"] == c["template_sha256"]
    assert c["original_sha256"] == pins["original_sha256"]
    assert c["inputs_sha256"] == pins["inputs_sha256"]
    assert sha(imported) == r["imported_sha256"] and r["imported_sha256"] not in pins.values()
    assert c["formulas"] == r["formulas"]["total"]["evaluated"]
    fields, values = by_name(r["fields"]), by_name(r["results"])
    assert len(values) == len({x["id"] for x in r["results"]}) == 154
    assert set(values).isdisjoint(fields)
    a = "Allg. Daten - dati generali!"
    actual = extract(imported, list(fields) + [a+"E13", a+"K4"], list(values))
    assert actual[a+"E13"] == ("str", c["project"]) and actual[a+"K4"] == ("str", c["version"])
    defaults = extract(template, list(fields), [])
    extra = by_name(c["supplements"])
    exported = extract(export, sorted({x["xlsx"] for x in fields.values() if x["xlsx"]} | set(r["export_errors"])), [])
    for k, err in r["export_errors"].items():
        assert exported[k] == ("e", err)
    for k, v in fields.items():
        before, after = decoded(v["expected"]), decoded(v["imported"])
        assert after == actual[k], k
        assert state(before, after) == v["state"] in {"different", "within_tolerance"}, k
        origin, address = v["provider"], v["xlsx"]
        if origin == "export":
            assert before == exported[address], k
        elif origin == "companion":
            assert before == decoded(extra[k]) and before != defaults[k]
            assert not address or exported[address] == ("missing", None)
        elif origin == "type":
            assert k.endswith("!P6") and exported[address][0] == "n" and before[0] == "str"
        else:
            assert origin is None and before == defaults[k], k
    changed = {k for k, x in fields.items() if x["state"] == "different"}
    assert r["inputs"]["different"] == len(changed)
    assert r["inputs"]["within_tolerance"] == len(fields) - len(changed)
    assert sum(r["inputs"].values()) == 29752
    assert [x[0] for x in table(folder, "Eingabeabweichungen", 8)] == list(fields)
    assert [x[1] for x in table(folder, "Kennwerte", 10)] == list(values)
    for k, x in values.items():
        before = decoded(x["calculated"])
        after = decoded(x["imported"])
        assert x["state"] == state(before, after)
        assert actual[k] == decoded(x["stored"]), k
        assert x["cache"] == state(after, actual[k]), k
        assert x["delta"] == (after[1]-before[1] if before[0] == after[0] == "n" else None)
    for name, attr in (("metrics", "state"), ("cached_metrics", "cache")):
        assert Counter(r[name]) == Counter(x[attr] for x in values.values())
    nf, nc = audit(folder, r["formulas"]), audit(folder/"Gespeichert", r["cached_formulas"])
    assert r["within_tolerance"] is (not (changed or nf or r["metrics"]["different"]))
    assert r["stored_within_tolerance"] is (not (nc or r["cached_metrics"]["different"]))
    for label, attr in (("expected_height", "calculated"), ("imported_height", "imported")):
        elevation = r[label]
        assert elevation["reference_m"] == next(x[attr]["value"] for x in values.values() if x["id"] == "height")
        if None not in [elevation["reference_m"], elevation["offset_m"]]:
            assert elevation["building_m"] == elevation["reference_m"] + elevation["offset_m"]
    if expect_equal:
        assert r["within_tolerance"] and r["stored_within_tolerance"]
    if reference:
        baseline = read(reference)
        assert baseline["project"] == r["project"]
        assert baseline["export_sha256"] == pins["export_sha256"]
        assert baseline["template_sha256"] == pins["template_sha256"]
        assert baseline["import_sha256"] == r["imported_sha256"]
        original = baseline["roundtrip"]
        assert original["original_sha256"] == pins["original_sha256"]
        assert original["changed"] == len(changed)
        assert original["different"] == r["metrics"]["different"]
        assert {k for k, v in by_name(original["fields"]).items() if v["state"] == "different"} == changed
        assert original["cells"]["received"]["total"]["changed"] == nf
        assert original["cells"]["import_cache"]["total"]["changed"] == nc
        for k, v in by_name(original["results"]).items():
            assert same(decoded(v["original"]["calculated"]), decoded(values[k]["calculated"])), k
            assert same(decoded(v["received"]["calculated"]), decoded(values[k]["imported"])), k
    if measurement:
        live = read(measurement)
        assert live["original"]["sha256"] == pins["original_sha256"]
        before = by_name(live["original"]["results"])
        if copy:
            proof = read(copy)
            assert proof["copy_sha256"] == r["imported_sha256"]
            assert proof["import_sha256"] == live["imported"]["sha256"]
            assert proof["original_sha256"] == pins["original_sha256"]
            assert proof["template_sha256"] == pins["template_sha256"]
            assert proof["export_sha256"] == pins["export_sha256"]
            assert r["within_tolerance"] and r["stored_within_tolerance"]
            after = by_name(proof["reopened"]["results"])
        else:
            assert live["imported"]["sha256"] == r["imported_sha256"]
            after = by_name(live["imported"]["results"])
            assert set(by_name(live["original"]["inputs"])) == set(by_name(live["imported"]["inputs"])) == changed
            for role, key in (("original", "expected"), ("imported", "imported")):
                for k, v in by_name(live[role]["inputs"]).items():
                    assert same(decoded(v), decoded(fields[k][key])), (role, k)
        assert before.keys() == after.keys() == values.keys()
        for k, v in values.items():
            assert same(decoded(before[k]), decoded(v["calculated"])), k
            assert same(decoded(after[k]), decoded(v["imported"])), k
    else:
        assert copy is None
    assert not list(folder.rglob("*.xls*")) and not list(folder.rglob("*.ps1"))
    doc = folder / "Importkontrolle.pdf"
    assert doc.read_bytes().startswith(b"%PDF-")
    if pdf:
        import fitz
        with fitz.open(doc) as f:
            assert all(p.get_text().strip() for p in f)
            compact = re.sub(r"\s+", "", "".join(p.get_text() for p in f))
            for h in [pins[k + "_sha256"] for k in ("original", "template", "export", "companion")] + [r["imported_sha256"]]:
                assert h in compact
            for k, v in values.items():
                if "different" in (v["state"], v["cache"]):
                    assert re.sub(r"\s+", "", k) in compact, k
            assert "ohneOriginal" in compact or "senzaoriginale" in compact
    print("BP-PAIRED-IMPORT", r["project"], len(changed), r["metrics"]["different"], nf, nc,
          "copy" if copy else "returned", "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("folder", "export", "companion", "imported", "template"):
        parser.add_argument(name, type=Path)
    for name in ("reference", "measurement", "copy"):
        parser.add_argument("--"+name, type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--expect-equal", action="store_true")
    verify(**vars(parser.parse_args()))
