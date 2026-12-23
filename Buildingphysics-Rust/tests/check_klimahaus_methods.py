"""Cross-check room and method reports without the spreadsheet evaluator."""
import argparse
import csv
import datetime as dt
import json
import math
from pathlib import Path


def table(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def number(s):
    return float(s.replace(",", "."))


def close(a, b, tol=1e-5):
    return math.isclose(a, b, abs_tol=tol, rel_tol=1e-10)


def compare_methods(base, calc, reference):
    rows = table(base / "Methodenvergleich.csv")
    assert len(rows) == 2
    from_excel = {}
    if reference and reference["annual_complete"] and not reference["extra"] and not reference.get("input_changes"):
        from_excel = {q["id"]: q["reference"] for q in reference["results"]}
    for identifier, row in zip(("heat", "cool"), rows, strict=True):
        assert len(row) in (12, 16, 21) and row[9] == calc["input_sha256"]
        comparable = True
        if len(row) >= 16:
            assert row[12] in {"same-city", "different-city", "unchecked"}
            comparable = row[12] == "same-city"
            assert row[13] == calc["values"].get("climate", "–") or row[12] == "unchecked"
            if not comparable:
                assert not row[7] and not row[8]
        if reference:
            assert row[10] == reference["source_sha256"]
        if identifier in calc["values"]:
            assert close(number(row[3]), calc["values"][identifier])
        if row[2]:
            assert int(row[2]) in (8760, 8784)
            assert math.isfinite(number(row[5]))
        else:
            assert not row[5] and not row[7] and not row[8]
        if from_excel.get(identifier) is None:
            assert not row[4] and not row[6] and not row[7]
            continue
        excel = number(row[4])
        assert close(excel, from_excel[identifier])
        if row[3]:
            assert close(number(row[3]) - excel, number(row[6]))
        if comparable and row[5]:
            assert close(number(row[5]) - excel, number(row[7]))
            if excel > 0.001:
                assert close(number(row[7]) / excel * 100, number(row[8]), 0.002)


def check_schedule(row, usage):
    """Legacy rows end at column 20 and can only describe year-round profiles."""
    keys = ("summer_night_air", "summer_shade")
    if len(row) == 20:
        assert not usage or not any(usage.get(key) for key in keys), "Missing seasonal profile"
        return False
    assert len(row) == 23
    shade = number(row[20])
    assert 0 <= shade <= 100
    assert all(value in ("all", "may_sep") for value in row[21:])
    if usage is not None:
        assert close(shade, 100 * usage["shade"])
        assert [("may_sep" if usage.get(key) else "all") for key in keys] == row[21:]
    return "may_sep" in row[21:]


def assumptions(base, calc, study, verify_pdf):
    """Check zone schedules against source inputs and recompute each hour separately."""
    rows = table(base / "Methodenansaetze.csv")
    zones = table(base / "Methodenzonen.csv")
    header = table(base / "Methodenvergleich.csv")[0]
    keys = ["area", "volume", "people", "vent_heat", "vent_cool", "vent_max",
            "person_hours", "internal", "bridges"]
    assert [r[1] for r in rows] == keys
    counts = [z for z in zones if z[3] == "1"]
    controls = calc["review"].get("production", {}).get("inputs", {})
    data = {k.split("!")[-1]: v for k, v in controls.items() if k.startswith("Objektdaten -")}
    static = [data.get("F10"), data.get("F12"), data.get("F13"),
              calc["values"].get("hv_heat"), calc["values"].get("hv_cool"), None, None, None,
              calc["values"].get("bridges")]
    inactive = ", ".join(str(m["month"]) for m in calc.get("usage", {}).get("months", [])
                         if m["complete"] and (m["count"] == 0 or m["factor"] == 0))
    stamp = rows[0][-1]
    assert len(stamp) == 64
    for row, value in zip(rows, static, strict=True):
        assert len(row) == 16 and row[0] == header[0]
        if isinstance(value, (int, float)):
            assert close(value, number(row[5]))
        else:
            assert not row[5]
        assert int(row[7]) == len(counts) and int(row[8]) == len(zones)
        assert row[11] == ("year" if header[2] else "inputs") and row[12] == inactive
        assert row[13:] == [calc["input_sha256"], calc["model_sha256"], stamp]
    bridge = rows[-1]
    assert bridge[3:5] == ["W/K", "Qh · J15"]
    if verify_pdf:
        import fitz
        with fitz.open(base / "Berechnung.pdf") as book:
            pages = [p.get_text() for p in book if "Methodenansaetze.csv" in p.get_text()]
            assert len(pages) == 1 and "Methodenzonen.csv" in pages[0]
            assert "Qh · J15" in pages[0] and ("Wärmebrücken" in pages[0] or "Ponti termici" in pages[0])
            assert "Nutzung und Lüftung im Vergleich" in pages[0] or "Confronto di uso e ventilazione" in pages[0]
    case = None
    if study:
        idx, case = next((i, c) for i, c in enumerate(study["project"]["cases"])
                         if c["name"] == calc["variant"])
        assert len(zones) == len(case["model"]["zones"])
        # An empty Shell is omitted in the saved project. A populated shell
        # can explicitly exclude individual rooms from the thermal envelope.
        shell = case["model"].get("shell", {})
        unheated = set(shell.get("boundary", {}).get("unheated", []))
        if header[2]:
            assert any(r["case"] == idx and r["stamp"] == stamp and r["result"]["method"] == "Energy"
                       for r in study["records"])
    persons, power, max_vent = [[0.] * 24 for _ in range(3)]
    area = volume = base_h = 0.
    season = False
    assert len(set(map(len, zones))) <= 1
    for i, z in enumerate(zones):
        assert z[0] == header[0] and z[18:20] == [calc["model_sha256"], stamp]
        u = None
        if case:
            room = case["model"]["zones"][i]
            u = case.get("per_zone", {}).get(room["id"], case["usage"])
            regulated = (room["inside"] and not u["free_floating"]
                         and room["id"] not in unheated)
            assert int(z[3]) == regulated
            raw = [room["area"], room["volume"], u["start_hour"], u["end_hour"],
                   u["occupancy"], u["watt_per_m2"], u["air_change"], u["night_air"], 100 * u["recovery"]]
            assert all(close(number(x), y) for x, y in zip(z[4:13], raw, strict=True))
            assert close(number(z[14]), u["heat"]) and close(number(z[15]), u["cool"])
        else:
            raw = list(map(number, z[4:13]))
        limited = check_schedule(z, u)
        if z[3] == "1":
            season |= limited
        size, vol, start, end, occ, watt, air, extra, wrg = raw
        conductance = 0.335 * vol * (1 - wrg / 100)
        gain = 75 * occ + watt * size
        active = (end - start) % 24 or 24
        assert close(number(z[13]), conductance * air, 0.0005)
        assert active == int(z[16]) and close(number(z[17]), gain * active / 1000, 0.0005)
        if z[3] != "1":
            continue
        area += size
        volume += vol
        base_h += conductance * air
        for h in range(24):
            if (h - start) % 24 < active:
                persons[h] += occ
                power[h] += gain
            else:
                max_vent[h] += conductance * extra
    if verify_pdf and counts and len(zones[0]) == 23:
        assert ("Mai–Sep." in pages[0] or "Mag–Set" in pages[0]) == season
    if counts:
        expected = [area, volume, max(persons), base_h, base_h,
                    base_h + max(max_vent), sum(persons), sum(power) / 1000]
        for x, v in zip(rows[:-1], expected, strict=True):
            assert close(number(x[6]), v, 1e-5 if study else 0.002), (x[1], x[6], v)
        if case and not case.get("bridges", {}).get("active"):
            f = case["fabric"]
            if not f["edge_auto"] or f["psi"] == 0:
                # The hourly solver uses the project input, independent of
                # the fallback that the static review may apply to each joint.
                value = f["psi"] * f["psi_length"] + f["chi"]
                assert close(number(bridge[6]), value, 1e-5)
                if isinstance(static[-1], (int, float)) and abs(value - static[-1]) >= .01 and verify_pdf:
                    assert "W/K" in pages[0] and ("ψ" in pages[0] or "Ψ" in pages[0])
        print("BP-METHOD-INPUTS", header[0], len(counts), max(persons), round(base_h, 3), inactive)
    else:
        assert all(not row[6] for row in rows)


def recorded(study, variant):
    """Read the stored hour totals and average the actual UTC end-stamped weather."""
    year = study["project"]["weather"]
    case = next(i for i, x in enumerate(study["project"]["cases"]) if x["name"] == variant)
    energy = next(rec["result"]["values"] for rec in reversed(study["records"])
                  if rec["case"] == case and rec["result"]["method"] == "Energy")
    months = energy["monthly"]
    assert energy["hours"] in (8760, 8784) and len(months) == 12
    begin = dt.datetime(months[0]["year"], 1, 1, tzinfo=dt.timezone.utc)
    assert len(year["hours"]) == energy["hours"]
    samples = [[] for _ in range(12)]
    half = dt.timedelta(minutes=30)
    for i, obs in enumerate(year["hours"], 1):
        end = dt.datetime.fromisoformat(obs["time_utc"].replace("Z", "+00:00"))
        assert begin + dt.timedelta(hours=i) == end
        samples[(end - half).month - 1].append(obs["temperature_c"])
    assert end == begin.replace(year=begin.year + 1)
    for k, (measured, m) in enumerate(zip(samples, months, strict=True), 1):
        assert len(measured) == m["hours"] and m["year"] == begin.year and k == m["month"]
    for key in ["heat", "cool"]:
        assert close(math.fsum(m[key] for m in months), energy[key])
    return months, [math.fsum(t) / len(t) for t in samples], year["digest"]


def monthly(base, calc, reference, study, verify_pdf):
    result = table(base / "Methodenmonate.csv")
    annual = table(base / "Methodenvergleich.csv")
    assert len(result) == 24 and len(annual) == 2
    if study and annual[0][2]:
        months, temperature, digest = recorded(study, calc["variant"])
    valid = (reference and reference["annual_complete"] and not reference["extra"]
             and not reference.get("input_changes")
             and all(reference[q] == calc[q] for q in ["variant", "input_sha256", "model_sha256", "template_sha256"]))
    proof = {r["id"]: r for r in reference["results"]} if valid else {}
    climate = (calc["review"].get("moisture") or {}).get("weather")
    document = None
    if verify_pdf:
        import fitz
        with fitz.open(base / "Berechnung.pdf") as book:
            pages = [p.get_text() for p in book if "Methodenmonate.csv" in p.get_text()]
            if annual[0][2]:
                assert len(pages) == 1
                document = pages[0]
                assert "Statik und Stundenrechnung" in document or "Calcolo statico e orario" in document
            else:
                assert not pages
    for idx, (key, prop, column, first) in enumerate([("heat", "heating", "BB", 17), ("cool", "cooling", "BJ", 68)]):
        total = annual[idx]
        complete = bool(total[2]) and total[12] == "same-city" and calc["seasonal_sum_ok"]
        excel = valid and all(name in proof for name in [key]+[f"{key}-{k:02}" for k in range(1,13)])
        expected = "Excel" if excel else ("Statik" if annual[0][1] == "Heizwärme" else "Statico")
        if not complete or (reference and not excel):
            expected = ""
        entries = result[idx*12:(idx+1)*12]
        for k, row in enumerate(entries, 1):
            assert len(row) == 23 and int(row[2]) == k
            assert row[0] == total[0] and row[19] == total[12] and row[20] == calc["input_sha256"]
            assert row[21] == (reference["source_sha256"] if valid else "") and row[22] == total[11]
            active = (5 <= k <= 9) == (key == "cool")
            assert int(row[3]) == active
            assert row[17] == f"monatliche Berechnung!{column}{first+k-1}"
            assert row[18] == f"monatliche Berechnung!C{157+k}"
            if climate:
                assert close(number(row[15]), climate[k-1][0])
            else:
                assert not row[15]
            local = calc["months"][k-1][prop]
            source = proof.get(f"{key}-{k:02}")
            if source:
                assert source["cell"] == row[17]
            for j, raw in enumerate((local, source and source["reference"])):
                if raw is not None:
                    assert close(number(row[4+j]), raw)
                    assert close(number(row[6+j]), raw if active else 0)
                else:
                    assert not row[4+j] and not row[6+j]
            assert row[11] == expected, (base, k, row[11], expected)
            if total[2]:
                assert int(row[9]) in (672,696,720,744) and math.isfinite(number(row[16]))
                if study:
                    m = months[k-1]
                    assert row[22] == digest and int(row[8]) == m["year"] and int(row[9]) == m["hours"]
                    assert close(number(row[10]), m[key]) and close(number(row[16]), temperature[k-1])
            else:
                assert not any([*row[8:11], row[16]])
            if expected:
                d = number(row[10]) - number(row[7 if excel else 6])
                assert close(number(row[14]), d)
                assert close(number(row[12 if active else 13]), d) and not row[13 if active else 12]
            else:
                assert not any(row[12:15])
        if len(total) == 21:
            assert total[16] == expected
            if not expected:
                assert not any(total[17:])
        if total[2]:
            assert sum(int(row[9]) for row in entries) == int(total[2])
            assert close(sum(number(row[10]) for row in entries), number(total[5]))
        if expected:
            inside, outside, delta = [math.fsum(number(row[j]) for row in entries if row[j]) for j in (12,13,14)]
            assert outside >= 0 and close(delta, inside + outside)
            basis = number(total[4 if excel else 3])
            assert close(delta, number(total[5])-basis)
            if len(total) == 21:
                for j, value in enumerate((inside, outside, delta), 17):
                    assert close(number(total[j]), value)
                raw = proof[key]["reference"] if excel else calc["values"][key]
                if raw > 0:
                    assert close(number(total[20]), 100*delta/raw, 0.000002 + 0.001/raw)
                else:
                    assert not total[20]
            if document:
                for v in (inside, outside, delta):
                    # Rounding from six to two places can differ at half cents.
                    if abs(abs(v)*100 % 1-0.5)>0.001:
                        formatted = f"{v:+.2f}" if abs(v) >= .005 else "0.00"
                        assert formatted.replace(".", ",") in document, formatted
            print("BP-METHOD-MONTHS", calc["variant"], key, expected, round(inside, 3), round(outside, 3), round(delta, 3))


def daylight(base, report):
    import fitz
    rooms = report.get("light_rooms", [])
    if not rooms:
        return
    rows = table(base / "Tageslicht.csv")
    points = iter(table(base / "Tageslichtpunkte.csv"))
    with fitz.open(base / "Berechnung.pdf") as document:
        pages = [p.get_text() for p in document]
    for room, row in zip(rooms, rows, strict=True):
        if room["glass_m2"] is not None:
            assert close(number(row[5]), room["glass_m2"])
            assert close(number(row[6]), 100 * room["glass_m2"] / room["net_m2"])
            if room["wall_m2"]:
                assert close(number(row[7]), 100 * room["glass_m2"] / room["wall_m2"])
        g = room["grid"]
        if not g:
            continue
        data = g["map"]
        cols, lines = data["cols"], data["rows"]
        assert len(data["values"]) == cols * lines
        x0, y0, z0 = g["origin_m"]
        dx, dy = g["span_m"]
        values = []
        for i, v in enumerate(data["values"]):
            if v is None:
                continue
            assert math.isfinite(v) and v >= 0
            values.append(v)
            name, x, y, z, value = next(points)
            assert name == row[1]
            assert close(number(x), x0 + (i % cols + 0.5) * dx / cols)
            assert close(number(y), y0 + (i // cols + 0.5) * dy / lines)
            assert close(number(z), z0 + g["workplane_m"])
            assert close(number(value), v)
        assert len(values) == g["points"] == int(row[12])
        assert close(sum(values) / len(values), number(row[8]))
        assert min(values) == g["low"] and max(values) == g["high"]
        assert any("FLDm" in page and "CIE" in page and "Nature" in page for page in pages)
    assert next(points, None) is None


def r_solar(folder, study):
    """Four-person roof example with both actual Excel imports and second exports."""
    import hashlib

    project = study["project"]
    assert project["sample"] and project["uid"] == "DEMO-HUELLE-6" and not study.get("link")
    assert project["site"]["kind"] == "renovation" and project["site"]["city"] == "Bolzano"
    assert len(project["weather"]["hours"]) == 8760
    assert [c["name"] for c in project["cases"]] == ["A", "B"]
    assert not json.loads((folder / "Pruefstand.json").read_bytes())["approved"]
    for i, case in enumerate(project["cases"]):
        v = case["name"]
        assert len(case["model"]["zones"]) == 9 and not case.get("per_zone")
        usage = case["usage"]
        assert usage["start_hour"] == 8 and usage["end_hour"] == 18
        assert close(9 * usage["occupancy"], 4., 1e-10)
        values = [r["result"]["values"] for r in study["records"]
                  if r["case"] == i and r["result"]["method"] == "Energy"]
        annual, = values
        # The static and the hourly models use different internal profiles and weather.
        assert close(annual["heat"], (5182.17456, 7861.10117)[i], 0.0001)
        assert close(annual["cool"], (4445.88470, 1530.53857)[i], 0.0001)
        static = case["kh_static"]
        assert static["fields"]["Allg. Daten - dati generali!E13"] == "KIONOV Hof R Solar " + v
        assert static["fields"]["Objektdaten - dati dell'oggetto!J6"] is (i == 0)
        assert static["fields"]["Daten-Dati!D22"] == 0.039
        label = f"V{i+1:02}"
        base = folder / "Berechnung" / label
        calc = json.loads((base / "Statik.json").read_bytes())
        ref = json.loads((base / "ProCasaClima" / "Abgleich.json").read_bytes())
        assert calc["project"] == ref["project"] == project["uid"]
        assert calc["variant"] == ref["variant"] == v
        assert calc["issues"] == ["example"] and calc["example"] and calc["seasonal_sum_ok"]
        assert calc["elevation"] == dict(reference_m=262., offset_m=0., building_m=262.)
        assert calc["locality"]["code"] == "BZ" and not calc["locality"]["ambiguous"]
        assert ref["source_sha256"] == static["reference"]["sha256"]
        assert ref["template_sha256"] == static["reference"]["template"] == calc["template_sha256"]
        assert ref["input_sha256"] == static["reference"]["inputs"] == calc["input_sha256"]
        assert ref["model_sha256"] == calc["model_sha256"]
        assert ref["annual_complete"] and not ref["extra"] and not ref.get("input_changes")
        assert ref["fields"] == calc["fields"] == (1051, 1300)[i]
        assert ref["deviations"] == 0 and len(ref["results"]) == (2342, 2349)[i]
        assert all(row["equal"] for row in ref["results"])
        total = ref["cells"]["total"]
        assert total["evaluated"] == 811598 and total["same_errors"] == (64469, 64255)[i]
        assert not any(total[k] for k in ("engine_errors", "missing_formula", "missing_cache",
                                         "additional_formula", "changed"))
        export, = calc["exports"]
        assert export["phase"] == "doc-04" and export["layout"] == "excel"
        assert not export["market_rate_unmapped"] and not export["issue"]
        assert export["different"] == export["unmapped_costs"] == export["unmapped"] == 0
        assert export["errors"] == {"Daten!B402": "#VALUE!"}
        assert export["compared"] + export["type_labels"] == ref["fields"]
        path = folder / "Belege" / label / "BH-001-001.xlsx"
        assert hashlib.sha256(path.read_bytes()).hexdigest() == export["sha256"]
        expected = {"heat": (6560.981942, 7295.532545), "cool": (3858.353535, 1948.781677),
                    "global_cost": (123909.862114, 130599.747658), "nature_score": (378.068632, 280.965331),
                    "icc": (394., 532.), "nature_lifecycle": (394., 532.)}
        excel = {r["id"]: r["reference"] for r in ref["results"]}
        for key, pair in expected.items():
            assert close(calc["values"][key], pair[i]) and close(excel[key], pair[i])
        for key, value in (("rating", "B"), ("climate", "Bolzano"), ("nature_state", "Non soddisfatto"),
                           ("summer", ("Non soddisfatto", "Soddisfatto")[i])):
            assert calc["values"][key] == excel[key] == value
        audit = {q["id"]: q["outcome"] for q in calc["review"]["checks"]}
        assert audit["r-cool"] == ("failed", "met")[i]
        assert audit["nature-products"] == audit["nature-product-bonus"] == "failed"
        if i == 0:
            assert audit["gen-K1-combustion"] == "failed"
        print("BP-R-SOLAR", v, ref["source_sha256"], export["sha256"], "4 8760 811598 OK")


def check(folder, nature=False, study=None, energy_only=False):
    if (folder / "Berechnung").is_dir():
        folder = folder / "Berechnung"
    cases = sorted(p.parent for p in folder.glob("V*/Statik.json"))
    assert cases, "No cases"
    for base in cases:
        calc = json.loads((base / "Statik.json").read_bytes())
        path = base / "ProCasaClima" / "Abgleich.json"
        reference = json.loads(path.read_bytes()) if path.exists() else None
        compare_methods(base, calc, reference)
        assumptions(base, calc, study, not energy_only)
        monthly(base, calc, reference, study, not energy_only)
        if not energy_only:
            daylight(base, calc["review"])
        if nature and base.name == "V02":
            audit = {r["id"]: r["outcome"] for r in calc["review"]["checks"]}
            v = calc["values"]
            assert v["nature_score"] < 250 < v["icc"] == v["nature_lifecycle"]
            assert audit["nature-icc"] == audit["nature-program"] == "failed"
            assert audit["nature-water-days"] == "failed" and audit["nature-water"] == "review"
            assert calc["review"]["water"]["inputs"]["I41"] == 365
            assert audit["nature-vent-13"] == "failed"
            assert len(calc["review"]["light_rooms"]) == 1
            flow=calc['review']['flows'][0]
            assert flow['valid'] and flow['zones']==list(range(1,10))
            assert abs(flow['volume_m3']-439.60)<0.02 and abs(flow['area_m2']-152.77)<0.02
            assert abs(flow['demand_m3h']-flow['volume_m3']*.4)<1e-6
            assert abs(flow['air_change']-140./flow['volume_m3'])<1e-6
            assert audit['nature-air-u1-q']==audit['nature-air-u1-n']=='failed'
            assert audit['nature-vent-allocation-1']=='met' and audit['nature-vent-volume-1']=='review'
            assert (base/'Luftwechsel.csv').is_file()
            assert audit["nature-light-3"] == "met"
            assert audit["nature-radon-zone"] == audit["nature-radon-contact"] == "met"
            assert audit["nature-radon-base"] == audit["nature-radon-slab"] == "review"
            assert audit["nature-radon-project"] == audit["nature-radon-photos"] == "document"
            assert not {"nature-radon-extraction", "nature-radon-basement"} & audit.keys()
            assert reference and len(reference["results"]) >= 153 and reference["deviations"] == 0
    print(f"Methods verified for {len(cases)} cases")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    fixture = parser.add_mutually_exclusive_group()
    fixture.add_argument("--nature", action="store_true", help="Check the original mixed R and Nature test")
    fixture.add_argument("--r-solar", action="store_true", help="Check the four-person R Solar dossier against Excel")
    parser.add_argument("--study", type=Path, help="verify the selected example against the original UTC samples and monthly energy record")
    parser.add_argument("--energy-only", action="store_true", help="skip daylight and PDF checks on a bare Linux system")
    args = parser.parse_args()
    data = json.loads(args.study.read_bytes())["data"] if args.study else None
    if args.r_solar and data is None:
        parser.error("--r-solar requires --study")
    check(args.folder, args.nature, data, args.energy_only)
    if args.r_solar:
        r_solar(args.folder, data)
