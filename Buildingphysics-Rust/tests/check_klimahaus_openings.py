"""Cross-check A.10 using the physical openings, type assignment and net host."""
from pathlib import Path
import math
import csv
import json
import sys


def read(path):
    return json.loads(path.read_bytes())


def close(got, expected):
    assert isinstance(got, (int, float)) and math.isclose(got, expected, abs_tol=1e-8), (got, expected)


def window_u(width, height):
    area = width * height
    w, h = width - 0.19, height - 0.19
    return (0.61 * w * h + 1.05 * (area - w * h) + 0.038 * 2 * (w + h)) / area


def drawings(plans, case, rows):
    from check_klimahaus_nature_plans import sheet
    import fitz
    book = plans / case
    root = book / "Oeffnungen"
    data = read(root / "Oeffnungen.json")
    assert [s["code"] for s in data] == ["KH-24-0", "KH-24-1"]
    seen = set()
    with fitz.open(book / "KlimaHaus.pdf") as pdf:
        for entry in data:
            page = next(p for p in pdf if entry["code"] in p.get_text() and entry["title"] in p.get_text())
            sheet(root, page, entry)
            for key, loc, size, mode, u in entry["rows"]:
                assert key not in seen
                seen.add(key)
                r = rows[key]
                q = r["link"]
                assert loc == f'R{q["room"]} · {q["wall"]}'
                assert mode.startswith("P · ") == q["buffer"]
                assert ("DoP" in mode) == q["declared"]
                assert abs(float(u.replace(",", ".")) - q["u"]) <= 0.000501
                a, b = [float(v.replace(",", ".")) for v in size.split(" × ")]
                close(a, q["width"])
                close(b, q["height"])
            assert {s["label"] for s in entry["shapes"] if s["layer"] in ("KH-WINDOW","KH-DOOR")} == {r[0] for r in entry["rows"]}
    assert seen == rows.keys()
    with (book / "Flaechen.csv").open(encoding="utf-8-sig") as file:
        geom = {row[0]:row for row in csv.reader(file, delimiter=";")}
    for key in seen:
        close(float(geom[key][4]), rows[key]["area"])
        close(float(geom[key][5]), rows[key]["u"])


def check(base, plans=None):
    for case in ("V01","V02"):
        p = base / case
        raw = read(p / "Statik.json")
        data = read(p / "Eingabeplan.json")["Eingaben"]
        lines = raw["review"]["transfers"]
        rows = {r["link"]["key"]:r for r in lines}
        assert len(rows)==len(lines)==18 and all(r["matched"] for r in lines)
        assert not any(t.startswith(("boundary-opening", "opening-match", "annual-incomplete")) for t in raw["issues"])
        cold = {k for k,v in rows.items() if v["link"]["buffer"]}
        assert cold == {"T-14","F-91","F-92"}
        f = "Fenster-finestre!"
        d = "Türen-porte!"
        declared = case=="V02"
        if declared:
            close(data[f+"A47"], 0.82)
            close(rows["F-20"]["u"], 0.82)
        else:
            assert f+"A47" not in data
        assert set(data.get(f+"B"+str(n)) for n in range(47,198)).isdisjoint(cold)
        ids = set()
        for key in cold:
            r = rows[key]
            q = r["link"]
            assert q["room"]==3 and q["wall"]=="I-7"
            n = str(q["row"])
            assert data[d+"B"+n]==key and data[d+"E"+n]=="I-7"
            assert int(n) in (62,63,64)
            kind = data[d+"D"+n]
            ids.add(kind)
            w, h = {"F-91":(1.4,1.2),"F-92":(0.8,1.2),"T-14":(0.95,2.1)}[key]
            close(data[d+"F"+n],w)
            close(data[d+"G"+n],h)
            u = 2.2 if key=="T-14" else (0.82 if declared else window_u(w,h))
            close(data[d+"I"+str(53+int(kind[1:]))], u)
            close(r["u"],u)
            close(r["area"],w*h)
            close(r["factor"],0.5)
            close(r["transmission"],0.5*w*h*u)
            close(r["gross"],16.8)
            close(r["deducted"],4.635)
            close(r["opaque"],12.165)
            ref = str(r["wall_row"])
            assert data["T-diff!C"+ref]=="I-7"
            close(data["T-diff!E"+ref],16.8)
        assert len(ids)==(2 if declared else 3)
        with (p/"Oeffnungsbilanz.csv").open(encoding="utf-8-sig") as file:
            table = list(csv.reader(file,delimiter=";"))
            assert len(table)==19 and all(r[-1]=="1" for r in table[1:])
        if (p/"ProCasaClima/Abgleich.json").exists():
            checks = read(p/"ProCasaClima/Abgleich.json")
            assert checks["annual_complete"] and not checks["deviations"]
            covered = {v["cell"] for v in checks["results"] if v["equal"]}
            assert {d+"H62",d+"I64","T-diff!L"+ref,f+"N47"}<=covered
        if plans:
            drawings(plans,case,rows)
        print("BP-OPENINGS",case,len(rows),len(ids),r["opaque"])


if __name__=="__main__":
    check(*map(Path,sys.argv[1:]))
