"""Run a working-copy edit on two floors and check IDs, variant and areas.
Run on a copy of the synthetic annual example. Every output uses a new path.
"""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess


def study(path):
    return json.loads(path.read_bytes())["data"]["project"]["cases"]


def edited_plan(raw, name):
    v = json.loads(raw)
    assert v["format_version"] == 1
    assert v["cad_ng"]["meta"]["uid"].startswith("BP137-")
    h = v["cad_ng"]["house"]
    assert h["active"] == 0 and len(h["levels"]) == 2
    eg = v["items"]
    assert eg[2]["kind"] == "window" and eg[2]["id"] == 3 and eg[4]["kind"] == "door"
    eg[2]["a"]["y"] = -0.25
    eg[2]["height"] = 1.25
    eg[2]["sill"] = 1.10
    eg[4]["height"] = 2.15
    og = h["levels"][1]["plan"]["items"]
    assert og[2]["kind"] == "window"
    og[2]["height"] = 1.35
    for end in ("a", "b"):
        eg[9][end], eg[10][end] = eg[10][end], eg[9][end]
    # The source and assigned room are different concepts.
    v["cad_ng"]["rooms"]["records"][0]["info"]["name"] = "Studio " + name
    h["active"] = 1
    h["levels"][0]["plan"]["items"] = eg
    h["levels"][1]["plan"]["items"] = []
    v["items"] = og
    return json.dumps(v, ensure_ascii=False).encode()


def visible(raw):
    doc = json.loads(raw)
    items = doc["items"] + doc["cad_ng"]["house"]["levels"][1]["plan"]["items"]
    index = {x["id"]: x for x in items}
    assert len(items) == len(index)
    return index


def previous_worksheet(args, name, source, raw, expected, target):
    """The new chains must not renumber windows on higher floors."""
    old = target / "Previous"
    subprocess.run([args.previous.resolve(), args.example, "--kh-work-plan", name, "KH-02-0", old], check=True)
    file = old / "KIONOV.plan" / "KH-02-0.json"
    initial = file.read_bytes()
    before, after = visible(initial), visible(raw)
    assert before.keys() < after.keys()
    for key, item in before.items():
        assert after[key]["kind"] == item["kind"]
        if item["kind"] in ("window", "door", "wall"):
            assert item == after[key]
    for key in after.keys() - before.keys():
        assert key > max(before) and after[key]["kind"] == "dim"
    edit = old / "Edit.json"
    edit.write_bytes(edited_plan(initial, name))
    result = old / "Preview.json"
    subprocess.run([args.binary.resolve(), source, "--kh-plan-preview", name, edit, result], check=True)
    view = json.loads(result.read_bytes())
    assert view.pop("sha256") == hashlib.sha256(edit.read_bytes()).hexdigest()
    assert view == {k: v for k, v in expected.items() if k != "sha256"}
    assert initial == file.read_bytes()
    print("BP-PREVIOUS-PLAN", name, len(before), len(after) - len(before))


def calculation_results(path):
    records = json.loads(path.read_bytes())["data"]["records"]
    return [{key: value for key, value in rec.items() if key not in {"id", "elapsed_ms"}}
            for rec in records]


def native_return(args, name, source, edit, target, report, cases, args_calc):
    """Run the same two-floor edit through the public Plan kernel."""
    folder = (target / "Revision" / "KIONOV.plan").resolve()
    folder.mkdir(parents=True)
    vector = folder / "KH-02-0.json"
    vector.write_bytes(edit.read_bytes())
    subprocess.run([args.writer.resolve(), "--kh-write", folder], check=True, timeout=180)
    native = vector.with_suffix(".kplan")
    digest = hashlib.sha256(native.read_bytes()).hexdigest()
    binary = args.binary.resolve()
    output = target / "Vorschau-Plan.json"
    subprocess.run([binary, source, "--kh-plan-preview", name, native, output], check=True, timeout=180)
    assert json.loads(output.read_bytes()) == {**report, "sha256": digest}
    result = target / "Modell-Plan.kionovbp"
    subprocess.run([binary, source, "--kh-plan-return", name, native, "--save", result, *args_calc],
                   check=True, timeout=180)
    assert study(result) == cases
    assert calculation_results(result) == calculation_results(target / "Modell.kionovbp")
    for reason, base, variant in (("stale", result, name),
                                  ("variant", source, "B" if name == "A" else "A")):
        rejected = target / (reason + ".json")
        status = subprocess.run([binary, base, "--kh-plan-preview", variant, native, rejected],
                                capture_output=True, timeout=180)
        assert status.returncode != 0 and not rejected.exists(), reason
    assert vector.read_bytes() == edit.read_bytes()
    assert hashlib.sha256(native.read_bytes()).hexdigest() == digest
    print("BP-NATIVE-EDIT", name, "same changes, stale and crossed inputs rejected")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("example", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("--calculate", action="store_true")
    parser.add_argument("--writer", type=Path, help="Also test edited .kplan via PlanWriter and the installed PlanReader")
    parser.add_argument("--previous", type=Path, help="Pre-chain executable to verify legacy item numbers")
    args = parser.parse_args()
    base = args.dest
    base.mkdir(parents=True, exist_ok=False)
    initial = args.example.read_bytes()
    source = args.example
    for i, name in enumerate(("A", "B")):
        old = study(source)
        target = base / name
        subprocess.run([args.binary.resolve(), args.example, "--kh-work-plan", name, "KH-02-0", target], check=True)
        raw = (target / "KIONOV.plan" / "KH-02-0.json").read_bytes()
        edit = target / "Arbeitskopie.json"
        edit.write_bytes(edited_plan(raw, name))
        digest = hashlib.sha256(edit.read_bytes()).hexdigest()
        report = target / "Vorschau.json"
        subprocess.run([args.binary.resolve(), source, "--kh-plan-preview", name, edit, report], check=True)
        v = json.loads(report.read_bytes())
        assert v["sha256"] == digest and v["variant"] == name
        assert len(v["rooms"]) == 1 and len(v["changes"]) == 5
        assert len([p for p in v["changes"] if p["from"] != p["to"]]) == 2
        assert {p["floor"] for p in v["changes"]} == {0, 1}
        assert v["reference"] == bool(old[i].get("kh_static", {}).get("reference"))
        if args.previous:
            previous_worksheet(args, name, source, raw, v, target)
        result = target / "Modell.kionovbp"
        args_calc = ["--calculate"] if i == 1 and args.calculate else []
        subprocess.run([args.binary.resolve(), source, "--kh-plan-return", name, edit, "--save", result, *args_calc], check=True)
        cases = study(result)
        assert old[1 - i] == cases[1 - i]
        assert "reference" not in cases[i]["kh_static"]
        assert not cases[i]["kh_static"]["surfaces_confirmed"]
        m = cases[i]["model"]
        for f in m["faces"]:
            assert abs(f["opaque"] + sum(op["area"] for op in f["openings"]) - f["gross"]) < 1e-6
        openings = {o["id"]: (o, f["from"]) for f in m["faces"] for o in f["openings"]}
        assert abs(openings[20][0]["area"] - 1.625) < 1e-7
        assert openings[21][1] == 4 and openings[22][1] == 3
        assert m["zones"][0]["name"].endswith("Studio " + name)
        if args.writer:
            native_return(args, name, source, edit, target, v, cases, args_calc)
        assert (target / "KIONOV.plan" / "KH-02-0.json").read_bytes() == raw
        assert hashlib.sha256(edit.read_bytes()).hexdigest() == digest
        assert args.example.read_bytes() == initial
        source = result
        print("BP-PLAN", name, v["reference"], v["evidence"], len(v["changes"]), len(v["rooms"]))


if __name__ == "__main__":
    main()
