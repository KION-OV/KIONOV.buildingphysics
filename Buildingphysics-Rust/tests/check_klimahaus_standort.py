"""Independently verify the local Graun comparison and its weather conversion."""
import argparse
import csv
import datetime as dt
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


COLUMNS = dict(temperature_c="T2M", rh_pct="RH2M", rain_mm="PRECTOTCORR", wind_ms="WS10M",
               wind_from_deg="WD10M", ghi_wm2="ALLSKY_SFC_SW_DWN", dni_wm2="ALLSKY_SFC_SW_DNI",
               dhi_wm2="ALLSKY_SFC_SW_DIFF")
CITY = ("same-city", "different-city")


def load(path):
    return json.loads(path.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_weather(raw, path, study):
    meta = load(path / "Wetterquelle.json")
    assert meta["raw_sha256"] == digest(raw)
    assert meta["station"] == "Curon Venosta" and meta["hourly_comparison"] == "B"
    assert meta["reference_m"] == 1520 and meta["offset_m"] == 0
    assert meta["project_m"] == 1520 and meta["grid_m"] == 2008.4 and meta["height_correction"] is False
    source = load(raw)
    assert meta["header"] == source["header"] and meta["geometry"] == source["geometry"]
    assert meta["header"]["time_standard"] == "UTC" and meta["geometry"]["coordinates"][2] == 2008.4
    hours = source["properties"]["parameter"]
    p = study["project"]
    assert p["site"]["city"] == "Curon Venosta" and p["site"]["country"] == "IT"
    assert p["site"]["lat"] == 46.8078 and p["site"]["lon"] == 10.5422
    assert study["selected"] == 1 and p["sample"] and p["uid"] == "DEMO-HUELLE-6"
    assert len(p["cases"]) == 2 and "2.008,4 m" in p["cases"][1]["kh_static"]["notes"]
    weather = p["weather"]
    data = path / "Graun-NASA-POWER-2022-UTC-2008m_Hotel-1520m.csv"
    assert data.name == weather["source"]
    assert digest(data) == weather["digest"] == meta["csv_sha256"]
    assert len(weather["hours"]) == 8760
    start = dt.datetime(2022, 1, 1, tzinfo=dt.timezone.utc)
    with data.open(encoding="utf-8", newline="") as stream:
        values = csv.DictReader(stream)
        assert values.fieldnames == ["time_utc", *COLUMNS]
        for i, (row, h) in enumerate(zip(values, weather["hours"], strict=True)):
            t = start + dt.timedelta(hours=i)
            key = t.strftime("%Y%m%d%H")
            end = (t + dt.timedelta(hours=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
            assert row["time_utc"] == h["time_utc"] == end
            for field, column in COLUMNS.items():
                value = hours[column][key]
                assert value != meta["header"]["fill_value"]
                assert value == float(row[field]) == h[field], (field, key)
    print("Graun UTC", len(weather["hours"]), "hours", len(COLUMNS) * 8760, "values", weather["digest"])


def verify_static(study, before, after):
    for i, name in enumerate(("V01", "V02")):
        old, new = (root / "Berechnung" / name for root in (before, after))
        baseline, updated = (load(d / "ProCasaClima" / "Abgleich.json") for d in (old, new))
        for key in ["variant", "source_sha256", "input_sha256", "template_sha256", "fields", "results"]:
            assert baseline[key] == updated[key], (name, key)
        assert updated["fields"] == (1035, 1319)[i] and len(updated["results"]) == (2325, 2336)[i]
        assert updated["annual_complete"] and not updated["deviations"]
        assert not updated["missing"] and not updated["extra"] and not updated.get("input_changes")
        a, b = (load(d / "Statik.json") for d in (old, new))
        assert a["values"] == b["values"] and a["months"] == b["months"]
        height = (262, 1520)[i]
        assert a["elevation"] == b["elevation"] == dict(reference_m=height, offset_m=0, building_m=height)
        assert not any(key.startswith("height-") for key in b["issues"])
        assert abs(b["values"]["heat"] - (4304.852668270253, 9756.528574553136)[i]) < 1e-6
        assert abs(b["values"]["cool"] - (5889.390389086645, 839.9456917743521)[i]) < 1e-6
        for d, loc in [(old, CITY[i]), (new, CITY[1-i])]:
            with (d / "Methodenvergleich.csv").open(encoding="utf-8-sig", newline="") as stream:
                header, heat, cool = csv.reader(stream, delimiter=";")
            assert len(header) == 16
            for row in (heat, cool):
                assert row[2] == "8760" and row[3] == row[4] and row[5] and row[12] == loc
                assert row[13] == ("Bolzano", "Curon")[i]
                assert row[10] == updated["source_sha256"]
                if d == new:
                    w = study["project"]["weather"]
                    assert row[11] == w["digest"] and row[14:16] == ["Curon Venosta", w["source"]]
                if loc == "same-city":
                    assert abs(float(row[7].replace(",", ".")) - float(row[5].replace(",", "."))
                               + float(row[4].replace(",", "."))) < 2e-6
                else:
                    assert not row[7] and not row[8]
        print("Graun", name, "Excel", updated["fields"], len(updated["results"]), heat[3:9], cool[3:9])


def rejection_tests(exe, raw, original):
    def run(file, target):
        result = subprocess.run([exe, original, file, target], capture_output=True, timeout=90)
        assert result.returncode != 0 and result.stderr, result.stdout

    original_hash = digest(original)
    raw_hash = digest(raw)
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp) / "study"
        name = Path(tmp) / "wrong.json"
        for key, bad in [
            (["header", "time_standard"], "LST"),
            (["header", "start"], "20210101"),
            (["geometry", "coordinates", 1], 46.5),
            (["geometry", "coordinates", 2], 1520),
            (["parameters", "ALLSKY_SFC_SW_DWN", "units"], "kWh/m2"),
            (["properties", "parameter", "RH2M", "2022060100"], -999),
            (["properties", "parameter", "T2M", "2022123123"], None),
            (["properties", "parameter", "WS10M", "2022030102"], -0.1),
        ]:
            source = load(raw)
            x = source
            for part in key[:-1]:
                x = x[part]
            if bad is None:
                del x[key[-1]]
            else:
                x[key[-1]] = bad
            name.write_text(json.dumps(source), encoding="utf-8")
            run(name, target)
            assert not target.exists(), key
        target.mkdir()
        existing = target / "Graun-Eingaben.kionovbp"
        existing.write_bytes(b"keep")
        run(raw, target)
        assert list(target.iterdir()) == [existing] and existing.read_bytes() == b"keep"
        assert digest(original) == original_hash and digest(raw) == raw_hash
    print("Graun safeguards OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("raw", type=Path)
    parser.add_argument("weather_dir", type=Path)
    parser.add_argument("study", type=Path)
    parser.add_argument("bozen", type=Path)
    parser.add_argument("graun", type=Path)
    parser.add_argument("--generator", nargs=2, type=Path, metavar=("EXE", "INPUT"))
    args = parser.parse_args()
    saved = load(args.study)["data"]
    verify_weather(args.raw, args.weather_dir, saved)
    verify_static(saved, args.bozen, args.graun)
    if args.generator:
        rejection_tests(args.generator[0].resolve(), args.raw, args.generator[1])
