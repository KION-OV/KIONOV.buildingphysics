"""Independent verification of the read-only, three-file handover checklist."""
import argparse
import csv
from decimal import Decimal
import json
import math
from pathlib import Path
import re

# The sequence is part of the printed work order, not the order of the JSON.
SOURCES = ("transfer", "market_rate", "area", "renewable_factor", "efficient_district",
           "public_use", "types", "auxiliary", "inspect", "export_only")


def order(at):
    sheet, address = at.rsplit("!", 1)
    col, number = re.fullmatch(r"([A-Z]+)(\d+)", address).groups()
    return sheet, int(number), len(col), col, at


def verify_value(cell, kind, value):
    if cell is None:
        assert (kind, value) == ("unmapped", "")
        return
    v = cell["value"]
    if "error" in cell:
        assert (kind, value) == ("error", cell["error"])
    elif v is None:
        assert (kind, value) == ("blank", "")
    elif isinstance(v, bool):
        assert (kind, value) == ("boolean", str(v).lower())
    elif isinstance(v, str):
        if v.lstrip().startswith(("=", "+", "-", "@")) or v.startswith(("\t", "\n", "\r")):
            v = "'" + v
        assert (kind, value) == ("text", v)
    else:
        assert kind == "number" and Decimal(value.replace(",", ".")) == Decimal(str(v))


def compact(s):
    return "".join(s.split())


POINTS = {
    "in_export": ("bereits in der XLSX", "già nel file XLSX"),
    "after_export": ("erst im Import", "solo dopo l’importazione"),
    "unmapped": ("ohne XLSX-Zuordnung", "senza associazione XLSX"),
    "template": ("Vorgabe der Vorlage", "valore predefinito"),
    "unknown": ("nicht feststellbar", "non identificabile"),
}
ANNUAL = ("Die Jahreswerte für Heizwärme und sensible Kühlung stimmen überein.",
          "I valori annui di riscaldamento e raffrescamento sensibile coincidono.")


def same_numeric(a, b):
    return (type(a) in (float, int) and type(b) in (float, int)
            and math.isfinite(a) and math.isfinite(b)
            and abs(a - b) <= max(1e-8, max(abs(a), abs(b)) * 1e-10))


def verified_annual(audit):
    for key in ("heat", "cool"):
        rows = [r for r in audit["results"] if r["id"] == key and r["month"] is None]
        if len(rows) != 1:
            return False
        left, right = (rows[0][name] for name in ("original", "received"))
        def pair(cell):
            return cell["calculated"].get("value"), cell["stored"].get("value")
        a, b = pair(left)
        c, d = pair(right)
        if not (same_numeric(a, b) and same_numeric(c, d)
                and same_numeric(a, c) and same_numeric(b, d)):
            return False
    return True


def first_change(field):
    if field["state"] != "different":
        return None
    original = field["original"]
    sent = field.get("type_label", field["sent"])
    if field["xlsx"] is None and sent is None:
        return "unmapped"
    if sent is None or original.get("error") or sent.get("error"):
        return "unknown"
    if field["export_status"] == "default":
        return "template"
    if field["export_status"] in ("error", "formula"):
        return "unknown"
    left, right = original.get("value"), sent.get("value")
    if type(left) in (float, int):
        same = same_numeric(left, right)
    elif left in (None, ""):
        same = right in (None, "")
    else:
        same = type(left) == type(right) and left == right
    return "after_export" if same else "in_export"


def verify_changes(folder, audit):
    counts = dict.fromkeys(POINTS, 0)
    with (folder / "Projektfelder.csv").open(encoding="utf-8-sig", newline="") as stream:
        table = csv.reader(stream, delimiter=";")
        assert next(table)[-2:] == ["Erste feststellbare Abweichung", "Prima differenza osservabile"]
        for row, field in zip(table, audit["fields"], strict=True):
            point = first_change(field)
            assert row[0] == field["xlsm"]
            assert tuple(row[-2:]) == POINTS.get(point, ("", "")), (row, field)
            if point:
                counts[point] += 1
    assert counts == audit["input_changes"] and sum(counts.values()) == audit["changed"], counts


def verify_pdf(path, data, fields, it):
    import fitz
    with fitz.open(path) as book:
        lines = []
        for page in book:
            assert abs(page.rect.width - 595) < 0.1 and abs(page.rect.height - 842) < 0.1
            for block in page.get_text("dict")["blocks"]:
                for line in block.get("lines", []):
                    for span in line["spans"]:
                        left, top, right, bottom = span["bbox"]
                        assert 38 <= left < right <= 557 and 12 <= top < bottom <= 820, span
                        if top > 98:
                            assert "…" not in span["text"], span
                        lines.append(span["text"])
        text = compact("".join(lines))
        assert compact("Verifica della reimportazione" if it else "Rückimport prüfen") in text
        audit = data["roundtrip"]
        first = compact(book[0].get_text())
        if audit["changed"]:
            summary = "·".join(f"{n}{compact(POINTS[key][it])}"
                               for key in POINTS if (n := audit["input_changes"][key]))
            assert summary in first, summary
        assert (compact(ANNUAL[it]) in first) == verified_annual(audit)
        for digest in (audit["original_sha256"], data["import_sha256"],
                       data["template_sha256"], data["export_sha256"]):
            assert digest in text, digest
        if "structure" in data:
            assert compact("Differenze nella struttura delle formule" if it else
                           "Abweichungen der Formelstruktur") in text
        printed=[compact(line) for line in lines]
        # The sheet name may wrap, the complete !A123 must remain on one line.
        def printed_cell(address):
            suffix="!"+address.rsplit("!",1)[1]
            assert any(line.endswith(suffix) for line in printed),address
        for e in audit["results"]:
            if e["state"] == "different":
                assert compact(e["xlsm"]) in text
                printed_cell(e["xlsm"])
                if e["unit"] in ("€","€/a"):
                    vals=[e[side]["calculated"].get("value") for side in ("original","received")]
                    if all(type(x) in (float,int) and (not x or abs(x)>=0.005) for x in vals):
                        amounts=[f"{x:,.2f}".translate(str.maketrans(",.",".,")) for x in vals]
                        if len(set(amounts))==2:
                            assert all(s in printed for s in amounts),amounts
        for address, error in data["errors"].items():
            assert compact(address) in text and compact(error) in text
        start = text.index(compact("Verifica dei dati" if it else "Eingaben prüfen")) if fields else 0
        for i, f in enumerate(fields, 1):
            # Require both addresses in the correct printed row, including wrapped names.
            printed_cell(f["xlsm"])
            at = str(i) + compact(f["xlsm"])
            assert at in text[start:], (i, at)
            start = text.index(at, start) + len(at)
            if f["xlsx"]:
                printed_cell(f["xlsx"])
                assert compact(f["xlsx"]) in text[start:], (i, f["xlsx"])
                start = text.index(compact(f["xlsx"]), start) + len(compact(f["xlsx"]))


def check(folder, it=False, pdf=False):
    data = json.loads((folder / "Importvergleich.json").read_bytes())
    audit = data["roundtrip"]
    verify_changes(folder, audit)
    phases = {x["xlsm"]: x["source"] for x in audit.get("preview", {}).get("changes", [])}
    for step in audit.get("targeted", {}).get("steps", []):
        for at in step["addresses"]:
            assert at not in phases
            phases[at] = step["kind"]
    fields = []
    for f in audit["fields"]:
        if f["state"] == "different":
            phases.setdefault(f["xlsm"], "inspect")
        elif f["export_status"] in {"missing", "different", "inserted", "error", "formula"}:
            phases[f["xlsm"]] = "export_only"
        else:
            assert f["xlsm"] not in phases
            continue
        fields.append(f)
    fields.sort(key=lambda f: (SOURCES.index(phases[f["xlsm"]]), order(f["xlsm"])))
    with (folder / "Eingabekontrolle.csv").open(encoding="utf-8-sig", newline="") as stream:
        found = list(csv.reader(stream, delimiter=";"))
    assert found[0][1] == ("Verifica" if it else "Prüfschritt")
    assert len(fields) == len(found) - 1 == len(phases)
    titles = {}
    for i, f in enumerate(fields, 1):
        row = found[i]
        assert len(row) == 13 and int(row[0]) == i
        assert row[3] == f["xlsm"] and row[6] == (f["xlsx"] or ""), (i, row[3], f["xlsm"])
        phase = phases[row[3]]
        assert row[1] and row[2] and titles.setdefault(phase, row[1:3]) == row[1:3]
        for k, off in (("original", 4), ("sent", 7), ("received", 9)):
            verify_value(f[k], *row[off:off+2])
        assert row[11] == f.get("type_label", {}).get("value", "")
        if f["state"] == "different":
            assert row[12] == ("diverso" if it else "abweichend")
    assert len(titles) == len(set(map(tuple, titles.values())))
    path = folder / "Importpruefung.pdf"
    content = path.read_bytes()
    assert content.startswith(b"%PDF-") and content.rstrip().endswith(b"%%EOF")
    if pdf:
        verify_pdf(path, data, fields, it)
    print("BP-IMPORT-CHECKLIST", len(fields), len(titles), "IT" if it else "DE", "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--it", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    check(args.folder, args.it, args.pdf)
