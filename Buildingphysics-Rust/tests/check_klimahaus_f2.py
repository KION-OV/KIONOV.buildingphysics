"""Independently check the two synthetic F2 round trips. No Excel or macros.

Compare a --kh-check-roundtrip report with the actual XLSM/XLSX literals,
the station hours and the 154 cached readings. A raw IMPORTA is deliberately
tested for known losses. --corrected requires them all to be gone.
"""
import argparse
import math
from pathlib import Path

from check_klimahaus_dossier import digest, read
from check_klimahaus_import_cells import check as check_cells
from check_klimahaus_return_copy import check_filename_hint
from check_klimahaus_roundtrip import values

F2 = "calc boden-terr(det)!"
PARKING = "Mobilität - Mobilità!C5"
GENERAL = "Allg. Daten - dati generali!"
STATION = "Clima Provinz (h)!"
MISSING = {"G6", "G7", "M14"}
BRIDGE = {"K14", "L14"}


def same(a, b):
    if type(a) in (float, int) and type(b) in (float, int):
        return math.isclose(a, b, rel_tol=1e-10, abs_tol=1e-7)
    return type(a) is type(b) and a == b


def check(variant, folder, original, exported, imported, corrected=False):
    data = read(folder / "Importvergleich.json")
    rt = data["roundtrip"]
    second = variant == "B"
    assert variant in ("A", "B")
    pins = list(map(digest, (original, exported, imported)))
    assert pins == [rt["original_sha256"], data["export_sha256"], data["import_sha256"]]
    assert len(set(pins + [data["template_sha256"]])) == 4
    assert data["layout"] == "excel" and data["version"] == "versione: 1.3.7"
    assert data["project"] == "KIONOV Hof F2 Probe " + variant
    assert data["errors"] == {"Daten!B402": "#VALUE!"}
    # A402:A404 only name the worksheet. The three stored export values
    # recur in DB!B1:B3 after IMPORTA. DB!A1 is a formula with the same
    # cached error as the constant in B1, so source attribution stays open.
    assert data.get("file_name_check") is not None
    check_filename_hint(data, original, exported, imported)
    meta = {f"Daten!B{401 + i}": f"DB!B{i}" for i in range(1, 4)}
    src, expressions = values(exported, set(meta))
    dst, imported_expressions = values(imported, set(meta.values()))
    assert not expressions and not imported_expressions
    assert all(src[key] == dst[cell] for key, cell in meta.items())
    assert dst["DB!B1"] == "#VALUE!"
    assert rt["export_differences"] == 0
    assert rt["cache_missing"] == rt["cache_differences"] == rt["errors"] == rt["empty"] == 0
    assert rt["different"] == (0 if corrected else (71 if second else 73))
    assert rt["equal"] + rt["different"] == len(rt["results"]) == 154
    assert rt["costs"]["original"] == rt["costs"]["exported_equal"] == (111 if second else 107)
    for k in ("missing_in_import", "missing_after_export", "changed_in_import", "added_in_import"):
        assert rt["costs"][k] == 0, k

    floor = {"B14": "BP BP01@2" if second else "BP BP01@1", "C14": 41.44, "D14": 0.36,
             "G6": 2.327 if second else 1.713, "G7": 2.183 if second else 1.947,
             "K14": 1.0, "L14": 38.9, "M14": "BP 14"}
    if second:
        floor.update(E14=2., F14=.08, G14=.8)
    expected = {F2 + addr: value for addr, value in floor.items()}
    expected[PARKING] = 5. if second else 4.
    positions = {F2 + addr: F2 + addr[0] + "3" for addr in floor if addr not in MISSING}
    positions[PARKING] = "Dati gen_DLH6!C13"
    targets = {v for v in positions.values()}
    export, formulas = values(exported, targets | {"Dati gen_DLH6!A13", "Dati gen_DLH6!B13"})
    assert not formulas
    assert export["Dati gen_DLH6!A13"] == "Mobilität - Mobilità"
    assert export["Dati gen_DLH6!B13"] == "Numero posti auto"
    fields = {f["xlsm"]: f for f in rt["fields"]}
    changed = {k for k, f in fields.items() if f["state"] == "different"}
    losses = {F2 + k for k in MISSING | BRIDGE} | {GENERAL + k for k in ("C12", "F12")}
    labels = {f"{i}!P6" for i in range(1, 7 if second else 6)}
    losses |= labels
    # The two-file report cannot verify restored nonempty values absent
    # from the XLSX or derived from its type codes. The three-file report
    # checks every such value against the original workbook.
    supplements = labels | {F2 + k for k in MISSING}
    extra = [x for x in data["rows"] if x["status"] == "unmapped"]
    assert data["unmapped"] == len(extra) == (len(supplements) if corrected else 0)
    assert {x["xlsm"] for x in extra} == (supplements if corrected else set())
    for row in extra:
        field = fields[row["xlsm"]]
        assert row["xlsx"] is None and field["state"] == "equal"
        assert same(row["received"], field["original"]["value"])
        if row["xlsm"] in labels:
            assert row["type_source"] == field["xlsx"]
            assert field["type_label"] == field["original"]
    assert changed == (set() if corrected else losses)
    assert rt["changed"] == len(changed)
    assert data["differences"] == (0 if corrected else 2)
    assert {q["xlsm"] for q in data["rows"] if q["status"] == "missing"} == (
        set() if corrected else {F2 + k for k in BRIDGE})
    for key, at in positions.items():
        assert fields[key]["xlsx"] == at and fields[key]["export_status"] == "equal"
        assert same(export[at], expected[key]), at
    assert all(not fields[F2 + addr].get("xlsx") for addr in MISSING)

    coordinates = {item["xlsm"] for item in rt["results"]}
    climate = {f"{STATION}{col}{row}" for col in "EF" for row in range(34, 8794)}
    names = coordinates | climate | set(expected) | {GENERAL + "E13"}
    initial, initial_formulas = values(original, names)
    actual, actual_formulas = values(imported, names)
    assert initial_formulas == actual_formulas == coordinates
    assert initial[GENERAL + "E13"] == actual[GENERAL + "E13"] == data["project"]
    for key, v in expected.items():
        assert same(initial[key], v), key
        wanted = v
        if key in changed:
            wanted = 2.0 if key in (F2 + "G6", F2 + "G7") else None
        assert same(actual.get(key), wanted), key
        assert same(fields[key]["received"].get("value"), wanted), key
    assert climate <= initial.keys() and climate <= actual.keys()
    for k in climate:
        assert type(initial[k]) is float and type(actual[k]) is float
        assert math.isfinite(initial[k]) and math.isfinite(actual[k])
    hours = sum(any(abs(initial[k] - actual[k]) > 1e-11
                    for k in (f"{STATION}E{row}", f"{STATION}F{row}")) for row in range(34, 8794))
    assert rt["weather"]["hours"] == 8760
    assert rt["weather"]["profile"]["source"]["station"] == "Bolzano"
    assert rt["weather"]["changed"] == hours == (0 if corrected else 8760)
    for item in rt["results"]:
        for name, book in (("original", initial), ("received", actual)):
            assert item[name]["cache_matches"] is True
            assert same(item[name]["calculated"]["value"], book[item["xlsm"]]), item["id"]
    totals = check_cells(folder)
    if corrected:
        assert totals["received"]["changed"] == 0
    assert list(map(digest, (original, exported, imported))) == pins
    print("BP-F2", variant, "corrected" if corrected else "raw",
          len(expected), len(changed), hours, rt["different"], "OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("variant", choices=("A", "B"))
    for name in ("folder", "original", "exported", "imported"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--corrected", action="store_true")
    check(**vars(parser.parse_args()))
