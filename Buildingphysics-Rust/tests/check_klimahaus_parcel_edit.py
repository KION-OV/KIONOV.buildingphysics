"""Exercise KH-30 working drawings against both synthetic variants and real Plan codecs."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def load(file):
    return json.loads(file.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cases(path):
    return load(path)["data"]["project"]["cases"]


def edited(raw, delta):
    book = json.loads(raw)
    assert book["format_version"] == 1
    assert book["cad_ng"]["meta"]["uid"].startswith("BP137P-0-")
    assert book["cad_ng"]["meta"]["code"] == "KH-30-0"
    # Retain every edge identity. Reverse both order and endpoints as a CAD
    # program may do. Change only the two rightmost surveyed vertical edges.
    moved = 0
    for item in book["items"]:
        assert item["kind"] == "line"
        item["a"], item["b"] = item["b"], item["a"]
        for q in (item["a"], item["b"]):
            if q["x"] == 16 and q["y"] in [5, -16]:
                q["x"] += delta * 0.5
                moved += 1
            if q["x"] == 13 and q["y"] in [4.5, 2.5]:
                q["x"] -= delta
                moved += 1
    assert moved == 8
    book["items"].reverse()
    book["identities"].reverse()
    return json.dumps(book, ensure_ascii=False).encode("utf-8")


def verify(root, refs=None):
    for name,delta in [("V01",1),("V02",-1)]:
        path = root/name
        report = load(path/"Statik.json")
        b = report["review"]["water"]
        q = b["parcel"]
        assert q["area_m2"] == 420 + delta * 10.5
        assert q["projection_m2"] == q["roofs_m2"] == 95.3296
        assert abs(b["inputs"]["I14"] - (262.6704 + delta * 12.5)) < 1e-8
        assert b["inputs"]["I17"] == 32 - delta * 2
        assert b["values"]["I6"] == q["area_m2"]
        assert abs(b["values"]["I7"] - (145.43016 - delta * 0.35)) < 1e-8
        assert all(r["equal"] for r in b["checks"])
        assert len(b["checks"]) == 45 and not b["confirmed"]
        if refs:
            from check_klimahaus_water import reference
            reference(path, refs/name/"KIONOV-Entwurf.xlsm", b)
        print("BP-PARCEL-RECALC", name, q["area_m2"], b["values"]["I7"], b["improvement_pct"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("binary", type=Path, nargs="?")
    parser.add_argument("example", type=Path, nargs="?")
    parser.add_argument("dest", type=Path, nargs="?")
    parser.add_argument("--codec", type=Path, help="Local kh-plan-io test driver")
    parser.add_argument("--calculate", action="store_true")
    parser.add_argument("--series", type=Path, help="Italian work set from the same A/B project")
    parser.add_argument("--writer", type=Path, help="Local KIONOV-PlanWriter for edited contours")
    args = parser.parse_args()
    if args.verify:
        verify(args.verify, args.reference)
        return
    if not (args.binary and args.example and args.dest):
        parser.error("binary example dest")
    exe = args.binary.resolve()
    folder = args.dest.resolve()
    folder.mkdir(parents=True, exist_ok=False)
    initial = digest(args.example)
    source = args.example.resolve()

    def run(*cmd, reject=False):
        result = subprocess.run([exe, *cmd], capture_output=True, timeout=180)
        assert bool(result.returncode) == reject, (cmd, result.returncode, result.stderr[:300])

    for i, name in enumerate(("A","B")):
        old = cases(source)
        cfg = old[i]["kh_static"]
        target = folder / name
        run(source, "--kh-work-plan", name, "KH-30-0", target, "--it")
        work = target / "KIONOV.plan" / "KH-30-0.json"
        if args.series:
            # Compare the batch copy with a fresh single export. B remains
            # usable after applying A. Only the matching variant may change.
            batch = args.series.resolve(strict=True)
            index = load(batch / "Planverzeichnis.json")
            variant = f"V{i + 1:02d}"
            row, = [r for r in index["sheets"] if r["return_to_model"] == "parcel"
                    and r["code"] == "KH-30-0" and r["variant"] == variant]
            original = batch / variant / "KIONOV.plan" / "KH-30-0.json"
            assert original == batch / row["working_json"] and digest(original) == row["json_sha256"]
            assert load(original) == load(work)
            work = original
        raw = work.read_bytes()
        same = target / "Gleich.json"
        run(source, "--kh-plan-preview", name, work, same)
        assert not load(same)["parcel"]["points"]
        mod = target / "Entwurf.json"
        delta = (1, -1)[i]
        mod.write_bytes(edited(raw, delta))
        files = [mod]
        if args.codec:
            native, project = target/"Plan.kplan", target/"Plan.json"
            subprocess.run([args.codec.resolve(), mod, native, project], check=True)
            files.extend([native, project])
        if args.writer:
            storage = target / "Bearbeitung" / "KIONOV.plan"
            storage.mkdir(parents=True)
            json_file = storage / "KH-30-0.json"
            json_file.write_bytes(mod.read_bytes())
            cmd = [args.writer.resolve(strict=True), "--kh-write", storage]
            result = subprocess.run(cmd, check=True, capture_output=True, timeout=60)
            assert result.stdout.startswith(b"KIONOV.plan/2 ")
            assert json.loads(result.stdout.split(b" ", 1)[1]) == {"KH-30-0": True}
            native = json_file.with_suffix(".kplan")
            pin = digest(native)
            retry = subprocess.run(cmd, capture_output=True, timeout=60)
            assert retry.returncode and digest(native) == pin and digest(json_file) == digest(mod)
            files.append(native)
        expected, report = None, None
        for n, file in enumerate(files):
            before = digest(file)
            preview = target / f"Pruefung-{n}.json"
            run(source, "--kh-plan-preview", name, file, preview)
            doc = load(preview)
            assert doc.pop("sha256") == before and doc["variant"] == name
            assert not doc["rooms"] and not doc["changes"]
            assert doc["reference"] == bool(cfg.get("reference"))
            info = doc["parcel"]
            assert info["before"]["total_m2"] == 420
            assert info["after"]["total_m2"] == 420 + 10.5 * delta
            assert info["after"]["allocated"]["17"] == 32 - 2*delta
            assert info["after"]["allocated"]["16"] == 95.3296
            assert abs(info["after"]["sealed_m2"] - (145.43016 - delta*0.35)) < 1e-8
            assert info["patches"][0]["id"] == "W03"
            assert len(info["points"]) == 4
            assert {s["contour"] for s in info["points"]} == {"boundary","W03"}
            assert report is None or report == doc
            report = doc
            bad = target / f"Falsch-{n}.json"
            run(source, "--kh-plan-preview", "BA"[i], file, bad, reject=True)
            assert not bad.exists()
            dest = target / f"Modell-{n}.kionovbp"
            extra = ["--calculate"] if i == 1 and n == 0 and args.calculate else []
            run(source, "--kh-plan-return", name, file, "--save", dest, *extra)
            actual = cases(dest)
            assert actual[1-i] == old[1-i]
            assert actual[i]["model"] == old[i]["model"]
            saved = actual[i]["kh_static"]
            assert "reference" not in saved and saved["surfaces_confirmed"]
            assert "water_verified" not in saved["audit"].get("facts", [])
            assert saved["parcel"]["types"] == cfg["parcel"]["types"]
            assert saved["parcel"]["boundary"][1]["x"] == 16 + 0.5*delta
            assert saved["parcel"]["areas"][1]["ring"][2]["x"] == 13 - delta
            assert expected is None or actual == expected
            expected = actual
            stale = target / f"Alt-{n}.json"
            run(dest, "--kh-plan-preview", name, file, stale, reject=True)
            assert not stale.exists() and digest(file) == before
        assert work.read_bytes() == raw and digest(args.example) == initial
        source = target / "Modell-0.kionovbp"
        print("BP-PARCEL-RETURN", name, len(files), len(info["points"]),
              info["after"]["total_m2"], info["after"]["allocated"]["17"])


if __name__ == "__main__":
    main()
