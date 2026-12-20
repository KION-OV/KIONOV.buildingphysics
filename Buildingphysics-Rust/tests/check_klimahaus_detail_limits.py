"""Audit the thermal limit in each drawing against the independent input check."""
import argparse
import csv
import json
import math
from pathlib import Path


def load(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def eq(x, y, tol=1e-6):
    assert math.isclose(float(str(x).replace(",", ".")), y, abs_tol=tol), (x, y)


def xy(point):
    return (round(point["x"], 8), round(point["y"], 8))


def verts(shape):
    return {xy(p) for p in shape["points"]}


def segments(obj):
    pts = [xy(p) for p in obj["points"]]
    return {tuple(sorted((p, q))) for p, q in zip(pts, pts[1:]) if math.dist(p, q) >= .001}


def drawing(root, section, inputs, checks):
    code = section["code"]
    shapes = section["shapes"]
    limits = section.get("limits", [])
    hidden = [q for q in shapes if q["layer"] == "KH-CLADDING"]
    edges = [q for q in shapes if q["layer"] == "KH-THERMAL"]
    assert len(edges) == len(limits) and all(not q["closed"] for q in edges)
    assert len(hidden) == sum(q.get("excluded", False) for q in section["layers"])
    assert all(q["closed"] for q in hidden)
    if not limits:
        return 0
    links = load(root/(code+"-IDs.json"))
    plan = load(root/"KIONOV.plan"/(code+".json"))
    def pos(q):
        return xy({"x": q["x"], "y": -q["y"]})
    def line(q):
        return tuple(sorted((pos(q["a"]), pos(q["b"]))))
    items = {q["id"]: q for q in plan["items"]}
    for kind in ("KH-THERMAL", "KH-RETURN"):
        expected = set().union(*(segments(q) for q in shapes if q["layer"] == kind))
        actual = {line(items[q["item"]]) for q in links if q["layer"] == kind}
        assert actual == expected, (code, kind, expected, actual)
    for limit in limits:
        arm, key = limit["arm"], limit["key"]
        data = inputs[key]
        layers = [q for q in section["layers"] if q["id"].startswith(arm)]
        assert len(layers) == len(data["layers"])
        assert limit["code"] == data["code"] and data["code"] in (2, 4, 6, 8)
        row = checks.pop((code, arm))
        assert row[2:4] == [key, str(data["code"])]
        for col, field, flag in [(4, "added_mm", "extra"), (5, "outside_mm", "excluded"),
                                 (6, "thermal_mm", "active")]:
            value = sum(q["mm"] for q in data["layers"]
                        if (not q["excluded"] if flag == "active" else q[flag]))
            eq(limit[field], value)
            eq(row[col], value, .00051)
        eq(row[7], data["resistance"]["u"])
        eq(limit["u"], data["resistance"]["u"])
        faces = []
        for a, b in zip(layers, data["layers"]):
            assert a["material"] == b["key"]
            eq(a["mm"], b["mm"])
            for field in ("extra", "excluded"):
                assert a.get(field, False) == b[field]
            shape = next(q for q in shapes if q["label"] == a["id"] and q["closed"])
            assert (shape["layer"] == "KH-CLADDING") == b["excluded"]
            faces.append(shape)
        first = next(i for i, t in enumerate(data["layers"]) if not t["excluded"])
        assert [x.get("limit") for x in layers] == [key if i == first else None for i in range(len(layers))]
        allowed = verts(faces[first])
        if first:
            allowed &= verts(faces[first-1])
        edge = next(q for q in edges if q["key"] == key and verts(q) <= allowed)
        edges.remove(edge)
        assert len(verts(edge)) == len(edge["points"]) >= 2
        if first:
            assert verts(edge) == allowed
    assert not edges
    returns = [q for q in shapes if q["layer"] == "KH-RETURN"]
    if len(limits) == 2 and section["kind"] in ("corner", "reentrant"):
        ratios = [q["outside_mm"]/(q["thermal_mm"] + q["outside_mm"]) for q in limits]
        assert len(returns) == int(abs(ratios[0]-ratios[1]) > 1e-7)
        if returns:
            ends = verts(returns[0])
            assert len(ends) == 2
            assert all(len(verts(q) & ends) == 1 for q in shapes if q["layer"] == "KH-THERMAL")
    return len(limits)


def slopes(details, v):
    roof = [q for q in details if q["kind"] == "roof"]
    assert roof
    angle = math.radians(35)
    active, outside, key = ((441., 67., "DA01@1/Slope") if v == "V01"
                            else (253.2, 99., "DA02@1/Slope"))
    names = set()
    for d in roof:
        eaves = d["name"] in ("Traufe", "Gronda")
        assert eaves or d["name"] in ("Ortgang", "Bordo laterale")
        names.add(eaves)
        limit, = [q for q in d["limits"] if q["key"] == key]
        assert limit["arm"] == "B" and limit["code"] == 8
        eq(limit["thermal_mm"], active)
        eq(limit["outside_mm"], outside)
        eq(limit["added_mm"], 22.)
        edge, = [q for q in d["shapes"] if q["layer"] == "KH-THERMAL" and q["key"] == key]
        a, b = edge["points"]
        rise = math.tan(angle) if eaves else 0.
        eq(b["y"] - a["y"], (b["x"]-a["x"]) * rise)
        measure = d["dimensions"][1]
        eq(measure["a"]["x"], measure["b"]["x"])
        eq(measure["mm"], (active + outside) / math.cos(angle))
        # The dimension is drawn 60 mm to the right of the vertical cut.
        eq(measure["a"]["x"] - b["x"], .06)
        start = measure["a"]["y"]
        level = b["y"]
        eq((level-start) * 1000, active/math.cos(angle))
        eq((measure["b"]["y"]-level) * 1000, outside/math.cos(angle))
    assert names == {True, False}
    print("BP-SLOPES", v, len(roof), active, outside)


def compare(current, previous, focus):
    old = {q["id"]: q for q in previous["lines"]}
    details = {d["code"]: d for d in previous["details"]}
    changed = matches = 0
    for new in current["lines"]:
        prior = old.pop(new["id"])
        assert prior["line"] == new["line"] and prior["key"] != ""
        expected = any(x["key"] == focus for x in details[prior["detail"]].get("limits", []))
        for field in ("key", "type_hash", "location_hash"):
            assert (new[field] != prior[field]) == expected, (field, new["id"], focus, expected)
        changed += expected
    assert not old and 0 < changed < len(current["lines"])
    for q in current["details"]:
        a = next((v for v in q.get("limits", []) if v["key"] == focus and v["arm"] == "A"), None)
        if not a:
            continue
        def frame(d):
            return next((v for v in d["shapes"] if v["layer"] == "KH-FRAME"), None)
        before, after = frame(details[q["code"]]), frame(q)
        if not before:
            continue
        assert after and a["added_mm"] > 0
        for p, r in zip(after["points"], before["points"]):
            eq((p["x"]-r["x"])*1000, a["added_mm"])
            eq(p["y"], r["y"])
        matches += 1
    assert focus != "AW02@1" or matches > 0
    return changed, matches


def check(args, v):
    p = args.folder
    base = p/"Plaene"/v
    root = base/"Anschluesse"
    current = load(root/"Anschluesse.json")
    stat = load(p/"Berechnung"/v/"Statik.json")
    text = None
    if not args.no_pdf:
        import fitz
        with fitz.open(base/"Anschluesse.pdf") as doc:
            text = " ".join(page.get_text() for page in doc)
    if args.proofs:
        seen = {}
        for d in current["details"]:
            for group in d.get("references", []):
                ref = group["proof"]["reference"]
                assert text is None or ref in text, ref
                for item in group["ids"]:
                    assert item not in seen
                    seen[item] = (d["code"],ref)
        table = rows(root/"Anschlussreferenzen.csv")
        assert seen and len(table) == len(seen)
        assert {q[1]:(q[0],q[5]) for q in table} == seen
        print("BP-REFERENCE", v, len(seen))
        return
    inputs = {q["key"]: q for q in stat["review"]["cladding"]["rows"]}
    body = rows(root/"Schichtanschluesse.csv")
    checks = {(r[0], r[1]): r for r in body}
    n = sum(drawing(root, d, inputs, checks) for d in current["details"])
    assert not checks and n == len(body) and n > 0
    if text is not None:
        assert "Thermische Grenze" in text or "Limite termico" in text
        for r in body:
            assert r[2] in text
    if args.slopes:
        slopes(current["details"], v)
    if args.compare:
        prior = load(args.compare/"Plaene"/v/"Anschluesse"/"Anschluesse.json")
        changed, frames = compare(current, prior, "AW02@1" if v == "V01" else "DA02@1")
        print("BP-REVISED", v, changed, frames)
    assert len({q["id"] for q in current["lines"]}) == len(current["lines"])
    print("BP-LIMITS", v, n, len(current["details"]), len(current["lines"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--compare", type=Path)
    parser.add_argument("--proofs", action="store_true")
    parser.add_argument("--slopes", action="store_true")
    parser.add_argument("--no-pdf", action="store_true")
    args = parser.parse_args()
    for v in ("V01","V02"):
        check(args, v)
