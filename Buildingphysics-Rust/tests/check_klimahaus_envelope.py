"""Audit unfolded heat-loss areas and the exact row/host in the 1.3.7 transfer."""
import argparse
from collections import Counter, defaultdict
import csv
import json
import math
from pathlib import Path


def read(file):
    return json.loads(file.read_bytes())


def close(a, b, tol=1e-6):
    assert math.isclose(a, b, abs_tol=tol, rel_tol=1e-8), (a, b)


def area(points):
    return abs(sum(q["x"] * p["y"] - q["y"] * p["x"]
                   for p, q in zip(points, points[1:] + points[:1]))) / 2


def records(f):
    with f.open("r", encoding="utf-8-sig", newline="") as src:
        return list(csv.reader(src, delimiter=";"))


def check_input(sub, data, root, name):
    transfer = read(root / name / "Eingabeplan.json")
    fields = transfer["Eingaben"]
    index = read(root / name / "Flaechenzuordnung.json")
    detail = read(sub / "Huellenvergleich.json")
    state = read(root.parent / "Pruefstand.json")
    variant, = [v for v in state["variants"] if v["folder"] == name]
    assert index["project"] == transfer["Projekt"] == data["project"]
    assert variant["name"] == data["case"] == detail["case"] == index["variant"]
    assert detail["model"] == data["model"]
    assert index["model_sha256"] == variant["model_sha256"] == transfer["Modell"]
    assert index["template_sha256"] == transfer["Vorlage"]
    assert index["input_sha256"] == variant["input_sha256"] == detail["input_sha256"]
    summary = variant["areas"]["envelope"]
    assert summary == detail["summary"] and summary["projections_equal"]
    assert not summary["manual"] and summary["inputs_equal"], summary
    assert summary["matched"] == summary["positions"] == len(index["rows"]) > 0
    assert not summary["unassigned"] and not summary["missing"]
    by_key = defaultdict(list)
    for row in data["rows"]:
        by_key[row["key"]].append(row)
    header, *table = records(sub / "Huellenvergleich.csv")
    assert len(header) == 14
    total = 0
    for pos, entry, line in zip(index["rows"], detail["rows"], table, strict=True):
        sheet, r = pos["sheet"], pos["row"]
        assert entry["equal"] and entry["sheet"] == sheet and entry["row"] == r
        assert line[:4] == [data["case"], sheet, str(r), entry["cells"]]
        assert line[-1] in ("Gleich", "Uguale")
        assert entry["keys"] == pos["keys"]
        parts = [row for key in pos["keys"] for row in by_key.pop(key)]
        assert set(entry["parts"]) == {p["id"] for p in parts}
        assert set(entry["floors"]) == {p["floor"] for p in parts}
        def value(c):
            return fields[f"{sheet}!{c}{r}"]
        window = sheet == "Fenster-finestre"
        opening = window or sheet == "Türen-porte"
        assert value("B" if opening else "C") == pos["label"] == entry["input_label"] == entry["label"]
        if opening:
            part, = parts
            assert entry["dimensions_match"] and part["id"] == pos["label"]
            host, x, y = "GHI" if window else "EFG"
            assert value(host) == part["host"] == entry["host"] == entry["input_host"]
            assert value("C") == 1
            close(value(x), part["width_m"])
            close(value(y), part["height_m"])
            target = value(x) * value(y)
        else:
            assert all(p["host"] is None for p in parts)
            target = value("E")
            total += target
        close(target, sum(p["gross_m2"] for p in parts))
        close(target, entry["input_m2"])
        close(target, entry["model_m2"])
        close(float(line[10]), target)
        close(float(line[11]), target)
        close(float(line[12]), 0.)
    assert not by_key
    close(total, data["envelope_m2"])
    close(total, summary["input_m2"])


def check_cad(sub, page, dxf):
    code = page["code"]
    book = read(sub / "KIONOV.plan" / (code + ".json"))
    links = read(sub / (code + "-IDs.json"))
    items = {q["id"]: q for q in book["items"]}
    assert all(v["item"] in items for v in links)
    dimensions = {v["key"]: v for v in page["shapes"] if v["layer"] == "KH-CHAIN"}
    assert len(dimensions) == 2 * len(page["items"]) == sum(i["kind"] == "dim" for i in items.values())
    for link in links:
        if link["layer"] != "KH-CHAIN":
            continue
        shape = dimensions.pop(link["source"])
        dim = items[link["item"]]
        for end, pt in zip(("a","b"), shape["points"], strict=True):
            close(dim[end]["x"], pt["x"])
            close(dim[end]["y"], -pt["y"])
    assert not dimensions
    if dxf:
        import ezdxf
        doc = ezdxf.readfile(sub / (code + ".dxf"))
        assert not doc.audit().has_errors
        lines = [obj for obj in doc.modelspace() if obj.dxftype() == "POLYLINE"]
        for obj, q in zip(lines, page["shapes"], strict=True):
            assert q["layer"] == obj.dxf.layer and q["closed"] == obj.is_closed
            for vert, pt in zip(obj.vertices, q["points"], strict=True):
                close(vert.dxf.location.x, pt["x"])
                close(vert.dxf.location.y, pt["y"])
        labels = {obj.dxf.text for obj in doc.modelspace() if obj.dxftype() == "TEXT"}
        assert all(q["label"] in labels for q in page["shapes"] if q["closed"] and q["label"])


def check_envelope(variant, *, inputs=None, pdf=False, dxf=False):
    model = read(variant / "Modell.json")
    sub = variant / "Flaechenplaene"
    data = read(sub / "Huellflaechen.json")
    assert data["model"] == model["fingerprint"] and data["case"] == model["case"]
    assert data["project"] == model["project"] and data["equal"]
    cols, *table = records(sub / "Huellflaechen.csv")
    totals = model["totals"]
    close(data["envelope_m2"], totals["wall_m2"] + totals["horizontal_m2"])
    close(data["envelope_m2"], sum(q["area_m2"] for q in model["surfaces"]))
    vertical = {"wall", "door", "window"}
    expected = Counter()
    for pos, s, line in zip(data["rows"], model["surfaces"], table, strict=True):
        for k in ("zone", "id", "floor", "boundary", "source", "tilt_deg"):
            assert pos[k] == s[k]
        close(pos["area_m2"], s["area_m2"])
        close(pos["gross_m2"], pos["area_m2"] + pos["openings_m2"])
        assert line[cols.index("id")] == s["id"]
        close(float(line[cols.index("gross_m2")]), pos["gross_m2"])
        if pos["kind"] in vertical:
            close(pos["drawn_m2"], pos["gross_m2"])
            expected[pos["floor"], s["source"], round(pos["gross_m2"], 6)] += 1
        else:
            assert pos["drawn_m2"] is None
    for floor in data["floors"]:
        q = model["floors"][str(floor["floor"])]
        assert floor["equal"] and floor["projections_equal"]
        for key in ("wall_m2","opaque_m2","horizontal_m2"):
            close(floor[key], q[key])
        close(floor["openings_m2"], q["windows_m2"] + q["doors_m2"])
        close(floor["envelope_m2"], q["horizontal_m2"] + q["wall_m2"])
    if pdf:
        import fitz
        with fitz.open(variant / "KlimaHaus.pdf") as file:
            pdfs = [p.get_text() for p in file]
    pages = read(sub / "Wandansichten.json")
    actual = Counter()
    for page in pages:
        code = page["code"]
        assert code.startswith("KH-06-") and page["scale"] > 0
        check_cad(sub, page, dxf)
        if pdf:
            text, = [v for v in pdfs if code + " " in v]
            assert "Enge Öffnungen" not in text and "aperture strette" not in text
        for g in page["items"]:
            assert g["checked"]
            close(g["projected_m2"], g["gross_m2"])
            close(g["opaque_m2"] + g["openings_m2"], g["gross_m2"])
            if pdf:
                assert g["id"] in text
                for opening in g["openings"]:
                    assert text.count(opening) >= 2, (code, opening)
        for q in page["shapes"]:
            if q["closed"]:
                assert q["layer"] in {"KH-WALL","KH-DOOR","KH-WINDOW"}
                actual[q["floor"], q["key"], round(area(q["points"]),6)] += 1
    assert actual == expected, (actual - expected, expected - actual)
    if inputs:
        check_input(sub, data, inputs, variant.name)
    print("BP-ENVELOPE", variant.name, len(pages), len(data["rows"]), round(data["envelope_m2"], 4), "OK")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("plans", type=Path)
    p.add_argument("--inputs", type=Path)
    for opt in ("dxf","pdf"):
        p.add_argument("--" + opt, action="store_true")
    args = p.parse_args()
    variants = sorted(args.plans.glob("V[0-9]*"))
    assert variants
    for folder in variants:
        check_envelope(folder, inputs=args.inputs, dxf=args.dxf, pdf=args.pdf)
