"""Audit the two hourly controls on the unchanged residential model."""
import argparse
import datetime as dt
import json
import math
from pathlib import Path


def close(x, y):
    return math.isclose(x, y, abs_tol=1e-7, rel_tol=1e-10)


def annual(data, index):
    items = [r for r in data["records"]
             if r["case"] == index and r["result"]["method"] == "Energy"]
    record, = items
    values = record["result"]["values"]
    assert values["hours"] == 8760 and len(values["monthly"]) == 12
    assert len(values["zones"]) == 9
    assert all(len(zone) == values["hours"] for zone in values["zones"])
    assert values["imbalance_wh"] < 1 and values["solar_available"]
    # Rebuild reporting periods at UTC midpoints, independently of the local
    # moments used for the controls. Both variants use one step per hour.
    assert data["project"]["cases"][index].get("energy_steps", 1) == 1
    weather = data["project"]["weather"]["hours"]
    moments = [dt.datetime.fromisoformat(r["time_utc"].replace("Z", "+00:00"))
               - dt.timedelta(minutes=30) for r in weather]
    start = dt.datetime(moments[0].year, 1, 1, 0, 30, tzinfo=dt.timezone.utc)
    assert all(t == start + dt.timedelta(hours=i) for i, t in enumerate(moments))
    series = {k: [] for k in ("heat", "cool", "solar")}
    assert len(moments) == values["hours"]
    for rooms in zip(*values["zones"], strict=True):
        for k, totals in series.items():
            samples = [zone[k] for zone in rooms]
            assert all(math.isfinite(v) and v >= 0 for v in samples)
            totals.append(math.fsum(samples))
    for k in ("heat", "cool"):
        assert close(values[k], math.fsum(series[k]))
        assert close(values["peak_" + k], max(series[k]))
    for month, m in enumerate(values["monthly"], 1):
        inside = [i for i, t in enumerate(moments) if t.month == month]
        assert m["year"] == start.year and m["month"] == month and len(inside) == m["hours"]
        for k, totals in series.items():
            assert close(m[k], math.fsum(totals[i] for i in inside)), (index, month, k)
    return values, record["stamp"]


def check_zone(zone, old, updated, weather, local, profile):
    """Integrate CO2 separately and check the transmitted solar gain hour by hour."""
    assert not (profile.get("summer_shade") or profile.get("summer_night_air"))
    assert 0 < profile["shade"] < 1 and profile["night_air"] > 0
    assert 0 <= profile["start_hour"] < profile["end_hour"] <= 24
    co2, previous = 420., profile["start_t"]
    open_hours = unshaded = 0
    for before, after, row, moment in zip(old, updated, weather, local, strict=True):
        summer = 5 <= moment.month <= 9
        expected = before["solar"] if summer else before["solar"] / (1 - profile["shade"])
        assert close(expected, after["solar"]), (zone["id"], moment, "solar")
        unshaded += not summer and expected > 1e-8
        occupied = profile["start_hour"] <= moment.hour < profile["end_hour"]
        air = profile["air_change"]
        if summer and not occupied and row["temperature_c"] < previous and previous > profile["heat"]:
            air += profile["night_air"]
            open_hours += 1
        factor = math.exp(-air)
        co2 = 420 + (co2 - 420) * factor
        if occupied:
            intake = (1 - factor) / air if air > 1e-9 else 1.
            co2 += profile["occupancy"] * 18000 / zone["volume"] * intake
        assert close(after["co2"], co2), (zone["id"], moment, "CO2")
        previous = after["air"]
    return open_hours, unshaded


def check_year(original, seasonal, series):
    base = json.loads(original.read_bytes())["data"]
    changed = json.loads(seasonal.read_bytes())["data"]
    source, project = base["project"], changed["project"]
    assert len(source["cases"]) == len(project["cases"]) == 2
    assert [c["name"] for c in project["cases"]] == ["A", "B"]
    assert project["sample"] and project["site"]["city"] == "Bolzano"
    assert source["cases"][0] == project["cases"][0]
    assert annual(base, 0) == annual(changed, 0)
    old, old_stamp = annual(base, 1)
    new, new_stamp = annual(changed, 1)
    assert old_stamp != new_stamp
    case = project["cases"][1]
    assert not case.get("per_zone") and case.get("energy_steps", 1) == 1
    assert source["weather"] == project["weather"]
    weather = project["weather"]["hours"]
    assert len(weather) == new["hours"] == 8760
    offset = dt.timedelta(hours=project["site"]["utc_offset"], minutes=-30)
    local = [dt.datetime.fromisoformat(r["time_utc"].replace("Z", "+00:00")) + offset
             for r in weather]
    assert sum(5 <= x.month <= 9 for x in local) == 153 * 24
    assert case["usage"].pop("summer_shade") is True
    assert case["usage"].pop("summer_night_air") is True
    assert source == project, "Unexpected changes outside the two controls"
    counts = [check_zone(z, before, after, weather, local, case["usage"])
              for z, before, after in zip(case["model"]["zones"], old["zones"], new["zones"], strict=True)]
    assert sum(o for o, _ in counts) and sum(s for _, s in counts)
    sensitivity = json.loads(series.read_bytes())
    for i, row in enumerate(sensitivity):
        assert (row["summer_shade"], row["summer_night_air"]) == (bool(i & 1), bool(i & 2))
        assert all(type(row[k]) is bool for k in ("summer_shade", "summer_night_air"))
        assert len(row["monthly"]) == 12
        for expected, month in zip(old["monthly"], row["monthly"], strict=True):
            assert all(expected[k] == month[k] for k in ("year", "month", "hours"))
            assert all(math.isfinite(month[k]) and month[k] >= 0 for k in ("heat", "cool", "solar"))
        for key in ("heat", "cool"):
            assert close(row[key], sum(m[key] for m in row["monthly"]))
    assert len(sensitivity) == 4
    for k in ("heat", "cool"):
        assert close(old[k], sensitivity[0][k]) and close(new[k], sensitivity[3][k])
    assert old["monthly"] == sensitivity[0]["monthly"] and new["monthly"] == sensitivity[3]["monthly"]
    print("BP-SUMMER-AUDIT", len(local) * len(counts), sum(o for o, _ in counts),
          sum(s for _, s in counts), new["heat"], new["cool"], "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("seasonal", type=Path)
    parser.add_argument("series", type=Path)
    args = parser.parse_args()
    check_year(args.original, args.seasonal, args.series)
