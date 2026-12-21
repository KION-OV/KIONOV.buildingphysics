"""Cross-check --kh-check-export against two separate local --kh-static runs.

Use the same model with blank-template hours and with a pinned station.
The XLSX contains the input records. We verify the hourly data separately
using the original template XML and the installed station CSV.
"""
import argparse
import hashlib
import math
from pathlib import Path

from check_klimahaus_export import check as check_export
from check_klimahaus_outgoing import read_plan, table
from check_klimahaus_return_pair import (
    check_hours, check_sheet_values, read, rows, station_hours,
)


ENERGY = {
    "heat": "kWh/a",
    "cool": "kWh/a",
    "primary": "kWh/a",
    "co2": "kg/a",
    "nonrenewable": "kWh/a",
    "renewable": "kWh/a",
    "cool_total": "kWh/(m²a)",
    "dehumidification": "kWh/(m²a)",
    "pv_used": "kWh/a",
    "pv_export": "kWh/a",
    "pv_coverage": "–",
    "pv_used_share": "–",
}
COSTS = {
    "global_cost": "€",
    "user_cost": "€",
    "global_primary": "kWh/(m²a)",
    "cool_cost": "€/a",
    "aux_cost": "€/a",
    "light_cost": "€/a",
}


def number(n):
    if type(n) in (float, int):
        assert math.isfinite(n)
        return n
    return None


def decimal(text):
    if not text:
        return None
    assert "." not in text and text == text.strip()
    return number(float(text.replace(",", ".")))


def equivalent(a, b):
    if a is None or b is None:
        return a is None and b is None
    return (number(a) is not None and number(b) is not None
            and math.isclose(a, b, rel_tol=1e-12, abs_tol=1e-8))


def validate_row(key, unit, data, line, expected, climate):
    assert set(data) == {"unit", "template", "station", "delta"}
    assert data["unit"] == unit and len(line) == 14 and line[3] == unit
    assert line[1] and line[2] and line[13] == "Nein / No"
    profile = climate["profile"]
    source = profile["source"]
    assert line[7:9] == [source["station"], source["sha256"]]
    assert decimal(line[9]) == profile["correction_m"]
    assert line[10:13] == ["8760", str(climate["changed"]), str(climate["first_hour"] or "")]
    for col, field, target in zip(line[4:7], ["template", "station", "delta"], expected, strict=True):
        assert equivalent(data[field], target) and equivalent(decimal(col), target), (key, field)


def check(directory, xlsx, template, baseline, station=None, unavailable=False):
    """The two independent annual runs must have identical typed inputs."""
    if not __debug__:
        raise RuntimeError("Run this checker without -O")
    raw = template.read_bytes()
    compare = read(directory / "Exportvergleich.json")
    assert hashlib.sha256(raw).hexdigest() == compare["template_sha256"]
    check_export(directory, xlsx, station or baseline)
    first = read(baseline / "Statik.json")
    variant, fields = read_plan(baseline)
    assert first.get("weather") is None
    assert variant == compare["variant"]
    assert read(baseline / "Eingabeplan.json").get("Stundenklima") is None
    for key in ("template_sha256", "input_sha256", "variant"):
        assert first[key] == compare[key], key
    local = compare["local_hourly"]
    assert local["verified_by_xlsx"] is False
    csv_file = directory / "Stundenklima.csv"
    if station is None:
        assert not unavailable
        assert local == {"basis": "template", "verified_by_xlsx": False}
        assert not csv_file.exists()
        print("BP-EXPORT-WEATHER", variant, "template OK")
        return
    other = read(station / "Statik.json")
    assert first["model_sha256"] != other["model_sha256"]
    assert read_plan(station) == (variant, fields)
    assert (baseline / "XLSX-Zuordnung.csv").read_bytes() == (station / "XLSX-Zuordnung.csv").read_bytes()
    assert first["project"] == other["project"]
    profile = other["weather"]
    assert read(station / "Eingabeplan.json")["Stundenklima"] == profile
    if unavailable:
        assert local == {"basis": "unavailable", "verified_by_xlsx": False}
        assert not csv_file.exists()
        try:
            station_hours(template, profile)
        except (OSError, ValueError):
            print("BP-EXPORT-WEATHER", variant, "unavailable OK")
            return
        raise AssertionError("This test expects a missing or changed station file")
    assert local["basis"] == "station"
    climate = local["vs_template"]
    assert climate["profile"] == profile
    check_hours(check_sheet_values(raw, None, "template"), station_hours(template, profile), climate)
    _, _, costs = table(baseline, fields)
    expected = ENERGY | COSTS if costs else ENERGY
    assert local["values"].keys() == expected.keys()
    assert csv_file.read_bytes().startswith(b"\xef\xbb\xbf")
    header, *data = rows(csv_file)
    assert len(header) == 14 and header[0] == "ID" and "XLSX" in header[13]
    lines = {row[0]: row for row in data}
    assert len(data) == len(lines) and lines.keys() == expected.keys()
    for key, unit in expected.items():
        a = number(first["values"].get(key))
        b = number(other["values"].get(key))
        change = None if a is None or b is None else b - a
        validate_row(key, unit, local["values"][key], lines[key], (a, b, change), climate)
    print("BP-EXPORT-WEATHER", variant, climate["changed"], len(expected), "OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("directory", type=Path, help="directory containing Exportvergleich.json")
    cli.add_argument("xlsx", type=Path)
    cli.add_argument("template", type=Path, help="blank 1.3.7 XLSM with the adjacent clima directory")
    cli.add_argument("baseline", type=Path, help="--kh-static variant with template hours")
    cli.add_argument("--station", type=Path, help="--kh-static variant with the selected station")
    cli.add_argument("--unavailable", action="store_true", help="expect missing or changed station file")
    check(**vars(cli.parse_args()))
