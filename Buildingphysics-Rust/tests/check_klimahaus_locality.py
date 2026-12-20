"""Exercise the Italian controls on two detached cases with a known project site."""
import argparse
import csv
import json
import math
from pathlib import Path

OBJ = "Objektdaten - dati dell'oggetto!"
# template indices for I15, I16, I17, expected J17, province, F18 and G18
PAIRS = {
    "samone": [(1, 97, 235, "Samone", "TO", 247, 0), (1, 99, 162, "Samone", "TN", 673, 0)],
    "regions": [(2, None, 9, "Bolzano", "BZ", 262, -100.5), (3, None, 203, "Trieste", "TS", 2, 5)],
    "corvara": [(1, 72, 16, "Corvara", "PE", 625, -10), (2, None, 15, "Corvara", "BZ", 1568, 15)],
    "accent": [(1, 27, 27, "Cagno", "CO", 405, 20), (1, 99, 28, "Cagnò", "TN", 663, -20)],
    "low": [(1, 86, 16, "Contarina", "RO", -1, 0), (3, None, 4, "Andreis", "PN", 455, 30)],
}


def prepare(mode, output):
    cfg = {"version": "1.3.7", "project": "DEMO-HUELLE-6", "variants": {}}
    for letter, (group, province, town, _, code, _, offset) in zip("AB", PAIRS[mode], strict=True):
        fields = {OBJ + "I15": group, OBJ + "I16": province, OBJ + "I17": town, OBJ + "G18": offset}
        cfg["variants"][letter] = {"example": True, "fields": fields, "notes": f"Test {mode} · {code}"}
    with output.open("x", encoding="utf-8") as file:
        json.dump(cfg, file, ensure_ascii=False)


def check(mode, root, pdf):
    for i, (group, province, town, name, code, base, offset) in enumerate(PAIRS[mode], start=1):
        p = root / f"V{i:02}"
        data = json.loads((p / "Statik.json").read_bytes())
        fields = json.loads((p / "Eingabeplan.json").read_bytes())["Eingaben"]
        place = data["locality"]
        expected = (group, province, town)
        assert tuple(fields.get(OBJ + k) for k in ("I15", "I16", "I17")) == expected
        assert tuple(place[k] for k in ("group", "province_index", "town_index")) == expected
        assert place["code"] == code and place["province"]
        assert place["ambiguous"] == (mode in ("corvara", "samone"))
        assert "climate-selection" not in data["issues"] and data["seasonal_sum_ok"]
        values = data["values"]
        assert values["climate"] == name and values["height"] == base
        assert fields[OBJ + "G18"] == offset
        assert data["elevation"] == dict(reference_m=base, offset_m=offset, building_m=base + offset)
        for metric in ("heat", "cool"):
            assert math.isfinite(values[metric]) and values[metric] >= 0
        if mode == "samone":
            assert values["zone"] == ("E" if code == "TO" else "F")
        label = f"{name} · {code}"
        scope = [q for q in data["review"]["checks"] if q["id"] == "scope"]
        assert data["review"]["climate_group"] == group
        if group == 2:
            assert not scope
        else:
            assert len(scope) == 1 and scope[0]["outcome"] == "review"
            assert scope[0]["value"] == label
        with (p / "Methodenvergleich.csv").open(encoding="utf-8-sig", newline="") as stream:
            rows = list(csv.reader(stream, delimiter=";"))[1:]
        assert len(rows) == 2
        for row in rows:
            assert row[13:15] == [name, "Bolzano"]
            if name == "Bolzano":
                assert row[12] == "same-city"
            else:
                assert row[12] == "different-city" and not row[7] and not row[8]
        if pdf:
            import fitz
            with fitz.open(p / "Berechnung.pdf") as doc:
                assert label in " ".join(doc[0].get_text().split()), (mode, label)
        print("BP-PLACE", code, group, town, base, base + offset, "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=PAIRS)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--preset", type=Path)
    action.add_argument("--result", type=Path)
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    if args.preset:
        prepare(args.mode, args.preset)
    else:
        check(args.mode, args.result, args.pdf)
