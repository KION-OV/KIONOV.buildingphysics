"""Check a prepared or restored 1.3.7 export independently against both Office files."""
from collections import Counter
import argparse
import csv
from pathlib import Path
import re

from check_klimahaus_measurements import decoded, extract, read, same, sha


def verify(folder, original, export, template, companion=None, measurement=None, pdf=False):
    report = read(folder / "Nachrechnung.json")
    path = companion if companion else folder / "Begleitdatei.json"
    assert (folder / "Begleitdatei.json").exists() is (companion is None)
    data = read(path)
    assert report["schema"] == "kionov.klimahaus.paired-export/1"
    assert data["schema"] == "kionov.klimahaus.companion/1"
    assert set(data) == {"schema", "version", "layout", "project", "template_sha256",
                         "original_sha256", "export_sha256", "inputs_sha256", "formulas",
                         "supplements", "checksum"}
    assert report["original_checked"] is (companion is None)
    assert report["approved"] is False
    assert report["companion_sha256"] == sha(path)
    for k in ("layout", "project", "version", "template_sha256", "original_sha256",
              "export_sha256", "inputs_sha256", "formulas"):
        assert data[k] == report[k]
    assert data["version"] == "1.3.7"
    assert sha(original) == report["original_sha256"]
    assert sha(export) == report["export_sha256"]
    assert sha(template) == report["template_sha256"]
    assert re.fullmatch(r"[a-f0-9]{64}", report["inputs_sha256"])
    assert re.fullmatch(r"[a-f0-9]{64}", data["checksum"])
    assert [s["xlsm"] for s in data["supplements"]] == sorted(set(s["xlsm"] for s in data["supplements"]))
    assert all(set(s) == {"xlsm", "value"} for s in data["supplements"])
    if "inventory" in report or (folder / "XLSX-Zellen.csv").exists():
        from check_klimahaus_export_inventory import verify_inventory
        verify_inventory(report, folder, export)
    positions = report["positions"]
    readings = report["readings"]
    inputs = [p["xlsm"] for p in positions]
    outputs = [p["xlsm"] for p in readings]
    assert len(inputs) == len(set(inputs)) and inputs == sorted(inputs)
    assert len(outputs) == len(set(outputs)) == len({x["id"] for x in readings}) == 154
    assert not set(inputs).intersection(outputs)
    assert report["allowed"] >= len(inputs)
    assert report["formulas"] > 0
    assert report["different_from_template"] == sum(x["different_from_template"] for x in positions)
    n = Counter(x["origin"] for x in positions)
    assert n == Counter(export=report["supplied"], type=report["decoded"], companion=report["added"])
    assert report["supplied"] > 0
    supplements = {x["xlsm"]: decoded(x) for x in data["supplements"]}
    assert supplements == {x["xlsm"]: decoded(x) for x in positions if x["origin"] == "companion"}
    assert len(supplements) == report["added"]
    saved = extract(original, inputs, outputs)
    base = extract(template, inputs, [])
    covered = {p["xlsm"]: p for p in positions}
    targets = sorted({p["xlsx"] for p in positions if p["xlsx"]} | set(report["errors"]))
    exported = extract(export, targets, [])
    assert all(exported[k] == ("e", v) for k, v in report["errors"].items())
    assert len(set(p["xlsx"] for p in positions if p["origin"] == "export")) == report["supplied"]
    for p in positions:
        xlsm, xlsx = p["xlsm"], p["xlsx"]
        value = decoded(p)
        assert saved[xlsm] == value, (xlsm, saved[xlsm][0], value[0])
        assert (value != base[xlsm]) is p["different_from_template"], xlsm
        if p["origin"] == "export":
            assert exported[xlsx] == value, (xlsm, xlsx)
        elif p["origin"] == "type":
            kind = xlsm.removesuffix("!P6") + "!AG6"
            assert xlsm.endswith("!P6") and value[0] == "str"
            assert covered[kind]["xlsx"] == xlsx and saved[kind] == exported[xlsx]
        else:
            assert p["origin"] == "companion" and value != base[xlsm]
            assert xlsx is None or exported[xlsx] == ("missing", None)
    assert saved["Allg. Daten - dati generali!E13"] == ("str", data["project"])
    for row in readings:
        assert same(decoded(row["calculated"]), saved[row["xlsm"]]), row["xlsm"]
    if measurement:
        observations = read(measurement)["original"]
        assert observations["role"] == "Original"
        assert observations["sha256"] == report["original_sha256"]
        direct = {v["xlsm"]: decoded(v) for v in observations["results"]}
        assert len(direct) == len(observations["results"]) == len(readings)
        for row in readings:
            assert same(direct[row["xlsm"]], decoded(row["calculated"])), row["xlsm"]
    for name, keys, column in [("Kennwerte", outputs, 1), ("Eingaben", inputs, 0)]:
        with (folder / f"{name}.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            lines = list(csv.reader(stream, delimiter=";"))
        assert [x[column] for x in lines[1:]] == keys
        assert all(len(line) == len(lines[0]) for line in lines)
    assert not list(folder.glob("*.xls*")) and not list(folder.glob("*.ps1"))
    file = folder / "Nachrechnung.pdf"
    assert file.read_bytes().startswith(b"%PDF-")
    if pdf:
        import fitz
        with fitz.open(file) as doc:
            assert all(p.get_text().strip() for p in doc)
            text = re.sub(r"\s+", "", "".join(p.get_text() for p in doc))
            for field in ("inputs", "template", "export", "original", "companion"):
                assert report[f"{field}_sha256"] in text, field
            assert "Begleitdatei.json" in text
    print("BP-PAIRED", report["layout"], len(inputs), len(supplements), len(outputs),
          report["formulas"], "prepared" if not companion else "restored",
          "with-excel" if measurement else "saved", "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("folder", "original", "export", "template"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--companion", type=Path)
    parser.add_argument("--measurement", type=Path)
    parser.add_argument("--pdf", action="store_true")
    verify(**vars(parser.parse_args()))
