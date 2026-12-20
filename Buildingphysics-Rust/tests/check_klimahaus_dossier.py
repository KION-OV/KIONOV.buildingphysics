"""Independent check of a generated working dossier (PyMuPDF, openpyxl)."""
import argparse
import csv
import hashlib
import json
import math
import zipfile
from pathlib import Path


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
    return sha.hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def same(a, b):
    if type(a) in (float, int) and type(b) in (float, int):
        return math.isclose(a, b, rel_tol=1e-10, abs_tol=1e-8)
    return type(a) is type(b) and a == b


def check_export(path, fields, attachment):
    import openpyxl

    assert zipfile.is_zipfile(path)
    with zipfile.ZipFile(path) as archive:
        assert archive.testzip() is None
        assert not any(n.lower().endswith("vbaproject.bin") for n in archive.namelist())
    report = read(path.with_suffix(".xlsx.json"))
    assert report["sha256"] == digest(path) == attachment["sha256"]
    assert report["compared"] == len(report["cells"]) == len(set(report["cells"].values()))
    assert not report["different"]
    assert report["fields"] == len(fields)
    direct, derived, absent = map(set, (report["cells"], report["type_labels"], report["unmapped"]))
    assert direct | derived | absent == set(fields)
    assert len(direct) + len(derived) + len(absent) == len(fields)
    wb = openpyxl.load_workbook(path, read_only=False, data_only=True)
    assert wb["Export Vers."]["C1"].value == "ProCasaClima 2022"
    assert wb["Export Vers."]["C2"].value.strip().endswith("1.3.7")
    assert wb["Daten"]["C2"].value == report["project"] == fields["Allg. Daten - dati generali!E13"]
    for field, cell in report["cells"].items():
        sheet, address = cell.rsplit("!", 1)
        assert same(wb[sheet][address].value, fields[field]), (sheet, address, field)
    for field, cell in report["type_labels"].items():
        assert field.endswith("!P6") and fields[field].strip()
        n = int(field.split("!")[0])
        assert cell == f"Konstruktionen!C{20*(n-1)+1}"
        assert cell == report["cells"][f"{n}!AG6"]
    errors = {f"{sheet.title}!{cell.coordinate}": cell.value
              for sheet in wb for row in sheet for cell in row if cell.data_type == "e"}
    assert report["errors"] == errors, errors
    assert errors == attachment["xlsx"]["errors"]
    print(f"{path.name} · {len(direct)} values · {len(derived)} type labels · {len(absent)} unmapped · {errors}")
    wb.close()


def check(root, require_xlsx=False):
    import fitz

    listing = read(root / "Pruefsummen.json")
    actual = {f.relative_to(root).as_posix(): digest(f)
              for f in root.rglob("*") if f.is_file() and f != root / "Pruefsummen.json"}
    assert listing == actual and "Pruefstand.json" in actual
    assert not any(n.lower().endswith((".xlsm", ".exe", ".dll", ".ps1")) for n in actual)
    info = read(root / "Pruefstand.json")
    assert info["version"] == "1.3.7" and not info["approved"]
    assert info["variants"] and len({v["folder"] for v in info["variants"]}) == len(info["variants"])
    for case in info["variants"]:
        base = root / "Berechnung" / case["folder"]
        drawing = root / "Plaene" / case["folder"]
        audit = root / "Belege" / case["folder"]
        calc = read(base / "Statik.json")
        geo = read(drawing / "Modell.json")
        plan = read(base / "Eingabeplan.json")
        if "Zahlen64" in plan:
            from check_klimahaus_cells import check_numbers
            check_numbers(plan)
        assert info["study_sha256"] == plan["SHA256"]
        assert info["template_sha256"] == plan["Vorlage"] == calc["template_sha256"]
        assert calc["variant"] == plan["Variante"] == case["name"] == geo["case"]
        assert calc["project"] == plan["Projekt"] == geo["project"]
        assert case["review_scope"] == calc["review"]["scope"]
        assert calc["review"]["checks"] == case["review"]
        assert calc["model_sha256"] == case["model_sha256"] == plan["Modell"]
        assert len(calc["months"]) == 12 and calc["seasonal_sum_ok"]
        assert calc["sections"] and not any(s["engine_errors"] for s in calc["sections"])
        for attr, cell in (("net_m2", "F10"), ("net_m3", "F12"), ("contour_m2", "F9"), ("contour_m3", "F11")):
            key = "Objektdaten - dati dell'oggetto!" + cell
            if plan["Quellen"].get(key) not in ("user", None):
                assert same(geo["totals"][attr], plan["Eingaben"][key]), (attr, key)
        with fitz.open(base / "Berechnung.pdf") as doc:
            assert len(doc) >= 5
            text = "\n".join(p.get_text() for p in doc)
            assert all(calc[k] in text for k in ("template_sha256", "input_sha256", "model_sha256"))
            assert "KIONOV.buildingphysics" in text and "1.3.7" in text
            if require_xlsx:
                assert "ProCasaClima" in text
            for exported in calc.get("exports", []):
                assert exported["sha256"] in text
                for cell in list(exported["errors"])[:6]:
                    assert cell in text
        attachment = case["attachments"]
        assert attachment["official_origin_verified"] is False
        assert len(attachment["documents"]) >= 22
        with (audit / "Unterlagen.csv").open(encoding="utf-8", newline="") as stream:
            rows = list(csv.reader(stream, delimiter=";"))[1:]
        assert len(rows) == len(attachment["documents"])
        for row, item in zip(rows, attachment["documents"], strict=True):
            assert row[0] == item["id"] and row[3] == item["state"]
            assert row[4] == item["working"]
            assert item["source"].startswith("https://")
            drawings = {"doc-05": ("Einreichplan.pdf", "KlimaHaus.pdf"),
                        "doc-06": ("KlimaHaus.pdf", "Flaechen.csv"),
                        "doc-07": ("Anschluesse.pdf",)}
            if item["id"] in drawings and "Zahlen64" in plan:
                candidates = [drawing / q for q in drawings[item["id"]]]
                expected = next((p.relative_to(root).as_posix()
                                 for p in candidates if p.is_file()), "")
                assert item["working"] == expected, (item["id"], item["working"], expected)
            if item["working"]:
                assert item["working"] in actual
            assert set(item["files"]) <= actual.keys()
        if require_xlsx:
            assert attachment["xlsx_application_attached"]
        for item in attachment["evidence"]:
            if "excluded" in item:
                assert "path" not in item
                continue
            request = calc["review"].get("application_scope")
            special = item["requirement"].startswith("app-") or request and item["requirement"] == "doc-01"
            expected_scope = request if special else case["review_scope"]
            assert expected_scope and item["scope"] == expected_scope and item["content_approved"] is False
            assert actual[item["path"]] == item["sha256"]
            if item["requirement"] in ("doc-04", "doc-20"):
                check_export(root / item["path"], plan["Eingaben"], item)
        if case["comparison"]:
            cmp = read(base / "ProCasaClima" / "Abgleich.json")
            assert calc["input_sha256"] == cmp["input_sha256"] == case["input_sha256"]
            assert cmp["source_sha256"] == case["comparison"]["source_sha256"]
            assert len(cmp["results"]) == case["comparison"]["evaluated"]
            assert sum(not v["equal"] for v in cmp["results"]) == case["comparison"]["deviations"]
            assert len(cmp["results"]) + len(cmp["missing"]) >= 153
            mandatory = {"heat", "ref_heat", "cool", "ref_cool", "primary", "nonrenewable", "renewable", "co2"}
            blockers = {"primary-sum", "ground-water", "ground-material", "ground-edge", "ground-parameters",
                        "ground-match", "ground-orphan", "ground-basement", "ground-wall-u", "ground-type"}
            blockers.update({"missing-G18", "height-reference", "climate-selection", "height-range", "opening-match", "dormer-check",
                             "stock-check", "solar-check", "production-check", "district-check", "district-source",
                             "shaft-check", "partition-match", "adjacent-renovation"})
            complete = calc["seasonal_sum_ok"] and len(calc["months"]) == 12 and not blockers.intersection(calc["issues"])
            complete = complete and not any(k.startswith(("boundary-opening-", "usage-")) for k in calc["issues"])
            if calc.get("usage"):
                complete = complete and calc["usage"]["sum_ok"] and not calc["usage"]["missing"]
            complete = complete and all(type(calc["values"].get(k)) in (int, float)
                                        and math.isfinite(calc["values"][k]) for k in mandatory)
            assert cmp["annual_complete"] == case["comparison"]["annual_complete"] == complete
            cell_ok = True
            if cmp.get("cells") is not None:
                from check_klimahaus_cells import check as verify_cells
                total = verify_cells(base, clean=False)
                assert total == case["comparison"]["cells"]
                if "precision" in cmp:
                    p, meta = cmp["precision"], case["comparison"]["precision"]
                    assert meta["windows_decimal"] == p["windows_decimal"]
                    assert meta["inputs"] == len(p["inputs"])
                    assert meta["control"] == p.get("control", {}).get("total")
                    if meta["control_agrees"]:
                        assert meta["control"] and not case["comparison"]["matches_available"]
                        assert not any(meta["control"][k] for k in ("changed", "engine_errors",
                                                                   "missing_formula", "additional_formula",
                                                                   "missing_cache"))
                cell_ok = not any(total[k] for k in ("changed", "additional_formula", "missing_formula",
                                                       "missing_cache", "engine_errors"))
            structure = cmp.get("structure")
            assert case["comparison"].get("structure") == structure
            if structure is not None:
                if "controls" in structure:
                    cell_ok &= structure["controls"] == dict(expected=8692, changed=0, missing=0, additional=0)
                cell_ok &= (structure["schema"] == "kionov.klimahaus.formulas/1"
                            and structure["formulas"]["expected"] > 0
                            and structure["date_system_equal"] and structure["sheets_equal"]
                            and not (structure["overlaps"] or structure["examples"])
                            and not any(structure[key][field]
                                        for key in ("formulas", "tables", "definitions")
                                        for field in ("changed", "missing", "additional")))
            assert case["comparison"]["matches_available"] == (
                complete and bool(cmp["results"]) and not cmp["extra"] and not cmp.get("input_changes") and not cmp["deviations"]
                and cell_ok and not any(k.startswith(("sun-f", "assembly-", "ground-", "opening-", "partition-",
                                                       "climate-month-")) for k in cmp["missing"])
            )
            if complete:
                assert mandatory <= {r["id"] for r in cmp["results"]}
        print(case["name"], len(calc["months"]), "months", len(case["review"]), "checks")
    print(len(listing), "verified files")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--require-xlsx", action="store_true")
    args = parser.parse_args()
    check(args.folder, args.require_xlsx)
