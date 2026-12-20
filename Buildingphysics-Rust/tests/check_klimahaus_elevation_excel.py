"""Cross-check synthetic static scenarios at the reference elevation using Excel.
No registered project is touched. Each pair of comparison copies lives only in
the private temporary directory for the duration of its test. Macros stay off.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

BP = Path(__file__).resolve().parents[1]
CASES = {
    "sun": "Sonnenschutz", "details": "Details", "moisture": "Feuchte",
    "stock": "Kennwerte", "renewables": "Erneuerbare", "costs": "Kosten",
    "district": "Fernwaerme", "cladding": "Verkleidungen",
    "voids": "Luftraum", "adjacent": "Nebenraeume", "stairwell": "Treppenraum",
    "dormers": "Dachgauben", "aligned": "Planmasse", "water": "Wassermanagement",
}


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require_study(data, name):
    project = data["project"]
    cases = project["cases"]
    roof = {"aligned": "Dach-2", "water": "Dach-2", "dormers": "Dach-1"}.get(name)
    if (not project.get("sample") or project["uid"] != "DEMO-HUELLE-6"
            or project["site"]["city"] != "Bolzano" or data.get("link")
            or [c["name"] for c in cases] != ["A", "B"]
            or any(c["model"]["revision"] != (roof or "A") for c in cases)
            or any((c.get("kh_static") or {}).get("reference") for c in cases)
            or not roof and any(c.get("kh_static") for c in cases)):
        raise ValueError(f"{name} requires the unpinned synthetic study {roof or 'Haus am Hof'} in Bolzano")


def verify(exe, study, destination, name, template, env):
    options = ["--kh-settings", BP / "Beispiel" / f"KlimaHaus-{CASES[name]}.json"]
    if name == "district":
        network = Path(os.environ["KIONOV_KH_NETWORK"]).resolve(strict=True)
        options += ["--kh-network", "A", network, "72", "100", "12",
                    "--kh-network", "B", network, "5", "1", "20"]
    with TemporaryDirectory(prefix="kh-excel-scenario-") as temp:
        cache = Path(temp)
        private = cache / "local"
        private.mkdir()
        isolated = dict(env, KIONOV_BP_HOME=str(private))
        raw = cache / "design"
        out = destination / name
        language = "--de" if name == "costs" else "--it"

        def run(*cmd):
            result = subprocess.run(cmd, env=isolated, cwd=BP, timeout=600)
            if result.returncode:
                log = private / "Fehler.txt"
                raise RuntimeError(log.read_text("utf-8")[:500] if log.exists() else f"{name} {result.returncode}")

        run(exe, study, *options, "--kh-static", raw, language)
        args = []
        refs = {}
        for i, variant in enumerate("AB", 1):
            folder = f"V{i:02}"
            plan = raw / folder / "Eingabeplan.json"
            metadata = read(plan)
            if (metadata["Variante"] != variant or metadata["Vorlage"].lower() != digest(template)
                    or metadata["Eingaben"]["Objektdaten - dati dell'oggetto!G18"] != 0):
                raise ValueError(f"{name} {variant} is not a reference-elevation scenario")
            trial = cache / folder
            run("pwsh", "-NoProfile", "-NonInteractive", "-File", BP / "KlimaHaus-Statik.ps1",
                "-Vorlage", template, "-Plan", plan, "-PlanSHA256", digest(plan), "-Ausgabe", trial)
            copy = trial / "KIONOV-Entwurf.xlsm"
            args.extend(["--kh-reference", variant, copy])
            refs[variant] = digest(copy)
        run(exe, study, *options, *args, "--kh-static", out, language)
        for i, variant in enumerate("AB", 1):
            folder = f"V{i:02}"
            original = read(raw / folder / "Statik.json")
            current = read(out / folder / "Statik.json")
            report = read(out / folder / "ProCasaClima" / "Abgleich.json")
            expected = 1520 if name == "district" and variant == "B" else 262
            assert current["elevation"] == {"reference_m": expected, "offset_m": 0, "building_m": expected}
            assert current["variant"] == variant and current["example"]
            assert original["values"] == current["values"] and original["months"] == current["months"]
            for key in ("template_sha256", "input_sha256", "model_sha256", "fields"):
                assert original[key] == current[key] == report[key], key
            assert refs[variant] == report["source_sha256"].lower()
            assert report["annual_complete"] and not report["deviations"] and not report["extra"]
            assert all(v["equal"] for v in report["results"])
            water = {"drinking_water", "water_impact", "water_reference",
                     "water_fraction", "water", "water_gain"}
            lifecycle = {"gwp_lifecycle", "icc", "nature_lifecycle"}
            absent = water | lifecycle
            if name == "stairwell":
                absent = water
            if name in ("aligned", "water", "cladding"):
                absent = set()
            if name == "renewables" and variant == "B":
                absent.add("dlh_action")
            assert set(report["missing"]) == absent and len(report["missing"]) == len(absent)
            expected_count = {
                "costs": (2222, 2229), "stock": (2066, 2073), "voids": (2073, 2080),
                "adjacent": (2069, 2082), "stairwell": (1977, 1988), "aligned": (2172, 2179),
                "water": (2172, 2179), "cladding": (2172, 2179),
            }.get(name, (2052, 2059))
            assert len(current["months"]) == 12
            assert len(report["results"]) == expected_count[i - 1] - int("dlh_action" in absent)
            assert not any(v["engine_errors"] for v in current["sections"])
            print("BP-EXCEL-SCENARIO", name, variant, report["fields"], len(report["results"]),
                  "unavailable", len(report["missing"]), "OK", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("study", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--cases", nargs="+", choices=CASES, default=[k for k in CASES if k not in ("aligned", "dormers", "water")])
    args = parser.parse_args()
    if os.name != "nt" or not shutil.which("pwsh"):
        raise RuntimeError("Requires Microsoft Excel and PowerShell 7 on Windows")
    template = Path(os.environ["KIONOV_KH_TEMPLATE"]).resolve(strict=True)
    study = args.study.resolve(strict=True)
    original = digest(template), digest(study)
    data = read(study)["data"]
    for name in args.cases:
        require_study(data, name)
    target = args.destination.resolve()
    target.mkdir(exist_ok=False)
    for name in args.cases:
        verify(args.executable.resolve(strict=True), study, target, name, template, os.environ)
        assert original == (digest(template), digest(study))


if __name__ == "__main__":
    main()
