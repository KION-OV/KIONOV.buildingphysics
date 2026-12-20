"""Check both open-project observations and reject invalid replays.

Inputs are the separate synthetic R Solar projects. This test never opens
a workbook, executes its macros, or changes the application settings.
"""
import argparse
import copy
import csv
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from check_klimahaus_measurements import read, sha, verify


def check_triplet(report, v):
    summary = read(report / "Importvergleich.json")
    assert summary["layout"] == "excel" and summary["project"] == "KIONOV Hof R Solar " + v
    result = summary["roundtrip"]
    assert result["changed"] == result["different"] == result["cache_differences"] == 0
    assert result["equal"] == 154
    rows = {r["xlsm"]: r for r in summary["rows"]}
    types = {k: r for k, r in rows.items() if "type_source" in r}
    expected = {str(n) + "!P6" for n in range(1, 6 if v == "A" else 7)}
    assert types.keys() == expected and summary["unmapped"] == len(types)
    fields = {r["xlsm"]: r for r in result["fields"]}
    with (report / "Importvergleich.csv").open("r", encoding="utf-8-sig", newline="") as stream:
        table = {r["XLSM"]: r for r in csv.DictReader(stream, delimiter=";")}
    for address, item in types.items():
        key = address.replace("!P6", "!AG6")
        label = fields[address]
        position = "Konstruktionen!C" + str(1 + 20 * (int(address.split("!")[0]) - 1))
        assert rows[key]["xlsx"] == label["xlsx"] == item["type_source"] == position
        assert item["xlsx"] is None and item["status"] == "unmapped"
        assert rows[key]["sent"] == rows[key]["received"] == label["sent"]["value"]
        assert label["original"] == label["received"] == label["type_label"] == {"value": item["received"]}
        assert table[address]["Befund"] == "Typcode bestätigt · " + position
        assert table[address]["Esito"] == "Codice tipo confermato · " + position
    print("BP-CODE-LABELS", v, len(types), "OK", flush=True)


def run(program, template, variant, original, export, imported, folder, replay_only):
    source = folder / "Messwerte.json"
    files = [template, original, export, imported, source]
    pins = list(map(sha, files))
    data = read(source)
    addr = read(folder / "Messadressen.json")
    assert addr["template_sha256"] == pins[0]
    assert addr["project"] == "KIONOV Hof R Solar " + variant
    assert addr["layout"] == "excel" and addr["inputs"] == []
    verify(folder, original, export, imported, pdf=True, opened=True)
    assert read(folder / "Excelvergleich.json")["equal"] == 154

    with TemporaryDirectory(prefix="kh-open-") as directory:
        root = Path(directory)

        def invoke(mode, out, record=None, success=True):
            params = [program, "--kh-" + mode, original, export, imported]
            if record:
                params.append(record)
            proc = subprocess.run([*params, out, "--kh-template", template, "--it"],
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=600)
            if success:
                assert proc.returncode == 0, (mode, proc.stderr[-250:])
                assert out.is_dir()
            else:
                assert proc.returncode and not out.exists(), out.name
            return proc

        trip = root / "roundtrip"
        invoke("check-roundtrip", trip)
        check_triplet(trip, variant)
        replay = root / "replay"
        invoke("review-excel", replay, source)
        verify(replay, original, export, imported, source, pdf=True, opened=True)
        assert not read(replay / "Excelvergleich.json")["live"]
        if not replay_only:
            controls = [
                ("schema", "kionov.klimahaus.excel-readings/1"),
                ("window.checked_inputs", 29751),
                ("window.calculation_version", 0),
                ("window.imported_saved", "yes"),
                ("window.invented", True),
                ("original.sha256", data["imported"]["sha256"]),
                ("imported.role", "Original"),
                ("original.results", data["original"]["results"][1:]),
                ("addresses_sha256", "0" * 64),
            ]
            for name, value in controls:
                false = copy.deepcopy(data)
                target = false
                for field in name.split(".")[:-1]:
                    target = target[field]
                target[name.split(".")[-1]] = value
                fake = root / (name + ".json")
                fake.write_text(json.dumps(false, ensure_ascii=False), encoding="utf-8")
                invoke("review-excel", root / name, fake, False)
                print("BP-REFUSED-OPEN", name, flush=True)
            # A different measured value must remain visible as a disagreement.
            changed = copy.deepcopy(data)
            changed["imported"]["results"][0]["value"] += 1.0
            edited = root / "observed.json"
            edited.write_text(json.dumps(changed, ensure_ascii=False), encoding="utf-8")
            after = root / "observed"
            invoke("review-excel", after, edited)
            verify(after, original, export, imported, edited, pdf=True, example=False, opened=True)
            report = read(after / "Excelvergleich.json")
            assert report["different"] == report["calculation_mismatches"] == report["saved_mismatches"] == 1
            assert not report["live"]
    assert list(map(sha, files)) == pins
    print("BP-OPEN-COMPARED", variant, "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("template", type=Path)
    parser.add_argument("variant", choices=("A", "B"))
    for name in ("original", "export", "imported", "folder"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--replay-only", action="store_true", help="Skip modified-record controls")
    run(**vars(parser.parse_args()))
