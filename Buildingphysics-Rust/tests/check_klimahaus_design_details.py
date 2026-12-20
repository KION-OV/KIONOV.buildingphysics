"""Cross-check design details, tracing each W/K contribution back to a sheet row."""
from argparse import ArgumentParser
from collections import Counter, defaultdict
from math import fsum
from pathlib import Path

from check_klimahaus_model_amounts import budget, services
from check_klimahaus_residential import check_geometry, check_sun, close, read

BRIDGE = "WB-PT!"
SOIL = "calc boden-terr(det)!"


def check_rows(index, rows, inputs, conservative):
    assert len(rows) == len({row["place"] for row in rows}) == 120
    assert {q["id"] for q in rows} == {f"J-{n:04d}" for n in range(1, 121)}
    assert Counter(row["ground"] for row in rows) == {False: 108, True: 12}
    assert all(not q.get("resolution") for q in rows)
    # Centre lines run along a net 40 m storey outline. At ground level
    # the 1.10 m door threshold has its own exterior position.
    floor = [q for q in rows if q["ground"]]
    close(fsum(q["metres"] for q in floor), 38.9)
    threshold, = [q for q in rows if q["kind"] == "threshold"]
    assert not threshold["ground"]
    close(threshold["metres"], 1.1)
    close(inputs[SOIL + "C14"], 41.44)  # outer perimeter, with the wall thickness
    close(inputs[SOIL + "D14"], 0.36)
    assert inputs[SOIL + "B14"] == "BP BP01@" + str(index + 1)
    for cell, value in (("G6", 2), ("G7", 2), ("G9", 40), ("G10", 0)):
        close(inputs[SOIL + cell], value)
    if index:
        for cell, value in (("E14", 2), ("F14", 0.08), ("G14", 0.8)):
            close(inputs[SOIL + cell], value)
    if conservative:
        assert all(q["origin"] == "fallback" and q["psi"] == 1 for q in rows)
        assert all(q["row"] == 14 for q in floor)
        close(inputs[SOIL + "K14"], 1)
        close(inputs[SOIL + "L14"], 38.9)
    else:
        assert all(q["psi"] is None and q["origin"] == "none" for q in floor)
        assert all(k not in inputs for k in (SOIL + "L14", SOIL + "K14"))
    assigned = defaultdict(list)
    for row in rows:
        if not row["ground"]:
            assert 12 <= row["row"] <= 42
            if not conservative:
                assert row["origin"] == "demo"
                close(row["psi"], 0.035)
            assigned[row["row"]].append(row)
    assert len(assigned) == 11
    for line, items in assigned.items():
        close(inputs[BRIDGE + f"D{line}"], fsum(q["metres"] for q in items))
        close(inputs[BRIDGE + f"E{line}"], items[0]["psi"])
    close(fsum(q["metres"] for q in rows), 293.85 if index else 293.45)
    amounts = {BRIDGE + f"D{k}" for k in assigned}
    assert {k for k in inputs if k.startswith(BRIDGE + "D")} == amounts
    outdoor = fsum(inputs[k] * inputs[k.replace("!D", "!E")] for k in amounts)
    earth = inputs.get(SOIL + "K14", 0) * inputs.get(SOIL + "L14", 0)
    close(outdoor, (254.95 if index else 254.55) * (1 if conservative else 0.035))
    close(earth, 38.9 if conservative else 0)
    return outdoor, earth


def compare_edge(old, folder, index, inputs, calc, fem, rows, support=False):
    """Only the edge and the threshold may change in B. A is the control."""
    src=old/"Berechnung"/folder.name
    original=read(src/"Statik.json")
    previous=read(src/"FEM"/"FEM.json")
    source=read(src/"Eingabeplan.json")["Eingaben"]
    title="Allg. Daten - dati generali!E13"
    assert source[title]==("KIONOV Hof Rand " if support else "KIONOV Hof A11 ")+calc["variant"]
    assert inputs=={**source,title:inputs[title]}
    assert original["values"]==calc["values"]
    prior=original["review"]["joints"]
    assert prior["balance"]==calc["review"]["joints"]["balance"]
    assert prior["soil"]==calc["review"]["joints"]["soil"]
    assert prior["coldest"]==-0.5
    def indexed(report):
        return {i:e for e in report["sections"] for i in e["positions"]}
    before,after=indexed(previous),indexed(fem)
    assert set(before)==set(after)==set(range(120))
    changed=set()
    for i,(row,oldpos,newpos) in enumerate(zip(rows,previous["positions"],fem["positions"],strict=True)):
        identifier=row["id"]
        assert identifier==newpos["id"]==oldpos["id"]
        if not index or row["kind"] not in ("ground","threshold"):
            assert newpos==oldpos
            assert before[i]==after[i],identifier
            continue
        changed.add(identifier)
        assert all(oldpos[k]!=newpos[k] for k in ("place","token"))
        assert all(oldpos[k]==newpos[k] for k in ("minimum","a11_minimum","psi_in_balance","detail"))
        b,a=before[i],after[i]
        m,n=b["model"],a["model"]
        assert m["references"]==n["references"] and m.get("mount")==n.get("mount")
        assert m["soil"]["joint"]["spec"].get("continuous", False)==support
        assert n["soil"]["joint"]["spec"]["continuous"] is True
        assert m["soil"]["joint"]["rim"]==n["soil"]["joint"]["rim"]
        assert b["results"]["model_sha256"]!=a["results"]["model_sha256"]
        cold=lambda item:item["results"]["temperature"]["fine"]["surface"]["c"]
        if support:
            # Only the floor finish and the local bearing change. Check
            # contact widths and material data against the independent study.
            threshold=identifier=="J-0120"
            spec=n["soil"]["joint"]["spec"]
            seat=spec["door_support" if threshold else "wall_support"]
            assert seat["layer"]==3 and seat["assumed"]
            assert seat["lambda"]==(.08 if threshold else .15)
            assert all(q["id"]!="T" for q in m["loss"]["regions"])
            assert [v for v in n["layers"] if v["code"]!="T"]==m["layers"]
            stop=.178 if threshold else .36
            for key in ["surface","loss"]:
                assert n[key]["edges"]==m[key]["edges"]
                old_cells=m[key]["regions"]
                seat,= [c for c in n[key]["regions"] if c["id"]=="T"]
                assert all(abs(x-y)<1e-8 for x,y in zip(seat["a"]+seat["b"],[.08,-.102,stop,0.],strict=True))
                for before_cell,cell in zip(old_cells,[c for c in n[key]["regions"] if c["id"]!="T"],strict=True):
                    if cell["id"] in {"B4","B5","B6"}:
                        assert abs(cell["a"][0]-stop)<1e-8 and abs(before_cell["a"][0]-.08)<1e-8
                        assert before_cell=={**cell,"a":[before_cell["a"][0],cell["a"][1]]}
                    else:
                        assert before_cell==cell
            expected={
                "KH-10-025":(17.349534,18.198457),
                "KH-10-026":(17.813252,18.305477),
                "KH-10-027":(18.113187,18.277408),
                "KH-12-049":(15.693481,16.345039),
            }[newpos["detail"]]
            assert cold(a)>cold(b)
            for t,ref in zip((cold(b),cold(a)),expected):
                assert abs(t-ref)<1e-4,(identifier,t,ref)
            assert newpos["below_minimum"]==threshold
            assert newpos["below_minimum"]==(cold(a)<newpos["minimum"])
            print("BP-SUPPORT",identifier,round(cold(b),5),round(cold(a),5),round(cold(a)-cold(b),5))
            continue
        # At municipal elevation the reference has three wall constructions
        # and a separate threshold. Keep both absolute values and the sign.
        expected={
            "KH-10-025":(14.157254,17.349534),
            "KH-10-026":(14.830374,17.813252),
            "KH-10-027":(15.547009,18.113187),
            "KH-12-049":(10.795646,15.693481),
        }[newpos["detail"]]
        assert cold(a)>cold(b)
        for t,ref in zip((cold(b),cold(a)),expected):
            assert abs(t-ref)<1e-4,(identifier,t,ref)
        assert newpos["below_minimum"]==(identifier=="J-0120")
        print("BP-EDGE",identifier,round(cold(b),5),round(cold(a),5),round(cold(a)-cold(b),5))
    assert changed==({f"J-{i:04d}" for i in range(45,57)}|{"J-0120"} if index else set())
    print("BP-SEAT" if support else "BP-CONTINUOUS",folder.name,len(changed),120-len(changed),"OK")


def check(study, root, conservative, flush_against=None, support=False):
    if flush_against:
        assert conservative
    data = read(study)["data"]
    project = data["project"]
    assert [q["name"] for q in project["cases"]] == ["A", "B"]
    for i, case in enumerate(project["cases"]):
        cfg = case["kh_static"]
        assert cfg["example"] and not cfg["surfaces_confirmed"] and not cfg.get("reference")
        survey = cfg["audit"]["joints"]
        assert survey["conservative"] == conservative
        assert all(q["assumed"] for q in survey["installation"].values())
        assert not survey["types"] and not survey["places"]
        assert list(survey["rafts"]) == ["BP01@" + str(i + 1)]
        assert all(q["assumed"] and q["drop_mm"] == 150 for q in survey["rafts"].values())
        assert all(q.get("continuous", False)==bool(flush_against and i) for q in survey["rafts"].values())
        variant = "V0" + str(i + 1)
        folder = root / "Berechnung" / variant
        assert not (folder / "ProCasaClima").exists()
        calc = read(folder / "Statik.json")
        assert calc["variant"] == case["name"] and calc["example"]
        assert calc["version"] == "1.3.7" and calc["seasonal_sum_ok"]
        assert ("bridge-fallback" in calc["issues"]) == conservative
        assert "bridge-ground" not in calc["issues"]
        assert calc["elevation"] == dict(reference_m=262, offset_m=0, building_m=262)
        review = calc["review"]
        assert review["preliminary"]
        inputs = read(folder / "Eingabeplan.json")["Eingaben"]
        name = "Auflager" if support else "Rand" if flush_against else ("A11" if conservative else "Einbau")
        assert inputs["Allg. Daten - dati generali!E13"] == "KIONOV Hof " + name + " " + case["name"]
        plan = read(root / "Plaene" / variant / "Einreichplan/Plan.json")
        check_sun(case, cfg, bool(i))
        check_geometry(case, plan, inputs, review, bool(i))
        services(case, cfg, inputs, review)
        econ = budget(folder, case, cfg, inputs, review)
        rows = review["joints"]["rows"]
        assert not review["joints"]["ventilation"]
        expected = check_rows(i, rows, inputs, conservative)
        fem = read(folder / "FEM" / "FEM.json")
        result = fem["coverage"]
        assert fem["preview_only"] and not result["used_for_deduction"]
        assert result["calculated"] == result["compared"] == result["converged"] == 120
        assert result["benchmark_passed"] and result["skipped"] == 0
        assert result["below_minimum"] == sum(q["below_minimum"] for q in fem["positions"])
        if flush_against:
            compare_edge(flush_against, folder, i, inputs, calc, fem, rows, support)
        assert result["below_minimum"] == (58 if not i else (8 if flush_against else 20))
        if i:
            kind = {q["id"]: q["kind"] for q in rows}
            failed = Counter(kind[q["id"]] for q in fem["positions"] if q["below_minimum"])
            expected_failed={"sill":4,"door_jamb":2,"door_head":1,"threshold":1}
            if not flush_against:
                expected_failed["ground"]=12
            assert failed==expected_failed
        lookup = {q["place"]: q for q in rows}
        for q in fem["positions"]:
            linked = lookup[q["place"]]
            assert q["id"] == linked["id"] and q["detail"] == linked["detail"]
            assert q["psi_in_balance"] == linked["psi"] and q["declared"] is None
            assert linked["outcome"] == "missing" and q["section"]
        values = calc["values"]
        if conservative:
            assert values["rating"] == "F"
            close(values["heat"], 21986.277707582 if i else 22950.932031165)
            close(values["cool"], 50.823936574 if i else 1278.396693794)
        else:
            assert values["rating"] == ("A" if i else "B")
            close(values["heat"], 4510.52516964 if i else 5274.72544147)
            close(values["cool"], 593.71002865 if i else 3932.27331046)
        print("BP-DESIGN-DETAILS", name, variant, *expected, result["converged"],
              result["below_minimum"], values["rating"], round(values["heat"], 3),
              round(values["cool"], 3), round(econ["total"], 2), "OK")


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("study", type=Path)
    parser.add_argument("dossier", type=Path)
    parser.add_argument("--a11", action="store_true")
    control=parser.add_mutually_exclusive_group()
    control.add_argument("--flush-against",type=Path,help="A.11 dossier with buried insulation as control")
    control.add_argument("--support-against",type=Path,help="A.11 dossier with flush edge only as control")
    args = parser.parse_args()
    check(args.study, args.dossier, args.a11, args.flush_against or args.support_against, bool(args.support_against))
