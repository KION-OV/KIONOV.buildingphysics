"""Exercise the same saved KIONOV.plan revisions with both native executables.

The private fixtures are outputs of the Plan reader applied to the synthetic
Bauteile example and to the two floor variants from check_klimahaus_kplan.py.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def load(path):
    return json.loads(path.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(exe, files, snapshots, example):
    def run(*args, reject=False):
        result = subprocess.run([exe, *args], env=dict(os.environ, KIONOV_BP_HOME=str(local)),
                                capture_output=True, timeout=180)
        assert (result.returncode != 0) == reject, (args, result.returncode, result.stderr[-320:])

    def rejected(name, snapshot, plan):
        target = tmp / f"rejected-{name}.kionovbp"
        run(snapshot, "--kh-cad", plan, "--save", target, "--de", reject=True)
        assert not target.exists(), name

    with TemporaryDirectory(prefix="kh-storeys-") as work:
        tmp = Path(work)
        local = tmp / "local"
        local.mkdir()
        sources = {}
        for name in ("Bauteile", "floor-A", "floor-B"):
            snapshot = snapshots / f"{name}.bp-plan.json"
            doc = load(snapshot)
            uid = doc["meta"]["uid"]
            assert uid == "KIONOV-MUSTER-HOF" if name == "Bauteile" else uid.startswith("BP137-")
            assert doc["commit"]["number"] == (2 if name == "Bauteile" else 1)
            stairs = 0 if name == "Bauteile" else 1
            homes = []
            for ext in (["kplan"] if name == "Bauteile" else ["json", "kplan"]):
                plan = example if name == "Bauteile" else files / f"{name}.{ext}"
                sources.update({plan: digest(plan), snapshot: digest(snapshot)})
                project = tmp / f"{name}-{ext}.kionovbp"
                run(snapshot, "--kh-cad", plan, "--save", project, "--it")
                study = load(project)["data"]
                p = study["project"]
                assert p["uid"] == uid and len(p["cases"]) == 2
                assert study["link"]["base"]["plan_inputs"]["commit"] == doc["commit"]
                cad = [c["kh_static"]["cad"] for c in p["cases"]]
                assert cad[0] == cad[1] and cad[0]["uid"] == uid and cad[0]["sha256"] == digest(plan)
                assert cad[0].get("revision") == (doc["commit"] if ext == "kplan" else None)
                house = cad[0]["house"]
                assert len(house["levels"]) == 2 and len(house["stairs"]) == stairs
                homes.append(house)
            assert all(h == homes[0] for h in homes)
            out = tmp / name
            run(project, "--kh-plans", out, "--de")
            for tag in ("V01", "V02"):
                root = out / tag
                model = load(root / "Modell.json")
                assert model["cad_source"] == digest(plan)
                assert sorted(model["floors"]) == ["0", "1"]
                for sheet in ("KlimaHaus.pdf", "Anschluesse.pdf"):
                    assert (root / sheet).read_bytes().startswith(b"%PDF-")
                for level in range(2):
                    sheet = f"KH-02-{level}"
                    view = load(root / "KIONOV.plan" / f"{sheet}.json")
                    cad = view["cad_ng"]
                    assert cad["house"]["active"] == level
                    assert len(cad["rooms"]["records"]) == 9
                    assert len(cad["house"].get("stairs", [])) == stairs
                    assert len(cad["house"]["levels"]) == 2
                    assert len({q["id"] for q in view["items"]}) == len(view["items"]) > 0
                    assert b"ENTITIES" in (root / f"{sheet}.dxf").read_bytes()
                assert len(list((root / "Anschluesse").glob("KH-08-*.dxf"))) > 0
            print("BP-STOREYS", name, "OK", flush=True)

        snapshot = snapshots / "floor-A.bp-plan.json"
        plan = files / "floor-A.kplan"
        for label in ("changed-revision", "changed-content", "wrong-plan", "floor-B"):
            path = files / f"{label}.kplan"
            sources[path] = digest(path)
            rejected(label, snapshot, path)
        for label in ("number", "digest", "missing", "legacy", "uid"):
            doc = load(snapshot)
            if label == "legacy":
                doc.pop("commit")
            elif label == "missing":
                del doc["commit"]["digest"]
            elif label == "uid":
                doc["meta"]["uid"] = "KIONOV-MUSTER-HOF"
            else:
                doc["commit"][label] = 2 if label == "number" else "0" * 64
            changed = tmp / f"{label}.bp-plan.json"
            changed.write_text(json.dumps(doc), encoding="utf-8")
            rejected(label, changed, plan)
        for suffix in ("-wal", "-journal"):
            copy = tmp / f"busy{suffix}.kplan"
            copy.write_bytes(plan.read_bytes())
            side = copy.with_name(copy.name + suffix)
            side.write_bytes(b"unfinished transaction")
            rejected(suffix, snapshot, copy)
            assert digest(plan) == digest(copy) and side.read_bytes() == b"unfinished transaction"
        assert all(digest(path) == old for path, old in sources.items())
        print("BP-STOREYS rejections OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("exe", "plans", "snapshots", "example"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    verify(args.exe.resolve(), args.plans.resolve(), args.snapshots.resolve(), args.example.resolve())
