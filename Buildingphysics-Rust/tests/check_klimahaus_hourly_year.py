"""Exercise UTC end stamps and year selection in the public example, offline."""
import argparse
import csv
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


def fixture(path, gap=False):
    first = dt.datetime(2023, 12, 31, 23)
    count = 2 + 8784 + 8760 + 1
    with path.open("x", encoding="utf-8", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(("time_utc", "temperature_c", "rh_pct", "rain_mm", "wind_ms", "wind_from_deg",
                         "ghi_wm2", "dni_wm2", "dhi_wm2"))
        for i in range(count):
            if gap and i == 6500:
                continue
            t = first + dt.timedelta(hours=i)
            x = (t-dt.timedelta(minutes=30)).year
            writer.writerow((t.isoformat()+"Z", x-2014, 60, 0, 1, 180, 0, 0, 0))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(path, year):
    study = json.loads(path.read_bytes())["data"]
    p = study["project"]
    assert p["sample"] and p["site"]["city"] == "Bolzano"
    w = p["weather"]
    hours = w["hours"]
    assert len(hours) == {2024: 8784, 2025: 8760}[year]
    assert hours[0]["time_utc"] == f"{year}-01-01T01:00:00Z"
    assert hours[-1]["time_utc"] == f"{year+1}-01-01T00:00:00Z"
    assert all(v["temperature_c"] == year-2014 for v in hours)
    assert w["source"] == "Serie Bozen.csv"
    energy = {rec["case"]: rec["result"]["values"] for rec in study["records"]
              if rec["result"]["method"] == "Energy"}
    assert set(energy) == {0, 1}
    for v in energy.values():
        assert v["hours"] == len(hours)
        assert len(v["monthly"]) == 12 and v["monthly"][1]["hours"] == (696 if year == 2024 else 672)
        assert sum(m["hours"] for m in v["monthly"]) == len(hours)
    print("BP-HOURLY-YEAR", year, len(hours), w["digest"], "OK")
    return w["digest"], [c.get("kh_static") for c in p["cases"]]


def main(program, base, generator=None):
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        series = root/"Serie Bozen.csv"
        gap = root/"Luecke.csv"
        fixture(series)
        fixture(gap, True)
        before = {f: digest(f) for f in (base, series, gap)}
        env = dict(os.environ, KIONOV_BP_HOME=str(root/"local"))

        def call(label, year, weather, accepted, extra=("--kh-residential-example",)):
            result = root/(label+".kionovbp")
            cmd = [program, base, *extra, "--kh-weather-year", str(year), weather, "--save", result]
            q = subprocess.run(cmd, env=env, cwd=root, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, timeout=600)
            assert (q.returncode == 0) == accepted, (label, q.stdout[-320:])
            assert result.exists() == accepted, label
            if accepted:
                return verify(result, year)

        leap, a = call("leap", 2024, series, True)
        normal, b = call("normal", 2025, series, True)
        assert leap != normal and a == b and len(a) == 2 and all(a)
        call("before", 2023, series, False)
        call("after", 2026, series, False)
        call("gap", 2024, gap, False)
        call("no-example", 2024, series, False, ())
        call("twice", 2024, series, False, ("--kh-residential-example", "--kh-weather-year", "2025", series))
        if generator:
            home = base.parents[1]
            example = root/"Annual"
            cmd = [generator, example, "--kh-weather-year", "2024", series]
            q = subprocess.run(cmd, env=env, cwd=home, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, timeout=600)
            assert q.returncode == 0, q.stdout[-320:]
            selected, local = verify(example/"Haus-am-Hof.kionovbp", 2024)
            assert local == [None, None]
            assert selected == leap == digest(example/"Bozen-2024-UTC.csv")
            assert (example/"Bilanz").is_dir()
            bad = root/"No-data"
            for y, data in [("2026", series), ("2024", gap)]:
                q = subprocess.run([generator, bad, "--kh-weather-year", y, data], env=env, cwd=home,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=120)
                assert q.returncode != 0 and not bad.exists()
            print("BP-HOURLY-EXAMPLE 1 valid 2 rejected OK")
        assert all(digest(f) == pin for f, pin in before.items())
        print("BP-HOURLY-YEAR 2 valid 5 rejected OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("program", type=Path)
    parser.add_argument("--base", type=Path, default=Path(__file__).resolve().parents[1]/"Beispiel/Bauteile.kionovbp")
    parser.add_argument("--generator", type=Path)
    args = parser.parse_args()
    main(args.program.resolve(), args.base.resolve(), args.generator.resolve() if args.generator else None)
