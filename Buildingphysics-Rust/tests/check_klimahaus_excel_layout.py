"""Independent, read-only 1.3.7 checks for the two synthetic R Solar projects.

The marker test identifies each cost slot by three literal values. It reads
the marker plan and the Office output only. No worksheet from the application,
Office installation, macro or project is bundled or needed by other tests.
"""
import argparse
from collections import Counter
from decimal import Decimal, ROUND_HALF_UP
import hashlib
from itertools import product
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from check_klimahaus_saved_cells import manifest, stored


COST = "Costi-Benefici"
PAGES = ("Daten-Dati", "Investition-Investimento", "Betrieb-Esercizio", "Gesamtkosten-Costi globali")
AREA = "Solaranlage - Impianti solari!J40"
PUBLIC = "Objektdaten - dati dell'oggetto!J6"
RATE = "Daten-Dati!D22"
TOTAL = "Gesamtkosten-Costi globali!R45"
BLANK = ("missing", None)


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest().upper()


def literal(value):
    kind, v = value
    if kind == "n":
        return kind, Decimal(str(v)).quantize(Decimal("0.0000001"))
    return value


def cells(path, wanted=None):
    """Read typed XML values. Avoid treating false, zero or empty text as blank."""
    contents = {}
    sheets = {}
    if wanted is not None:
        for key in wanted:
            page, ad = key.rsplit("!", 1)
            sheets.setdefault(page, set()).add(ad)
    with ZipFile(path) as book:
        parts, strings = manifest(book)
        for page in sheets if wanted is not None else parts:
            with book.open(parts[page]) as xml:
                for _, el in ET.iterparse(xml):
                    if el.tag.endswith("}c"):
                        ad = el.get("r")
                        if wanted is None or ad in sheets[page]:
                            key = f"{page}!{ad}"
                            assert key == TOTAL or el.find("{*}f") is None, key
                            value = literal(stored(el, strings))
                            if value != BLANK:
                                assert key not in contents, key
                                contents[key] = value
                        el.clear()
                    elif el.tag.endswith("}row"):
                        el.clear()
    return len(parts), contents


def signatures(plan):
    expected = {}
    rounded = set()
    for block in json.loads(plan.read_bytes()):
        sheet = block["tab"]
        assert sheet in PAGES and len(block["tests"]) == 3
        for (row, col), raw in zip(product(block["rows"], block["cols"]),
                                   zip(*block["tests"], strict=True), strict=True):
            address = f"{sheet}!{col}{row}"
            values = [literal(("str", x) if isinstance(x, str) else ("n", x)) for x in raw]
            if ((sheet == PAGES[2] and col in "FGHIJMN" and row not in (11, 15, 20, 23, 26))
                    or (sheet == PAGES[3] and col == "K")):
                cents = values[0][1].quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)
                if cents != values[0][1]:
                    rounded.add(address)
                values[0] = ("n", cents)
            assert address not in expected
            expected[address] = tuple(values)
    assert len(rounded) == 821
    assert len(expected) == len(set(expected.values())) == 1965
    assert Counter(k.rsplit("!", 1)[0] for k in expected) == dict(zip(PAGES, (25, 520, 1350, 70)))
    return expected


def derive(plan, exports):
    expected = signatures(plan)
    tests = []
    for path in exports:
        count, data = cells(path)
        assert count == 17 and data["Daten!C2"] == ("str", "KIONOV Hof R Kontrolle A")
        assert data["Daten!B402"] == ("e", "#VALUE!")
        tests.append(data)
    reverse = {}
    for i in range(1, 1977):
        row = tuple(data.get(f"{COST}!B{i}") for data in tests)
        if i == 13 or i in range(1898, 1977, 8):
            assert row == (None, None, None)
        else:
            assert None not in row and row not in reverse, i
            reverse[row] = i
    assert reverse.keys() == set(expected.values())
    mapping = {key: reverse[sig] for key, sig in expected.items()}
    for page, first, last in zip(PAGES, (1, 27, 547, 1897), (26, 546, 1896, 1976)):
        assert all(first <= n <= last for k, n in mapping.items() if k.startswith(page + "!"))
    assert mapping[RATE] == 26 and mapping[PAGES[1] + "!I158"] == 67
    assert mapping[PAGES[1] + "!G158"] == 546
    print("BP-MARKER", len(mapping), "821 rounded OK")
    return mapping, {k: v[2] for k, v in expected.items()}


def check_markers(args):
    mapping, expected = derive(args.plan, args.exports)
    for book in (args.before, args.after):
        _, data = cells(book, mapping)
        assert len(data) == len(mapping) and data == expected
    assert digest(args.before) != digest(args.after)
    print("BP-MARKER-IMPORT", len(mapping), "OK")


def check_routes(args):
    addresses, _ = derive(args.plan, args.exports)
    wanted = [*addresses, AREA, PUBLIC, TOTAL]
    _, source = cells(args.original, wanted)
    active = {k: source[k] for k in addresses if k in source}
    assert len(active) == 109 and source[RATE] == ("n", Decimal("0.039"))
    assert source[PUBLIC] == ("b", args.variant == "A")
    assert source[AREA] == ("n", Decimal("95.3296"))
    editions = {}
    for kind, path in (("x", args.excel), ("l", args.launcher)):
        count, data = cells(path)
        assert count == (17 if kind == "x" else 16)
        assert data["Daten!C2"] == ("str", "KIONOV Hof R Solar " + args.variant)
        expect = {"Daten!E42": source[PUBLIC], AREA.split("!")[0] + "!C19": source[AREA]}
        for k, v in expect.items():
            assert data.get(k) == (v if kind == "x" else None), k
        if kind == "x":
            assert data["Daten!B402"] == ("e", "#VALUE!")
        else:
            assert data[COST + "!B546"] == ("e", "#N/A")
        for key, n in addresses.items():
            if kind == "l":
                if key == RATE:
                    continue
                n -= int(key.startswith(PAGES[1] + "!"))
            assert data.get(f"{COST}!B{n}") == active.get(key), key
        editions[kind] = digest(path)
    for code, (imported, report) in zip(("xx", "xl", "lx", "ll"), args.route, strict=True):
        report = json.loads(report.read_bytes())
        audit = report["roundtrip"]
        assert report["import_sha256"].upper() == digest(imported)
        assert report["export_sha256"].upper() == editions[code[0]]
        assert audit["original_sha256"].upper() == digest(args.original)
        assert report["layout"] == ("excel" if code[0] == "x" else "launcher")
        assert report["project"] == "KIONOV Hof R Solar " + args.variant
        _, data = cells(imported, wanted)
        if code == "xx":
            assert data == source
            expected = 0
        elif code[1] == "l":
            assert not any(k in data for k in [*addresses, AREA, PUBLIC])
            assert data[TOTAL][0] == "n" and data[TOTAL] != source[TOTAL]
            expected = 8
        else:
            assert data[TOTAL] == ("e", "#VALUE!")
            assert data[PAGES[1] + "!E158"] == ("n", 440)
            expected = 3
        assert audit["different"] == expected and audit["equal"] == 154 - expected
        print("BP-EXCEL-ROUTE", args.variant, code, audit["equal"], expected, "OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="test", required=True)
    marker = modes.add_parser("marker")
    marker.add_argument("plan", type=Path)
    marker.add_argument("exports", type=Path, nargs=3)
    marker.add_argument("before", type=Path)
    marker.add_argument("after", type=Path)
    marker.set_defaults(run=check_markers)
    runs = modes.add_parser("routes")
    runs.add_argument("plan", type=Path)
    runs.add_argument("exports", type=Path, nargs=3)
    runs.add_argument("variant", choices=("A", "B"))
    for name in ("original", "excel", "launcher"):
        runs.add_argument(name, type=Path)
    runs.add_argument("--route", type=Path, nargs=2, action="append", required=True,
                      metavar=("IMPORT", "REPORT"), help="Repeat in xx, xl, lx, ll order. x=Excel, l=Launcher.")
    runs.set_defaults(run=check_routes)
    args = parser.parse_args()
    args.run(args)
