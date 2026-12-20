"""Verify the synthetic planning-aid export against the geometry and optional Agency ZIP.

Reads only a local, SHA-checked kit. Never extracts or runs Excel or AutoCAD.
Run with --dxf for an independent ezdxf reader and --kit for the menu checks.
"""
from argparse import ArgumentParser
from collections import Counter, defaultdict
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import csv
import json
import math
import re


def read(f):
    return json.loads(f.read_bytes())


def table(f, delim=";"):
    with f.open(encoding="utf-8-sig", newline="") as fp:
        return list(csv.reader(fp, delimiter=delim))


def number(s):
    assert re.fullmatch(r"[0-9]+(?:,[0-9]+)?", s), s
    return float(s.replace(",", "."))


def equal(a, b):
    assert math.isclose(a, b, rel_tol=1.1e-8, abs_tol=1.1e-6), (a, b)


def menu(kit, pin):
    raw = kit.read_bytes()
    assert sha256(raw).hexdigest() == pin
    with ZipFile(BytesIO(raw)) as z:
        [name] = [s for s in z.namelist() if s.lower().endswith(".xlsm")]
        file = BytesIO(z.read(name))
    with ZipFile(file) as z:
        strings = ["".join(el.itertext()) for el in ET.fromstring(z.read("xl/sharedStrings.xml"))]
        def sheet(i):
            return ET.fromstring(z.read(f"xl/worksheets/sheet{i}.xml"))
        data = {}
        for c in sheet(9).findall(".//{*}c"):
            v = c.findtext("{*}v")
            if c.get("t") == "s" and v:
                data[c.get("r")] = strings[int(v)]
        def choices(i, col, start, end, target):
            formula = "!$%s$%d:$%s$%d %s" % (col, start, col, end, target)
            assert any(" ".join(el.itertext()).endswith(formula)
                       for el in sheet(i).findall(".//{*}dataValidation")), formula
            return {data[f"{col}{r}"] for r in range(start, end+1) if f"{col}{r}" in data}
        result = dict(levels=choices(2, "C", 2, 19, "A2:A18"),
                      horizontal=choices(3, "E", 2, 17, "A2:A300"),
                      deck=choices(3, "F", 2, 34, "B2:B300"),
                      vertical=choices(4, "A", 2, 17, "B2:B300"),
                      wall=choices(4, "B", 2, 21, "C2:C300"))
        assert choices(4, "C", 2, 19, "A2:A300") == result["levels"]
        # Shared formula children often have no expression text of their own.
        def formulas(i):
            return {c.get("r") for c in sheet(i).findall(".//{*}c") if c.find("{*}f") is not None}
        assert formulas(2) >= {"B19", "F19", *(f"F{i}" for i in range(2, 7))}
        assert formulas(3) == {f"E{i}" for i in range(2, 301)}
        values = {}
        for c in sheet(10).findall(".//{*}c"):
            v = c.findtext("{*}v")
            if v:
                values[c.get("r")] = strings[int(v)] if c.get("t") == "s" else v
        radon = defaultdict(list)
        for i in range(2, 118):
            radon[values[f"M{i}"]].append(int(values[f"N{i}"]))
        assert sum(map(len, radon.values())) == 116
        assert {k for k, v in radon.items() if len(v) > 1} == ({"SELVA"} if "D12" in formulas(8) else set())
        assert not formulas(8) & {"D3", *(f"D{i}" for i in range(5, 10))}
        result.update(radon=radon, option=[data["I5"], data["I6"]], answers=formulas(8))
        german = "D13" in result["answers"]
        roles = choices(5, "I", 2, 4, "C2:C307" if german else "C2:C361")
        assert roles == {data["I2"], data["I3"]}
        result.update(light={"kitchen": data["I2"], "living": data["I3"]})
        assert formulas(5) == ({f"{k}{i}" for k in "LN" for i in range(2, 362)}
                               | {f"M{i}" for i in range(2, 362, 6)})
        merged = {el.get("ref") for el in sheet(5).findall(".//{*}mergeCell")}
        assert merged == {f"{k}{i}:{k}{i+5}" for k in "ABCM" for i in range(2, 362, 6)}
        for letter, length in [("A", 100), ("B", 500), ("C", 100), ("D", 20)]:
            expected = list(range(1, length+1))
            if letter == "B" and not german:
                expected[249] = 200
            assert [int(values[f"{letter}{i+1}"]) for i in range(1, length+1)] == expected
        def sources(i):
            values = {}
            for c in sheet(i).findall(".//{*}c"):
                v = c.findtext("{*}v")
                if v:
                    values[c.get("r")] = strings[int(v)] if c.get("t") == "s" else v
            return values
        devices = sources(6)
        assert Counter(devices[f"I{i}"] for i in range(2, 245)) == dict(aktuell=135, delete=59, verfallen=49)
        title_gap = [i for i in range(2, 245) if devices[f"C{i}"] != values[f"J{i}"]]
        rate_gap = [i for i in range(2, 245) if float(devices[f"H{i}"]) != float(values[f"K{i}"])]
        assert title_gap == ([] if german else [58, 59, 78, 95, 232])
        assert rate_gap == ([101, 169] if german else [])
        assert formulas(7) == {f"{k}{i}" for k in "DFIJK" for i in range(2, 90)}
        result.update(devices=devices, lookup=values)
    return result


def pasted(folder, name, width, cap, length, ready):
    dest = folder / (name+"-A2.tsv")
    assert dest.is_file() == ready, (dest, ready)
    if not ready:
        return []
    rows = table(dest, "\t")
    assert len(rows) == cap and all(len(r) == width for r in rows), dest
    assert all(r == [""] * width for r in rows[length:])
    assert all(not v.lstrip().startswith(("=", "+", "-", "@")) for r in rows for v in r)
    return rows[:length]


def inputs(folder, a, choices, complete):
    l, v, h = a["levels"], a["vertical"], a["horizontal"]
    levels = {q["floor"]: q for q in l}
    assert len(levels) == len(l)
    def assigned(e):
        return e["layer"] and e["category"] and e["checked"]
    available = [
        1 <= len(l) <= 17 and all(f["checked"] and f["name"] for f in l),
        1 <= len(v) <= 299 and all(assigned(e) and levels[e["floor"]]["name"] for e in v),
        1 <= len(h) <= 299 and all(assigned(e) and e["projected_m2"] is not None for e in h),
    ]
    if complete:
        assert all(available), (folder, available, a["warnings"][:5])
    fixed = len(l) > 5
    title = "BGF-Festwerte" if fixed else "BGF"
    assert not (folder / ("BGF-A2.tsv" if fixed else "BGF-Festwerte-A2.tsv")).exists()
    bgf = pasted(folder, title, 6 if fixed else 5, 17, len(l), available[0])
    wall = pasted(folder, "Vertikal", 4, 299, len(v), available[1])
    deck = pasted(folder, "Horizontal", 4, 299, len(h), available[2])
    for i, row in enumerate(bgf):
        f = l[i]
        assert row[0] == f["name"] and f["row"] == i+2 and row[2] == row[4] == ""
        if choices:
            assert row[0] in choices["levels"], row[0]
        equal(number(row[1]), f["gross_m2"])
        equal(number(row[1]) * number(row[3]), f["volume_m3"])
        if fixed:
            equal(number(row[5]), f["volume_m3"])
    keys = a["layers"]
    layers = table(folder / "Layer.csv")
    assert len(keys) == len({k["dxf"] for k in keys}) == len(layers)-1 == 30
    for i, k in enumerate(keys, 1):
        assert k["number"] == i
        assert layers[i][:3] == [f"{i:02}", k["dxf"], k["menu"]]
        if choices:
            assert k["menu"] in choices["vertical" if i <= 15 else "horizontal"], k
    for i, row in enumerate(wall):
        e = v[i]
        assert e["row"] == i+2 and e["layer"] <= 15
        assert row[:3] == [levels[e["floor"]]["name"], keys[e["layer"]-1]["menu"], e["category"]]
        if choices:
            assert row[0] in choices["levels"] and row[2] in choices["wall"], row
        equal(number(row[3]), e["gross_m2"])
    for i, row in enumerate(deck):
        e = h[i]
        assert e["row"] == i+2 and e["layer"] > 15
        assert row[:2] == [keys[e["layer"]-1]["menu"], e["category"]]
        if choices:
            assert row[1] in choices["deck"], row
        area, angle = map(number, row[2:])
        equal(area, e["projected_m2"])
        equal(angle, e["slope_deg"])
        equal(area / math.cos(math.radians(angle)), e["gross_m2"])
    for e in v+h:
        if e["layer"]:
            slot = keys[e["layer"]-1]
            assert (slot["code"], slot["material"]) == (e["code"], e["material"])
    rows = table(folder / "Zuordnung.csv")
    for e, row in zip(v+h, rows[1:], strict=True):
        assert e["id"] == row[0]
        assert row[7] == (str(e["row"]) if available[1 if e["vertical"] else 2] else "")
        equal(number(row[11]), e["gross_m2"])
        equal(number(row[12]), e["openings_m2"])
        equal(number(row[13]), e["gross_m2"]-e["openings_m2"])
        if r := e.get("stair_check"):
            assert not e["drawn"] and row[14] in ("Nein", "No")
            equal(number(row[15]), r["reference_m2"])
            assert row[16] == r["cut"]
            equal(number(row[17]), r["cut_m2"])
        else:
            assert row[15:] == ["", "", ""]
    for q, row in zip(a["apertures"], table(folder / "Oeffnungen.csv")[1:], strict=True):
        assert row[:2] == [q["id"], q["wall"]]
        equal(number(row[3]), q["area_m2"])
    return sum(available)


def radon_guide(d, aid, choices, guide):
    q = aid.get("radon")
    city = d / "Radon-D3.tsv"
    details = d / "Radon-D5.tsv"
    if q is None:
        assert not city.exists() and not details.exists()
        return
    it = aid["language"] == "It"
    assert re.fullmatch(r"021[0-9]{3}", q["code"]) and q["code"] in guide
    assert q["official_row"] == (12 if it else 13)
    for k in ("zone", "district"):
        assert q[k] in guide
    code = int(q["code"][3:])
    duplicate = code in (88, 89)
    conflict = code in (20, 76, 80)
    assert (q["de"] != q["it"]) == conflict
    assert bool(q["notice"]) == (conflict or duplicate)
    if conflict:
        assert (q["de"], q["it"]) == (200, 500)
    if choices:
        assert choices["answers"] >= {"D4", "D"+str(q["official_row"])}
        expected = [q["it"] if it else q["de"]]
        assert choices["radon"][q["key"]] == (expected*2 if it and duplicate else expected)
    if (it and duplicate) or (not it and conflict) or q["choice"] is None or q["contact"] is None:
        assert q["blocked"]
    if q["contact"] is not None:
        def measures(high):
            if q["contact"]:
                return "extraction" if high else "slab"
            return "basement" if high else "basic"
        assert q["worksheet"] == measures((q["it"] if it else q["de"]) > 200)
        assert q["provincial"] == measures(q["it"] > 200)
    if q["blocked"]:
        assert not city.exists() and not details.exists()
        assert q["blocked"] in guide
        return
    assert code == q["choice"] and q["worksheet"] == q["provincial"]
    assert city.read_bytes().decode("utf-8") == q["key"] + "\r\n"
    option = ["Si", "No"] if it else ["Ja", "Nein"]
    if choices:
        assert choices["option"] == option
    values = details.read_bytes().decode("utf-8").split("\r\n")
    expected = [option[not k] if k is not None else "" for k in [q["contact"], *q["ventilation"]]]
    assert len(values) == 6 and values == [*expected, ""]
    if q["it"] > 200:
        assert not any(values[1:])


def light_guide(d, aid, choices, guide):
    q = aid.get("daylight")
    listing = d / "Tageslicht.csv"
    geom = d / "Tageslicht-D2.tsv"
    decl = d / "Tageslicht-J2.tsv"
    rooms = q["rooms"] if q else []
    assert listing.is_file() == bool(rooms)
    ready = bool(rooms) and not q["warnings"]
    assert geom.is_file() == decl.is_file() == ready
    if not rooms:
        return
    assert "Tageslicht.csv" in guide
    assert all(any(v in s for s in aid["warnings"]) for v in q["warnings"])
    header, *rows = table(listing)
    assert len(header) == 19 and all(len(r) == 19 for r in rows)
    assert len(rows) == sum(max(len(room["panes"]), 1) for room in rooms)
    if not ready:
        return
    assert 1 <= len(rooms) <= 60 and q["use_code"] in (2, 3, 4)
    assert len(set(r["unit"] for r in rooms)) == len(rooms) == q["apartments"]
    assert q["manual_from_row"] == (308 if aid["language"] == "De" and len(rooms) > 51 else None)
    a = geom.read_bytes().decode("utf-8").split("\r\n")
    b = decl.read_bytes().decode("utf-8").split("\r\n")
    assert len(a) == len(b) == 361 and a[-1] == b[-1] == ""
    used, assigned = set(), {}
    src = iter(rows)
    for i, room in enumerate(rooms):
        assert room["row"] == 2 + i * 6 and 1 <= room["unit"] <= 100
        assert room["role"] in ("kitchen", "living")
        if choices:
            assert room["key"] == choices["light"][room["role"]]
        assert room["key"] in guide
        panes = room["panes"]
        assert 1 <= len(panes) <= 6
        need = room["area_m2"] / (5 if room["role"] == "living" else 7)
        equal(need, room["required_m2"])
        total = 0.0
        for offset, pane in enumerate(panes):
            index = i * 6 + offset
            assert index + 2 == pane["row"]
            used.add(index)
            no, w, h, leaves, cm = a[index].split("\t")
            assert assigned.setdefault(no, pane["aperture"]) == pane["aperture"]
            assert 1 <= int(no) <= 500 and int(no) == pane["number"]
            assert 1 <= int(leaves) == pane["leaves"]
            if aid["language"] == "It":
                assert int(no) != 250
                assert int(leaves) <= (20 if index < 6 else 10)
            equal(number(w), pane["width_m"])
            equal(number(h), pane["height_m"])
            if cm:
                assert 1 <= int(cm) <= 100 and int(cm) == pane["frame_cm"]
            else:
                assert pane["frame_cm"] is None
            if b[index]:
                area = number(b[index])
                assert pane["source"].strip()
                equal(area, pane["declared_m2"])
            else:
                assert cm and pane["declared_m2"] is None
                area = (number(w) - (int(leaves)+1)*int(cm)/100) * (number(h)-2*int(cm)/100)
            assert 0 < area <= number(w)*number(h)+1e-8
            equal(area, pane["applied_m2"])
            row = next(src)
            assert int(row[0]) == room["unit"] and int(row[3]) == room["row"]
            assert int(row[6]) == pane["row"] and row[7] == no and row[8] == pane["aperture"]
            assert row[9:14] == [w, h, leaves, cm, b[index]]
            equal(number(row[4]), room["area_m2"])
            assert row[5] == room["key"]
            equal(number(row[15]), need)
            equal(number(row[16]), area)
            equal(number(row[17]), room["glass_m2"])
            equal(float(row[18].replace(",", ".")), room["glass_m2"] - need)
            total += area
        equal(total, room["glass_m2"])
    assert all(a[n] == "\t"*4 and not b[n] for n in range(360) if n not in used)


def ventilation_guide(d, aid, choices, guide):
    q = aid.get("ventilation")
    listing = d / "Lueftung.csv"
    paths = [d / f"Lueftung-{k}2.tsv" for k in "AEG"]
    units = q["units"] if q else []
    assert listing.is_file() == bool(units)
    devices = [p for u in units for p in u["devices"]]
    ready = bool(units) and q["supplied"] and not q["warnings"] and all(
        u["devices"] and all(p["key"] and not p["warnings"] for p in u["devices"]) for u in units)
    assert all(f.is_file() == ready for f in paths)
    if not units:
        return
    assert "Lueftung.csv" in guide
    assert all(any(v in s for s in aid["warnings"]) for v in q["warnings"])
    header, *rows = table(listing)
    assert len(header) == 23 and all(len(r) == 23 for r in rows)
    assert len(rows) == sum(max(len(u["devices"]), 1) for u in units)
    if not ready:
        return
    data = [path.read_bytes().decode("utf-8").split("\r\n") for path in paths]
    assert all(len(lines) == 89 and lines[-1] == "" for lines in data)
    assert 1 <= len(devices) <= 88 and len({p["number"] for p in devices}) == len(devices)
    assert not q["missing_rooms"]
    assert len({u["id"] for u in units}) == len(units)
    zones = [v for u in units for v in u["zones"]]
    assert len(zones) == len(set(zones))
    n = 0
    for u in units:
        assert n + 2 == u["row"]
        equal(0.4 * u["volume_m3"], u["required_m3h"])
        equal(u["area_m2"] * u["height_m"], u["volume_m3"])
        total, design = 0.0, 0.0
        for offset, p in enumerate(u["devices"]):
            assert p["row"] == n + 2
            id_, a, h = data[0][n].split("\t")
            assert 1 <= int(id_) <= 100 and int(id_) == u["id"]
            if offset:
                assert a == h == ""
            else:
                equal(number(a), u["area_m2"])
                equal(number(h), u["height_m"])
                equal(number(a)*number(h), u["volume_m3"])
            name, qty = data[1][n], int(data[2][n])
            assert name == p["key"] and not name.lstrip().startswith(("=", "+", "-", "@"))
            assert 1 <= qty <= 100 and qty == p["quantity"]
            assert p["factor"] == (0.5 if p["kind"] == "alternating" else 1)
            assert all(p[k] > 0 for k in ("effective", "maximum", "reference", "allocation_m3h"))
            equal(p["allocation_m3h"], p["design_m3h"])
            equal(p["listed"], p["table"])
            equal(p["reference"] * p["factor"], p["listed"])
            equal(p["listed"] * qty, p["effective"])
            equal(100*p["reference"]/p["maximum"], p["ratio"])
            assert re.fullmatch(r"[a-f0-9]{64}", p["file"]) and p["point"]
            if choices:
                j = p["lookup_row"]
                t, s = choices["devices"], choices["lookup"]
                assert t[f"I{j}"] == "aktuell"
                assert t[f"C{j}"] == s[f"J{j}"] == name
                equal(float(t[f"H{j}"]), p["table"])
                equal(float(t[f"G{j}"]), p["maximum"])
                equal(float(s[f"K{j}"]), p["listed"])
            row = rows[n]
            assert int(row[0]) == n + 2 and row[1] == id_ and row[4:6] == [a, h]
            assert int(row[9]) == p["number"] and int(row[11]) == qty
            equal(number(row[16]), p["effective"])
            assert row[21] == p["file"]
            total += p["effective"]
            design += p["allocation_m3h"]
            n += 1
        equal(total, u["reference_m3h"])
        equal(design, u["design_m3h"])
    assert all(x == "\t\t" for x in data[0][n:88])
    assert not any(data[1][n:] + data[2][n:])


def model(base, aid):
    m = read(base / "Modell.json")
    plans = base / "Flaechenplaene"
    floors = read(plans / "Flaechen.json")
    volumes = read(plans / "Volumen.json")
    faces = read(plans / "Huellflaechen.json")
    assert m["fingerprint"] == aid["model"] == floors["model"] == faces["model"]
    assert m["north_deg"] == aid["north_deg"] and m["case"] == aid["variant"]
    for f, r, v in zip(aid["levels"], floors["floors"], volumes["floors"], strict=True):
        assert f["floor"] == r["floor"] == v["floor"]
        equal(f["gross_m2"], r["model_m2"])
        equal(f["volume_m3"], r["model_m3"])
        equal(f["net_m2"], r["net_m2"])
        equal(f["deductions_m2"], sum(q["m2"] for q in r["deductions"]))
        assert f["checked"] == (r["equal"] and v["volume_equal"] and r["model_m3"] > 0)
    # A host may be split into several wall sections. Do not silently group
    # their openings just because the wall identifiers happen to coincide.
    walls = iter(aid["vertical"])
    decks = iter(aid["horizontal"])
    openings = iter(aid["apertures"])
    wall = None
    for r in faces["rows"]:
        if r["kind"] in ("door", "window"):
            e = next(openings)
            assert e["wall"] == wall and r["id"] == e["id"] and e["door"] == (r["kind"] == "door")
            equal(r["area_m2"], e["area_m2"])
        else:
            if r["kind"] == "wall":
                e = next(walls)
                wall = e["id"]
            else:
                e = next(decks)
            assert r["key"] == e["key"] and r["id"] == e["surface"]
            assert r["azimuth"] == e["azimuth"]
            equal(r["gross_m2"], e["gross_m2"])
            equal(r["openings_m2"], e["openings_m2"])
            equal(e["slope_deg"], min(r["tilt_deg"], 180-r["tilt_deg"]))
        assert r["floor"] == e["floor"] and r["source"] == e["source"]
    assert not list(walls) and not list(decks) and not list(openings)
    equal(faces["envelope_m2"], aid["envelope_m2"])


def native(folder, page):
    code = page["code"]
    ids = read(folder / f"{code}-IDs.json")
    doc = read(folder / "KIONOV.plan" / f"{code}.json")
    items = {e["id"]: e for e in doc["items"]}
    assert len(items) == len(doc["items"]) and 3 <= len(items) <= 20000
    segments = defaultdict(list)
    for link in ids:
        item = items[link["item"]]
        segments[link["source"]].append((link, item))
    for r in page["paths"]:
        points = segments[r["key"]]
        assert len(points) >= 3, (code, r)
        for link, item in points:
            assert item["kind"] == "line"
            assert link["layer"] == r["layer"] and link["label"] == r["source"]
    return segments


def length(p, q):
    return math.hypot(p[0]-q[0], p[1]-q[1])


def drawing(path, layers):
    import ezdxf
    doc = ezdxf.readfile(path)
    assert doc.dxfversion == "AC1021" and doc.units == 6
    issue = doc.audit()
    assert not issue.errors, issue.errors
    names = {x.dxf.name for x in doc.layers}
    assert layers <= names, (path, layers-names)
    lines = []
    captions = []
    for e in doc.modelspace():
        layer = e.dxf.layer
        assert layer in names
        if e.dxftype() == "TEXT":
            assert e.dxf.text and e.dxf.height > 0
            captions.append((layer, e.dxf.text))
        else:
            assert e.dxftype() == "LWPOLYLINE" and e.closed
            pts = list(e.get_points("xy"))
            assert len(pts) >= 3 and all(math.isfinite(x) for pt in pts for x in pt)
            lines.append((layer, pts))
    return lines, captions


def segments_match(pts, native_edges):
    def xy(p):
        return p["x"], -p["y"]
    edges = [(xy(e["a"]), xy(e["b"])) for _, e in native_edges]
    for a, b in zip(pts, pts[1:] + pts[:1]):
        if length(a, b) < 0.001-1e-8:
            continue
        assert any(min(length(a, p)+length(b, q), length(a, q)+length(b, p)) < 1e-5
                   for p, q in edges), (a, b)


def polygons(folder, a, with_dxf, complete, axis_stair):
    full = complete or axis_stair
    checks = {q["id"]: q["stair_check"] for q in a["horizontal"] if q.get("stair_check")}
    if axis_stair:
        assert a["project"] == "DEMO-HUELLE-6" and a["example"] and list(checks) == ["H008"]
        ref = checks["H008"]
        assert ref["room"] == 8 and ref["cut"] == "ST-1"
        equal(ref["reference_m2"], 34.5848)
        equal(ref["cut_m2"], 3.4944)
    if complete:
        assert not checks
    stairs = {}
    it = a["language"] == "It"
    bgf, ngf, win, door, tag = (("SLR", "SNR", "FINESTRA", "PORTA", "TESTO_FINESTRA") if it else
                               ("Beh_Bruttogeschossfl", "Beh_Nettogeschossfl", "Fenster", "Tür", "Text_Fenster"))
    layers = {q["dxf"] for q in a["layers"]} | {bgf, ngf, win, door, tag}
    overall, texts = [], []
    total = 0
    if with_dxf and a["pages"]:
        overall, texts = drawing(folder / "Zeichenhilfe.dxf", layers)
    areas = defaultdict(float)
    expected_openings, drawn_openings = Counter(), Counter()
    for opening in a["apertures"]:
        if opening["drawn"]:
            expected_openings[(door if opening["door"] else win, opening["id"], opening["wall"])] += 1
    captions = []
    for page in a["pages"]:
        host = None
        paths = page["paths"]
        code = page["code"]
        assert code.startswith("KH-31-") and paths and (folder / f"{code}.dxf").is_file()
        edges = native(folder, page)
        shift = None
        if with_dxf:
            curves, titles = drawing(folder / f"{code}.dxf", layers)
            captions.extend(titles)
            assert len(curves) == len(paths)
            assert any(q.startswith(code+" / ") for k, q in titles)
        for i, trace in enumerate(paths):
            assert trace["key"] == f"{code}/{i+1}"
            layer = trace["layer"]
            sign = trace["sign"]
            assert sign in (1, -1) and trace["area_m2"] > 0
            if trace["source"] in checks:
                assert sign == 1 and layer == "KH-CHECK" and not page["vertical"]
            if layer == "KH-CUT-NET":
                assert sign == -1 and trace["source"] not in stairs
                stairs[trace["source"]] = page["floor"], trace["area_m2"]
            if page["vertical"] and sign == 1:
                host = trace["source"]
            if layer in (win, door):
                assert host and sign == -1
                drawn_openings[(layer, trace["source"], host)] += 1
            if layer in (bgf, ngf, "KH-CUT-NET", "KH-CUT-GROSS"):
                key = "gross" if layer in (bgf, "KH-CUT-GROSS") else "net"
                areas[(page["floor"], key)] += trace["area_m2"] * sign
            else:
                areas[trace["source"]] += trace["area_m2"] * sign
            if with_dxf:
                name, points = curves[i]
                all_name, all_points = overall[total]
                assert layer == name == all_name
                area = abs(sum(x*v-u*y for (x, y), (u, v) in zip(points, points[1:]+points[:1]))) / 2
                equal(area, trace["area_m2"])
                for (x, y), (u, v) in zip(points, all_points, strict=True):
                    equal(x, u)
                    if shift is None:
                        shift = v-y
                    equal(v-y, shift)
                segments_match(points, edges[trace["key"]])
            total += 1
    assert drawn_openings == expected_openings
    if with_dxf:
        assert total == len(overall) and Counter(texts) == Counter(captions)
        assert Counter(s for k, s in texts if k == tag) == Counter(
            v["id"].removeprefix("F-") for v in a["apertures"] if v["drawn"] and not v["door"])
    for f in a["levels"]:
        for name in ("net", "gross"):
            equal(areas[(f["floor"], name)], f["drawn_"+name+"_m2"])
            if full:
                equal(f["drawn_"+name+"_m2"], f[name+"_m2"])
    for e in a["vertical"] + a["horizontal"]:
        if stamp := checks.get(e["id"]):
            assert not (e["drawn"] or e["vertical"] or e["downward"])
            assert e["checked"] and e["slope_deg"] == 0
            floor, cut = stairs[stamp["cut"]]
            assert floor == e["floor"]
            equal(cut, stamp["cut_m2"])
            equal(areas[e["id"]], stamp["reference_m2"])
            equal(e["projected_m2"], stamp["reference_m2"]-cut)
        elif full:
            assert e["drawn"], (e["id"], e["surface"])
        if e["drawn"]:
            equal(areas[e["id"]], e["gross_m2"] if e["vertical"] else e["projected_m2"])
    for q in a["apertures"]:
        if full:
            assert q["drawn"]
        if q["drawn"]:
            equal(-areas[q["id"]], q["area_m2"])
    return total


def check(root, kit=None, with_dxf=False, compare=None, complete=False, sources=None, axis_stair=False, nature=False):
    if sources is None:
        sources = Path(__file__).resolve().parents[1] / "KlimaHaus-Quellen.json"
    sources = {c["id"]: c for c in read(sources)}
    folders = sorted(q for q in root.glob("V[0-9][0-9]") if q.is_dir())
    assert folders, root
    for f in folders:
        bundled = (f / "Zeichenhilfe").is_dir()
        d = f / "Zeichenhilfe" if bundled else f
        a = read(d / "Zeichenhilfe.json")
        assert a["schema"] == "kionov.klimahaus.planning-aid/1"
        assert a["language"] in ("De", "It")
        source = "1223" if a["language"] == "De" else "1225"
        assert a["source_id"] == source
        pin = sources[source]["files"][0]["sha256"]
        assert pin == a["source_sha256"]
        guide = (d / "Hinweise.md").read_text(encoding="utf-8")
        assert pin in guide and sources[source]["link"] in guide
        assert not any(q.suffix in (".zip", ".dwg", ".xlsm") for q in d.rglob("*"))
        choices = menu(kit, pin) if kit else None
        written = inputs(d, a, choices, complete or axis_stair)
        radon_guide(d, a, choices, guide)
        light_guide(d, a, choices, guide)
        ventilation_guide(d, a, choices, guide)
        if nature:
            assert choices and (d / "Lueftung-E2.tsv").is_file() and (d / "Tageslicht-D2.tsv").is_file()
            room, = a["daylight"]["rooms"]
            unit, = a["ventilation"]["units"]
            assert room["unit"] == unit["id"] == 1
            assert room["index"] in unit["zones"]
            assert len(unit["devices"]) == 2
            equal(room["required_m2"], 3.22672)
            equal(room["glass_m2"], {"V01": 3.2539, "V02": 3.5239}[f.name])
            equal(unit["design_m3h"], 205.)
            equal(unit["reference_m3h"], 320.)
            print("BP-NATURE-GUIDE", a["language"], f.name, f'{room["glass_m2"]:.6f}',
                  int(unit["design_m3h"]), int(unit["reference_m3h"]), "OK")
        if bundled:
            model(f, a)
        if compare:
            same = compare / f.name
            if (same / "Zeichenhilfe").is_dir():
                same = same / "Zeichenhilfe"
            def files(p):
                return {q.relative_to(p): sha256(q.read_bytes()).digest()
                        for q in p.rglob("*") if q.is_file()}
            assert files(same) == files(d), (same, d)
        equal(a["envelope_m2"], sum(x["gross_m2"] for x in a["horizontal"] + a["vertical"]))
        count = polygons(d, a, with_dxf, complete, axis_stair)
        print("BP-PLANNING-AID", a["language"], f.name, len(a["pages"]), count,
              len(a["vertical"]), len(a["horizontal"]), len(a["apertures"]), written, "OK")


if __name__ == "__main__":
    p = ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    p.add_argument("--kit", type=Path)
    p.add_argument("--dxf", action="store_true")
    p.add_argument("--compare", type=Path)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--complete", action="store_true")
    mode.add_argument("--axis-stair", action="store_true",
                      help="Haus am Hof with wall axes, one verified stair and the continuous roof reference")
    p.add_argument("--sources", type=Path)
    p.add_argument("--nature", action="store_true", help="Verify the dedicated two-device Nature study")
    args = p.parse_args()
    check(args.folder, args.kit, args.dxf, args.compare, args.complete, args.sources, args.axis_stair, args.nature)
