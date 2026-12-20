"""Cross-check both district-heating scenarios against the unmodified agency ZIP."""
import argparse
import csv
import hashlib
import io
import json
import math
from pathlib import Path
import xml.etree.ElementTree as ET
from zipfile import ZipFile


def source(path):
    raw = path.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == "b6c10745bb4eb24ddc8e5ecb1540b4a61618161e30eb322008539dfaafe7997c"
    with ZipFile(io.BytesIO(raw)) as archive:
        sheet = archive.read(next(name for name in archive.namelist() if name.endswith(".xlsx")))
    sha = hashlib.sha256(sheet).hexdigest()
    assert sha == "463b12e037101bdd504736544ca3094550015eaeac8317026181cd13c16ecc51"
    with ZipFile(io.BytesIO(sheet)) as book:
        strings = ["".join(el.itertext()) for el in ET.fromstring(book.read("xl/sharedStrings.xml"))]
        cells = {}
        for cell in ET.fromstring(book.read("xl/worksheets/sheet1.xml")).findall(".//{*}c"):
            raw = cell.findtext("{*}v")
            if raw:
                cells[cell.attrib["r"]] = strings[int(raw)].strip() if cell.get("t") == "s" else raw
    return sha, cells


def table(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.reader(stream, delimiter=";"))[1:]


def close(a, b):
    assert math.isclose(a, b, rel_tol=1e-10, abs_tol=1e-8), (a, b)


def check(base, original, pdf=False, excel=False):
    sha, src = source(original)
    if (base / "Berechnung").is_dir():
        base /= "Berechnung"
    for variant, row, code, id_, fuel, kw in [("V01", 72, 100, 8, 10, 12), ("V02", 5, 1, 27, 8, 20)]:
        path = base / variant
        stat = json.loads((path / "Statik.json").read_bytes())
        fields = json.loads((path / "Eingabeplan.json").read_bytes())["Eingaben"]
        ref = 262 if code == 100 else 1520
        assert stat["elevation"] == {"reference_m": ref, "offset_m": 0, "building_m": ref}
        district = stat["review"]["district"]
        network = district["assigned"]["network"]
        assert district["site"] == district["source"] == "met"
        assert not district["others"] and not district["dedicated"]
        assert not any(i.startswith("district") for i in stat["issues"])
        assert network["row"] == row and network["sha256"] == sha
        assert int(src[f"A{row}"]) == network["code"] == code
        assert network["town"] == src[f"D{row}"] and network["municipality"] == id_
        assert network["name"] == src[f"B{row}"] and network["operator"] == src[f"C{row}"]
        co2, nren, ren = (float(src[f"{col}{row}"]) for col in ("HKL" if code == 100 else "GIJ"))
        if code == 100:
            close(nren + ren, float(src[f"M{row}"]))
            close(network["total"], nren + ren)
        else:
            assert network["total"] is None
        efficient = src[f"N{row}"].startswith("Sì")
        assert network["certified_co2"] == (code == 100)
        assert efficient == network["efficient"] == district["efficient"]
        for addr, value in zip(["L186", "L187", "J188", "J189", "K189", "J190", "L191"],
                               [True, fuel, kw, nren, ren, co2, efficient]):
            actual = fields["Heizanlagen - Riscaldamento!" + addr]
            assert actual == value and isinstance(actual, bool) == isinstance(value, bool)
        source_rows = table(path / "Fernwaermenetz.csv")
        assert any(item[1] == sha for item in source_rows)
        assert [item[2] for item in source_rows if item[3] in ("J189", "K189", "J190")] == [
            f"{c}{row}" for c in ("KLH" if code == 100 else "IJG")]
        rows = table(path / "Fernwaerme.csv")
        assert len(rows) == len(district["rows"]) == 4
        totals = [0, 0, 0]
        if excel:
            diff = json.loads((path / "ProCasaClima" / "Abgleich.json").read_bytes())
            assert diff["annual_complete"] and not diff["deviations"] and not diff["extra"]
            verified = {v["cell"]: v for v in diff["results"] if v["id"].startswith("district-")}
            assert len(verified) == 39 and all(v["equal"] for v in verified.values())
            assert all(verified[f"CO2!{k}"]["reference"] == v or
                       math.isclose(verified[f"CO2!{k}"]["reference"], v, rel_tol=1e-10)
                       for k, v in district["indicators"].items())
        for data, item, idx in zip(district["rows"], rows, (5, 23, 77, 93)):
            assert data["verified"] and data["row"] == idx == int(item[2])
            assert data["comparison"] == (idx in (23, 93))
            assert data["dhw"] == (idx >= 77)
            gross = data["values"][f"P{idx}"]
            assert gross > 0
            values = [gross, nren, ren, gross*nren, gross*ren, gross*(ren+nren), co2, gross*co2]
            for col, n, x in zip("PQRSTUVX", values, item[3:11]):
                close(n, float(x))
                close(n, data["values"][f"{col}{idx}"])
                if excel:
                    close(n, verified[f"Energieträger!{col}{idx}"]["reference"])
            if idx in (5, 77):
                for i, j in enumerate((0, 5, 7)):
                    totals[i] += values[j]
        for x, y in zip(totals, ([8788.74209668, 3278.20080206, 593.24009153] if code == 100 else
                                [13951.18780687, 20926.78171031, 1674.14253682])):
            close(x, y)
        for method in table(path / "Methodenvergleich.csv"):
            assert method[12] == ("same-city" if code == 100 else "different-city")
            assert method[13] == ("Bolzano" if code == 100 else "Curon") and method[14] == "Bolzano"
            assert "Bozen" in method[15]
            if code == 1:
                assert not method[7] and not method[8]
        if pdf:
            import fitz
            with fitz.open(path / "Berechnung.pdf") as document:
                pages = [page.get_text() for page in document]
            assert any(f"COD {code} " in page and "J190" in page and "5+77" in page and
                       f"{co2:.5f}".replace(".", ",") in page for page in pages)
        print("BP-DISTRICT", variant, code, *map(lambda value: round(value, 5), totals))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("zip", type=Path)
    parser.add_argument("--pdf", action="store_true")
    parser.add_argument("--excel", action="store_true")
    args = parser.parse_args()
    check(args.folder, args.zip, args.pdf, args.excel)
