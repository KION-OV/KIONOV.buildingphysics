"""Read the example dossiers independently and verify the four editable PDF copies."""
import argparse
import csv
import hashlib
import json
import re
from pathlib import Path
from zipfile import ZipFile

import fitz
from pypdf import PdfReader


def read(path):
    return json.loads(path.read_bytes())


def sha(data):
    return hashlib.sha256(data).hexdigest()


def check_pdf(path, blank, entry, a):
    source = blank.read_bytes()
    target = path / entry["file"]
    copy = target.read_bytes()
    assert copy.startswith(source) and sha(copy) == entry["sha256"]
    assert entry["original_sha256"] == sha(source)
    assert a["sheets"][entry["kind"]]["form"] == sha(source)
    assert not entry["signed"] and not entry["approved"] and not entry["sent"]
    assert entry["attached"] and entry["available"] and not entry["skipped"]
    fields = {int(k): v for k, v in entry["widgets"].items()}
    reader = PdfReader(target)
    kind = entry["kind"]
    original = PdfReader(blank)
    assert len(original.pages) == len(reader.pages)
    assert set(original.get_fields()) == set(reader.get_fields())
    base = a["sheets"][kind]["values"]
    values = {}
    buttons = set()
    for x, label in fields.items():
        widget = reader.get_object(x)
        assert widget["/Subtype"] == "/Widget"
        field = widget.get("/Parent", widget)
        field = field.get_object()
        assert field.get("/Ff", 0) & 1 == 0
        raw = field["/V"]
        if field["/FT"] == "/Btn":
            assert raw != "/Off" and raw == widget["/AS"]
            assert raw in widget["/AP"]["/N"]
            buttons.add(x)
        else:
            assert field["/FT"] == "/Tx" and len(widget["/AP"]["/N"].get_data()) > 0
            values[x] = str(raw)
            if label in base:
                val = base[label]
                if label == "issued":
                    val = "/".join(reversed(val.split("-")))
                elif re.fullmatch(r"[0-9]+[.,][0-9]+", val):
                    val = val.replace(".", ",")
                assert val == raw, (x, label, val, raw)
    # Check every widget outside the allowlist. In particular no signature,
    # representation, split payment or other declaration may be filled.
    with fitz.open(blank) as old, fitz.open(target) as new:
        ids = {w.xref for p in old for w in p.widgets()}
        assert ids == {w.xref for p in new for w in p.widgets()} and fields.keys() <= ids
        for x in ids - fields.keys():
            assert old.xref_object(x) == new.xref_object(x), x
            parent = old.xref_get_key(x, "Parent")
            if parent[0] == "xref":
                group = int(parent[1].split()[0])
                children = original.get_object(group).get("/Kids", [])
                if not any(w.idnum in fields for w in children):
                    assert old.xref_object(group) == new.xref_object(group)
        # Some blank forms have a malformed structure tree. Require the
        # incremental revision to introduce no additional rendering warnings.
        fitz.TOOLS.mupdf_warnings()
        for p in old:
            p.get_pixmap(matrix=fitz.Matrix(.5, .5))
        previous = set(fitz.TOOLS.mupdf_warnings().splitlines())
        for p in new:
            p.get_pixmap(matrix=fitz.Matrix(.5, .5))
        warnings = set(fitz.TOOLS.mupdf_warnings().splitlines())
        assert not warnings - previous, warnings - previous
        text = " ".join(p.get_text() for p in new)
        if previous:
            print("Blank PDF warnings", kind, sorted(previous)[:2])
    if kind == "B3":
        assert values[1848] == a["fields"]["title"] == "Beispiel A · Klasse G"
        assert values[1843] in text and values[1849] == values[1843] == "Éva Muster (Test)"
        assert values[183] == str(a["built"]) == "1974"
        assert values[153] == a["fields"]["first"] and values[160] == a["fields"]["last"]
        assert values[161] == a["fields"]["private_tax"]
        assert values[1851] == "Bozen" and values[5543] == "42"
        assert values[8179] == "8230" and values[8386] == "10699"
        assert buttons == {5028, 1868, 6943, 5159, 7002, 5228, 5475, 5495, 5561, 5662,
                           5681, 5701, 5706, 6808, 5871, 5907}
        assert not {2080, 6426, 6446} & set(fields)
    elif kind == "B4":
        assert set(range(12, 26)) <= set(values)
        assert values[20] == "8850" and values[22] == "59"
        assert values[26] == "Muster VMC 140" and values[26] in text
        assert buttons == {130, 49, 57, 199, 203, 206, 63, 72, 76, 272, 81, 86}
        assert values[40] == "25" and values[39] == "4,6"
    elif kind == "renewal":
        assert set(fields) == {89, 90, 91, 94, 95, 96, 97}
        assert values[90] == "15/12/2016" and values[89] == "TEST-EN-137-A"
        assert values[89] in text and not buttons
        dates = entry["review"]["dates"]
        assert dates["over_70_kw"] and dates["expiry"] == "2026-12-15"
        assert dates["earliest"] == "2026-11-15" and dates["planned"] == "2026-12-16"
    else:
        assert kind == "concrete"
        assert values[396] == base["supplier"] and values[396] in text
        assert not buttons and values[427] == "9200" and values[432] == "13800"
        assert values[431] == "2300" and values[483] == "23000"
        assert values[484] == "23" and values[485] == "10"
        table = entry["review"]["concrete"]
        assert table["rows"][1]["reference"] and table["recycled"] == 2300
        assert table["mass"] == 23000 and table["share"] == 10
    assert blank.read_bytes() == source


def check(root, originals, study):
    fitz.TOOLS.mupdf_display_errors(False)
    cases = read(study)["data"]["project"]["cases"]
    sources = read(Path(__file__).resolve().parents[1] / "KlimaHaus-Quellen.json")
    for ix, case in enumerate(cases, 1):
        variant = f"V{ix:02d}"
        folder = root / "Belege" / variant / "Ansuchen"
        meta = read(folder / "Ansuchen.json")
        data = read(folder / "Zusatzformulare.json")
        a = case["kh_static"]["application"]
        result = read(root / "Berechnung" / variant / "Statik.json")
        assert data["example"] and data["variant"] == case["name"]
        assert data["scope"] == meta["scope"] == result["review"]["application_scope"]
        assert meta["supplements"] == data["items"] and len(data["items"]) == 1
        assert not meta["sent"] and not meta["approved"]
        item = data["items"][0]
        kind = item["kind"]
        source = {"B3": "1039", "B4": "1053", "renewal": "1153", "concrete": "1349"}[kind]
        doc = next(q for q in sources if q["id"] == source)["files"][0]
        assert item["source"] == doc["url"] and item["original_sha256"] == doc["sha256"]
        checks = item["review"]["checks"]
        status = {c["id"]: c["outcome"] for c in checks}
        assert len(status) == len(checks)
        assert status["template"] == "met" and not {"failed", "missing"} & set(status.values()), status
        with (folder / "Zusatzpruefung.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            rows = list(csv.reader(stream, delimiter=";"))[1:]
        assert {r[1] for r in rows} == set(status) and all(r[5] == item["source"] for r in rows)
        with fitz.open(folder / "Zusatzpruefung.pdf") as pdf:
            text = " ".join(page.get_text() for page in pdf)
            assert item["file"] in text and "Zusatzformulare.json" in text
        check_pdf(folder, originals / f"{source}.pdf", item, a)
        if kind in ("B3", "B4"):
            assert meta["report"]["fee"]["net_cents"] == 19000
            assert meta["report"]["code"] == kind
            assert next(t for t in meta["report"]["checks"] if t["id"] == "j8")["outcome"] == "met"
            assert status["model-kind"] == status["model-air"] == status["model-power"] == "met"
            assert all(v == "met" for k, v in status.items() if k.startswith("model-"))
            assert result["values"]["rating"] == ("G" if kind == "B3" else "B")
            ref = read(root / "Berechnung" / variant / "ProCasaClima" / "Abgleich.json")
            assert ref["deviations"] == 0 and not ref["extra"] and all(q["equal"] for q in ref["results"])
            archive = meta["archive"]
            limit = 10000000 if kind == "B3" else 15000000
            assert archive["max_bytes"] == limit and archive["bytes"] <= limit
            assert not archive["signed"] and archive["within_unsigned_limit"]
            docs = {d["id"]: d for d in meta["documents"]}
            key = "app-" + kind.lower()
            assert key in archive["missing"] and (root / docs[key]["working"]).is_file()
            with ZipFile(folder / archive["file"]) as z:
                assert z.testzip() is None
                assert len(z.namelist()) == len(archive["entries"]) == ix
                assert z.read("Entwurf/" + item["file"]) == (folder / item["file"]).read_bytes()
                for f in archive["entries"]:
                    assert f["draft"] and sha(z.read(f["name"])) == f["sha256"]
            if kind == "B3":
                assert meta["form"] is None and meta["pec"] is None
                assert meta["class_g"]["max_bytes"] == limit
                assert meta["class_g"]["subject"].endswith(a["fields"]["title"])
                assert not docs["app-identity"]["conditional"] and docs["app-photo-insulation"]["conditional"]
            else:
                assert meta["pec"]["max_bytes"] == limit and meta["form"]
                standard = PdfReader(folder / meta["form"]["file"])
                assert standard.get_object(1067)["/V"].startswith("B4 ")
                assert "model-net" not in status and status["specific"] == "met"
                assert result["values"]["heat"] != 8850
        else:
            assert not meta["archive"] and not meta["documents"] and not meta["pec"]
            assert not meta["form"] and not meta["report"]["checks"]
        print("BP-SUPPLEMENT", variant, kind, len(item["widgets"]), len(checks))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("originals", type=Path)
    parser.add_argument("study", type=Path)
    args = parser.parse_args()
    check(args.root, args.originals, args.study)
