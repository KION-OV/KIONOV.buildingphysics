"""Check saved KIONOV.plan working copies against the JSON exchange on either OS.

Use only the synthetic outputs from the local Plan codec and parcel tests.
Original studies and the supplied Plan files are kept read-only.
"""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(path):
    return json.loads(path.read_bytes())


def fixture(root, floors, lots):
    import sqlite3
    root.mkdir(exist_ok=False)
    for n, label in enumerate(("A","B"), 1):
        for kind, file in (("floor", floors/f"P{n:02}"), ("lot", lots/label/"Plan")):
            uid = load(file.with_suffix(".json"))["cad_ng"]["meta"]["uid"]
            assert uid.startswith("BP137-" if kind=="floor" else "BP137P-")
            for ext in (".kplan", ".json"):
                raw = file.with_suffix(ext).read_bytes()
                assert 0 < len(raw) < 1_000_000
                (root/f"{kind}-{label}{ext}").write_bytes(raw)
    # Only the three new local copies are modified. A parser must not present
    # their content as a revision saved by KIONOV.plan.
    for name, statement in (
        ("changed-content", "UPDATE project SET body=CAST(body||' ' AS BLOB)"),
        ("changed-revision", "UPDATE revisions SET digest=lower(hex(zeroblob(32)))"),
        ("wrong-plan", "PRAGMA application_id=0"),
    ):
        dest = root/f"{name}.kplan"
        dest.write_bytes((root/"floor-A.kplan").read_bytes())
        db = sqlite3.connect(dest)
        try:
            db.execute(statement)
            db.commit()
        finally:
            db.close()


def run(*args, reject=False):
    p = subprocess.run([str(x) for x in args], capture_output=True, timeout=360)
    assert (p.returncode != 0)==reject, (args, p.returncode, p.stderr[-400:])


def verify(exe, study, files, output, kind):
    exe=exe.resolve()
    output.mkdir(exist_ok=False)
    initial = digest(study)
    current = study
    for label in ("A","B"):
        base = files/f"{kind}-{label}"
        reports = []
        for ext in (".kplan",".json"):
            path = base.with_suffix(ext)
            original = digest(path)
            report = output/f"preview-{label}-{ext[1:]}.json"
            run(exe,current,"--kh-plan-preview",label,path,report,"--it")
            doc = load(report)
            assert doc.pop("sha256") == original == digest(path)
            assert doc["variant"]==label
            reports.append(doc)
        assert reports[0]==reports[1]
        if kind=="lot":
            assert len(doc["parcel"]["points"])==4
        else:
            assert len(doc["rooms"])==1 and len(doc["changes"])==5
        wrong = output/f"wrong-{label}.json"
        run(exe,current,"--kh-plan-preview","B" if label=="A" else "A",
            base.with_suffix(".kplan"),wrong,reject=True)
        assert not wrong.exists()
        if kind=="floor" and label=="A":
            for name in ("changed-revision","changed-content","wrong-plan"):
                run(exe,current,"--kh-plan-preview",label,files/f"{name}.kplan",wrong,reject=True)
                assert not wrong.exists()
        snapshots=[]
        for ext in (".json",".kplan"):
            file=base.with_suffix(ext)
            before=digest(file)
            result=output/f"result-{label}-{ext[1:]}.kionovbp"
            run(exe,current,"--kh-plan-return",label,file,"--save",result)
            assert before==digest(file)
            snapshots.append(hashlib.sha256(json.dumps(load(result)["data"]["project"]["cases"],sort_keys=True).encode()).hexdigest())
        assert snapshots[0]==snapshots[1] and digest(study)==initial
        current=result
        print("BP-KPLAN",kind,label,len(doc["changes"]),len(doc["rooms"]),doc["reference"])


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files",type=Path)
    parser.add_argument("--collect",nargs=2,type=Path,metavar=("FLOORS","LOTS"))
    parser.add_argument("--check",nargs=3,type=Path,metavar=("EXE","STUDY","OUT"))
    parser.add_argument("--kind",choices=("floor","lot"))
    args=parser.parse_args()
    if args.collect:
        fixture(args.files,*args.collect)
    if args.check:
        if not args.kind:
            parser.error("--kind is required with --check")
        exe, study, out = args.check
        verify(exe,study,args.files,out,args.kind)
