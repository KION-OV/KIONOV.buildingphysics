"""Independently verify service allocation and national supplementary cases."""
import argparse
import csv
import json
import math
from pathlib import Path


def eq(x, y):
    assert math.isclose(float(x), y, abs_tol=1e-8, rel_tol=1e-10), (x, y)


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def evaluate(cli, key):
    p = cli.folder/"Berechnung"/key
    review = json.loads((p/"Statik.json").read_bytes())["review"]
    fields = json.loads((p/"Eingabeplan.json").read_bytes())["Eingaben"]
    area = fields["Objektdaten - dati dell'oggetto!F10"]
    proj = fields["Solaranlage - Impianti solari!J40"]
    pv = fields["Solaranlage - Impianti solari!G42"]
    a = key == "V01"
    s = review["renewables"]
    d = s["electrical"]
    assert d["current"] and d["new_build"] and d["public"] == a
    assert (d["details"]["location"],d["perimeter"]) == (("building","met") if a else ("ground","failed"))
    assert d["standard"] == d["installation"] == "met"
    req = proj * (.055 if a else .05)
    kw = pv if a else 0
    assert d["numeric"] == d["outcome"] == "failed"
    for field, goal in (("footprint",proj),("pv",pv),("credited",kw),("available",kw),
                        ("required",req),("density",55 if a else 50),("deficit",req-kw)):
        eq(d[field],goal)
    values=rows(p/"Stromnachweis.csv")
    assert len(values)==16 and all(len(row)==3 for row in values)
    for pos,x in enumerate((proj,55 if a else 50,req,pv,None,3*proj,kw,None,kw,req-kw)):
        if x is None:
            assert values[1+pos][1]==""
        else:
            eq(values[1+pos][1],x)
    ref = d["comparison"]
    eq(ref["net_area"],area)
    services=["heating","cooling","water"]
    if a:
        site=s["site"]
        primary={f["service"]:math.fsum(t["kwh"]*t["factors"]["nonrenewable"] for t in f["carriers"])
                 for f in site["flows"]}
        aux=site["auxiliary"]
        actual=[primary[t]+primary["auxiliary"]*aux[t]/aux["total"] for t in services]
    else:
        actual=[2900,400,1100.02]
    out=[12320,2560,1920] if a else [4466,512,1408]
    aux=[500,40,60] if a else [0,0,0]
    ratios=[1.54,1.28,1.28]
    target=[n/ratio+extra for n,ratio,extra in zip(out,ratios,aux)]
    project,reference=math.fsum(actual),math.fsum(target)
    result="met" if project<reference else "failed"
    assert result==("met" if a else "failed")
    eq(ref["project"],project)
    eq(ref["reference"],reference)
    eq(ref["difference"],reference-project)
    eq(ref["project_index"],project/area)
    eq(ref["reference_index"],reference/area)
    assert ref["outcome"]==result, (ref["outcome"],s["issues"])
    values=rows(p/"Referenzenergie.csv")
    assert len(values)==4 and all(len(row)==11 for row in values)
    for i,(service,row) in enumerate(zip(ref["services"],values[:3],strict=True)):
        assert service["service"]==services[i] and service["present"]
        assert row[0]=="HCW"[i] and row[1]=="1"
        for col, field, wanted in zip(row[2:7],["efficiency","input","aux","reference","project"],
                                      [ratios[i],out[i],aux[i],target[i],actual[i]],strict=True):
            eq(col,wanted)
            eq(service[field],wanted)
    for x,y in zip(values[3][5:10],[reference,project,area,reference/area,project/area],strict=True):
        eq(x,y)
    states={item["id"]:item["outcome"] for item in review["checks"]}
    assert states["electric-capacity"]=="failed" and states["electric-nren"]==result
    assert states["electric-options"]==("met" if a else "failed")
    assert states["electric-copy" if a else "electric-municipality"]=="document"
    if cli.pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as doc:
            pages=[p.get_text() for p in doc]
            capacity,=[t for t in pages if "All. III B.3, B.5" in t and "G42" in t]
            table,=[t for t in pages if "All. III D.2" in t and "H+C+W" in t and "1,54" in t]
            assert "GSE" in capacity and "1,28" in table
            assert ("12100,000000" if a else "4400,020000") in table.replace(" ","").replace(".","")
    print("BP-NATIONAL", key, req, kw, project, reference, result)


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pdf", action="store_true")
    cli=parser.parse_args()
    for key in ("V01","V02"):
        evaluate(cli, key)


if __name__=="__main__":
    main()
