"""Exercise A.11 on both synthetic designs, with and without matching proof.

The input PDF files are test markers only. No submitted project is modified.
"""
import argparse
import csv
import hashlib
import json
import math
import os
import subprocess
from collections import defaultdict
from pathlib import Path

try:
    from check_klimahaus_photos import fixture
except ImportError:
    from photos import fixture


def read(path):
    return json.loads(path.read_bytes())


def execute(*args, expected=True):
    run = subprocess.run([str(x) for x in args], capture_output=True, timeout=600)
    assert (run.returncode == 0) == expected, (args[:6], run.returncode, run.stderr[-420:])
    return run


def prepare(exe, study, settings, root, lang):
    root.mkdir(exist_ok=False)
    draft = read(settings)
    params = []
    for case, config in draft["variants"].items():
        survey = config["audit"]["joints"]
        for key in ("types", "places"):
            for digest, evidence in survey[key].items():
                if evidence.get("omit_resolved"):
                    test = root/f"TEST-A11-{case}-{digest[:8]}.pdf"
                    test.write_bytes(fixture(f"A11 {case} {digest[:6]}"))
                    params.extend(("--kh-attachment", case, "a11-"+digest, test))
    assert len(params) == 28
    prefix = [exe, study, "--kh-settings", settings, lang]
    execute(*prefix, "--kh-static", root/"Ohne")
    execute(*prefix, *params, "--save", root/"Muster.kionovbp")
    execute(exe, root/"Muster.kionovbp", lang, "--kh-static", root/"Berechnung")
    if os.name == "nt":
        execute(*prefix, "--kh-attachment", "B", params[2], params[3], "--save",
                root/"wrong.kionovbp", expected=False)
        assert not (root/"wrong.kionovbp").exists()


def check_drawings(root, name, last, evidence):
    detail_path = root/"Plaene"/name/"Anschluesse"/"Anschluesse.json"
    if not detail_path.is_file():
        assert not (root/"Pruefstand.json").exists(), detail_path
        return
    book = read(detail_path)
    by_id = {q["id"]: q for q in book["lines"]}
    assert len(book["lines"]) == len(last) and by_id.keys() == last.keys()
    assert {i for place in book["positions"] for i in place["ids"]} == last.keys()
    marked = set()
    for key, q in last.items():
        line = by_id[key]
        assert (line["detail"], line["type_hash"], line["location_hash"]) == (
            q["detail"], q["token"], q["place"])
        if q.get("resolution"):
            marked.add(q["detail"])
    assert marked == {q["code"] for q in book["details"]
                      if any("A11.csv" in note for note in q["note"])}
    state = read(root/"Pruefstand.json")
    assert not state["approved"]
    case, = (v for v in state["variants"] if v["folder"] == name)
    documents = case["attachments"]["evidence"]
    assert {d["requirement"] for d in documents} == evidence.keys()
    for d in documents:
        item, = evidence[d["requirement"]]
        assert not d["content_approved"] and item["scope"] == d["scope"] == case["review_scope"]
        data = (root/d["path"]).read_bytes()
        assert hashlib.sha256(data).hexdigest() == item["sha256"] == d["sha256"]
    try:
        import fitz
    except ImportError:
        return
    with fitz.open(next(detail_path.parent.parent.rglob("Anschluesse.pdf"))) as pdf:
        pages = [page.get_text() for page in pdf]
    found = [text for text in pages if "A11.csv" in text]
    assert len(found) == len(marked)
    assert all(any(code in page for page in found) for code in marked)
    print("BP-A11-DETAILS", name, len(by_id), len(marked), len(documents))


def compare(before, after):
    for name in ("V01","V02"):
        old = read(before/name/"Statik.json")
        folder = after/name
        new = read(folder/"Statik.json")
        a, b = [v["review"]["joints"] for v in (old,new)]
        assert old["review"]["scope"] == new["review"]["scope"]
        assert old["input_sha256"] != new["input_sha256"]
        first = {x["id"]: x for x in a["rows"]}
        last = {x["id"]: x for x in b["rows"]}
        assert len(first) == len(last) == 120 and first.keys() == last.keys()
        checks = {x["id"]:x for x in new["review"]["checks"]}
        original = {x["id"]:x for x in old["review"]["checks"]}
        evidence = read(folder/"Pruefdaten.json")["evidence"]
        assert len(evidence) == (3 if name=="V01" else 4)
        omitted = []
        groups = defaultdict(list)
        for key, q in last.items():
            f = first[key]
            assert (q["detail"], q["place"], q["token"], q["metres"]) == (
                f["detail"], f["place"], f["token"], f["metres"])
            d = q.get("resolution")
            assert f["origin"] != "resolved"
            if d:
                doc = d["key"]
                rec, = evidence[doc]
                assert rec["scope"] == old["review"]["scope"]
                assert rec["sha256"] == d["report_sha256"]
                assert checks[doc]["outcome"] == "review"
                assert original[doc]["outcome"] == "document"
                assert d["original_psi"] == f["psi"] and d["original_row"] == f["row"]
                assert d["original_origin"] == f["origin"]
                assert d["minimum"] == 17
            if q["origin"] == "resolved":
                assert d["state"] == "applied" and q["surface"] >= 17
                assert f["resolution"]["state"] == "evidence"
                assert q["psi"] is None and q["row"] is None
                assert d["trial_class"] == new["values"]["rating"]
                omitted.append(key)
            else:
                assert q["psi"] == f["psi"]
                if not q["ground"] and q["row"] is not None:
                    groups[q["row"]].append(q)
        inputs = read(folder/"Eingabeplan.json")["Eingaben"]
        for index, parts in groups.items():
            assert math.isclose(sum(q["metres"] for q in parts), inputs[f"WB-PT!D{index}"])
            assert {q["psi"] for q in parts} == {inputs[f"WB-PT!E{index}"]}
        reduction = sum(first[k]["psi"]*first[k]["metres"] for k in omitted)
        assert math.isclose(old["values"]["bridges"]-new["values"]["bridges"], reduction, abs_tol=1e-8)
        assert new["values"]["heat"] < old["values"]["heat"]
        with (folder/"A11.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            table = list(csv.reader(stream, delimiter=";"))[1:]
        assert all(len(line)==17 for line in table)
        assert [line[0] for line in table if line[2] in ("Ja","Sì")] == omitted
        assert {line[0] for line in table} == {x["id"] for x in last.values() if "resolution" in x}
        for line in table:
            q = last[line[0]]
            assert line[14:] == [q["resolution"]["key"],q["resolution"]["report_sha256"],q["place"]]
        if name == "V01":
            assert omitted == ["J-0003"] and math.isclose(reduction,0.105)
            assert last["J-0001"]["minimum"] == 9.5
            assert last["J-0106"]["minimum"] == 12.6
            assert last["J-0106"]["resolution"]["state"] == "temperature"
        else:
            assert omitted == ["J-0001","J-0004"] and math.isclose(reduction,6)
            assert last["J-0001"]["token"] == last["J-0002"]["token"]
            assert last["J-0002"]["resolution"]["state"] == "temperature"
            assert last["J-0003"]["resolution"]["state"] == "proof"
        check_drawings(after.parent, name, last, evidence)
        print("BP-A11",name,omitted,reduction,new["values"]["bridges"],new["values"]["heat"])

def missing_or_stale(exe, study, settings, root, lang):
    inputs = read(settings)
    for name, cfg in zip(("V01","V02"), inputs["variants"].values(), strict=True):
        cfg["audit"]["evidence"] = read(root/"Berechnung"/name/"Pruefdaten.json")["evidence"]
        next(iter(cfg["audit"]["joints"]["types"].values()))["reference"] += " Rev.2"
    stale = root/"Veraltet.json"
    stale.write_text(json.dumps(inputs), encoding="utf-8")
    execute(exe,study,"--kh-settings",stale,lang,"--kh-static",root/"Veraltet")
    isolated = root/"Lokal-Leer"
    isolated.mkdir()
    status = subprocess.run([exe,root/"Muster.kionovbp",lang,"--kh-static",root/"Fehlt"],
                            env=dict(os.environ,KIONOV_BP_HOME=str(isolated.resolve())),
                            timeout=600, capture_output=True)
    assert status.returncode==0, status.stderr[-320:]
    for name in ("V01","V02"):
        first = read(root/"Ohne"/name/"Statik.json")
        for scenario in ("Veraltet","Fehlt"):
            now = read(root/scenario/name/"Statik.json")
            assert now["input_sha256"]==first["input_sha256"]
            assert all(q["origin"]!="resolved" for q in now["review"]["joints"]["rows"])
            assert (now["review"]["scope"]==first["review"]["scope"])==(scenario=="Fehlt")
            print("BP-A11-FALLBACK",name,scenario,now["values"]["bridges"])


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--exercise",type=Path,nargs=3,metavar=("EXE","STUDY","SETTINGS"))
    parser.add_argument("--verify",type=Path)
    parser.add_argument("--negative",action="store_true")
    parser.add_argument("--it",action="store_true")
    args=parser.parse_args()
    if args.exercise:
        exe, study, settings = (v.resolve() for v in args.exercise)
        lang = "--it" if args.it else "--de"
        prepare(exe,study,settings,args.root,lang)
        if args.negative:
            missing_or_stale(exe,study,settings,args.root,lang)
    compare(args.root/"Ohne",args.verify or args.root/"Berechnung")
