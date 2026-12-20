"""Cross-platform checks of registered residential, plant, Nature and CasaClima R transfers.

All files are local synthetic examples. Only a separate, ephemeral directory
is used for comparisons. The optional Arch guest consumes the same fixtures.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from check_klimahaus_archive import archive
from check_klimahaus_cells import check as verify_cells
from check_klimahaus_import_cells import check as verify_import_cells
from check_klimahaus_import_checklist import check as verify_checklist
from check_klimahaus_exchange import check as verify_import
from check_klimahaus_export import check as verify_export, values

TYPES = {"network": ("Netz", "AB"), "height": ("Hoehe", "AB"),
         "nature": ("Nature", "AB"), "r": ("R", "AB"),
         "electric": ("Strom", "A"), "home": ("Wohnen", "AB")}

CURRENT = {"height", "home", "nature", "r"}


def settings(kind):
    return "KIONOV_KH_HEAT_" + kind.upper() + "_"


def stages(kind):
    if kind == "home":
        return "Original", "Import", "Inputs"
    return ("Original", "Import", "Transfer", "Costs", "Restored") + (
        ("Factor", "Efficient") if kind in ("network", "height") else ()) + ("Public", "Inputs")


def files(kind, media=None):
    """Map unique, flat guest media names to local files without using a project directory."""
    prefix = settings(kind)
    result = {}

    def add(name, key, leaf=""):
        name = f"{kind}-{name}"
        if media:
            path = media / name
        else:
            path = Path(os.environ[prefix + key])
            if leaf:
                path = path / leaf
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"Missing example {name}")
        result[name] = path

    add("study.kionovbp", "STUDY")
    for v in TYPES[kind][1]:
        for role, ext in (("export", "xlsx"), ("source", "xlsm"), ("returned", "xlsm")):
            add(f"{role}-{v}.{ext}", f"{role.upper()}_{v}")
        for stage in stages(kind):
            leaf = f"{v}-{stage}.json"
            add(leaf, "EXCEL", leaf)
    return result


def assets(kind):
    """Restrict the private offline test image to the synthetic system studies."""
    entries = files(kind)
    group, variants = TYPES[kind]
    study = json.loads(entries[f"{kind}-study.kionovbp"].read_bytes())["data"]["project"]
    if not study.get("sample") or study["uid"] != "DEMO-HUELLE-6":
        raise ValueError("Synthetic study required")
    if [c["name"] for c in study["cases"]] != ["A", "B"]:
        raise ValueError("Expected A and B")
    for i, v in enumerate(variants):
        project = f"KIONOV Hof Wohnen {v}" if kind == "home" else f"KIONOV Hof {group} Solar {v}"
        if study["cases"][i]["kh_static"]["fields"]["Allg. Daten - dati generali!E13"] != project:
            raise ValueError(f"Unexpected study {kind} {v}")
        count, data, _ = values(entries[f"{kind}-export-{v}.xlsx"])
        if kind in CURRENT and (type(data.get("Daten!C53")) not in (int, float) or data["Daten!C53"] != 0):
            raise ValueError(f"Expected height difference of zero in project {v}")
        if count != 16 or data["Daten!C2"] != project:
            raise ValueError(f"Unexpected export {kind} {v}")
    payload = {name: path.read_bytes() for name, path in entries.items()}
    for v in variants:
        hashes = {role: hashlib.sha256(payload[f"{kind}-{role}-{v}.xlsm"]).hexdigest()
                  for role in ("source", "returned")}
        if hashes["source"] == hashes["returned"]:
            raise ValueError("Cannot compare the source to itself")
        for stage in stages(kind):
            doc = json.loads(payload[f"{kind}-{v}-{stage}.json"])
            if ((doc["variant"], doc["version"], doc["file"]) != (v, "1.3.7", stage)
                    or doc["source_sha256"] != hashes["source" if stage == "Original" else "returned"]):
                raise ValueError(f"Unexpected Excel reference {v} {stage}")
    return list(payload.items())


def annual(exe, kind, inputs, study, base, env, media):
    """Compare native annual results with pinned original workbooks, not the re-import."""
    expected = {
        "height": {"A": (1035, 2325, 262), "B": (1319, 2336, 1520)},
        "home": {"A": (646, 2052, 262), "B": (789, 2059, 262)},
        "nature": {"A": (1034, 2342, 262), "B": (1283, 2349, 262)},
        "r": {"A": (1051, 2342, 262), "B": (1300, 2349, 262)},
    }[kind]
    unavailable = {"gwp_lifecycle", "drinking_water", "water_impact", "water_reference",
                   "water_fraction", "icc", "nature_lifecycle", "water", "water_gain"} if kind == "home" else set()
    pinned = base / "pinned.kionovbp"
    destination = base / "calculation"
    args = [exe, study]
    if kind == "height":
        # A new account has no private list cache. Use the supported import
        # options. Below we also verify that no saved settings were changed.
        district = media / "district.zip" if media else Path(env["KIONOV_KH_NETWORK"])
        device = media / "ventilation.xlsm" if media else Path(env["KIONOV_KH_VMC"])
        for v, row, code, power, group in (("A", 72, 100, 12, 1), ("B", 5, 1, 20, 3)):
            args.extend(["--kh-network", v, district, str(row), str(code), str(power),
                         "--kh-vmc", v, "1", device, str(group), "5", "1"])
    for v in expected:
        args.extend(["--kh-reference", v, inputs[f"{kind}-source-{v}.xlsm"]])
    subprocess.run([*args, "--save", pinned, "--de"], env=env, timeout=420, check=True)
    original, attached = (json.loads(p.read_bytes())["data"]["project"]["cases"] for p in (study, pinned))
    assert len(original) == len(attached) == 2
    for src, dst in zip(original, attached):
        assert src["name"] == dst["name"]
        assert dst["kh_static"].pop("reference")
        assert src["kh_static"] == dst["kh_static"], src["name"]
    subprocess.run([exe, pinned, "--kh-static", destination, "--it"], env=env, timeout=480, check=True)
    reports = {}
    for i, (v, (fields, results, m)) in enumerate(expected.items(), 1):
        variant = destination / f"V{i:02}"
        report = json.loads((variant / "ProCasaClima/Abgleich.json").read_bytes())
        native = json.loads((variant / "Statik.json").read_bytes())
        sha = hashlib.sha256(inputs[f"{kind}-source-{v}.xlsm"].read_bytes()).hexdigest()
        assert report["source_sha256"].lower() == sha
        assert report["variant"] == native["variant"] == v
        assert report["fields"] == native["fields"] == fields
        assert report["annual_complete"] and report["deviations"] == 0 and not report["extra"]
        assert len(report["missing"]) == len(unavailable) and set(report["missing"]) == unavailable
        assert len(report["results"]) == results and all(r["equal"] for r in report["results"])
        assert native["elevation"] == {"reference_m": m, "offset_m": 0, "building_m": m}
        assert len(native["sections"]) == 71 and all(s["engine_errors"] == 0 for s in native["sections"])
        assert native["seasonal_sum_ok"] and len(native["months"]) == 12
        allow_control = (kind, v) in {("height", "B"), ("home", "A")}
        total = verify_cells(variant, allow_control=allow_control)
        assert total["evaluated"] == 811598 and total["changed"] == (2 if allow_control else 0)
        trace = report["precision"]
        assert trace["windows_decimal"] and len(trace["inputs"]) == ({"A": 6, "B": 3} if kind == "home"
                                                                       else {"A": 7, "B": 5})[v]
        if allow_control:
            assert trace["encoded"] == (["Radix!C48", "Radix!C49"] if kind == "home"
                                         else ["Radix!C58", "Radix!C141"])
        else:
            assert "control" not in trace
        if kind in ("nature", "r"):
            assert native["values"]["icc"] == (394 if v == "A" else 532)
            assert native["values"]["water"] == (0.53 if v == "A" else 0.63)
            assert native["review"]["public_building"] is (v == "A")
            assert len(native["review"]["economics"]["checks"]) == 189
            assert len(native["review"]["solar"]["values"]) == 174
            assert len(native["review"]["water"]["checks"]) == 39
        reports[v] = variant
        print("BP-ANNUAL", kind, v, fields, results, len(unavailable), m, "OK", flush=True)
    return pinned, reports


def test(exe, kind, media=None):
    inputs = files(kind, media)
    before = {name: hashlib.sha256(f.read_bytes()).digest() for name, f in inputs.items()}
    with TemporaryDirectory(prefix="kh-heating-") as temp:
        base = Path(temp)
        local = base / "local"
        local.mkdir()
        env = dict(os.environ, KIONOV_BP_HOME=str(local))
        study = inputs[f"{kind}-study.kionovbp"]
        if kind in ("network", "electric"):
            copy = base / "old-transfer.kionovbp"
            archive(exe, kind, study, copy, env)
            study = copy
        reports = {}
        if kind in CURRENT:
            # Attaching the reference changes the study fingerprint. Both checks
            # must open that same version, including its saved reference digest.
            study, reports = annual(exe, kind, inputs, study, base, env, media)
        for v in TYPES[kind][1]:
            source, transfer, received = (inputs[f"{kind}-{role}-{v}.{ext}"] for role, ext in
                                           (("source", "xlsm"), ("export", "xlsx"), ("returned", "xlsm")))
            export = base / f"Export-{v}"
            report = base / v
            subprocess.run([exe, study, "--kh-check-export", v, transfer, export],
                           env=env, timeout=240, check=True)
            verify_export(export, transfer, source=reports.get(v), fixture="network" if kind == "height" else kind)
            subprocess.run([exe, "--kh-check-roundtrip", source, transfer, received, report],
                           env=env, timeout=300, check=True)
            for stage in stages(kind):
                filename = f"{v}-{stage}.json"
                (base / filename).write_bytes(inputs[f"{kind}-{filename}"].read_bytes())
            verify_import(report, source, transfer, received, "launcher", base, trial=kind != "home", control=True)
            verify_import_cells(report, kind, v)
            verify_checklist(report)
            print("BP-HEATING", kind, v, len(stages(kind)), "OK", flush=True)
    assert before == {name: hashlib.sha256(f.read_bytes()).digest() for name, f in inputs.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("kind", choices=TYPES)
    parser.add_argument("--media", type=Path)
    args = parser.parse_args()
    if args.media is None:
        assets(args.kind)
    test(args.exe.resolve(), args.kind, args.media)
