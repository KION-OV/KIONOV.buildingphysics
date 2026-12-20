"""Verify new KlimaHaus work drawings against the regular drawing package.

Uses the unmodified JSON and DXF references, the SQLite files themselves,
and optionally an independent installation of KIONOV.plan. No Office access.
"""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import sqlite3
import subprocess
from tempfile import TemporaryDirectory


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def inside(root, name, suffix, pin):
    assert isinstance(name, str) and "\\" not in name
    p = root / name
    assert p.resolve() == p and p.is_relative_to(root) and p.is_file() and p.suffix == suffix
    assert sha(p) == pin, p.name
    return p


def check_db(project, data):
    # The active floor sits outside the nested house. Check every floor,
    # including tokens and object order, not just the number of items.
    db = sqlite3.connect(project.as_uri() + "?mode=ro&immutable=1", uri=True)
    try:
        db.execute("pragma trusted_schema=off")
        assert db.execute("pragma quick_check").fetchall() == [("ok",)]
        assert db.execute("pragma application_id").fetchone()[0] == 0x4B504C4E
        assert db.execute("pragma user_version").fetchone()[0] == 2
        header = json.loads(db.execute("select body from project where id=1").fetchone()[0])
        assert header["book"]["meta"] == data["cad_ng"]["meta"]
        src = data["cad_ng"].get("house")
        if src:
            assert src["active"] == header["book"]["house"]["active"]
            floors = [row["plan"]["items"] for row in src["levels"]]
            assert not floors[src["active"]]
            floors[src["active"]] = data["items"]
        else:
            floors = [data["items"]]
        assert header["levels"] == [[v["id"] for v in rows] for rows in floors]
        objects = {(i, v["id"]): v for i, rows in enumerate(floors) for v in rows}
        n = len(objects)
        assert db.execute("select number,parent,objects,written,removed from revisions").fetchall() == [
            (1, "", n, n, 0)]
        ids = {x["slot"]: (x["kind"], x["token"]) for x in data["identities"]}
        assert len(ids) == len(data["identities"])
        for token, floor, local, kind, body in db.execute("select token,storey,local_id,kind,body from objects"):
            assert ids.pop(f"item/{local}") == (kind, token)
            stored = json.loads(body)["item"]
            original = objects.pop((floor, local))
            assert all(stored[key] == raw for key, raw in original.items()), (project.name, floor, local)
        assert not objects
        assert ids == {x["slot"]: (x["kind"], x["token"]) for x in header["other"]}
    finally:
        db.close()


def previews(root, app, study):
    app = app.resolve(strict=True)
    study = study.resolve(strict=True)
    data = read(root / "Planverzeichnis.json")
    before = sha(study)
    count = 0
    with TemporaryDirectory(prefix="kh-copies-") as work:
        def preview(v, file, ok):
            result = Path(work) / ("read-" + str(count) + ".json")
            test = subprocess.run([app, study, "--kh-plan-preview", v, file, result],
                                  capture_output=True, timeout=120)
            if not ok:
                assert test.returncode and not result.exists(), (v, file.name)
                return
            assert not test.returncode and result.exists(), (file.name, test.stderr[-400:])
            report = read(result)
            assert report["variant"] == v and report["sha256"] == sha(file)
            assert not report["rooms"] and not report["changes"]
            assert not (report.get("parcel") or {}).get("points")
            result.unlink()
            return {k: item for k, item in report.items() if k != "sha256"}

        for row in data["sheets"]:
            if row["return_to_model"] == "independent":
                continue
            v = {"V01": "A", "V02": "B"}[row["variant"]]
            path = root / row["working_file"]
            report = preview(v, path, True)
            if path.suffix == ".kplan":
                assert preview(v, root / row["working_json"], True) == report
            preview("B" if v == "A" else "A", path, False)
            count += 1
        independent = next((row for row in data["sheets"] if row["return_to_model"] == "independent"), None)
        if independent:
            preview("A", root / independent["working_file"], False)
    assert sha(study) == before
    print("BP-WORK-PREVIEWS", count, "OK", flush=True)


def guard_checks(app, study):
    """Test copy isolation without changing anything in the source installation."""
    import os
    import shutil

    app, study = app.resolve(strict=True), study.resolve(strict=True)
    name = "KIONOV-PlanWriter" + (".exe" if os.name == "nt" else "")
    writer = app.with_name(name)
    side = writer.with_name(name + ".sha256")
    original = {p: sha(p) for p in (app, writer, side, study)}
    assert side.read_text("ascii").strip() == f"{original[writer]}  {name}"
    with TemporaryDirectory(prefix="kh-cad-check-") as work:
        folder = Path(work).resolve(strict=True)
        copied = Path(shutil.copy2(app, folder))
        target = folder / "Ausgabe"
        number = 0

        def reject(reason, *flags, output=target):
            nonlocal number
            number += 1
            env = os.environ.copy()
            local = folder / str(number)
            env["KIONOV_BP_HOME"] = str(local)
            run = subprocess.run([copied, study, *(flags or ["--kh-native-plans"]), output],
                                 capture_output=True, timeout=100, env=env)
            assert run.returncode and not target.exists(), (reason, run.returncode)
            error = (local / "Fehler.txt").read_text("utf-8")
            assert reason in error, error
            assert not list(folder.glob(".kh-*"))

        reject("KIONOV-PlanWriter")
        local_writer = Path(shutil.copy2(writer, folder))
        reject("KIONOV-PlanWriter")
        pin = folder / side.name
        pin.write_text(f"{'0' * 64}  {name}\n", "ascii")
        reject("KIONOV-PlanWriter")
        pin.write_text(f"{original[writer]}  Other\n", "ascii")
        reject("KIONOV-PlanWriter")
        shutil.copy2(side, pin)
        full = folder / "Geschützt"
        full.mkdir()
        (full / "Index").write_bytes(b"keep")
        for flag in ("--kh-native-plans", "--kh-work-plans"):
            reject("Neuer Ordner", flag, output=full)
            assert (full / "Index").read_bytes() == b"keep" and len(list(full.iterdir())) == 1
        reject("Planausgabe", "--kh-plans", target, "--kh-native-plans")
        assert sha(local_writer) == original[writer]
        assert sha(pin) == original[side]
    assert all(sha(f) == pin for f, pin in original.items())
    print("BP-WORK-GUARDS", number, "OK", flush=True)


def check_index(root, index, verify_pages):
    from html.parser import HTMLParser

    class Links(HTMLParser):
        def __init__(self):
            super().__init__()
            self.hrefs = Counter()
            self.logos = []

        def handle_starttag(self, tag, attrs):
            assert tag not in ("script", "iframe", "embed", "base", "object")
            assert not any(key.startswith("on") for key, _ in attrs)
            if tag == "a":
                self.hrefs[dict(attrs)["href"]] += 1
            if tag == "img":
                self.logos.append(dict(attrs)["src"])

    html = inside(root, "Planverzeichnis.html", ".html", index["html_sha256"])
    page = Links()
    page.feed(html.read_text(encoding="utf-8"))
    page.close()
    assert page.logos == ["Verzeichnis/Logo.png"]
    for name in ("Logo.png", "Inter-Regular.ttf", "Montserrat-SemiBold.ttf",
                 "Inter-Lizenz.txt", "Montserrat-Lizenz.txt"):
        asset = root / "Verzeichnis" / name
        assert asset.is_file() and asset.stat().st_size
        source = Path(__file__).resolve().parents[1] / "assets" / name
        if source.exists():
            assert sha(asset) == sha(source)
    expected = Counter(["Planverzeichnis.csv"])
    for variant in {s["variant"] for s in index["sheets"]}:
        expected.update(["#top", "#" + variant])
    files = index["pdf_sha256"]
    assert set(files) == {s["pdf"] for s in index["sheets"]}
    contents = {}
    for rel, pin in files.items():
        path = inside(root, rel, ".pdf", pin)
        if verify_pages:
            import fitz
            with fitz.open(path) as book:
                contents[rel] = [" ".join(p.get_text().split()) for p in book]
                if path.name == "Zeichenhilfe.pdf":
                    assert all(abs(p.rect.width - 420 * 72 / 25.4) < 0.1 and
                               abs(p.rect.height - 297 * 72 / 25.4) < 0.1 for p in book)
                    for sheet in book:
                        occupied = []
                        for block in sheet.get_text("dict")["blocks"]:
                            for line in block.get("lines", []):
                                for span in line["spans"]:
                                    box = fitz.Rect(span["bbox"])
                                    assert sheet.rect.contains(box) and span["size"] >= 8.49, span
                                    if 134 < box.y0 < 775:
                                        assert all((box & prev).get_area() < 0.25 for prev in occupied), (
                                            sheet.number, span["text"])
                                        occupied.append(box)
                        assert occupied and "100 %" in sheet.get_text()
    for row in index["sheets"]:
        expected.update([row["working_file"], row["dxf"]])
        code, pdf = row["code"], row["pdf"]
        assert pdf.startswith(f'Plaene/{row["variant"]}/') and row["pdf_pages"]
        assert sorted(set(row["pdf_pages"])) == row["pdf_pages"]
        for n in row["pdf_pages"]:
            assert type(n) is int and n >= 1
            expected[f"{pdf}#page={n}"] += 1
            if verify_pages:
                text = contents[pdf][n - 1]
                if code.startswith("KH-02-"):
                    import re
                    assert re.search(r"KH-02 (?:Grundriss · Geschoss|Pianta · piano) " +
                                     re.escape(code[6:]) + r"\b", text), (pdf, n, code)
                else:
                    assert code in text, (pdf, n, code)
    assert page.hrefs == expected, (page.hrefs - expected, expected - page.hrefs)
    print("BP-WORK-DIRECTORY", len(files), sum(len(x["pdf_pages"]) for x in index["sheets"]),
          "PDF" if verify_pages else "LINKS", "OK", flush=True)


def raft_sheets(root, variant, sheets):
    """Match the ground plan to the actual connections of the R + F2 example."""
    base = root / "Plaene" / variant
    codes = {entry["code"]: entry for entry in sheets if entry["variant"] == variant}
    ground, = read(base / "Erdreich" / "Erdreich.json")
    assert ground["code"] == "KH-21-0" and ground["floor"] == 0 and ground["subject"] == "slab"
    sheet = codes[ground["code"]]
    assert (sheet["paper"], sheet["scale"]) == ("A2", 50)
    assert sheet["dxf"] == f"Plaene/{variant}/Erdreich/KH-21-0.dxf"
    assert sheet["return_to_model"] == "independent"
    assert any("38,9000 m" in line and "F2" in line for line in ground["info"])
    assert ground["rows"][-1][-2:] == ["95,3296", "41,4400"]
    assert [row[2] for row in ground["rows"][:-1]] == ["BP01@1"] * 5
    joints = read(base / "Anschluesse" / "Anschluesse.json")
    assert joints["model"] == read(base / "Modell.json")["fingerprint"]
    assert joints["variant"] == ("A" if variant == "V01" else "B")
    details = {r["code"]: r for r in joints["details"]}
    positions = {r["id"]: r for r in joints["lines"]}
    assert len(positions) == len(joints["lines"]) == 122 and set(details) <= codes.keys()
    base_index, sill = (26, 44) if variant == "V01" else (27, 48)
    names = [f"KH-10-{n:03}" for n in range(base_index, base_index + 3)]
    edge = [row for row in positions.values() if row["line"]["kind"] == "ground"]
    assert {q["id"] for q in edge} == {f"J-{n:04}" for n in range(47, 59)}
    assert Counter(row["detail"] for row in edge) == dict(zip(names, (2, 7, 3), strict=True))
    for code, length in zip(names, (8., 18.9, 12.), strict=True):
        row = details[code]
        assert row["kind"] == "ground" and row["psi"] == 1
        assert abs(row["length"] - length) < 1e-8
        assert abs(length - sum(q["line"]["metres"] for q in edge if q["detail"] == code)) < 1e-8
    for pos, ref, kind in [("J-0113", f"KH-11-{sill:03}", "sill"),
                           ("J-0122", f"KH-12-{sill+3:03}", "threshold")]:
        assert positions[pos]["detail"] == ref and details[ref]["kind"] == kind
    assert abs(details[positions["J-0122"]["detail"]]["length"] - 1.10) < 1e-8


def height_sheets(root, variant, sheets, required):
    """Check that the working geometry carries both elevations and the peer."""
    path = root / "Plaene" / variant / "Anschluesse"
    project = read(path / "Anschluesse.json")
    detail = {q["code"]: q for q in project["details"] if q.get("span")}
    if not detail:
        assert not required
        return False
    rows = {r["id"]: r for r in project["lines"] if r["detail"] in detail}
    assert sorted(rows) == ["J-0012", "J-0020"] and len(detail) == 2
    for key, row in rows.items():
        code = row["detail"]
        model = detail[code]
        other = model["span"]["peer"]
        assert key != other and detail[rows[other]["detail"]]["span"]["peer"] == key
        assert model["span"]["with_partition"] == (key == "J-0020")
        assert ("C1" in {q["id"] for q in model["layers"]}) == (key == "J-0020")
        sheet, = (s for s in sheets if s["variant"] == variant and s["code"] == code)
        ids = read(path / (code + "-IDs.json"))
        captions = [s["label"] for s in model["shapes"] if s["layer"] == "KH-SPAN"]
        assert len(captions) == 2 and captions[0].startswith(key) and captions[1].endswith(other)
        drawing = read(root / sheet["working_json"])
        lines = {q["id"] for q in drawing["items"] if q["kind"] == "line"}
        for label in captions:
            strokes = [r["item"] for r in ids if r.get("role") == "KH-SPAN"
                       and r.get("text") == label and r["source"] == key]
            assert len(strokes) > 40 and len(set(strokes)) == len(strokes)
            assert all(i in lines for i in strokes)
        print("BP-WORK-HEIGHT", variant, code, sheet["items"], len(captions), "OK", flush=True)
    return True


def wall_labels(root, index, sheet, page, it, pdf):
    # A sheet number in the overview must identify an actual wall drawing.
    dxf = (root / sheet["dxf"]).read_bytes().splitlines()
    if pdf:
        import fitz
        with fitz.open(root / sheet["pdf"]) as document:
            printed = " ".join(document[sheet["pdf_pages"][0] - 1].get_text().split())
    for floor in page["floors"]:
        code = f"KH-06-{floor}"
        matching = [item["code"] for item in index["sheets"] if item["variant"] == sheet["variant"]
                    and (item["code"] == code or item["code"].startswith(code + "-"))]
        assert matching == [code], (sheet["variant"], matching)
        assert any(link["code"] == code for link in page["links"])
        singular = "tavola di dettaglio" if it else "Detailblatt"
        caption, = [c for c in page["captions"] if c["text"].startswith(code + " ")]
        prefix = f"{code} · 1 {singular} ·"
        assert caption["cad"] and " ".join(caption["text"].split()).startswith(prefix)
        assert any(line.startswith(prefix.replace("·", "/").upper().encode("ascii")) for line in dxf)
        if pdf:
            assert prefix in printed, prefix


def verify(root, native=False, solar=False, it=False, reader=None, pdf=False, raft=False, heights=False):
    root = root.resolve(strict=True)
    index = read(root / "Planverzeichnis.json")
    assert index["schema"] == "kionov.klimahaus.work-plans/1" and index["approved"] is False
    check_index(root, index, pdf)
    table = inside(root, "Planverzeichnis.csv", ".csv", index["csv_sha256"])
    with table.open("r", encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.reader(stream, delimiter=";"))
    assert rows[0][0] == ("Stato" if it else "Stand")
    unique, sources, targets, files = set(), set(), set(), set()
    counts, totals, kinds = Counter(), Counter(), Counter()
    for line, item in zip(rows[1:], index["sheets"], strict=True):
        variant, code = item["variant"], item["code"]
        link = item["return_to_model"]
        assert link == ("floor" if code.startswith("KH-02-") else
                        "parcel" if code.startswith("KH-30-") else "independent")
        assert len(line) == 13 and line[0] == variant and line[2] == code and line[3] == str(item["items"])
        assert line[5:7] == [item["working_file"], item["dxf"]]
        assert line[7:11] == [item["pdf"], ", ".join(map(str, item["pdf_pages"])), item["paper"],
                              "1:" + str(item["scale"])]
        assert line[11] and (isinstance(item.get("native_print_preview"), bool) == native)
        assert (variant, code) not in unique
        unique.add((variant, code))
        source = inside(root, item["reference"], ".json", item["reference_sha256"])
        assert source.is_relative_to(root / "Plaene" / variant) and source.stem == code
        dxf = inside(root, item["dxf"], ".dxf", item["dxf_sha256"])
        assert dxf == source.parent.parent / (code + ".dxf")
        sources.add(source)
        path = inside(root, item["working_json"], ".json", item["json_sha256"])
        assert path == root / variant / "KIONOV.plan" / source.name
        files.add(path)
        doc = read(path)
        assert doc["format_version"] == 1 and len(doc["items"]) == item["items"]
        meta = doc["cad_ng"]["meta"]
        assert meta["code"] == code and meta["lang"] == int(it)
        assert meta["format"] in range(3) and item["paper"] == ("A3", "A2", "A1")[meta["format"]]
        assert meta["scale"] == item["scale"] and item["scale"] in (20, 50, 100, 200)
        assert meta["uid"] == item["uid"] and item["uid"] not in targets
        targets.add(item["uid"])
        if link == "independent":
            assert meta["uid"].startswith("BP137-D-")
        if link == "parcel":
            assert meta["uid"].startswith("BP137P-")
        else:
            assert doc["items"] == read(source)["items"]
        if native:
            project = inside(root, item["working_file"], ".kplan", item["native_sha256"])
            assert project == root / variant / (code + ".kplan") and line[-1] == item["native_sha256"]
            check_db(project, doc)
            if reader is not None:
                with TemporaryDirectory(prefix="kh-plan-check-") as work:
                    out = Path(work) / "projection.json"
                    subprocess.run([reader, "--bp-snapshot", project, out], capture_output=True,
                                   timeout=60, check=True)
                    assert out.is_file() and out.stat().st_size
                assert sha(project) == item["native_sha256"]
        else:
            assert item["working_file"] == item["working_json"] and "native_sha256" not in item
            assert line[-1] == item["json_sha256"]
        counts[variant] += 1
        totals[variant] += item["items"]
        kinds[link] += 1
    assert sources and sources == set((root / "Plaene").rglob("KIONOV.plan/*.json"))
    assert files == set(root.glob("V*/KIONOV.plan/*.json"))
    assert len(list(root.rglob("*.kplan"))) == (len(files) if native else 0)
    if solar or raft:
        assert counts == ({"V01": 93, "V02": 96} if raft else {"V01": 91, "V02": 94}), counts
        assert kinds == {"floor": 4, "independent": 185 if raft else 181}
        if native:
            oversize = [(row["variant"], row["code"]) for row in index["sheets"]
                        if not row["native_print_preview"]]
            assert not oversize, oversize
        with_heights = set()
        for variant in ("V01", "V02"):
            with_heights.add(height_sheets(root, variant, index["sheets"], heights))
            if raft:
                raft_sheets(root, variant, index["sheets"])
            overview, = (r for r in index["sheets"] if r["variant"] == variant and r["code"] == "KH-00-01")
            assert (overview["paper"], overview["scale"]) == ("A1", 200)
            page = read(root / "Plaene" / variant / "Einreichplan" / "Plan.json")["pages"][0]
            assert page["code"] == overview["code"] and page["scale"] == 250
            assert page["size_mm"] == [594, 420] and not page["notices"]
            if True in with_heights:
                wall_labels(root, index, overview, page, it, pdf)
            points = [p for line in page["paths"] if line["stroke"] for p in line["points"]]
            assert min(p["x"] for p in points) == 18 and max(p["x"] for p in points) == 576
            assert any(row["text"] == "A2   1 : 250" and row["cad"] for row in page["captions"])
            # Physical scale bar must stay 8 m long on both sheets.
            bar = [line for line in page["paths"] if line["layer"] == "KH-FRAME"
                   and line["ink"] == "Main" and line["closed"]
                   and min(p["y"] for p in line["points"]) == 402]
            assert len(bar) == 4
            ends = [p["x"] for line in bar for p in line["points"]]
            assert (max(ends) - min(ends)) * page["scale"] / 1000 == 8
        assert len(with_heights) == 1
        if True in with_heights:
            # Letters in KIONOV.plan are made of editable strokes. Their count depends on language.
            expected = {"V01": 25331, "V02": 25694} if raft else {"V01": 24837, "V02": 25182}
            if it:
                expected = {"V01": 25038, "V02": 25396} if raft else {"V01": 24544, "V02": 24884}
            assert totals == expected, totals
        elif not it:
            expected = {"V01": 25001, "V02": 25367} if raft else {"V01": 24507, "V02": 24855}
            assert totals == expected, totals
    print("BP-WORK-PLANS", "KPLAN" if native else "JSON", len(sources), sum(totals.values()),
          kinds["floor"], kinds["parcel"], "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--native", action="store_true")
    parser.add_argument("--pdf", action="store_true", help="Check all referenced pages with PyMuPDF")
    parser.add_argument("--guards", action="store_true", help="Reject conflicting modes, overwrite and wrong writer pins")
    example = parser.add_mutually_exclusive_group()
    example.add_argument("--solar", action="store_true", help="Assert the R Solar example inventory")
    example.add_argument("--raft", action="store_true", help="Assert the R + F2 ground and detail sheets")
    parser.add_argument("--it", action="store_true")
    parser.add_argument("--heights", action="store_true", help="Require a separate sheet for each height interval")
    parser.add_argument("--reader", type=Path, help="Optional installed Plan executable with --bp-snapshot")
    parser.add_argument("--app", type=Path, help="Check JSON and KPLAN return files in buildingphysics")
    parser.add_argument("--study", type=Path, help="Corresponding synthetic A/B study")
    args = parser.parse_args()
    if args.guards and not (args.native and args.app and args.study):
        parser.error("--guards requires --native, --app and --study")
    if args.reader and not args.native:
        parser.error("--reader requires --native")
    if bool(args.app) != bool(args.study):
        parser.error("--app and --study must be used together")
    if args.heights and not (args.solar or args.raft):
        parser.error("--heights requires the R Solar or R + F2 example")
    verify(args.root, args.native, args.solar, args.it, args.reader, args.pdf, args.raft, args.heights)
    if args.app:
        previews(args.root.resolve(strict=True), args.app, args.study)
    if args.guards:
        guard_checks(args.app, args.study)
