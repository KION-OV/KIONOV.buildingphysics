"""Keep the cached G16 verdict distinct from the Annex 8 checks."""
import argparse
import csv
import json
from pathlib import Path


def load(path):
    return json.loads(path.read_bytes())


def check(folder, it, pdf, require_cache, home):
    loc = lambda de, other: other if it else de
    count = 0
    for root in sorted(folder.glob("V[0-9][0-9]*")):
        if not (root / "Statik.json").is_file():
            continue
        data = load(root / "Statik.json")
        checks = [q for q in data["review"]["checks"] if q["id"] in ("summer-cooling", "r-cool")]
        assert len(checks) == 1, (root.name, checks)
        item = checks[0]
        section = "5.3" if item["id"] == "r-cool" else "4.5.1"
        assert item["source"] == "1327" and item["section"] == section
        v = data["values"]
        sun = data["review"]["sun"]
        vals = load(root / "Eingabeplan.json")["Eingaben"]
        use = vals["Objektdaten - dati dell'oggetto!I6"]
        assert use in range(1, 17) and use != 4
        limit = 15 if use in (2, 3, 5) else 20
        specific = v["summer_specific"]
        assert sun["limit"] == limit and sun["specific"] == specific
        accepted = specific <= limit
        comparison = f"{specific:g}".replace(".", ",") + (" ≤ " if accepted else " > ") + str(limit) + " kWh/(m²a)"
        assert item["value"] == comparison
        result = item["outcome"]
        if result == "exception":
            assert (sun["cold"] and sun["site_hdd"] > 4000) or (
                not accepted and sun["configured"] and sun["applicable"] == sun["qualified"]
            )
        else:
            assert not sun["cold"]
            assert result == ("met" if accepted else "failed")
        assert v["summer"] in ("Soddisfatto", "Non soddisfatto")
        raw_ok = v["summer"] == "Soddisfatto"
        cache = root / "ProCasaClima/Abgleich.json"
        if require_cache or cache.is_file():
            report = load(cache)
            assert report["input_sha256"] == data["input_sha256"]
            rows = {r["id"]: r for r in report["results"]}
            for key, cell in (("summer", "Zusamm-riepilogo!G16"), ("summer_specific", "KB+Entf-Qc+deum!J45")):
                c = rows[key]
                assert c["cell"] == cell and c["equal"] and c["reference"] == c["local"] == v[key]
        if home:
            assert root.name in ("V01", "V02") and section == "4.5.1"
            assert (specific, raw_ok, result) == ((30, False, "failed") if root.name == "V01" else (16, True, "failed"))
        status = {"met": loc("Eingehalten", "Rispettato"), "failed": loc("Verfehlt", "Non conforme"),
                  "exception": loc("Ausnahme prüfen", "Verificare deroga")}[result]
        with (root / "Regelpruefung.csv").open(encoding="utf-8-sig", newline="") as file:
            csv_item, = [r for r in csv.reader(file, delimiter=";") if r[0] == item["id"]]
        assert csv_item[2:5] == [comparison, status, section] and "1327" in csv_item[5]
        if pdf:
            import fitz
            with fitz.open(root / "Berechnung.pdf") as doc:
                page = " ".join(doc[0].get_text().split())
                actual = loc("erfüllt", "soddisfatto") if raw_ok else loc("nicht erfüllt", "non soddisfatto")
                assert loc("Vorlage G16", "Modello G16") + " · " + actual in page, page[:1200]
                assert loc("Anlage 8", "Allegato 8") + " § " + section + " · " + comparison + " · " + status in page, page[:1200]
                if result == "failed":
                    assert loc("Sonnenschutz", "schermature") in page
        count += 1
        print("BP-COOLING", root.name, section, specific, limit, int(raw_ok), result, "OK")
    assert count == 2, count


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--it", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--with-cache", action="store_true")
    parser.add_argument("--home", action="store_true")
    args = parser.parse_args()
    check(args.folder, args.it, args.pdf, args.with_cache, args.home)
