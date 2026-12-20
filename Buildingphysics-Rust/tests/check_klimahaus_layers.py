"""Cross-check construction sections and both schedules against the study."""
import argparse
from collections import defaultdict, Counter
import csv
import json
import math
from pathlib import Path


def close(actual, expected):
    assert math.isclose(float(actual), float(expected), abs_tol=0.000001,
                        rel_tol=1e-8), (actual, expected)


def inventory(model):
    zones = model["zones"]
    found = defaultdict(float)
    levels = {}
    seen = set()
    for f in model["faces"]:
        external = f["to"] is None
        key = ("W-" if external else "I-") + str(f["wall"])
        if not external:
            # Faces in adjacent rooms can describe the same partition.
            points = tuple(sorted((q["x"], q["y"]) for q in (f["a"], f["b"])))
            pair = tuple(sorted((f["from"], f["to"])))
            if (key, points, pair) in seen:
                continue
            seen.add((key, points, pair))
        levels[key] = zones[f["from"]]["floor"]
        found[key] += f["opaque"]
    for slab in model["horizontal"]:
        if slab.get("junction"):
            continue
        base = zones[slab["from"]]
        if slab["to"] is None:
            code = ("R-" if slab["top"] else "B-") + base["id"]
        else:
            other = zones[slab["to"]]
            if not slab["top"]:
                base, other = other, base
            zone = base["id"]
            code = f'D-{len(zone.encode())}:{zone}{other["id"]}'
        levels[code] = base["floor"]
        if code in found:
            close(slab["area"], found[code])
        found[code] = slab["area"]
    return found, levels


def rows(folder, name, key):
    with (folder / name).open(encoding="utf-8-sig", newline="") as src:
        items = list(csv.DictReader(src, delimiter=";"))
    result = {key(v): v for v in items}
    assert len(result) == len(items)
    return result


def compare(folder, case, sample):
    book = json.loads((folder / "Plan.json").read_bytes())
    summary = book["constructions"]
    assert book["variant"] == case["name"]
    assert "timber" in book
    positions = rows(folder, "Bauteilpositionen.csv", lambda v: v["position"])
    layers = rows(folder, "Bauteilschichten.csv",
                  lambda v: (v["product"], int(v["course"]), int(v["path"])))
    found, floors = inventory(case["model"])
    assigned = case["parts"]["assignments"]
    products = case["parts"]["products"]
    index = {x["product"]: x for x in summary["components"]}
    assert set(index) == {assigned[k] for k in found if k in assigned}
    assert set(positions) == set(found)
    assert {q["key"] for q in summary["unassigned"]} == found.keys()-assigned.keys()
    for k in found:
        assert positions[k]["product"] == assigned.get(k, "")
        assert int(positions[k]["floor"]) == floors[k]
        close(positions[k]["model_m2"], found[k])
    count, parallel = 0, 0
    seen = set()
    for page in book["pages"]:
        if "components" not in page:
            continue
        assert not page.get("timber")
        page_no = page["code"]
        texts = [q["text"] for q in page["captions"]]
        k = page["scale"]
        assert k in (5, 10, 20, 25, 50, 100) and f"{20*k} mm" in texts
        assert 1 <= len(page["components"]) <= 2
        for panel in page["components"]:
            info = summary["components"][panel["index"]]
            product = info["product"]
            assert panel["product"] == product
            obj = products[product]
            part = obj["part"]
            loc = {key for key, pid in assigned.items() if pid == product}
            assert {q["key"] for q in info["positions"]} == loc
            area = sum(found[key] for key in loc)
            thickness = sum(q["mm"] for q in part["layers"])
            assert part["name"] == info["name"] and part["kind"] == info["kind"]
            assert len(part["layers"]) == len(info["courses"])
            close(info["area_m2"], area)
            close(info["normal_mm"], thickness)
            x, y, w, h = panel["rect_mm"]
            wall = part["kind"] in {"wall", "partition"}
            close((w if wall else h)*k, thickness)
            total = 0
            offset = 0
            for no, (layer, printed) in enumerate(zip(part["layers"], info["courses"]), 1):
                assert no == printed["number"]
                close(printed["mm"], layer["mm"])
                depth = layer["mm"]/k
                branch = layer.get("parallel")
                a = (branch or {}).get("fraction", 0.)
                expected = [(layer["material"], 1-a)]
                if branch:
                    expected.append((branch["material"], a))
                assert len(printed["paths"]) == len(expected)
                ix = 0.
                for path, ((mid, share), p) in enumerate(zip(expected, printed["paths"]), 1):
                    assert p["material"] == mid
                    mat = obj["materials"][mid]
                    close(p["fraction"], share)
                    close(p["density_kg_m3"], mat["rho"])
                    assert p["name"] == mat["name"] and p["source"] == mat["source"]
                    vol = area * layer["mm"] * share / 1000
                    close(p["volume_m3"], vol)
                    close(p["model_kg"], vol * mat["rho"])
                    total += vol
                    if panel["start"] < no <= panel["end"]:
                        key = product, no, path
                        assert key not in seen
                        seen.add(key)
                        row = layers.pop(key)
                        assert row["sheet"] == page_no and row["material"] == mid
                        assert row["material_name"] == mat["name"] and row["source"] == mat["source"]
                        for field, value in [("model_m2", area), ("mm", layer["mm"]), ("fraction", share),
                                             ("volume_m3", vol), ("density_kg_m3", mat["rho"]),
                                             ("model_kg", vol*mat["rho"])]:
                            close(row[field], value)
                        count += 1
                        parallel += int(path == 2)
                    # Independently locate each path in paper space. Floor slabs
                    # start at ground level. Other decks run from top to bottom.
                    key = f"layer/{product}/{no}/{path}"
                    shapes = [s for s in page["paths"] if s["key"] == key and s["layer"] == "KH-CORE"]
                    if wall:
                        x0, y0, dx, dy = x+offset, y+h*ix, depth, h*share
                    else:
                        z = h-offset-depth if part["kind"] == "floor" else offset
                        x0, y0, dx, dy = x+w*ix, y+z, w*share, depth
                    def corners(s):
                        return Counter((round(v["x"], 5), round(v["y"], 5)) for v in s["points"])
                    expected_corners = Counter((round(px, 5), round(py, 5))
                                               for px in (x0, x0+dx) for py in (y0, y0+dy))
                    assert any(s["closed"] and corners(s) == expected_corners for s in shapes), key
                    ix += share
                close(ix, 1)
                offset += depth
            close(total, area * thickness/1000)
    assert not layers
    panels = [(page, panel) for page in book["pages"] for panel in page.get("components", [])]
    for page in book["pages"]:
        has_index = any(x["key"] == "register" for x in page["captions"])
        assert has_index == (len(page.get("components", [])) == 1)
        if has_index:
            starts = [(p["code"], item["product"]) for p, item in panels if item["start"] == 0]
            assert [v for _, v in starts] == list(index)
            for code, product in starts[:12]:
                refs = [row["text"] for row in page["captions"]
                        if row["key"] == product and row["at"]["y"] > 238]
                assert code in refs and product.replace("@", " · v") in refs, (code, product, refs)
    assert count == sum(len(c["paths"]) for f in index.values() for c in f["courses"])
    if sample:
        assert len(found) == 37 and not summary["unassigned"]
        expected = {"A": (8, 44, 2), "B": (9, 58, 5)}
        assert (len(index), count, parallel) == expected[case["name"]]
        assert {k[:2] for k in index} == {"AW", "BP", "IW", "GD", "DA"}
        assert case["kh_static"]["audit"].get("measures", {}).keys().isdisjoint({"wood_kg", "wood_region", "wood_area"})
    print("BP-COMPONENT-LAYERS", case["name"], len(found), len(index), count, parallel, "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("study", type=Path)
    parser.add_argument("plans", type=Path)
    parser.add_argument("--timber", action="store_true")
    args = parser.parse_args()
    body = json.loads(args.study.read_bytes())["data"]
    if isinstance(body, str):
        body = json.loads(body)
    cases = body["project"]["cases"]
    if args.timber:
        assert [x["name"] for x in cases] == ["A", "B"]
    for i, case in enumerate(cases, 1):
        compare(args.plans / f"V{i:02}" / "Einreichplan", case, args.timber)
