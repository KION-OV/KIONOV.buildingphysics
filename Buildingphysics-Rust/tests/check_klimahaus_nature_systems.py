"""Cross-check the synthetic Nature systems study against its source study.

The optional Excel checks require local, separately calculated 1.3.7 copies.
No reference workbooks, hourly weather or reports are part of the repository.
"""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path

from check_klimahaus_production import excel, limits


def load(path):
    return json.loads(path.read_bytes())


def same(a, b):
    assert math.isclose(a, b, rel_tol=1e-10, abs_tol=1e-7), (a, b)


def ventilation(path, row, pdf):
    flow = row["flow"]
    volume = row["volume"]
    same(volume, 439.6031)
    target = .4 * volume
    gap = max(0., target - flow)
    assert row["kind"] == "central" and row["count"] == 1
    assert row["reference"] == 210 and row["maximum"] == 300
    assert row["reference"] <= .7 * row["maximum"]
    trial = math.ceil(target) if gap else None
    scale = row["nature"]
    same(scale["minimum"], target)
    same(scale["shortfall"], gap)
    assert scale["effective_reference"] == 210
    assert scale["trial_gross"] == trial
    with (path / "Lueftungsgeraete.csv").open(encoding="utf-8-sig", newline="") as src:
        head, line = csv.reader(src, delimiter=";")
    assert len(head) == len(line) == 24, "Missing Nature ventilation inputs"
    assert line[0] == "V1"
    for idx, value in [(6, flow), (7, volume), (20, target), (21, gap), (22, 210), (23, trial)]:
        if value is None:
            assert not line[idx]
        else:
            same(float(line[idx].replace(",", ".")), value)
    if pdf:
        import fitz
        with fitz.open(path / "Berechnung.pdf") as book:
            pages = [p for p in book if "Nature 4.1" in p.get_text() and "175,841" in p.get_text()]
            assert len(pages) == 1
            text = " ".join(pages[0].get_text().split())
            trial_labels = ("Rechenprobe Zuluft", "Prova di immissione")
            assert any(s in text for s in trial_labels) == bool(trial)
            if trial:
                assert any(f"{s} {trial} m³/h" in text for s in trial_labels)
            assert all(pages[0].rect.contains(fitz.Rect(*b[:4])) for b in pages[0].get_text("blocks"))


def evidence(path, x, folder, count):
    ref = load(path / "ProCasaClima/Abgleich.json")
    book = folder / path.name / "KIONOV-Entwurf.xlsm"
    assert ref["source_sha256"] == hashlib.sha256(book.read_bytes()).hexdigest()
    for name in ("model_sha256", "input_sha256", "template_sha256", "variant"):
        assert ref[name] == x[name]
    assert ref["annual_complete"] and not ref["extra"] and not ref["deviations"]
    assert not ref["missing"] and len(ref["results"]) == count
    assert all(r["equal"] for r in ref["results"])
    assert ref["weather"]["hours"] == 8760 and not ref["weather"]["changed"]
    cells = ref["cells"]["total"]
    assert cells["evaluated"] == 811598 and not cells["changed"] and not cells["engine_errors"]
    excel(book, ref, x["review"]["production"])


def classes(path, data):
    import fitz
    with fitz.open(path / "Berechnung.pdf") as book:
        lines = book[0].get_text().splitlines()
        label, winter = (("Rechenklasse", "Heizwärmeklasse") if "Rechenklasse" in lines
                         else ("Classe di calcolo", "Classe invernale"))
        values = data["values"]
        paired = (path / "ProCasaClima/Abgleich.json").is_file()
        a, b = values["rating"], values["winter_class"]
        i = lines.index(label)
        assert lines[i:i + 8] == [
            label, a, a if paired else "–", "–", winter, b, b if paired else "–", "–"
        ], lines[i:i + 8]


def audit(folder, b, options):
    key = "V02" if b else "V01"
    path = folder / key
    x = load(path / "Statik.json")
    plan = load(path / "Eingabeplan.json")
    fields = plan["Eingaben"]
    rev = x["review"]
    row, = rev["mechanical"]["rows"]
    assert x["example"] and x["variant"] == ("B" if b else "A")
    assert x["values"]["rating"] == ("A" if b else "B")
    assert x["values"]["winter_class"] == "B"
    if options.pdf:
        classes(path, x)
    assert not x["errors"] and set(x["issues"]) == {"example", "contour"}
    assert fields["Allg. Daten - dati generali!E13"] == "KIONOV Hof Technik " + x["variant"]
    assert fields["Lüftung - ventilazione!G13"] == row["flow"] == (176 if b else 160)
    assert fields["Lüftung - ventilazione!G18"] == row["volume"]
    assert plan["Stundenklima"]["source"]["station"] == "Bolzano"
    ventilation(path, row, options.pdf)
    prod = rev["production"]
    limits(path, prod, options.pdf)
    assert prod["values"]["monatliche Berechnung!QH170"] == 0
    assert prod["values"]["monatliche Berechnung!QH188"] == 0
    pv = rev["solar"]
    panels = pv["layout"]["fields"]
    assert [r["count"] for r in panels] == ([14, 1] if b else [10])
    assert all(r["installation"] == "met" for r in panels)
    km = .4 * sum(r["count"] for r in panels)
    same(fields["Solaranlage - Impianti solari!G42"], km)
    same(fields["Investition-Investimento!G154"], km)
    nature, = [v for v in pv["limits"] if v["nature"]]
    same(nature["required"], pv["layout"]["footprint"] * .06)
    assert (km >= nature["required"]) == b
    outcomes = {v["id"]: v["outcome"] for v in rev["checks"]}
    assert outcomes["nature-vent-13"] == outcomes["nature-pv"] == ("met" if b else "failed")
    assert outcomes["nature-icc"] == "missing" and outcomes["nature-water"] == "review"
    assert not rev["water"]["confirmed"]
    assert x["values"]["icc"] == (514 if b else 389)
    assert x["values"]["nature_bonus"] == 0
    assert x["values"]["nature_state"] == "Non soddisfatto"
    same(x["values"]["water_fraction"], .63 if b else .53)
    if b:
        assert "failed" not in outcomes.values()
        assert "missing" in outcomes.values() and "document" in outcomes.values()
        assert fields["Kühlanlagen - Raffrescamento!J42"] == 2.07
        need = prod["values"]["monatliche Berechnung!OV162"]
        yield_per_kw = prod["limits"]["N162"] * prod["limits"]["OX162"]
        assert 2.06 * yield_per_kw < need <= 2.07 * yield_per_kw
        same(need - 2.06 * yield_per_kw, .04901482165)
    if options.excel:
        evidence(path, x, options.excel, 2194 if b else 2186)
    if options.baseline:
        original = options.baseline / key
        old_plan = load(original / "Eingabeplan.json")
        old = load(original / "Statik.json")
        old_fields = old_plan["Eingaben"]
        changed = {k for k in set(fields) | set(old_fields) if fields.get(k) != old_fields.get(k)}
        expected = {"Allg. Daten - dati generali!E13"}
        if b:
            expected.update({
                "Lüftung - ventilazione!G13", "Solaranlage - Impianti solari!G40",
                "Solaranlage - Impianti solari!G42", "Investition-Investimento!G154",
                "Kühlanlagen - Raffrescamento!J42",
            })
            same(rev["economics"]["initial"] - old["review"]["economics"]["initial"], 480.)
        else:
            assert old["values"] == x["values"]
        assert expected == changed, changed
        assert old_plan["Stundenklima"] == plan["Stundenklima"]
        assert panels[0] == old["review"]["solar"]["layout"]["fields"][0]
        for k in ("icc", "water_fraction", "gwp_lifecycle", "drinking_water"):
            assert old["values"][k] == x["values"][k]
    print("BP-NATURE-SYSTEMS", key, km, row["flow"], x["values"]["primary"], Counter(outcomes.values()))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", type=Path)
    args = parser.parse_args()
    for b in (False, True):
        audit(args.folder, b, args)


if __name__ == "__main__":
    main()
