"""Cross-check the synthetic R / F2 case against the input plan and optional Excel drafts.

The F2 example is intentionally separate from R Solar. An installation or
soil assumption is neither a measured surface temperature nor an exemption.
"""
import argparse
import hashlib
import json
from collections import Counter
from math import fsum, isclose
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def close(value, expected):
    assert type(value) in (float, int) and isclose(value, expected, abs_tol=1e-7, rel_tol=1e-10), (value, expected)


def study_checks(path, hours):
    data = read(path)["data"]
    assert not any(data.get(key) for key in ("link", "dossiers", "joint_runs"))
    project = data["project"]
    assert project["sample"] and project["uid"] == "DEMO-HUELLE-6"
    assert project["site"]["kind"] == "renovation" and project["site"]["city"] == "Bolzano"
    assert project["name"] == "Haus am Hof · KlimaHaus R · F2 · A.11"
    assert len(project["weather"]["hours"]) == hours and data["selected"] == 1
    assert [c["name"] for c in project["cases"]] == ["A", "B"]
    for c in project["cases"]:
        v = c["name"]
        assert len(c["model"]["zones"]) == 9
        close(c["usage"]["occupancy"] * 9, 4)
        cfg = c["kh_static"]
        assert cfg["example"] and cfg["audit"]["target"] == "renovation" and not cfg["audit"].get("evidence")
        assert "ψ = 1 W/(mK)" in cfg["notes"] and "40 m" in cfg["notes"]
        assert ("800 mm" in cfg["notes"]) == (v == "B")
        assert cfg["gauge"]["foundation"] == "raft" and cfg["types"] == {"BP01@1": 11}
        assert len(cfg["solar"]["arrays"]) == 2
        j = cfg["audit"]["joints"]
        assert j["conservative"] and not j["places"] and not j["types"]
        assert len(j["installation"]) == 7 and all(d["assumed"] for d in j["installation"].values())
        assert list(j["rafts"]) == ["BP01@1"]
        raft = j["rafts"]["BP01@1"]
        assert raft["assumed"] and raft["row"] == 14 and raft["drop_mm"] == 150
    return project["cases"]


def bridges(x, fields, v):
    summary = x["review"]["joints"]
    totals = summary["balance"]
    assert totals["assigned"] == totals["fallback"] == len(summary["rows"]) == 122
    assert not any(totals[k] for k in ("missing", "modeled", "omitted", "assumed", "unrelated"))
    expected = {f"J-{i:04}" for i in range(1, 123)}
    positions = {row["id"]: row for row in summary["rows"]}
    assert set(positions) == expected
    joined = Counter()
    for entry in totals["postings"]:
        row = entry["row"]
        ids = entry["ids"]
        assert ids and entry["agrees"]
        joined.update(ids)
        ground = entry["ground"]
        if ground:
            assert row == 14 and ids == [f"J-{i:04}" for i in range(47, 59)]
            length, psi = ("calc boden-terr(det)!L14", "calc boden-terr(det)!K14")
        else:
            assert 12 <= row <= 42
            length, psi = f"WB-PT!D{row}", f"WB-PT!E{row}"
        for tag in ids:
            item = positions[tag]
            assert item["ground"] is ground and item["row"] == row
            assert item["origin"] == "fallback" and not item.get("resolution") and item["psi"] == 1
        metres = fsum(positions[tag]["metres"] for tag in ids)
        close(fields[length], metres)
        close(fields[psi], 1)
        close(entry["linear_w_k"], metres)
    assert joined == Counter(expected)
    thresholds = [r for r in positions.values() if r["kind"] == "threshold"]
    assert len(thresholds) == 1 and not thresholds[0]["ground"]
    close(totals["ground_w_k"], 38.90)
    close(totals["ground_w_k"] + thresholds[0]["metres"], 40)
    close(totals["exterior_w_k"], 261.63944771428874 if v == "A" else 266.60647457721916)
    # Row 14 receives gross length times psi. The final bridge metric
    # already includes the *effective* increment from the ground model.
    floor, = x["review"]["ground"]
    assert floor["matched"] and floor["link"]["detail"] == 14
    close(floor["uncorrected"], totals["ground_w_k"])
    close(floor["conductance_with_bridges"] - floor["conductance"], totals["ground_w_k"])
    close(floor["bridge_conductance"], 13.62119984124104 if v == "A" else 11.072290518257555)
    close(x["values"]["bridges"], totals["exterior_w_k"] + floor["bridge_conductance"])
    ground = {k.split("!")[1]: n for k, n in fields.items() if k.startswith("calc boden-terr(det)!")}
    assert ground["B14"] == "BP BP01@1"
    for addr, value in {"C14": 41.44, "G6": 2, "G7": 2, "G9": 40, "G10": 0}.items():
        close(ground[addr], value)
    edge = {k: ground[k] for k in ("E14", "F14", "G14") if k in ground}
    assert edge == ({} if v == "A" else {"E14": 2, "F14": .08, "G14": .8})


def energy(x, v):
    assert not x["errors"] and x["seasonal_sum_ok"] and len(x["months"]) == 12
    assert set(x["issues"]) == ({"example", "bridge-fallback"} | ({"cooling-unmet"} if v == "B" else set()))
    values = x["values"]
    targets = {"A": (24821.79208765042, 1088.022727280164, 181255.63427171193, 394),
               "B": (25666.43587962469, 358.6624799997969, 178305.18296068424, 532)}
    for field, value in zip(("heat", "cool", "global_cost", "icc"), targets[v], strict=True):
        close(values[field], value)
    assert values["nature_state"] == "Non soddisfatto"
    assert values["rating"] == "G" and values["summer"] == "Soddisfatto"
    failed = {c["id"] for c in x["review"]["checks"] if c["outcome"] == "failed"}
    expected = {"r-class", "nature-products", "nature-product-bonus"}
    assert failed == (expected | ({"gen-K1-combustion"} if v == "A" else set()))
    plant = x["review"]["production"]
    assert plant["cooling"] == 1
    def cell(col, row):
        return plant["values"][f"monatliche Berechnung!{col}{row}"]
    for base in (158, 176):
        # The April residual is real but excluded from the template's annual row.
        assert cell("QH", base + 3) > 0
        for col in ("OV", "OZ", "QH"):
            close(cell(col, base + 12), fsum(cell(col, base + i) for i in range(4, 9)))
        may = base + 4
        close(cell("QH", may), cell("OV", may) - cell("OZ", may))
        close(cell("QH", base + 12), 0 if v == "A" else 17.216001005368625)
        if v == "B":
            close(cell("OZ", may), 99.84)


def draft(folder, x, path, v):
    report = read(folder / "ProCasaClima/Abgleich.json")
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    assert report["source_sha256"] == sha
    for key in ("model_sha256", "input_sha256", "template_sha256", "fields", "variant"):
        assert report[key] == x[key]
    assert report["annual_complete"] and not report["extra"]
    assert not report["missing"] and not report["deviations"]
    assert report["structure"]["formulas"] == {"expected": 811612, "changed": 0, "missing": 0, "additional": 0}
    assert len(report["results"]) == (2334 if v == "A" else 2341)
    assert all(r["equal"] for r in report["results"])
    for key in ("heat", "cool", "global_cost", "icc"):
        entry, = [r for r in report["results"] if r["id"] == key]
        close(entry["reference"], x["values"][key])
    totals = report["cells"]["total"]
    assert totals["evaluated"] == 811598 and len(report["cells"]["sheets"]) == 87
    assert not any(totals[k] for k in ("changed", "missing_formula", "missing_cache",
                                        "additional_formula", "engine_errors"))
    assert totals["same_errors"] == (64318 if v == "A" else 64240)
    print("BP-R-A11-EXCEL", v, sha, len(report["results"]), totals["evaluated"], "OK", flush=True)


def check(root, study=None, hours=8760, excel=None, fem=False):
    cases = study_checks(study, hours) if study else None
    if (root / "Berechnung").is_dir():
        root = root / "Berechnung"
    for i, v in enumerate("AB"):
        folder = root / f"V0{i + 1}"
        x = read(folder / "Statik.json")
        p = read(folder / "Eingabeplan.json")
        assert x["version"] == p["Version"] == "1.3.7"
        assert x["project"] == p["Projekt"] == "DEMO-HUELLE-6"
        assert x["variant"] == p["Variante"] == v and x["example"]
        assert x["model_sha256"] == p["Modell"] and x["template_sha256"] == p["Vorlage"]
        fields = p["Eingaben"]
        assert fields["Allg. Daten - dati generali!E13"] == "KIONOV Hof R A11 " + v
        assert x["fields"] == len(fields) == (1049 if v == "A" else 1301)
        bridges(x, fields, v)
        energy(x, v)
        if excel:
            draft(folder, x, excel[i], v)
        if cases:
            cfg = cases[i]["kh_static"]
            if cfg.get("reference"):
                assert excel and cfg["reference"]["sha256"] == hashlib.sha256(excel[i].read_bytes()).hexdigest()
                assert cfg["reference"]["template"] == x["template_sha256"]
        if fem:
            preview = read(folder / "FEM/FEM.json")
            summary = preview["coverage"]
            assert preview["preview_only"] and not summary["used_for_deduction"]
            assert summary["benchmark_passed"] and summary["positions"] == 122
            sections = preview["sections"]
            roofs = {pos for q in sections if q["model"].get("roof") for pos in q["positions"]}
            split = {pos for q in sections if q["model"].get("span") for pos in q["positions"]}
            extra = (folder / "FEM/FEM-Schnitte.csv").is_file()
            if extra:
                assert roofs == set(range(34, 46)) and split == {11, 19}
                assert summary["skipped"] == 0 and summary["below_a11"] == (60 if v == "A" else 52)
            else:
                # Earlier dossiers cover only level roofs and equal-height corners.
                assert not roofs and not split
                assert summary["skipped"] == 13 and summary["below_a11"] == (48 if v == "A" else 52)
            count = 122 if extra else 109
            assert summary["calculated"] == summary["converged"] == summary["a11_compared"] == count
        print("BP-R-A11", v, x["fields"], "122 12 38.90 OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--study", type=Path)
    parser.add_argument("--hours", type=int, choices=(24, 8760, 8784), default=8760)
    parser.add_argument("--excel", type=Path, nargs=2, metavar=("A", "B"))
    parser.add_argument("--fem", action="store_true")
    args = parser.parse_args()
    check(args.root, args.study, args.hours, args.excel, args.fem)
