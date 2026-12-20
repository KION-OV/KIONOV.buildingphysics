"""Verify the comparison of a saved study and the two-file interchange."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import struct

from check_klimahaus_measurements import decoded, extract, read, same, sha


def state(a, b):
    if not same(a, b):
        return "different"
    if a[0] == "e":
        return "same_error"
    if a in (("missing", None), ("str", "")):
        return "empty"
    if a != b:
        assert a[0] == b[0] == "n"
        return "within_tolerance"
    return "exact"


def validate_rows(folder, label, rows, counts):
    observed = Counter()
    for row in rows:
        a, b = decoded(row["study"]), decoded(row["paired"])
        assert state(a, b) == row["state"], row["xlsm"]
        delta = b[1] - a[1] if a[0] == b[0] == "n" else None
        assert delta == row["delta"], row["xlsm"]
        observed[row["state"]] += 1
    assert set(counts) == {"different", "same_error", "exact", "within_tolerance", "empty"}
    assert counts == {key: observed[key] for key in counts}
    with (folder / f"{label}.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        lines = list(csv.reader(stream, delimiter=";"))
    assert [r[0] for r in lines[1:]] == [r["xlsm"] for r in rows]
    assert all(len(line) == 13 for line in lines)


def title(project, case):
    static = case.get("kh_static") or {}
    example = static.get("example", False) if case.get("kh_static") is not None else (
        project.get("sample") and project["uid"] == "DEMO-HUELLE-6")
    name = project["name"].split(" · ")[0] if example else project["name"]
    return static.get("fields", {}).get("Allg. Daten - dati generali!E13",
                                         f"KIONOV {name} {case['name']}")


def verify(folder, study, original, export, template, companion, plan=None,
           measurement=None, pdf=False, expect_change=False):
    r = read(folder / "Studienvergleich.json")
    record = read(companion)
    assert r["schema"] == "kionov.klimahaus.study-pair/1"
    assert r["version"] == record["version"] == "1.3.7"
    assert r["project"] == record["project"]
    assert r["layout"] == record["layout"]
    assert r["study_sha256"] == sha(study)
    project = read(study)["data"]["project"]
    assert r["study_name"] == project["name"]
    assert [c["name"] for c in project["cases"] if title(project, c) == r["project"]] == [r["variant"]]
    assert r["approved"] is False
    assert (r["absolute"], r["relative"]) == (1e-8, 1e-10)
    pins = r["binding"]
    for field, p in (("original", original), ("template", template), ("export", export), ("companion", companion)):
        assert pins[field + "_sha256"] == sha(p)
        if p != companion:
            assert pins[field + "_sha256"] == record[field + "_sha256"]
    assert pins["inputs_sha256"] == record["inputs_sha256"]
    values = r["results"]
    names = [v["xlsm"] for v in values]
    fields = r["fields"]
    addresses = [v["xlsm"] for v in fields]
    assert len(names) == len(set(names)) == len({v["result_id"] for v in values}) == 154
    assert addresses == sorted(set(addresses))
    assert all(v["result_id"] is None for v in fields)
    validate_rows(folder, "Kennwerte", values, r["metrics"])
    validate_rows(folder, "Eingaben", fields, r["inputs"])
    assert len(addresses) >= max(r["study_fields"], r["paired_fields"])
    saved = extract(original, addresses, names)
    for v in fields:
        assert decoded(v["paired"]) == saved[v["xlsm"]], v["xlsm"]
    for v in values:
        assert same(decoded(v["paired"]), saved[v["xlsm"]]), v["xlsm"]
    if measurement:
        observed = read(measurement)["original"]
        assert observed["sha256"] == pins["original_sha256"]
        direct = {v["xlsm"]: decoded(v) for v in observed["results"]}
        assert len(direct) == len(values)
        for v in values:
            assert same(direct[v["xlsm"]], decoded(v["paired"])), v["xlsm"]
    if plan:
        data = read(plan)
        assert data["Variante"] == r["variant"] and data["Vorlage"] == pins["template_sha256"]
        assert len(data["Eingaben"]) == r["study_fields"]
        rows = {r["xlsm"]: r for r in fields}
        assert set(data["Eingaben"]).issubset(rows)
        for key, raw in data["Eingaben"].items():
            value = decoded({"value": raw})
            assert value == decoded(rows[key]["study"]), key
            if value[0] == "n" and "Zahlen64" in data:
                assert struct.pack(">d", value[1]).hex().upper() == data["Zahlen64"][key]
    audit = r["formulas"]
    total = audit["total"]
    assert total["evaluated"] == record["formulas"] == 811598
    assert (audit["absolute"], audit["relative"]) == (1e-7, 1e-10)
    losses = ("changed", "missing_formula", "additional_formula", "missing_cache", "engine_errors")
    count = sum(total[k] for k in losses)
    for k in total:
        assert total[k] == sum(s["counts"][k] for s in audit["sheets"])
    site = r["study_elevation"]
    paired = r["paired_elevation"]
    elevation = "Objektdaten - dati dell'oggetto!G18"
    for side, data in (("study", site), ("paired", paired)):
        assert data["reference_m"] == next(v[side]["value"] for v in values if v["result_id"] == "height")
        offset = next((v[side]["value"] for v in fields if v["xlsm"] == elevation), None)
        if offset is not None:
            assert data["offset_m"] == offset
        if data["reference_m"] is not None and data["offset_m"] is not None:
            assert data["building_m"] == data["reference_m"] + data["offset_m"]
    kinds = [t["kind"] for t in r["controls"]]
    assert kinds in ([], ["height"], ["legacy_decimal"], ["height", "legacy_decimal"])
    if (site["reference_m"] is not None and site["reference_m"] == paired["reference_m"]
            and site["offset_m"] is not None and paired["offset_m"] is not None
            and not same(("n", site["offset_m"]), ("n", paired["offset_m"]))):
        assert "height" in kinds
    for t in r["controls"]:
        assert len(t["results"]) == len(values)
        assert [x["xlsm"] for x in t["results"]] == names
        tr = Counter(state(decoded(x["study"]), decoded(x["paired"])) for x in t["results"])
        assert tr == Counter(t["metrics"])
        assert t["formulas"]["total"]["evaluated"] == total["evaluated"]
        if t["kind"] == "height":
            assert t["fields"] == [elevation]
            assert t["study_inputs_sha256"] == r["study_inputs_sha256"]
            assert t["paired_inputs_sha256"] != pins["inputs_sha256"]
            assert all(x["study"] == y["study"] for x, y in zip(t["results"], values))
        else:
            assert t["fields"] and t["study_inputs_sha256"] != r["study_inputs_sha256"]
            assert all(x["state"] == "within_tolerance" for x in fields if x["xlsm"] in t["fields"])
            assert t["paired_inputs_sha256"] == (r["controls"][0]["paired_inputs_sha256"]
                                                 if "height" in kinds else pins["inputs_sha256"])
    equal = not (count or r["inputs"]["different"] or r["metrics"]["different"])
    assert r["within_tolerance"] is equal and equal is not expect_change
    with (folder / "Zellvergleich.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        sheets = list(csv.reader(stream, delimiter=";"))[1:]
        assert len(sheets) == len(audit["sheets"])
        assert sum(int(x[3]) for x in sheets) == total["evaluated"]
        assert sum(int(x[6]) for x in sheets) == total["rounded"]
        assert sum(int(x[11]) for x in sheets) == count
    with (folder / "Zellabweichungen.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.reader(stream, delimiter=";"))
        assert "XLSX" in rows[0][-1] and bool(rows[1:]) == bool(count)
    assert not list(folder.glob("*.xls*")) and not list(folder.glob("*.kionovbp"))
    target = folder / "Studienvergleich.pdf"
    assert target.read_bytes().startswith(b"%PDF-")
    if pdf:
        import fitz
        with fitz.open(target) as doc:
            assert all(p.get_text().strip() for p in doc)
            text = re.sub(r"\s+", "", "".join(p.get_text() for p in doc))
            for pin in (r["study_sha256"], pins["export_sha256"], pins["template_sha256"], pins["companion_sha256"]):
                assert pin in text
            # New reports identify the source recorded in JSON. Legacy reports
            # only show up to eight changed or rounded rows.
            if "OriginallautJSON" in text or "OriginaledaJSON" in text:
                assert pins["original_sha256"] in text
                for item in [x for x in fields if x["state"] == "different"][:3]:
                    assert re.sub(r"\s+", "", item["xlsm"]) in text
                    if item["xlsx"]:
                        assert re.sub(r"\s+", "", item["xlsx"]) in text
                for item in values:
                    if item["state"] == "different":
                        assert re.sub(r"\s+", "", item["xlsm"]) in text
                if "height" in kinds and r["metrics"]["different"]:
                    assert "KontrolleG18" in text or "ControlloG18" in text
    print("BP-MATCH", r["project"], r["study_fields"], r["inputs"]["different"],
          r["inputs"]["within_tolerance"], r["metrics"]["different"],
          r["metrics"]["within_tolerance"], count, total["rounded"], "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("folder", "study", "original", "export", "template", "companion"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--measurement", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--expect-change", action="store_true")
    verify(**vars(parser.parse_args()))
