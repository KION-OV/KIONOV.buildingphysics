"""Audit drawing measurements against the actual CAD endpoints, including in the Arch guest."""
import csv
import json
from collections import defaultdict
from pathlib import Path
import math
import sys


def load(path):
    return json.loads(path.read_bytes())


def close(a, b):
    return math.isclose(a, b, abs_tol=1e-7, rel_tol=0.0)


def length(pts):
    a, b = pts
    return math.hypot(a["x"] - b["x"], a["y"] - b["y"])


def check_measurements(variant, *, sample=False):
    model = load(variant / "Modell.json")
    sheets = {f"KH-02-{floor}": [s for s in model["shapes"] if str(s["floor"]) == floor]
              for floor in model["floors"]}
    sheets.update({v["code"]: v["shapes"] for v in model["views"]})
    grouped = defaultdict(list)
    with (variant / "Massketten.csv").open("r", encoding="utf-8", newline="") as f:
        for record in csv.DictReader(f, delimiter=";"):
            assert record["sheet"] in sheets
            grouped[record["sheet"]].append(record)
    checks = count = 0
    for sheet, shapes in sheets.items():
        ground = sheet.startswith("KH-02-")
        chains = [s for s in shapes if s["layer"] == "KH-CHAIN"]
        native = load(variant / "KIONOV.plan" / (sheet + ".json"))
        links = load(variant / (sheet + "-IDs.json"))
        by_key = {l["source"]: l["item"] for l in links if l["layer"] == "KH-CHAIN"}
        dims = {i["id"]: i for i in native["items"] if i["kind"] == "dim"}
        assert len(chains) == len(by_key) == len(grouped[sheet]), sheet
        assert len(dims) == sum(s["layer"] in ("KH-CHAIN", "KH-SIZE", "KH-DIM") for s in shapes)
        primary = [s for s in shapes if s["layer"] in ("KH-WINDOW", "KH-DOOR")]
        ends = defaultdict(list)
        measured = []
        for sh, row in zip(chains, grouped[sheet], strict=True):
            keys = sh["key"].split("/chain/")[-1].split("/")
            assert keys == [row[k] for k in ("side", "position", "reference")]
            side, index, item = keys
            if side in ("width", "height", "heights"):
                assert not row["floor"]
            else:
                assert int(row["floor"]) == sh["floor"]
            d = dims[by_key[sh["key"]]]
            assert row["printed"] == str(bool(sh["label"])).lower()
            for pt, key in zip(sh["points"], ("a", "b"), strict=True):
                assert close(d[key]["x"], pt["x"]) and close(d[key]["y"], -pt["y"])
                for axis in ("x", "y"):
                    assert close(float(row[key + axis + "_m"]), pt[axis])
            w = length(sh["points"])
            assert close(float(row["length_m"]), w) and w >= 0.001 - 1e-8
            if sh["label"]:
                assert abs(float(sh["label"]) - w) <= 0.00050001
            a, b = sh["points"]
            axis = "x" if close(a["y"], b["y"]) else "y"
            assert b[axis] > a[axis]
            seq = ends[sh["floor"], side, axis]
            assert int(index) == len(seq) + 1
            if seq:
                assert close(seq[-1][1], a[axis])
            seq.append((a[axis], b[axis], w))
            if item.startswith(("F-", "T-")):
                obj, = [v for v in primary if v["label"] == item and v["floor"] == sh["floor"]]
                values = [p[axis] for p in obj["points"]]
                assert close(min(values), a[axis]) and close(max(values), b[axis]), (sheet, item)
                measured.append(item)
                checks += 1
            count += 1
        for (_, _, axis), segments in ends.items():
            total = sum(v[2] for v in segments)
            assert close(total, segments[-1][1] - segments[0][0])
            if ground:
                spans = [length(s["points"]) for s in shapes if s["layer"] == "KH-SIZE"
                         and not close(s["points"][0][axis], s["points"][1][axis])]
                assert len(spans) == 1 and close(total, spans[0])
        if not ground:
            base = [p for s in shapes if s["layer"] not in ("KH-CHAIN", "KH-MARK") for p in s["points"]]
            for side, axis in (("width", "x"), ("height", "y"), ("heights", "y")):
                segments = [v for (_, key, ax), v in ends.items() if key == side and ax == axis]
                if not segments and side == "heights":
                    continue
                dimension, = segments
                assert close(dimension[0][0], min(q[axis] for q in base))
                assert close(dimension[-1][1], max(q[axis] for q in base))
            if sample and sheet.startswith("KH-05-"):
                assert sorted(measured) == sorted(s["label"] for s in primary)
        if sample and ground:
            assert len(ends) >= 3 and sorted(measured) == sorted(s["label"] for s in primary)
            if sheet == "KH-02-0" and not model.get("exterior"):
                sizes = [round(row[2], 3) for row in ends[0, "bottom", "x"]]
                assert sizes == [8.0, 0.65, 1.1, 2.25], sizes
                assert len(measured) == 8
    if sample:
        assert count > 0 and checks > 0
    print("BP-DIMENSIONS", variant.name, count, checks, "OK", flush=True)


if __name__ == "__main__":
    root = Path(sys.argv[1])
    variants = sorted(root.glob("V[0-9]*"))
    assert variants
    for folder in variants:
        check_measurements(folder, sample="--sample" in sys.argv[2:])
