"""Exercise the local PVGIS CLI, including changed files and mismatches.

All inputs other than the two original test exports and the synthetic
gable study are created under a temporary BP home.
"""
import argparse
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("study", type=Path)
    parser.add_argument("files", type=Path)
    parser.add_argument("inputs", type=Path)
    cli = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="KH-PVGIS-") as tmp:
        run(cli, Path(tmp))


def run(cli, d):
    env = {**os.environ, "KIONOV_BP_HOME": str(d)}
    src = [cli.files/f"pvgis-test-{name}.json" for name in ("su","we")]
    a, b = src
    linked = d/"case.kionovbp"
    args = ["--kh-pvgis","A",a,"--kh-pvgis","B",b]

    def call(study, *args, valid=True):
        result = subprocess.run([cli.binary.resolve(), study, *args], env=env, capture_output=True, timeout=300)
        assert bool(result.returncode == 0) == valid, (args, result.returncode, result.stderr[-350:])

    def reviews(folder):
        for key in ("V01","V02"):
            path = folder/key/"Statik.json"
            yield json.loads(path.read_bytes())["review"]

    call(cli.study, "--kh-settings", cli.inputs, *args, "--save", linked)
    project = json.loads(linked.read_bytes())["data"]["project"]
    store = d/"KlimaHaus"/"PVGIS"
    for idx, file in enumerate(src):
        sha = hashlib.sha256(file.read_bytes()).hexdigest()
        assert project["cases"][idx]["kh_static"]["solar"]["pvgis"] == {"sha256": sha}
        assert (store/f"{sha}.json").read_bytes() == file.read_bytes()
    wrong = d/"wrong.kionovbp"
    for opts in (args+args, ["--kh-pvgis", "C", a], ["--kh-pvgis","B",d/"absent.json"]):
        call(cli.study, *opts, "--save", wrong, valid=False)
        assert not wrong.exists()
    doc = json.loads(b.read_bytes())
    for issue in ("units", "month", "peak", "sum", "short", "negative", "missing", "azimuth", "mounting"):
        test = copy.deepcopy(doc)
        i = test["inputs"]
        o = test["outputs"]
        if issue == "units":
            test["meta"]["outputs"]["totals"]["variables"]["E_y"]["units"] = "MWh/y"
        if issue == "month":
            o["monthly"]["fixed"][5]["month"] = 5
        if issue == "peak":
            i["pv_module"]["peak_power"] = 0
        if issue == "sum":
            o["totals"]["fixed"]["E_y"] -= .10
        if issue == "short":
            o["monthly"]["fixed"].pop()
        if issue == "negative":
            o["monthly"]["fixed"][7]["E_m"] = -1
        if issue == "missing":
            del test["meta"]
        if issue == "azimuth":
            i["mounting_system"]["fixed"]["azimuth"]["value"] = -181
        if issue == "mounting":
            del i["mounting_system"]["fixed"]
        draft = d/"malformed.json"
        draft.write_text(json.dumps(test))
        call(cli.study, "--kh-pvgis", "B", draft, "--save", wrong, valid=False)
        assert not wrong.exists(), issue
    print("BP-PVGIS-FILES", 12, flush=True)

    def verify(path, state, flag):
        for review in reviews(path):
            q, = [e for e in review["checks"] if e["id"] == "pv-resource"]
            assert q["outcome"] == state, q
            s = review["solar"]
            c = s["pvgis"]
            assert not c[flag], c
            assert not any(e["exception"] for e in s["limits"])

    call(linked, "--kh-pvgis", "A", b, "--kh-pvgis", "B", a, "--kh-static", d/"swapped")
    verify(d/"swapped", "review", "orientation")
    for idx, file in enumerate(src):
        dest = store/(hashlib.sha256(file.read_bytes()).hexdigest()+".json")
        if idx == 0:
            dest.unlink()
        else:
            dest.write_bytes(a.read_bytes())
    call(linked, "--kh-static", d/"lost")
    verify(d/"lost", "missing", "report")
    call(cli.study, "--kh-pvgis", "B", b, "--save", wrong, valid=False)
    assert not wrong.exists()
    print("BP-PVGIS-REJECT", "directions", "missing", "digest", flush=True)

    def synthetic(name, delta):
        opts = []
        for key, file, value in zip(("A", "B"), src, (800, 900)):
            ref = json.loads(file.read_bytes())
            loc = ref["inputs"]["location"]
            if name == "moved":
                loc["latitude"] += 0.01
            rows = ref["outputs"]["monthly"]["fixed"]
            for row in rows:
                row["E_m"] = 50
            rows[-1]["E_m"] = value-550+delta
            ref["outputs"]["totals"]["fixed"]["E_y"] = value+delta
            dest = d/(key+name+".json")
            dest.write_text(json.dumps(ref))
            opts.extend(["--kh-pvgis", key, dest])
        folder = d/name
        call(cli.study, "--kh-settings", cli.inputs, *opts, "--kh-static", folder)
        return folder

    verify(synthetic("moved", -101), "review", "coordinates")
    for name, delta in (("equal", 0), ("below", -0.01)):
        folder = synthetic(name, delta)
        for pos, review in enumerate(reviews(folder)):
            s = review["solar"]
            assert all(e["exception"] == (delta < 0 and (e["nature"] or pos == 0)) for e in s["limits"]), s["limits"]
    print("BP-PVGIS-LIMITS", "distance", "strict", "800", "900", flush=True)


if __name__ == "__main__":
    main()
