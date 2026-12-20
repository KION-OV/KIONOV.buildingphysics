"""Independent envelope and installation checks for the Anlage 8 C scenario."""
import argparse
import csv
import json
import math
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def eq(x, y, tol=1e-7):
    n = float(str(x).replace(",", "."))
    assert math.isclose(n, y, rel_tol=1e-9, abs_tol=tol), (n, y)


def glass_area(width, height, sight):
    return (width-2*sight)*(height-2*sight)


def check(p, variant, pdf):
    s = read(p/"Statik.json")
    e = read(p/"Eingabeplan.json")["Eingaben"]
    rev = s["review"]
    data = rev["stock"]
    assert s["fields"] == [776, 919][variant] and s["seasonal_sum_ok"]
    assert set(s["issues"]) == {"example", "geometry-slab-difference"}
    assert s["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
    eq(s["values"]["heat"], [7036.937736183334, 6359.39272885374][variant])
    eq(s["values"]["cool"], [4397.528873520876, 2401.3745074966805][variant], .000001)
    status = {c["id"]: c["outcome"] for c in rev["checks"]}
    values = rows(p/"Bauteilkennwerte.csv")
    insulation = rows(p/"Bestandsdaemmung.csv")
    assert len(insulation) == 2-variant
    assert len(values) == 12 and len(data) == 5
    main, wood, door, window, single = data
    assert main["input"]["targets"] == ["W-2", "W-3"]
    assert ("1979" in main["notes"]) == (variant == 0)
    assert ("stock-01-thickness" in status) == (variant == 0)
    assert status["stock-02-audit"] == "document"
    if not variant:
        outer, = main["insulation"]
        assert outer["measured"] and outer["status"] == "met"
        eq(outer["mm"], 160)
        assert outer["limits_mm"] == [80]*2
    cap, = wood["insulation"]
    eq(cap["mm"], 60)
    assert cap["limits_mm"] == [[60]*2, [80]*2][variant]
    assert not cap["measured"] and cap["status"] == "met"
    eq(insulation[-1][4], 60)
    eq(insulation[-1][5], [60, 80][variant])
    assert len({q["revision"] for q in data}) == 5
    assert door["input"]["targets"] == ["T-13"]
    assert window["input"]["targets"] == ["F-20", "F-22"]
    assert single["input"]["targets"] == ["F-54"]
    brick, wool = [(0.37, 0.045), (0.18, 0.034)][variant]
    ud = [2.8, 1.1][variant]
    first = [(2.4, .60, 3.6), (1., .50, 2.)][variant]
    last = [(2.3, .65, 1.8), (1.7, .60, 1.2)][variant]
    expected = [[1., wool, brick], [.045, .038], [ud], first, last]
    checks = 0
    for i, (q, reference) in enumerate(zip(data, expected, strict=True), 1):
        assert status[f"stock-{i:02}-source"] == "document"
        assert q["outcome"] == ("review" if i == 1 and not variant else "met")
        for change, x in zip(q["changes"], reference, strict=True):
            eq(change["after"], x)
            cell, = change["cells"]
            eq(e[cell], x)
            csv_row, = [v for v in values if v[2] == q["revision"] and v[12] == cell]
            assert csv_row[0] == f"C-{i:02}" and csv_row[4] == change["table"]
            eq(csv_row[10], change["before"])
            eq(csv_row[11], x)
            checks += 1
    # Compute U independently of the model's material and opening lookups.
    opaque = 1/(.13+.010+.160/wool+.175/brick+.015/.70+.04)
    transfers = {v["link"]["key"]: v for v in rev["transfers"]}
    eq(transfers["T-13"]["u"], ud)
    eq(transfers["F-20"]["wall_u"], round(opaque, 3))
    assert transfers["F-23"]["link"]["product"] == "FE01@1"
    for key, frame, psi, props, product in [
            ("F-20", .095, .038, first, window), ("F-22", .095, .038, first, window),
            ("F-54", .110, .042, last, single)]:
        row = transfers[key]
        link = row["link"]
        assert row["matched"] and link["product"] == product["revision"] and not link["declared"]
        w, h = link["width"], link["height"]
        pane = glass_area(w, h, frame)
        eq(row["glass"], pane)
        h_window = pane*props[0]+(w*h-pane)*props[2]+2*(w+h-4*frame)*psi
        eq(row["u"], h_window/(w*h))
        eq(row["transmission"], h_window)
    if pdf:
        import fitz
        with fitz.open(p/"Berechnung.pdf") as doc:
            pages = [page.get_text() for page in doc]
        report = "\n".join(pages)
        assert "Anhang C   /" in report or "Allegato C   /" in report
        assert all(q["revision"] in report for q in data)
        assert "C-05" in report and "F-54" in report and "C2" in report
        assert all(q["changes"][0]["cells"][0] in report for q in data)
    print(f"BP-STOCK {p.name} {checks} fields, U {opaque:.7f}, {len(insulation)} limits")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("calculation", type=Path)
    parser.add_argument("--pdf", action="store_true", help="Also read the report using PyMuPDF")
    args = parser.parse_args()
    for v in range(2):
        check(args.calculation/f"V0{v+1}", v, args.pdf)
