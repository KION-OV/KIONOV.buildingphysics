"""Integration test for the 35-degree gable, dormers, Nature, R, costs and solar.

Only the demonstration files shipped with the application are used to generate
settings. Supply local Excel copies to audit the independent calculation.
"""
import argparse
import copy
import json
from pathlib import Path

import check_klimahaus_costs as costs
import check_klimahaus_solar as solar
import check_klimahaus_water as water


def example(name):
    file = Path(__file__).resolve().parents[1] / "Beispiel" / f"KlimaHaus-{name}.json"
    value = json.loads(file.read_bytes())
    assert value["project"] == "DEMO-HUELLE-6" and set(value["variants"]) == {"A", "B"}
    return value


def generate(target):
    """Use one demonstration profile per target, with no inherited approvals."""
    assert target in ("Nature", "R")
    settings = example("Wassermanagement")
    price = example("Kosten")
    collectors = example("Solaranlagen")
    boiler = example("Heizkessel")
    for variant, data in settings["variants"].items():
        fields, audit = data["fields"], data["audit"]
        for key in list(fields):
            if key.startswith("Solaranlage - "):
                del fields[key]
        source = collectors["variants"][variant]
        data["solar"] = copy.deepcopy(source["solar"])
        pv, thermal = data["solar"]["arrays"]
        assert pv["kind"] == "pv" and thermal["kind"] == "thermal"
        # The full reference array intersects the dormers. Keep the module
        # type, azimuth and pitch fixed while using a smaller array.
        pv.update(columns=4, rows=3 if variant == "A" else 2)
        fields.update(source["fields"])
        for key, value in price["variants"][variant]["fields"].items():
            if key.startswith("Solaranlage - "):
                continue
            if target == "R" and value == "Wärmepumpe / Pompa di calore":
                value = ("Bestandskessel / Caldaia esistente" if variant == "A"
                         else "Pelletkessel / Caldaia a pellet")
            fields[key] = value
        if target == "R":
            base = boiler["variants"][variant]
            fields.update(base["fields"])
            audit.update(base["audit"])
            audit["legal"] = {"application": "2026-12-10", "intervention": "first", "existing": "before2005"}
            data["notes"] = base["notes"] + " " + data["notes"]
        else:
            audit["legal"] = {"application": "2026-12-10", "intervention": "new"}
            fields["Objektdaten - dati dell'oggetto!J8"] = 1
        fields["Allg. Daten - dati generali!E13"] = "KIONOV Hof " + target + " Solar " + variant
        data["notes"] += " Kostenannahmen für 30 Jahre. / Ipotesi economiche su 30 anni."
    return settings


def check(folder, target, refs=None, pdf=False):
    for index, key in enumerate(("V01", "V02")):
        path = folder / "Berechnung" / key
        report = solar.read(path / "Statik.json")
        detail = report["review"]
        balance = detail["solar"]
        inputs, values = balance["inputs"], balance["values"]
        w, econ = detail["water"], detail["economics"]
        assert report["issues"] == ["example"] and not report["errors"]
        assert all(not part["engine_errors"] for part in report["sections"])
        assert len(report["months"]) == 12 and len(report["values"]) == 82
        assert report["seasonal_sum_ok"] and detail["public_building"] == (index == 0)
        assert not econ["issues"] and len(econ["checks"]) == 189 and len(econ["values"]) == 478
        assert not w["errors"] and len(w["checks"]) == 39 and all(t["equal"] for t in w["checks"])
        assert w["displayed_pct"] == [53, 63][index]
        assert len(balance["values"]) == 174 and balance["pv"] and balance["thermal"]
        solar.monthly(path, balance, detail["renewables"]["site"])
        roof = balance["layout"]
        assert roof == solar.read(folder / "Plaene" / key / "Modell.json")["solar"]
        assert len(roof["roof"]["dormers"]) == 2
        area = 12.36 * 8.36 - 4 * 2
        solar.eq(inputs["J40"], area)
        solar.eq(inputs["G42"], [3, 4.4][index])
        solar.eq(inputs["G40"], [15, 22][index])
        assert [f["count"] for f in roof["fields"]] == [[12, 2], [8, 2]][index]
        assert all(f["installation"] == "met" for f in roof["fields"])
        readings = {v[0]: v[2] for v in solar.rows(path / "Solarenergie.csv")}
        assert readings["G45"] == values["G45"]
        checks = {q["id"]: q for q in detail["checks"]}
        notice = target == "Nature" and index == 1
        assert ("PV-check" in readings) == notice
        if target == "Nature":
            assert values["G45"] == ["Non soddisfatto", "Soddisfatto"][index]
            assert values["J41"] == [5, 4][index]
            assert checks["nature-water"]["outcome"] == "met"
            assert len(balance["limits"]) == 2
            for code, rate, limit in zip(("pv", "nature-pv"), ([55, 50][index], 60), balance["limits"]):
                assert limit["density"] == rate and limit["outcome"] == checks[code]["outcome"] == "failed"
                assert " < " in checks[code]["value"]
                solar.eq(limit["required"], area * rate / 1000)
                solar.eq(limit["gap"], area * rate / 1000 - inputs["G42"])
        else:
            assert detail["generators"]["repair"] and not detail["generators"]["new"]
            assert values["G45"] == "Nessun requisito" and not balance["limits"]
            assert checks["r-scope"]["outcome"] == "met" and checks["r-heating"]["outcome"] == "document"
        renderer = None
        if pdf:
            import fitz as renderer
            with renderer.open(path / "Berechnung.pdf") as book:
                text = " ".join(page.get_text() for page in book)
                assert ("ProCasaClima meldet in G45" in text or "ProCasaClima indica" in text) == notice
                if notice:
                    assert "0,366480 kWp" in text and "1,319776 kWp" in text
        solar.drawing(folder / "Plaene" / key, roof, index, renderer, pv_area=[15, 22][index])
        if refs:
            book = refs / key / "KIONOV-Entwurf.xlsm"
            proof = solar.read(path / "ProCasaClima" / "Abgleich.json")
            assert proof["fields"] == {"Nature": (1034, 1283), "R": (1051, 1300)}[target][index]
            assert len(proof["results"]) == [2342, 2349][index]
            assert all(v["equal"] for v in proof["results"])
            assert not proof["extra"] and not proof["deviations"] and proof["annual_complete"]
            costs.excel(book, proof, econ)
            solar.excel(book, proof, balance)
            water.reference(path, book, w)
        print("BP-COMBINATION", target, key, report["values"]["gwp_lifecycle"], inputs["G42"], values["G45"], econ["total"])


def extension(folder, before, target, refs=None, pdf=False):
    """Check actual added roof fields and the recalculated study, including the other limits."""
    nature = target == "Zubau"
    for idx, key in enumerate(("V01", "V02")):
        path = folder / "Berechnung" / key
        report = solar.read(path / "Statik.json")
        detail = report["review"]
        balance = detail["solar"]
        new = balance["layout"]
        old = solar.read(before / "Berechnung" / key / "Statik.json")["review"]["solar"]["layout"]
        assert old["roof"] == new["roof"] and new["fields"][:len(old["fields"])] == old["fields"]
        assert not balance["confirmed"]
        assert new == solar.read(folder / "Plaene" / key / "Modell.json")["solar"]
        assert not report["errors"] and not any(s["engine_errors"] for s in report["sections"])
        assert [f["id"] for f in old["fields"]] == ["PV-01", "ST-02"]
        start = old["fields"][0]
        more = new["fields"][len(old["fields"]):]
        assert all(f["kind"] == "pv" and f["module"]["center"] and f["installation"] == "met" for f in more)
        assert all(all(f["module"][k] == start["module"][k] for k in ("peak_w", "net_m2", "tilt", "azimuth")) for f in more)
        added = sum(f["count"] for f in more)
        assert added == ((11,3) if nature else (9,1))[idx]
        rated = start["module"]["peak_w"] / 1000
        power = rated * (start["count"] + added)
        required = (60 if nature else (55,50)[idx]) * (12.36 * 8.36 - 8) / 1000
        assert power - rated < required <= power
        solar.eq(balance["inputs"]["G42"], power)
        area = (start["count"] + added) * start["module"]["net_m2"]
        solar.eq(balance["inputs"]["G40"], area)
        assert [q["outcome"] for q in balance["limits"]] == ["met", "met" if nature else "failed"]
        assert balance["values"]["G45"] == "Soddisfatto"
        readings = {v[0]: v[2] for v in solar.rows(path / "Solarenergie.csv")}
        assert ("PV-check" in readings) == (not nature)
        renderer = None
        if pdf:
            import fitz as renderer
        solar.drawing(folder / "Plaene" / key, new, idx, renderer, pv_area=area)
        if refs:
            book = refs / key / "KIONOV-Entwurf.xlsm"
            proof = solar.read(path / "ProCasaClima" / "Abgleich.json")
            assert proof["fields"] == [1034,1283][idx] and len(proof["results"]) == [2342,2349][idx]
            assert not proof["extra"] and not proof["deviations"] and proof["annual_complete"]
            assert all(v["equal"] for v in proof["results"])
            costs.excel(book, proof, detail["economics"])
            solar.excel(book, proof, balance)
            water.reference(path, book, detail["water"])
        print("BP-EXTENSION", target, key, added, round(power, 5), round(required, 6), len(more))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=("Nature", "R", "Zubau", "Artikel4"))
    parser.add_argument("path", type=Path)
    parser.add_argument("--generate", action="store_true", help="create a new settings JSON instead of checking a dossier")
    parser.add_argument("--excel", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--before", type=Path, help="original Nature dossier for the PV extension test")
    args = parser.parse_args()
    if args.target in ("Zubau", "Artikel4"):
        if args.generate or not args.before:
            parser.error("Use --before with a previous Nature dossier")
        extension(args.path, args.before, args.target, args.excel, args.pdf)
    elif args.generate:
        with args.path.open("x", encoding="utf-8") as file:
            json.dump(generate(args.target), file, ensure_ascii=False, indent=2)
    else:
        check(args.path, args.target, args.excel, args.pdf)
