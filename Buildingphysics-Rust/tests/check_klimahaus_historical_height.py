"""Regressions on synthetic inputs with a deliberately repeated elevation.

Do not use these heights to seed a study. The 1.3.7 example inputs from
before the height correction passed the municipal elevation a second time.
Only a temporary settings file gets those overrides in this test.
"""
import argparse
import json
from math import isclose
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from check_klimahaus_elevation_excel import BP, CASES, read, require_study

DELTA = "Objektdaten - dati dell'oggetto!G18"


def close(actual, expected):
    assert isclose(actual, expected, rel_tol=1.e-9, abs_tol=0.000001), (actual, expected)


def check(name, base):
    for i, folder in enumerate(("V01", "V02")):
        result = read(base / folder / "Statik.json")
        height = 1520 if name == "district" and i else 262
        assert result["elevation"] == {"reference_m": height, "offset_m": height, "building_m": 2 * height}
        assert result["example"] and result["variant"] == "AB"[i]
        assert "height-repeat" in result["issues"] and result["seasonal_sum_ok"]
        audit, values = result["review"], result["values"]
        if name == "sun":
            close(values["heat"], (6026.27707790693, 5238.61512523913)[i])
            close(values["cool"], (2634.16884794813, 2896.58298714302)[i])
            assert values["summer_specific"] == (17, 18)[i]
        elif name == "details":
            close(audit["joints"]["coldest"], -1.9719101123595506)
            sill = next(r for r in audit["joints"]["rows"] if r["id"] == "J-0106")
            # A test certificate valid for the new height cannot be reused.
            assert sill["outcome"] == "review" and "boundaries" in sill["reasons"]
        elif name == "moisture":
            roof = next(e for e in audit["moisture"]["elements"] if e["key"] == ("DA01@1", "DA02@1")[i])
            assert roof["outcome"] == ("met", "failed")[i]
            assert ("remaining" in roof["reasons"]) == bool(i)
            close(roof["years"][-1]["peak"], (3.687798, 60.908338)[i])
            close(roof["years"][-1]["remaining"], (0, 4.851330)[i])
        elif name == "stock":
            close(values["heat"], (8115.09552327885, 7337.40207757251)[i])
            close(values["cool"], (3515.275090, 1736.773577)[i])
        elif name == "renewables":
            close(audit["renewables"]["values"]["CO2!J36"], .79)
            close(audit["renewables"]["values"]["CO2!J39"], (.75, .74)[i])
        elif name == "costs":
            close(audit["economics"]["total"], (101768.34204430383, 117895.40096978101)[i])
        elif name == "cladding":
            close(values["heat"], (4494.616737683076, 5178.602542172648)[i])
            close(values["cool"], (4320.539239051377, 2168.1509181565843)[i])
        elif name == "district":
            totals = [(9745.54987516, 3635.09010343, 657.82461657),
                      (23284.78845001, 34927.18267501, 2794.17461400)]
            rows = audit["district"]["rows"]
            for col, expected in zip("PUX", totals[i], strict=True):
                close(sum(r["values"][col + str(r["row"])] for r in rows if r["row"] in (5, 77)), expected)
        elif name in ("voids", "adjacent", "stairwell", "dormers", "aligned"):
            legacy = {
                "voids": (5804.77737068, 5943.76651099),
                "adjacent": (10678.25513616, 6369.74194865),
                "stairwell": (6699.31517802, 6966.56872769),
                "dormers": (7754.500162748687, 8675.139084263192),
                "aligned": (7583.711243762906, 8402.71463309156),
            }
            close(values["heat"], legacy[name][i])
            if name == "aligned":
                close(values["cool"], (2983.829683496954, 1285.2794964663035)[i])
        else:
            raise ValueError(name)
        print("BP-HISTORICAL-HEIGHT", name, folder, 2 * height, "OK", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("study", type=Path)
    parser.add_argument("--cases", nargs="+", choices=CASES.keys() - {"water"}, default=[k for k in CASES if k not in ("aligned", "dormers", "water")])
    args = parser.parse_args()
    exe = args.executable.resolve(strict=True)
    source = args.study.resolve(strict=True)
    initial = source.read_bytes()
    data = json.loads(initial)["data"]
    for name in args.cases:
        require_study(data, name)
        cfg = read(BP / "Beispiel" / f"KlimaHaus-{CASES[name]}.json")
        for vid, case in cfg["variants"].items():
            if not case.get("example") or case.get("reference"):
                raise ValueError("Unpinned examples only")
            case.setdefault("fields", {})[DELTA] = 1520 if name == "district" and vid == "B" else 262
        with TemporaryDirectory(prefix="kh-historical-") as work:
            folder = Path(work)
            settings, base = folder / "test.json", folder / "result"
            settings.write_text(json.dumps(cfg, ensure_ascii=False), encoding="utf-8")
            cmd = [exe, source, "--kh-settings", settings]
            if name == "district":
                net = Path(os.environ["KIONOV_KH_NETWORK"]).resolve(strict=True)
                cmd += ["--kh-network", "A", net, "72", "100", "12", "--kh-network", "B", net, "5", "1", "20"]
            env = dict(os.environ, KIONOV_BP_HOME=str(folder))
            subprocess.run([*cmd, "--kh-static", base, "--de"], check=True, env=env, timeout=600, cwd=BP)
            check(name, base)
        assert source.read_bytes() == initial


if __name__ == "__main__":
    main()
