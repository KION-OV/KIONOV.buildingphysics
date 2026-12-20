"""Independently recompute the example paths using all admissible chords.

The Rust implementation removes redundant contact planes with a convex hull.
This check instead enumerates chords and applies the flux law at every node.
"""
from pathlib import Path
import math
import csv
import json
import sys

DAYS = (31,28,31,30,31,30,31,31,30,31,30,31)


def read(path):
    return json.loads(path.read_bytes())


def close(x, y):
    assert math.isclose(x, y, rel_tol=1e-8, abs_tol=1e-7), (x, y)


def psat(t):
    return 610.5*math.exp(17.269*t/(237.3+t) if t>=0 else 21.875*t/(265.5+t))


def check_path(data, outdoor, high):
    assert len(data["months"]) == 12
    section = data["section"]
    depth = [0.]
    resistance = [section["rse"]]
    sd = [0.]
    for layer in section["layers"]:
        r = 0.001*layer["mm"]/layer["lambda"]
        n = max(1, math.ceil(4*r-1e-10))
        for _ in range(n):
            depth.append(depth[-1]+layer["mm"]/n)
            resistance.append(resistance[-1]+r/n)
            sd.append(sd[-1]+layer["mm"]*layer["mu"]/(1000*n))
    for node,x,s,r in zip(section["nodes"],depth,sd,resistance,strict=True):
        close(node["sd"],s)
        close(node["mm"],x)
        close(node["r"],r)
    end = len(sd)-1
    mass = [0.]*(end+1)
    peak = 0.
    first = data["months"][0]["month"]
    for k,m in enumerate(data["months"]):
        i = (first+k-1)%12
        assert m["month"] == i+1
        te, phi = outdoor[i]
        ti = min(25., max(20.,15.+te/2.))
        hi = min(65.,max(35.,te+45.))+(5 if high else 0)
        close(m["boundary"]["ti"],ti)
        close(m["boundary"]["rh_i"],hi)
        t = [te+(ti-te)*r/(resistance[-1]+section["rsi"]) for r in resistance]
        sat = [psat(v) for v in t]
        limit = [phi*psat(te)/100]+sat[1:-1]+[hi*psat(ti)/100]
        p = list(limit)
        anchors = [0]+[j for j in range(1,end) if mass[j]>1.e-8]+[end]
        for lo,hi_index in zip(anchors, anchors[1:]):
            for a in range(lo,hi_index):
                for b in range(a+2,hi_index+1):
                    for j in range(a+1,b):
                        w = (sd[j]-sd[a])/(sd[b]-sd[a])
                        p[j] = min(p[j], (1-w)*limit[a]+w*limit[b])
        flux = [2.e-10*(p[j+1]-p[j])/(sd[j+1]-sd[j]) for j in range(end)]
        gain = loss = 0.
        for j in range(1,end):
            delta = max(-mass[j], (flux[j]-flux[j-1])*86400*DAYS[i]*1000)
            if abs(delta)<1.e-8:
                delta=0.
            mass[j]+=delta
            gain+=max(0.,delta)
            loss+=max(0.,-delta)
        for actual, expected in [(m["temperature"],t),(m["pressure"],p),(m["stores"],mass)]:
            for x,y in zip(actual,expected,strict=True):
                close(x,y)
        close(m["condensed"],gain)
        close(m["evaporated"],loss)
        close(m["total"],sum(mass))
        peak=max(sum(mass),peak)
    close(peak,data["peak"])
    close(sum(mass),data["remaining"])
    return 12*(end+1)


def verify_pdf(p, rows):
    import fitz

    with fitz.open(p/"Berechnung.pdf") as pdf:
        pages = [" ".join(pg.get_text().split()) for pg in pdf]
    for key, row in rows.items():
        for i, year in enumerate(row["years"], 1):
            matches = [t for t in pages if any(f"D.2 / {key} / {path} {i} ·" in t for path in ("Pfad", "Percorso"))]
            assert len(matches) == 1, (key, i, len(matches))
            text = matches[0]
            assert "…" not in text and "φe [%]" in text and "φi [%]" in text and "λ [W/(m K)]" in text
            for value in (year["peak"],year["remaining"]):
                assert f"{value:.3f}".replace(".",",") in text
            for m in year["months"]:
                b = m["boundary"]
                cells = [f'{m["month"]:02}']
                cells.extend(f"{b[x]:.2f}" for x in ("te","rh_e","ti","rh_i"))
                cells.extend(f"{m[x]:.3f}" for x in ("condensed","evaporated","total"))
                assert " ".join(cells).replace(".",",") in text, (key, i, cells)
            if not year["remaining"] and year["peak"] == 0:
                continue
            assert year["peak_month"] in range(1,13)
            if year["remaining"] > 4:
                assert "Abdichtung / 2 · Holzfaser" in text or "Impermeabilizzazione / 2 · Fibra di legno" in text


def check(base):

    for case in ("V01","V02"):
        p = base / case
        raw = read(p/"Statik.json")
        high = case=="V02"
        info = raw["review"]["moisture"]
        assert info["new"]==high and not info["orphan"]
        weather = info["weather"]
        assert len(weather)==12
        rows = {r["key"]: r for r in info["elements"]}
        roof = rows["DA02@1" if high else "DA01@1"]
        assert roof["required"] and rows["AW02@1"]["required"]!=high
        assert rows["AW01@1"]["etics"] and rows["AW01@1"]["outcome"]=="met"
        assert rows["AW02@1"]["outcome"]=="review" and "paths" in rows["AW02@1"]["reasons"]
        assert raw["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
        assert roof["outcome"] == ("review" if high else "met")
        assert set(roof["reasons"]) == ({"effects","paths"} if high else set())
        peaks = (30.25529, 51.62155) if high else (2.58462,)
        for year, peak in zip(roof["years"], peaks, strict=True):
            assert year["remaining"] == 0
            assert math.isclose(peak, year["peak"], abs_tol=0.00001)
        if "--pdf" in sys.argv:
            verify_pdf(p, rows)
        count = paths = 0
        for row in rows.values():
            if row["years"]:
                close(1.,sum(v["section"]["fraction"] for v in row["years"]))
            for year in row["years"]:
                count+=check_path(year,weather,high)
                paths+=1
        for stem,total in [("Feuchteschutz",len(rows)),("Tauwasser",12*paths),("Dampfdruck",count)]:
            with (p/(stem+".csv")).open(encoding="utf-8-sig") as file:
                assert len(list(csv.reader(file,delimiter=";")))==total+1
        if (p/"ProCasaClima/Abgleich.json").exists():
            checks = read(p/"ProCasaClima/Abgleich.json")
            actual = {v["id"]:v["reference"] for v in checks["results"] if v["equal"]}
            for i,(te,rh) in enumerate(weather,1):
                close(te,actual[f"climate-month-{i}-temperature"])
                close(rh,100*actual[f"climate-month-{i}-rh"])
        print("BP-MOISTURE",case,paths,count,max(y["remaining"] for y in roof["years"]))


if __name__=="__main__":
    check(Path(sys.argv[1]))
