"""Reconcile per-position linear losses with raw numeric inputs, CSV and PDF."""
import csv
import json
from argparse import ArgumentParser
from collections import Counter, defaultdict
from math import fsum, isclose
from pathlib import Path


def close(got, expected):
    if expected is None:
        assert got is None
    else:
        assert isclose(got, expected, rel_tol=1e-9, abs_tol=1e-7), (got, expected)


def check_pdf(path, raw, with_rows):
    import fitz
    with fitz.open(path) as doc:
        pages = [p for p in doc if any(h in p.get_text() for h in
                 ("Wärmebrückenbilanz", "Bilancio dei ponti termici"))]
        assert pages, path
        page = pages[0]
        text = page.get_text()
        assert "W/K" in text
        if with_rows:
            assert "WB-PT" in text or "calc boden" in text
        # The effective annual value is a result, not a sum of the input rows.
        def printed(value):
            if value is None:
                return "–"
            return f"{value:.3f}".replace(".", ",")

        lines = [" ".join(line.split()) for line in text.splitlines()]
        annual = printed(raw["values"].get("bridges"))
        assert any(f"HWB-Qh!J15 {annual} W/K" in line for line in lines), text[:520]
        balance = raw["review"]["joints"]["balance"]
        amounts = [balance[k] for k in ("exterior_w_k", "ground_w_k") if balance[k] is not None]
        if amounts:
            total = printed(fsum(amounts))
            assert any(f"ψ × L {total} W/K" in line for line in lines), text[:520]
        for post in balance["postings"]:
            if not (post["ground"] and post["agrees"]):
                continue
            row = post["row"]
            matches = [g for g in raw["review"].get("ground", [])
                       if not g["link"]["wall"] and g["link"].get("detail") == row]
            cell = (14, 15, 19, 20, 24, 25, 29, 30).index(row) + 47
            if len(matches) != 1 or not matches[0]["matched"] or matches[0].get("bridge_conductance") is None:
                assert f"WB-PT!G{cell} " not in text
                continue
            reading = matches[0]
            expected = printed(reading["bridge_conductance"])
            assert any(f"WB-PT!G{cell} {expected} W/K" in line for line in lines), text[:520]
        for word in page.get_text("words"):
            assert word[0] >= 0 and word[2] <= page.rect.width + 0.1, word
            assert word[1] >= 0 and word[3] <= page.rect.height + 0.1, word


def check(folder, pdf):
    raw = json.loads((folder / "Statik.json").read_bytes())
    summary = raw["review"].get("joints")
    export = folder / "Waermebrueckenbilanz.csv"
    if not summary or not summary["rows"]:
        assert not export.exists()
        return
    inputs = json.loads((folder / "Eingabeplan.json").read_bytes())["Eingaben"]
    balance = summary["balance"]
    by_row = defaultdict(list)
    origins = Counter()
    missing = 0
    for pos in summary["rows"]:
        source = pos["origin"]
        origins[source] += 1
        if source == "resolved":
            assert pos["resolution"]
        elif pos["psi"] is None or pos["row"] is None or pos["metres"] <= 0:
            missing += 1
        else:
            by_row[pos["ground"], pos["row"]].append(pos)
    assert balance["missing"] == missing
    for key, source in [("assumed", "demo"), ("fallback", "fallback"),
                        ("modeled", "model"), ("omitted", "resolved")]:
        assert balance[key] == origins[source]
    paid = defaultdict(list)
    calibrated = 0
    postings = balance["postings"]
    with export.open(encoding="utf-8-sig", newline="") as stream:
        head, *entries = csv.reader(stream, delimiter=";")
    assert len(head) == 12
    assert len(entries) == len(by_row) + len(balance["unrelated"])
    assert [row[0] for row in entries[len(postings):]] == balance["unrelated"]
    assert {(p["ground"], p["row"]) for p in postings} == by_row.keys()
    for p, line in zip(postings, entries[:len(postings)], strict=True):
        ground, row = p["ground"], p["row"]
        sheet = "calc boden-terr(det)" if ground else "WB-PT"
        m, k = (("L", "K") if ground else ("D", "E"))
        length = inputs.get(f"{sheet}!{m}{row}")
        psi = inputs.get(f"{sheet}!{k}{row}")
        group = by_row[ground, row]
        ids = [q["id"] for q in group]
        assert line[:6] == [sheet, str(row), m + str(row), k + str(row),
                             str(len(ids)), ", ".join(ids)]
        assert ids == p["ids"]
        metres = fsum(q["metres"] for q in group)
        linear = fsum(q["psi"] * q["metres"] for q in group)
        close(p["length_m"], metres)
        close(p["linear_w_k"], linear)
        close(p["input_m"], length)
        close(p["input_psi"], psi)
        assert p["agrees"] and line[11] == "OK"
        close(length, metres)
        close(psi, linear / metres)
        close(length * psi, linear)
        for column, value in enumerate([metres, linear, length, psi, psi * length], start=6):
            close(float(line[column]), value)
        paid[ground].append(psi * length)
        calibrated += len(ids)
    assert calibrated == balance["assigned"]
    assert calibrated + balance["missing"] + balance["omitted"] == len(summary["rows"])
    for ground, field in [(True, "ground_w_k"), (False, "exterior_w_k")]:
        close(balance[field], fsum(paid[ground]) if paid[ground] else None)
    if pdf:
        check_pdf(folder / "Berechnung.pdf", raw, bool(postings))
    print("BP-JOINT-BALANCE", folder.name, calibrated, balance["missing"],
          balance["omitted"], len(postings), balance["exterior_w_k"], balance["ground_w_k"], "OK")


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("calculation", type=Path)
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    folders = sorted(args.calculation.glob("V*/Statik.json"))
    assert folders, args.calculation
    for entry in folders:
        check(entry.parent, args.pdf)
