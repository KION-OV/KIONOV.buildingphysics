"""Non-residential DHW and service profiles tested on the synthetic Haus am Hof.

Combine the demonstration assumptions. The licensed district-heating and
ventilation catalogues are selected separately by the native CLI.
"""
import argparse
import calendar
import copy
import json
from pathlib import Path

OBJECT = "Objektdaten - dati dell'oggetto!"
ACTIVITY = "Wasseranlagen-ACS!L8"
OTHER = {
    "Bildung": [(5, 2, 12, "Kindergarten / Scuola dell’infanzia"), (8, 2, 12, "Krankenhaus / Ospedale")],
    "Freizeit": [(11, 1, 12, "Restaurant / Ristorante"), (14, 1, 4, "Sporthalle / Palestra")],
}


def generate(mode):
    from check_klimahaus_combination import example, generate as roof

    if mode == "Beispiel":
        return example("Kraft-Waerme")
    if mode == "Hoehe":
        settings = generate("Netz")
        for case, data in settings["variants"].items():
            h = 262 if case == "A" else 1520
            data["fields"][OBJECT + "G18"] = 0
            data["fields"]["Allg. Daten - dati generali!E13"] = "KIONOV Hof Hoehe Solar " + case
            data["notes"] += (f" Gebäude auf Bezugshöhe {h} m, Differenz 0 m."
                              f" / Edificio alla quota di riferimento di {h} m, differenza 0 m.")
        return settings
    if mode in OTHER:
        settings = generate("KWK")
        for case, (kind, activity, count, label) in zip("AB", OTHER[mode]):
            data = settings["variants"][case]
            fields = data["fields"]
            for key in list(fields):
                if key.startswith("Wkw-idrico!") or key in [OBJECT + "G" + str(k) for k in range(39, 51)]:
                    del fields[key]
            fields["Allg. Daten - dati generali!E13"] = "KIONOV Hof " + mode + " Solar " + case
            fields[OBJECT + "I6"] = kind
            fields[OBJECT + "F13"] = 12
            fields[ACTIVITY] = activity
            for index in range(12):
                fields[f"{OBJECT}F{39 + index}"] = 0 if kind == 5 and index == 6 else count
                if kind == 11:
                    fields[f"{OBJECT}G{39 + index}"] = 1.5
            data["notes"] = (label + ". Fiktive Monatsnutzung mit 12 Personen. Nur zur Prüfung der Warmwasserberechnung. "
                             "Keine Nature-Wasserbilanz. / Uso ipotetico con 12 persone. Solo per la prova ACS. "
                             "Bilancio idrico Nature escluso.")
        return settings
    assert mode in ("Netz", "KWK")
    settings = example("Kraft-Waerme")
    district = example("Fernwaerme")
    air = example("Lueftung")
    panels = roof("Nature")
    for case, data in settings["variants"].items():
        fields = data["fields"]
        for key in list(fields):
            if key.startswith("Solaranlage - ") or (mode == "Netz" and key.startswith(("Heizanlagen - ", "Kühlanlagen - "))):
                del fields[key]
        source = panels["variants"][case]
        for key in ("solar", "gauge", "north_confirmed", "surfaces_confirmed", "environment", "dormers"):
            if key in source:
                data[key] = copy.deepcopy(source[key])
        for key, value in source["fields"].items():
            if key.startswith(("Solaranlage - ", "Daten-Dati!", "Investition-", "Betrieb-")) or key == "Heizanlagen - Riscaldamento!L7":
                if value == "Wärmepumpe / Pompa di calore":
                    if mode == "Netz":
                        value = "Fernwärme / Teleriscaldamento"
                    elif case == "A":
                        value = "BHKW + WP / CHP + PDC"
                if mode == "KWK" and case == "B" and value == "Kühlung / Raffrescamento":
                    value = "Absorption + KWK / Assorbimento + CHP"
                fields[key] = value
        data["audit"]["products"] = copy.deepcopy(source["audit"]["products"])
        if case == "B":
            # 12 guest and staff beds. In the CHP test an entire month is
            # closed. Keep the independent water profile consistent as well.
            percent = ([75] * 12 if mode == "Netz" else
                       [55, 80, 80, 40, 70, 80, 95, 95, 90, 65, 0, 85])
            days = [calendar.monthrange(2026, m)[1] for m in range(1, 13)]
            for index, value in enumerate(percent):
                fields[f"Objektdaten - dati dell'oggetto!F{39 + index}"] = 12
                fields[f"Objektdaten - dati dell'oggetto!G{39 + index}"] = value / 100
            fields["Wasseranlagen-ACS!L8"] = 3
            fields["Wkw-idrico!I41"] = sum(n for n, p in zip(days, percent) if p)
            fields["Wkw-idrico!I42"] = sum(n * p for n, p in zip(days, percent)) / (100 * fields["Wkw-idrico!I41"])
            if mode == "KWK":
                data["notes"] = data["notes"].split("Wasserprofil")[0].strip()
        ventilation = air["variants"][case]
        data["audit"]["mechanical"] = copy.deepcopy(ventilation["audit"]["mechanical"])
        fields.update({k: v for k, v in ventilation["fields"].items() if k.startswith("Lüftung")})
        if mode == "Netz":
            fields.update(district["variants"][case]["fields"])
            fields.update({k: v for k, v in example("Kraft-Waerme")["variants"]["A"]["fields"].items()
                           if k.startswith("Kühlanlagen - ")})
            data["notes"] = district["variants"][case]["notes"]
        fields["Allg. Daten - dati generali!E13"] = "KIONOV Hof " + mode + " Solar " + case
        data["notes"] += (" Büro mit 8 Personen. / Ufficio con 8 persone." if case == "A" else
                          " Hotel mit 12 Betten, drei Sterne ohne Wäscherei. / Albergo con 12 letti, tre stelle senza lavanderia.")
        if case == "B":
            data["notes"] += (" 75 % ganzjährig. / 75 % tutto l’anno." if mode == "Netz" else
                              " Saisonprofil, November geschlossen. / Profilo stagionale, chiuso a novembre.")
        data["notes"] += (" Fiktive PV und Solarthermie, Lüftung und Kosten über 30 Jahre. Keine Anlagenfreigabe."
                          " / FV e solare termico, ventilazione e costi ipotetici su 30 anni. Nessuna approvazione.")
    return settings



def check(mode, base, sheet=None, pdf=False):
    import csv
    import math

    def close(a, b):
        assert math.isclose(a, b, rel_tol=1e-8, abs_tol=1e-7), (a, b)

    def number(value):
        return float(value.replace(",", "."))

    if (base / "Berechnung").is_dir():
        base /= "Berechnung"
    for idx, key in enumerate(("V01", "V02")):
        path = base / key
        static = json.loads((path / "Statik.json").read_bytes())
        assert static["project"] == "DEMO-HUELLE-6"
        fields = json.loads((path / "Eingabeplan.json").read_bytes())["Eingaben"]
        if mode in ("Hoehe", "Netz"):
            h = (262, 1520)[idx]
            assert static["elevation"] == {"reference_m": h, "offset_m": 0, "building_m": h}
            assert fields[OBJECT + "G18"] == 0
            assert fields["Allg. Daten - dati generali!E13"] == f"KIONOV Hof {mode} Solar {'AB'[idx]}"
        assert static["variant"] == "AB"[idx]
        assert not any(i.startswith("usage-") or i == "annual-incomplete" for i in static["issues"]), static["issues"]
        k = fields[OBJECT + "I6"]
        profile = static.get("usage")
        year = static["values"]["hot_water"]
        expected = [324.18685137222224, 5729.5875][idx]
        if mode in OTHER:
            use, activity, count, _ = OTHER[mode][idx]
            assert k == use and profile["activity"] == activity
            assert profile["kind"] == {5: "school", 8: "hospital", 11: "catering", 14: "sport"}[use]
            expected = {5: 1018.5933333333334 * 334 / 365, 8: 10185.933333333334,
                        11: 12414.10625, 14: 6366.208333333333 / 3}[use]
        else:
            assert k == (1, 6)[idx]
            if mode == "KWK" and idx:
                expected = 5323.5455
            if idx:
                assert profile["kind"] == "hotel" and profile["activity"] == 3
        close(year, expected)
        close(year, sum(m["hot_water"] for m in static["months"]))
        file = path / "Monatsnutzung.csv"
        if k == 1:
            assert not profile and not file.exists()
        else:
            assert profile["sum_ok"] and not profile["missing"]
            assert profile["activity"] == fields[ACTIVITY]
            close(profile["hot_water"], year)
            with file.open(encoding="utf-8-sig", newline="") as stream:
                rows = list(csv.reader(stream, delimiter=";"))[1:]
            assert len(profile["months"]) == len(rows) == 12
            for i, (entry, output) in enumerate(zip(profile["months"], rows)):
                assert i + 1 == entry["month"] == int(output[2]) and entry["complete"]
                assert entry["count"] == fields[f"{OBJECT}F{39 + i}"] == number(output[3])
                assert entry["count"] == (0 if k == 5 and i == 6 else 4 if k == 14 else 12)
                if k in (6, 11):
                    close(entry["factor"], fields[f"{OBJECT}G{39 + i}"])
                    close(entry["factor"], number(output[4]) / (100 if k == 6 else 1))
                else:
                    assert entry["factor"] is None and not output[4]
                assert output[6] == output[7] and output[6] in ("Ja", "Sì")
                assert output[8:11] == [str(int(k)), str(profile["activity"]), static["input_sha256"]]
                close(entry["hot_water"], static["months"][i]["hot_water"])
                assert abs(entry["hot_water"] - number(output[5])) < 0.000001
                closed = (mode == "KWK" and i == 10) or (k == 5 and i == 6)
                assert closed == (entry["hot_water"] == 0)
            if pdf:
                import fitz
                with fitz.open(path / "Berechnung.pdf") as book:
                    pages = [page.get_text() for page in book if "H158" in page.get_text() and "F39" in page.get_text()]
                    assert len(pages) == 1
                    assert "I10" in pages[0] and "L8" in pages[0] and "kWh" in pages[0]
                    assert f"{year:.2f}".replace(".", ",") in pages[0].replace(" ", "").replace(".", ""), pages[0]
        if sheet:
            from check_klimahaus_production import excel
            report = json.loads((path / "ProCasaClima/Abgleich.json").read_bytes())
            assert report["input_sha256"] == static["input_sha256"]
            assert report["variant"] == static["variant"]
            expected_open = ({"drinking_water", "water_impact", "water_reference", "water_fraction", "water", "water_gain"}
                             if mode in OTHER else set())
            assert set(report["missing"]) == expected_open
            assert not report.get("input_changes") and all(r["equal"] for r in report["results"])
            inputs = {OBJECT + "I6": k}
            if profile:
                inputs[ACTIVITY] = fields[ACTIVITY]
                for i in range(39, 51):
                    for col in ("FG" if k in (6, 11) else "F"):
                        label = f"{OBJECT}{col}{i}"
                        inputs[label] = fields[label]
            values = {"Wasseranlagen-ACS!I10": year}
            for i, m in enumerate(static["months"]):
                values[f"monatliche Berechnung!H{158 + i}"] = m["hot_water"]
            excel(sheet / key / "KIONOV-Entwurf.xlsm", report, {"inputs": inputs, "values": values})
        print("BP-PROFILE", mode, key, k, year)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=("Beispiel", "KWK", "Netz", "Hoehe", *OTHER))
    parser.add_argument("folder", type=Path)
    parser.add_argument("--generate", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", type=Path)
    args = parser.parse_args()
    if args.generate:
        data = generate(args.mode)
        with args.folder.open("x", encoding="utf-8") as file:
            json.dump(data, file, ensure_ascii=False, indent=2)
    else:
        check(args.mode, args.folder, args.excel, args.pdf)


if __name__ == "__main__":
    main()
