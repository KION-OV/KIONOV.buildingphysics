"""Cross-check energy inputs, rule triggers, recommendations and delivery files."""
import argparse
import csv
import json
import math
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig") as file:
        return list(csv.reader(file, delimiter=";"))[1:]


def verify(p, boiler, pdf, peer):
    first = p.name == "V01"
    result = read(p/"Statik.json")
    plan = read(p/"Eingabeplan.json")
    review = result["review"]
    group = review["generators"]
    assert group["repair"] and not group["new"]
    device, = group["units"]
    assert not group["orphan"]
    core = {a["id"]:a for a in review["checks"] if a["id"].startswith("gen-")}
    findings = {f["id"]:f for f in device["checks"]}
    trace = rows(p/"Waermeerzeuger.csv")
    assert set(row[0] for row in trace) == set(findings)
    assert all(f["outcome"] == core[k]["outcome"] if f["outcome"] is not None
               else k not in core for k,f in findings.items())
    points = rows(p/"Waermepumpen.csv")
    assert core["gen-"+device["id"]+"-report"]["outcome"]=="document"
    if boiler:
        assert device["id"]=="K1" and device["rated"]==20
        assert device["slot"].endswith("!L136")
        assert not points
        if first:
            assert device["kind"]=="gas_condensing"
            assert device["stage"]=="retained"
            threshold = 91 + math.log10(min(400., device["rated"]))
            reading = core["gen-K1-combustion"]
            assert reading["outcome"]=="failed" and f"{threshold:.4f}".rstrip("0").replace(".",",") in reading["value"]
            assert 92.1 < threshold
        else:
            assert device["kind"]=="biomass"
            assert device["stage"]=="installed"
            threshold = 87 + math.log10(device["rated"])
            assert 89. >= threshold
            assert core["gen-K1-full"]["outcome"]=="met"
            assert f"{threshold:.4f}".rstrip("0").replace(".",",") in core["gen-K1-full"]["value"]
            for name in ("bunker","storage","vent","fuel","water"):
                assert findings["gen-K1-"+name]["outcome"] is None
            assert "360" in findings["gen-K1-storage"]["value"] and "400" in findings["gen-K1-storage"]["value"]
    else:
        assert device["id"]=="WP-H" and device["kind"]=="electric"
        assert device["medium"]=="air" and device["sink"]=="water"
        assert device["dhw"] and device["rated"]==(10 if first else 9)
        assert len(points)==len(device["points"])==4
        factor = 1 if first else .7
        for i,(entry,point,raw) in enumerate(zip(points,device["points"],(2.7,1.9,4.5,3.),strict=True)):
            address = point["address"]
            assert address.endswith("!J"+str(121+i))
            assert point["source"]==(-7 if i<2 else 7)
            assert point["delivery"]==(35 if i%2==0 else 55)
            assert math.isclose(point["input"],raw)
            assert math.isclose(plan["Eingaben"][address],raw*factor)
            assert math.isclose(point["effective"],raw*factor)
            assert math.isclose(float(entry[-1].replace(",",".")),raw*factor)
            assert (plan["Quellen"][address]=="generator") != first
        for code,value,minimum in (("nominal",4.5,3.8),("cold",2.7,2.7),("cooling",3.5 if first else 4.7,3.5)):
            outcome = "met" if value*factor>=minimum else "failed"
            assert findings["gen-WP-H-"+code]["outcome"] == outcome
        assert ("gen-WP-H-derating" in core)!=first
        assert "gen-WP-H-compressor" not in core
        if peer:
            adjusted=read(peer/p.name/"Statik.json")
            for key in ("values","months","input_sha256"):
                assert adjusted[key]==result[key], key
    if pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as book:
            text=" ".join(" ".join(page.get_text().split()) for page in book)
        assert ("Anlagenprüfung / Wärmeerzeuger" in text or "Verifica impianti / Generatori" in text)
        assert device["slot"] in text and device["id"] in text
        for point in device["points"]:
            assert f'{point["effective"]:.3f}'.replace(".",",") in text
    print("BP-GENERATOR",p.name,device["id"],len(findings),len(points),result["values"]["primary"])


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("folder",type=Path)
    parser.add_argument("--boiler",action="store_true")
    parser.add_argument("--pdf",action="store_true")
    parser.add_argument("--adjusted",type=Path)
    args=parser.parse_args()
    for case in ("V01","V02"):
        verify(args.folder/case,args.boiler,args.pdf,args.adjusted)
