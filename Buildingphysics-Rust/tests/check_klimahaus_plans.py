"""Audit generated plan geometry. Requires PyMuPDF and ezdxf in the test environment."""
import csv
import json
import math
import sys
from pathlib import Path

import ezdxf
import fitz

from check_klimahaus_chains import check_measurements
from check_klimahaus_takeoff import check_areas
from check_klimahaus_envelope import check_envelope
from check_klimahaus_volume import check as check_volume


def read(path):
    return json.loads(path.read_bytes())

def check_native(items, links, shapes, expected_native):
    """Apply the receiving editor's constraints, including the opening host."""
    assert 0 < len(items) <= 20000
    by_id = {i["id"]: i for i in items}
    assert len(items) == len(by_id) and min(by_id) > 0
    assert set(by_id) == {link["item"] for link in links}
    def pt(i, k):
        x, y = i[k]["x"], i[k]["y"]
        assert abs(x) <= 1e5 and abs(y) <= 1e5
        return complex(x, -y)
    cuts = {}
    for i in items:
        assert abs(pt(i, "a") - pt(i, "b")) >= 0.001 - 1e-8
        if i["kind"] == "wall":
            assert 0.001 <= i["height"] <= 1000 and 0.001 <= i["thick"] <= 20
        if i["kind"] not in ("window", "door"):
            continue
        w = by_id[i["host"]]
        assert w["kind"] == "wall"
        assert 0 <= i["sill"] and 0.001 <= i["height"]
        assert i["sill"] + i["height"] <= w["height"] + 1e-8
        axis = pt(w, "b") - pt(w, "a")
        u = axis / abs(axis)
        p, q = ((pt(i, k) - pt(w, "a")) / u for k in ("a", "b"))
        assert abs(p.imag) <= 1e-8 and abs(q.imag) <= 1e-8
        left, right = sorted([p.real, q.real])
        assert -1e-8 <= left < right <= abs(axis)+1e-8
        cuts.setdefault(w["id"], []).append((left, right))
        if i["kind"] == "door":
            assert any(r["item"] == i["id"] and r.get("hinge") == "unspecified" for r in links)
    for ranges in cuts.values():
        ranges.sort()
        assert all(q[0] >= p[1]-1e-8 for p, q in zip(ranges, ranges[1:]))
    if expected_native:
        for shape in shapes:
            kind = {"KH-WALL": "wall", "KH-WINDOW": "window", "KH-DOOR": "door"}.get(shape["layer"])
            if not kind:
                continue
            matches = [by_id[r["item"]] for r in links if r["source"] == shape["key"]
                       and r.get("native") and r["label"] == shape["label"]]
            assert any(i["kind"] == kind for i in matches), (kind, shape["key"])
            if kind in ("door","window"):
                p, q = (complex(v["x"], v["y"]) for v in shape["points"])
                assert any(abs(pt(i, "a")-p) < 1e-8 and abs(pt(i, "b")-q) < 1e-8
                           for i in matches)
    return {i["kind"] for i in items}


def check_connections(variant, model):
    root = variant / "Anschluesse"
    evidence = read(root / "Anschluesse.json")
    assert evidence["model"] == model["fingerprint"] and evidence["revision"] == model["revision"]
    sections = {s["code"]: s for s in evidence["details"]}
    assert len(sections) == len(evidence["details"])
    with (root / "Anschlussliste.csv").open(encoding="utf-8") as file:
        entries = list(csv.reader(file, delimiter=";"))[1:]
        assert len(entries) == len(evidence["lines"])
    with fitz.open(variant / "Anschluesse.pdf") as pdf:
        text = "".join(page.get_text() for page in pdf)
        assert "KH-08" in text and "KH-13" in text
        for line in evidence["lines"]:
            assert line["id"] in text and line["detail"] in sections
            q = line["line"]
            assert math.isclose(math.dist(q["a"], q["b"]), q["metres"], abs_tol=1e-8)
            assert sections[line["detail"]]["key"] == line["key"]
        all_ids = {row["id"]: row for row in evidence["lines"]}
        seen = set()
        for sheet in evidence["positions"]:
            prefix = sheet["code"]
            assert prefix in text and 0 < len(sheet["ids"]) <= 14
            assert not seen.intersection(sheet["ids"])
            seen.update(sheet["ids"])
            tags = {s["key"]: s for s in sheet["shapes"] if s["layer"] == "KH-TAG"}
            points = {s["key"]: s for s in sheet["shapes"] if s["layer"] == "KH-POINT"}
            assert set(points) == set(tags) == set(sheet["ids"])
            for key, tag in tags.items():
                entry = all_ids[key]
                assert tag["label"] == f"{key} / {entry['detail']}"
                assert sheet["floor"] == entry["line"]["floor"]
                center = points[key]["points"]
                for j, axis in enumerate(("x", "y")):
                    measured = sum(p[axis] for p in center) / len(center)
                    a, b = entry["line"]["a"][j], entry["line"]["b"][j]
                    assert math.isclose(measured, (a+b)/2, abs_tol=1e-8)
            drawing = ezdxf.readfile(root / (prefix + ".dxf"))
            audited = drawing.audit()
            assert not audited.errors and not audited.fixes, prefix
            labels = {e.dxf.text for e in drawing.modelspace().query("TEXT")}
            assert set(tags) <= labels
            assert all(all_ids[q]["detail"] in labels for q in sheet["ids"])
            items = read(root / "KIONOV.plan" / (prefix + ".json"))["items"]
            links = read(root / (prefix + "-IDs.json"))
            assert {item["id"] for item in items} == {link["item"] for link in links}
            assert {link["source"] for link in links if link["layer"] == "KH-TAG"} == set(tags)
            check_native(items, links, [], False)
            assert {r.get("text") for r in links if r.get("role") == "KH-TAG"} == (
                set(tags) | {all_ids[q]["detail"] for q in sheet["ids"]})
        assert seen == set(all_ids)
        print(variant.name, len(evidence["positions"]), "location sheets", len(seen), "tagged")
        for code, s in sections.items():
            assert code in text
            instances = [r for r in evidence["lines"] if r["detail"] == code]
            assert len(instances) == s["count"] > 0
            assert math.isclose(sum(r["line"]["metres"] for r in instances), s["length"])
            if not s["shapes"]:
                assert s["note"]
                continue
            drawing = ezdxf.readfile(root / (code + ".dxf"))
            audited = drawing.audit()
            assert not audited.errors and not audited.fixes, code
            paths = drawing.modelspace().query("POLYLINE")
            assert len(paths) == len(s["shapes"])
            for geom, shape in zip(paths, s["shapes"]):
                assert geom.dxf.layer == shape["layer"]
                assert geom.is_closed == shape["closed"]
                for a, b in zip(geom.points(), shape["points"], strict=True):
                    assert abs(a.x-b["x"]) < 1e-6 and abs(a.y-b["y"]) < 1e-6
            items = read(root / "KIONOV.plan" / (code + ".json"))["items"]
            ids = {x["id"] for x in items}
            assert len(items) == len(ids) and ids
            assert ids == {x["item"] for x in read(root / (code+"-IDs.json"))}
            check_native(items, read(root / (code+"-IDs.json")), [], False)
            dims = [i for i in items if i["kind"] == "dim"]
            assert len(dims) == len(s["dimensions"])
            for dim, measure in zip(dims, s["dimensions"]):
                assert math.isclose(1000*math.hypot(dim["a"]["x"]-dim["b"]["x"],
                                                    dim["a"]["y"]-dim["b"]["y"]), measure["mm"])
                for end in "ab":
                    assert dim[end]["x"] == measure[end]["x"] and dim[end]["y"] == -measure[end]["y"]
        print(variant.name, len(pdf), "connection pages,", len(sections), "types,", len(entries), "instances")


def check(folder):
    with (folder / "Nachweise.csv").open(encoding="utf-8") as file:
        checks = list(csv.reader(file, delimiter=";"))[1:]
        assert {row[0] for row in checks} == {"1", "2", "3"}
        assert all(len(row[4]) == 64 for row in checks)
    for variant in sorted(folder.glob("V[0-9]*")):
        model = read(variant / "Modell.json")
        check_connections(variant, model)
        check_measurements(variant)
        check_areas(variant, pdf=True, dxf=True)
        check_envelope(variant, pdf=True, dxf=True)
        check_volume(variant, pdf=True, dxf=True)
        total = model["totals"]
        assert math.isclose(total["wall_m2"], sum(total[k] for k in ("opaque_m2", "windows_m2", "doors_m2")))
        assert math.isclose(total["ua_w_k"], sum(s["area_m2"]*s["u"] for s in model["surfaces"]))
        drawings = {"KH-02-" + floor: [s for s in model["shapes"] if str(s["floor"]) == floor]
                    for floor in model["floors"]}
        drawings.update({v["code"]: v["shapes"] for v in model["views"]})
        for name, shapes in drawings.items():
            doc = ezdxf.readfile(variant / (name + ".dxf"))
            audit = doc.audit()
            assert not audit.errors and not audit.fixes
            paths = doc.modelspace().query("POLYLINE")
            assert len(paths) == len(shapes)
            for path, shape in zip(paths, shapes):
                assert path.is_closed == shape["closed"]
                assert path.dxf.layer == shape["layer"]
                points = list(path.points())
                assert len(points) == len(shape["points"])
                for p, q in zip(points, shape["points"]):
                    assert abs(p.x-q["x"]) < 1e-6 and abs(p.y-q["y"]) < 1e-6
            items = read(variant / "KIONOV.plan" / (name + ".json"))["items"]
            ids = {x["id"] for x in items}
            assert len(items) == len(ids) and ids
            assert ids == {x["item"] for x in read(variant / (name + "-IDs.json"))}
            links = read(variant / (name + "-IDs.json"))
            check_native(items, links, shapes, name.startswith("KH-02-") and "plan-lines" not in model["issues"])
            if name.startswith("KH-02-"):
                project = read(variant / "KIONOV.plan" / (name + ".json"))
                records = project.get("cad_ng", {}).get("rooms", {}).get("records", [])
                house = project.get("cad_ng", {}).get("house", {})
                ix = house.get("active", 0)
                if house:
                    assert str(ix) == name.removeprefix("KH-02-")
                    other = [item["id"] for q in house["levels"] for item in q["plan"]["items"]]
                    assert len(set(other)) == len(other) and not ids.intersection(other)
                    assert house["levels"][ix]["plan"]["items"] == []
                    assert len(model["cad_source"]) == 64
                records = [r for r in records if r["ix"] == ix]
                for record in records:
                    nr = record["info"]["number"]
                    zone = next(s for s in shapes if s["label"].split(" ")[0] == nr)
                    wall_ids = sorted({q["item"] for q in links if q["source"] == zone["key"]
                                       and q["layer"] in ("KH-ZONE","KH-COLD")})
                    assert record["slot"] == f"room/{ix}/" + "-".join(map(str, wall_ids)) + "/1"
                    # The house stores the native room including any native stair
                    # cut. Deduct only additional registered gallery voids, whose
                    # areas must match the editable contour, room and sidecar.
                    net = record["last_area"]
                    holes = [o for o in model.get("openings", {}).get("rows", [])
                             if not o["stair"] and nr == f'R{o["upper"]}']
                    for hole in holes:
                        poly = next(q["points"] for q in shapes if q["layer"] == "KH-VOID"
                                    and q["label"] == hole["id"])
                        cut = abs(sum(x["x"]*y["y"] - y["x"]*x["y"]
                                      for x, y in zip(poly, poly[1:] + poly[:1]))) / 2
                        assert cut > 0 and math.isclose(cut, hole["net_deduction_m2"], abs_tol=1e-8)
                        net -= cut
                    for hole in holes:
                        edges = [e for e in links if e["layer"] == "KH-VOID" and e["label"] == hole["id"]]
                        assert len(edges) == len(hole["points"])
                        assert all(e["room"] == nr and e["plan_net_m2"] == record["last_area"]
                                   and e["cut_m2"] == hole["net_deduction_m2"]
                                   and math.isclose(e["kh_net_m2"], net, abs_tol=1e-8) for e in edges)
                    assert net > 0 and abs(net - float(zone["label"].split()[1])) < .00501
                if model["project"] == "DEMO-HUELLE-6":
                    assert len(records) == sum(q["layer"] in ("KH-ZONE","KH-COLD") for q in shapes)
                if model["north_deg"] is not None:
                    assert any(r.get("text") == "N" for r in links)
                base = {r["item"] for r in links if r["layer"] == "KH-SIZE"}
                dims = [x for x in items if x["kind"] == "dim" and x["id"] in base]
                assert len(dims) == 2
                pts = [p for s in shapes if s["layer"] not in ("KH-CUT", "KH-SIZE", "KH-NORTH", "KH-EXTEND", "KH-CHAIN", "KH-MARK")
                       for p in s["points"]]
                for d, key in zip(dims, ("x", "y"), strict=True):
                    size = max(p[key] for p in pts) - min(p[key] for p in pts)
                    assert math.isclose(size, abs(d["b"][key] - d["a"][key]), abs_tol=1e-8)
                north = [v for v in shapes if v["layer"] == "KH-NORTH" and v["label"] == "N"]
                assert bool(north) == (model["north_deg"] is not None)
                if north:
                    a, b = north[0]["points"]
                    angle = math.degrees(math.atan2(b["x"]-a["x"], b["y"]-a["y"]))
                    assert math.isclose(math.remainder(angle-model["north_deg"], 360), 0, abs_tol=1e-6)
        with fitz.open(variant / "KlimaHaus.pdf") as pdf:
            text = "".join(page.get_text() for page in pdf)
            assert all(x["id"] in text for x in model["surfaces"])
            assert all(code in text for code in ("KH-01", "KH-02", "KH-03", "KH-06", "KH-07", "KH-14"))
            print(variant.name, len(pdf), "PDF pages,", len(drawings), "DXF / KIONOV.plan")
        data = read(variant / "Monatsbilanz.json")
        assert data["model"] == model["fingerprint"]
        if "estimate" in data:
            year = data["estimate"]
            assert len(year["months"]) == 12
            for key in ["heating_kwh", "cooling_kwh"]:
                assert math.isclose(sum(m[key] for m in year["months"]), year[key])
            if year["plant"]:
                for m in year["months"]:
                    r = m["services"]
                    assert math.isclose(r["electric_kwh"], r["grid_kwh"] + r["pv_used_kwh"])
                    assert math.isclose(data["input"]["pv_kwh"][m["month"]-1], r["pv_excess_kwh"] + r["pv_used_kwh"])


if __name__ == "__main__":
    root = Path(sys.argv[1])
    assert any(root.glob("V[0-9]*"))
    check(root)
