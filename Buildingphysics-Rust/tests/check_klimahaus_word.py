"""Independent check of local DOCX working copies for the synthetic renovation.

The agency documents are never bundled. Compare each package member with its
reviewed original. No office program is required for the XML checks.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
from xml.etree import ElementTree as ET
import zipfile

NS = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
MAIN = "word/document.xml"
KINDS = {"certificate": "1089", "M2": "1219", "M2-it": "1221"}
CERT = ("project_number owner_de owner_it town_de town_it address_de address_it "
        "cadastre_de cadastre_it parcel units").split()
M2 = "declarant town address province".split()
LIMITS = "monument ensemble landscape urban height area other".split()


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def contents(path):
    with zipfile.ZipFile(path) as book:
        assert book.testzip() is None
        members = {p: book.read(p) for p in book.namelist()}
        assert len(members) == len(book.namelist())
    return members


def text(node):
    return "".join(t.text or "" for t in node.iter(NS + "t"))


def check_positions(kind, app, original, draft, widgets):
    a = ET.fromstring(original).find(NS + "body")
    b = ET.fromstring(draft).find(NS + "body")
    tables = b.findall(NS + "tbl")
    assert len(tables) == len(a.findall(NS + "tbl"))

    def cell(t, r, c):
        return text(tables[t].findall(NS + "tr")[r].findall(NS + "tc")[c])

    values = app["sheets"][kind]["values"].copy()
    written = {}
    if kind == "certificate":
        values.setdefault("parcel", app["fields"]["parcel"])
        assert len(tables) == 2
        for tag in ("ffData", "fldChar", "instrText", "textInput"):
            assert [ET.tostring(t) for t in a.iter(NS + tag)] == [
                ET.tostring(t) for t in b.iter(NS + tag)]
        assert len(list(b.iter(NS + "textInput"))) == 11
        for i, key in enumerate(CERT):
            value = cell(1, i, 1 if i in (0, 9) else 2)
            assert values[key] == value, (key, value)
            written[str(i + 1)] = key
    else:
        it = kind == "M2-it"
        values.setdefault("town", app["fields"]["town"])
        assert len(tables) == 4
        old, new = (e.findall(NS + "p") for e in (a, b))
        assert len(old) == len(new)
        changed = [i for i, p in enumerate(old) if ET.tostring(p) != ET.tostring(new[i])]
        assert changed == ([9, 13, 15, 17] if it else []), changed
        if it:
            for i in [1, 3]:
                assert ET.tostring(tables[i]) == ET.tostring(a.findall(NS + "tbl")[i])
        for i, key in enumerate(M2):
            if it:
                pos = changed[i]
                assert text(new[pos]).strip().startswith(text(old[pos]).strip())
                assert text(new[pos]).strip().endswith(values[key])
            else:
                assert cell(int(i > 0), max(0, i - 1), 1) == values[key]
            written[str(i + 1)] = key
        for i, key in enumerate(LIMITS):
            answer = values[key]
            assert answer in ("yes", "no")
            boxes = [cell(0 if it else 2, i + 1, col).strip() for col in (2, 3)]
            assert boxes == (["X", ""] if answer == "yes" else ["", "X"]), key
            written[str(11 + 2 * i + int(answer == "no"))] = key
        for i in range(10):
            for col, field in enumerate(("element", "reason")):
                key = f"{field}_{i + 1}"
                assert cell(2 if it else 3, i + 1, col) == values.get(key, ""), key
                if key in values:
                    written[str(31 + 2 * i + col)] = key

    assert widgets == written, (kind, widgets, written)
    assert set(values) == set(written.values())
    return values


def check_render(pdf, kind, values):
    import fitz
    with fitz.open(pdf) as doc:
        assert len(doc) == (1 if kind == "certificate" else 2), (pdf, len(doc))
        pages = [" ".join(p.get_text().split()) for p in doc]
        for key, value in values.items():
            if key not in LIMITS:
                idx = int(key.startswith(("element_", "reason_")))
                assert value in pages[idx], (pdf, key, value)
        if kind != "certificate":
            assert pages[0].split().count("X") == 7, pdf
            if kind == "M2-it":
                first = doc[0]
                starts = [first.search_for(values[key])[0].x0 for key in M2[:3]]
                # The synthetic province and town share the same name.
                starts.append([box.x0 for box in first.search_for(values["province"])
                               if box.y0 < first.rect.height / 2][-1])
                assert max(starts) - min(starts) < 1.0, (pdf, starts)


def check(root, originals, settings, catalog, renders):
    data = read(settings)
    assert data["project"] == "DEMO-HUELLE-6"
    sources = {i["id"]: i["files"][0] for i in read(catalog) if i["id"] in KINDS.values()}
    for variant, name in (("V01", "A"), ("V02", "B")):
        app = data["variants"][name]
        supplied = root / "Belege" / variant / "Ansuchen"
        meta = read(supplied / "Ansuchen.json")
        entry = read(supplied / "Zusatzformulare.json")
        assert entry["example"] and entry["variant"] == name
        assert entry["scope"] == meta["scope"]
        assert entry["items"] == meta["supplements"] and len(entry["items"]) == 2
        assert not meta["sent"] and not meta["approved"]
        assert {it["kind"] for it in entry["items"]} == set(app["sheets"])
        assert (supplied / "Zusatzpruefung.pdf").read_bytes().startswith(b"%PDF-")
        for item in entry["items"]:
            kind = item["kind"]
            code = KINDS[kind]
            desc = sources[code]
            orig = originals / f"{code}.docx"
            assert digest(orig) == desc["sha256"] == item["original_sha256"]
            assert item["source"] == desc["url"]
            assert item["attached"] and item["available"] and not item["skipped"]
            assert not any(item[key] for key in ("sent", "approved", "signed"))
            checks = {c["id"]: c["outcome"] for c in item["review"]["checks"]}
            assert not {"failed", "missing"} & set(checks.values()), checks
            assert checks["template"] == "met"
            if kind != "certificate":
                assert checks["m2-sign"] == checks["m2-opinion"] == "review"
                assert ("m2-committee" in checks) == (kind == "M2-it")
            else:
                assert checks["completion"] == "review"
            path = supplied / item["file"]
            assert path.parent == supplied and path.suffix == ".docx"
            assert digest(path) == item["sha256"] != digest(orig)
            a, b = contents(orig), contents(path)
            left, right = a.pop(MAIN), b.pop(MAIN)
            assert a == b and left != right
            if kind == "certificate":
                p = ET.fromstring(b["word/settings.xml"]).find(NS + "documentProtection")
                assert p.get(NS + "edit") == "forms" and p.get(NS + "enforcement") == "1"
            values = check_positions(kind, app, left, right, item["widgets"])
            for folder in renders:
                check_render(folder / variant / path.with_suffix(".pdf").name, kind, values)
            print("BP-DOCX", variant, code, len(values), len(a) + 1)


if __name__ == "__main__":
    base = Path(__file__).resolve().parents[1]
    parser = ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("originals", type=Path)
    parser.add_argument("--settings", type=Path, default=base / "Beispiel/KlimaHaus-Erklaerungen.json")
    parser.add_argument("--catalog", type=Path, default=base / "KlimaHaus-Quellen.json")
    parser.add_argument("--render", dest="renders", type=Path, action="append", default=[])
    check(**vars(parser.parse_args()))
