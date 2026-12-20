"""Audit additional 2D sections against the original 3D seam and the plans.

Only --pdf requires PyMuPDF. --house requires both pitched sample roofs,
including all eaves and verges and the split height at the re-entrant corner.
"""
import argparse
import csv
import json
from collections import Counter
from math import atan, cos, degrees, dist, hypot, isclose, radians, sin, tan
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def close(a, b, tol=1e-8):
    assert isclose(a, b, rel_tol=tol, abs_tol=tol), (a, b)


def xy(point):
    return point["x"], point["y"]


def number(text):
    return float(text.replace(",", "."))


def profile(model, line, case, drawing):
    roof = model["roof"]
    assert model["form"] == "pitched_roof" and not model.get("span")
    assert line["kind"] == "roof"
    a, b = line["a"], line["b"]
    close(line["metres"], dist(a, b))
    span = dist(a[:2], b[:2])
    s = (b[2] - a[2]) / span
    close(roof["line_deg"], degrees(atan(abs(s))))
    wkey, rkey = line["parts"]
    face = next(q for q in case["model"]["faces"]
                if q["wall"] == int(wkey.split("-")[1]) and q["from"] == line["zones"][0])
    body, = (q for q in case["model"]["shell"]["bodies"]
             if q["kind"] == "roof" and q["floor"] == line["floor"])
    close(roof["pitch_deg"], body["pitch"])
    normal = body["normal"]
    offset = lambda p: sum(n * x for n, x in zip(normal, p)) - body["ridge"]
    assert offset(a) * offset(b) >= -1e-7
    slope = tan(radians(body["pitch"]))
    close(b[2] - a[2], slope * (abs(offset(a)) - abs(offset(b))))
    # Intersect the actual roof normal with the plane normal to the line.
    sign = 1 if offset(a) + offset(b) > 0 else -1
    norm = hypot(slope, 1)
    n = [sign * slope * v / norm for v in normal] + [1 / norm]
    wall = [*xy(face["outward"]), 0.]
    tangent = [(v - u) / dist(a, b) for u, v in zip(a, b, strict=True)]
    dot = lambda u, v: sum(x * y for x, y in zip(u, v, strict=True))
    close(dot(n, tangent), 0)
    close(dot(wall, tangent), 0)
    # The roof and wall normals both lie in the true section.
    angle = radians(roof["section_deg"])
    close(sin(angle), dot(wall, n))
    plane = roof["plane"]
    g = tan(angle)
    close(g, plane["gradient"])
    w, d = (plane[k] for k in ("wall_m", "roof_m"))
    close(w, face["thickness"])
    close(d, body["depth"])
    c = cos(angle)
    h, run = plane["wall_height_m"], plane["roof_run_m"]
    assert min(h, h - g * w) >= max(1, 3 * w) - 1e-9
    assert min(run, run - g * d) >= max(1, 3 * d) - 1e-9
    assert len(roof["edges"]) == len(model["loss"]["edges"]) == 6
    edges = [(e["side"], p) for e, p in zip(model["loss"]["edges"], roof["edges"], strict=True)]
    assert [side for side, _ in edges] == ["outside", "inside"] * 2 + ["adiabatic"] * 2
    assert len(model["references"]) == 2
    for j in (0, 1):
        close(dist(*edges[2 * j][1]), model["references"][j]["length_m"])
    close(dist(*edges[0][1]), h - g * w + d / c)
    close(dist(*edges[1][1]), h)
    close(dist(*edges[2][1]), run + w / c - d * g)
    close(dist(*edges[3][1]), run)
    close(dist(*edges[4][1]), d)
    close(dist(*edges[5][1]), w)
    far_a, far_b = edges[4][1]
    close((far_b[0] - far_a[0]) * c + (far_b[1] - far_a[1]) * sin(angle), 0)

    raw = case["parts"]
    shapes = {q["label"]: q for q in drawing["shapes"] if q["label"]}
    materials = {p["id"]: p["vertices"] for p in roof["materials"]}
    assert len(materials) == len(model["loss"]["regions"]) == len(model["layers"])
    assert [p["id"] for p in roof["materials"]] == [p["id"] for p in model["loss"]["regions"]]
    depth = lambda z: ((z[1] - h) - g * (z[0] - w)) * c
    for key, prefix in [(wkey, "A"), (rkey, "B")]:
        product = raw["products"][raw["assignments"][key]]
        stack = product["part"]["layers"]
        at = 0.
        for j, layer in enumerate(stack, 1):
            code = prefix + str(j)
            points = materials[code]
            barrier = [xy(p) for p in shapes[code]["points"]]
            thickness = layer["mm"] / 1000
            values = [p[0] if prefix == "A" else d - depth(p) for p in points]
            close(min(values), at)
            close(max(values), at + thickness)
            # The vertical plan section has an apparent roof depth.
            # Recover normal thickness before comparing it to the FEM.
            if prefix == "A":
                close(max(p[0] for p in barrier) - min(p[0] for p in barrier), thickness)
            else:
                vertical = [y - g * hypot(1, s) * x for x, y in barrier]
                close((max(vertical) - min(vertical)) / norm, thickness)
            at += thickness
        close(at, w if prefix == "A" else d)
    return "verge" if abs(g) < 1e-7 else "eave" if abs(s) < 1e-7 else "oblique"


def height(model, item, lines, by_id):
    cut = model["span"]
    group = item["id"], cut["peer"]
    assert item["id"] != cut["peer"] and not model.get("roof")
    assert len({lines[k]["floor"] for k in group}) == 1
    assert len({tuple(lines[k]["zones"]) for k in group}) == 1
    assert len({tuple(lines[k][end][:2]) for k in group for end in ("a", "b")}) == 1
    first, other = (lines[k] for k in group)
    shared = cut["with_partition"]
    assert (first["kind"], other["kind"]) == (
        ("partition", "reentrant") if shared else ("reentrant", "partition"))
    assert model["form"] == ("divided_corner" if shared else "reentrant")
    assert any(p["code"].startswith("C") for p in model["layers"]) == shared
    corner, wall = (other, first) if shared else (first, other)
    assert corner["parts"] == wall["parts"][::2]
    peer = by_id[cut["peer"]]["model"]["span"]
    assert peer["peer"] == item["id"] and peer["with_partition"] != shared
    assert cut["range_m"] == peer["other_m"] and cut["other_m"] == peer["range_m"]
    ranges = sorted((cut["range_m"], cut["other_m"]))
    close(ranges[0][0], corner["a"][2])
    close(ranges[0][1], ranges[1][0])
    close(ranges[1][1], corner["b"][2])
    close(sum(b - a for a, b in ranges), corner["metres"])
    if shared:
        assert cut["range_m"] == [wall["a"][2], wall["b"][2]]
        close(cut["range_m"][1] - cut["range_m"][0], wall["metres"])
    return "with" if shared else "without"


def level_text(plan, path, item, cut, line, use_pdf):
    """Match both printed dimensions back to the original, unsplit inventory."""
    def fmt(x):
        return f"{x:.3f}".replace(".", ",")

    own, peer = item["id"], cut["peer"]
    assert plan.get("span") == cut, (own, plan.get("span"), cut)
    assert plan["count"] == 1
    close(plan["length"], line["metres"])
    a, b = cut["range_m"]
    labels = [s for s in plan["shapes"] if s["layer"] == "KH-SPAN"]
    assert len(labels) == 2 and all(not s["closed"] and s["key"] == own for s in labels)
    top, bottom = (s["label"] for s in labels)
    assert top == f"{own}   Z {fmt(a)} - {fmt(b)} m   /   L {fmt(b - a)} m", top
    assert bottom in [f"{first} {fmt(plan['length'])} m   /   {other} {peer}"
                      for first, other in [("MODELL", "SIEHE"), ("MODELLO", "VEDI")]], bottom
    assert all(p["y"] > labels[0]["anchor"]["y"]
               for s in plan["shapes"] if s["layer"] != "KH-SPAN" for p in s["points"])
    code = plan["code"]
    links = read(path / (code + "-IDs.json"))
    cad = read(path / "KIONOV.plan" / (code + ".json"))
    segments = {q["id"]: q for q in cad["items"] if q["kind"] == "line"}
    lines = (path / (code + ".dxf")).read_text("utf8").splitlines()
    texts = []
    tag = {}
    for n, value in zip(lines[::2], lines[1::2], strict=True):
        if int(n) == 0:
            if tag.get(0) == "TEXT":
                texts.append(tag)
            tag = {}
        tag[int(n)] = value
    for s in labels:
        label = s["label"]
        x, y = xy(s["anchor"])
        match, = (t for t in texts if t.get(1) == label)
        assert match[8] == "KH-ID" and int(match[72]) == 1 and int(match[73]) == 2
        close(float(match[11]), x, 1.e-6)
        close(float(match[21]), y, 1.e-6)
        glyphs = [segments[q["item"]] for q in links if q["layer"] == "KH-ID"
                  and q.get("role") == "KH-SPAN" and q["source"] == own and q.get("text") == label]
        assert len(glyphs) > 40
        xx, yy = zip(*(xy(g[p]) for g in glyphs for p in ("a", "b")))
        close(max(yy) - min(yy), float(match[40]), 1.e-6)
        close((max(yy) + min(yy)) / -2, y)
        assert min(xx) > s["points"][0]["x"] and max(xx) < s["points"][1]["x"]
        assert s["points"][0]["y"] < -max(yy)
    if use_pdf:
        import fitz
        with fitz.open(path.with_suffix(".pdf")) as pdf:
            pages = [p.get_text() for p in pdf if p.rect.width > 600 and code in p.get_text()]
            assert len(pages) == 1
            for caption in (top, bottom):
                assert " ".join(caption.split()) in " ".join(pages[0].split()), (code, caption)


def check(root, study, use_pdf, house):
    cases = read(study)["data"]["project"]["cases"]
    total = 0
    for v in read(root / "Pruefstand.json")["variants"]:
        base = root / "Berechnung" / v["folder"]
        fem = base / "FEM"
        if not (fem / "FEM.json").exists():
            assert not house
            continue
        data = read(fem / "FEM.json")
        assert data["preview_only"] and not data["coverage"]["used_for_deduction"]
        raw = read(base / "Statik.json")
        plan = root / "Plaene" / v["folder"] / "Anschluesse"
        details = read(plan / "Anschluesse.json")
        lines = {q["id"]: q["line"] for q in details["lines"]}
        occurrences = {q["id"]: q for q in details["lines"]}
        drawings = {q["code"]: q for q in details["details"]}
        stat = {q["id"]: q for q in raw["review"]["joints"]["rows"]}
        matches = [q for q in cases if q["name"] == raw["variant"]]
        assert len(matches) == 1
        case = matches[0]
        assert raw["variant"] == details["variant"] == case["name"]
        rows = data["positions"]
        models = {rows[n]["id"]: entry for entry in data["sections"] for n in entry["positions"]}
        selected = {k: v for k, v in models.items() if v["model"].get("roof") or v["model"].get("span")}
        path = fem / "FEM-Schnitte.csv"
        if not selected:
            assert not house and not path.exists()
            continue
        with path.open(encoding="utf-8-sig", newline="") as stream:
            head, *table = csv.reader(stream, delimiter=";")
            assert len(head) == 18
        assert len(table) == len(selected)
        assert [x[0] for x in table] == [q["id"] for q in rows if q["id"] in selected]
        pdf = ""
        if use_pdf:
            import fitz
            with fitz.open(fem / "FEM.pdf") as doc:
                pdf = "".join(p.get_text() for p in doc)
        checked = Counter()
        for row in table:
            assert len(row) == len(head)
            idx, detail, section = row[:3]
            entry = selected[idx]
            model, result = entry["model"], entry["results"]
            p, = (q for q in rows if q["id"] == idx)
            occ = occurrences[idx]
            assert p["place"] == occ["location_hash"] and p["token"] == occ["type_hash"]
            assert p["detail"] == detail == occ["detail"] and p["section"] == section == entry["id"]
            assert result["model_sha256"] == row[-1]
            assert result["preview_only"] and int(row[16]) == int(result["converged"])
            close(number(row[12]), result["temperature"]["fine"]["surface"]["c"])
            close(number(row[13]), result["heat"]["fine"]["flux"]["l2d_w_mk"])
            close(number(row[14]), result["psi_external_w_mk"])
            if stat[idx]["psi"] is None:
                assert p["psi_in_balance"] is None and not row[15]
            else:
                close(number(row[15]), stat[idx]["psi"])
                close(p["psi_in_balance"], stat[idx]["psi"])
            if use_pdf:
                assert idx in pdf and detail in pdf and section in pdf and result["model_sha256"][:24] in pdf
            if model.get("roof"):
                case_type = profile(model, lines[idx], case, drawings[detail])
                assert not any(row[7:12])
                for i, key in enumerate(("pitch_deg", "line_deg", "section_deg"), 4):
                    close(number(row[i]), model["roof"][key])
                if use_pdf:
                    assert "Schnitt senkrecht" in pdf or "Sezione normale" in pdf
            else:
                case_type = height(model, p, lines, selected)
                span = model["span"]
                level_text(drawings[detail], plan, p, span, lines[idx], use_pdf)
                assert not any(row[4:7]) and row[9] == span["peer"]
                for i, z in zip((7, 8, 10, 11), span["range_m"] + span["other_m"], strict=True):
                    close(number(row[i]), z)
                if use_pdf:
                    assert "Weitere Teilhöhe" in pdf or "Altra quota" in pdf
            if house:
                assert result["converged"]
                if idx in ("J-0012", "J-0020"):
                    assert case_type == ("with" if idx == "J-0020" else "without")
                else:
                    close(model["roof"]["pitch_deg"], 35.)
            checked[case_type] += 1
        if house:
            assert set(selected) == {"J-0012", "J-0020"} | {f"J-{i:04d}" for i in range(35, 47)}
            assert checked == Counter({"with": 1, "without": 1, "eave": 5, "verge": 7})
        total += len(selected)
        print("BP-FEM-SECTIONS", raw["variant"], len(selected), dict(checked), "OK", flush=True)
    if house:
        assert total == 28
    assert total > 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--study", required=True, type=Path)
    parser.add_argument("--house", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    check(args.root, args.study, args.pdf, args.house)
