"""Cross-check the offline project overview against each frozen dossier."""
import argparse
from collections import Counter
import csv
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path, PurePosixPath
import re


class Overview(HTMLParser):
    def __init__(self):
        super().__init__()
        self.files = set()
        self.targets = set()
        self.ids = {}
        self.current = None
        self.lang = self.csp = ""

    def handle_starttag(self, tag, attrs):
        assert tag not in {"script", "iframe", "embed", "base", "object", "form"}
        assert not any(key.startswith("on") for key, _ in attrs)
        values = dict(attrs)
        if tag == "html":
            self.lang = values["lang"]
        if values.get("http-equiv") == "Content-Security-Policy":
            self.csp = values["content"]
        if "id" in values:
            key = values["id"]
            assert key not in self.ids
            self.ids[key] = ""
            if tag in {"td", "span", "h1", "h2"}:
                self.current = (tag, key)
        for key in ("href", "src"):
            if key not in values:
                continue
            url = values[key]
            if url.startswith("#"):
                self.targets.add(url[1:])
            else:
                path = PurePosixPath(url)
                assert path.as_posix() == url and not path.is_absolute()
                assert ".." not in path.parts and re.fullmatch(r"[a-zA-Z0-9._/-]+", url)
                self.files.add(url)

    def handle_endtag(self, tag):
        if self.current and tag == self.current[0]:
            self.current = None

    def handle_data(self, data):
        if self.current:
            self.ids[self.current[1]] += data


def number(text):
    return float(text.replace(".", "").replace(",", ".").strip()) if text != "–" else None


def near(text, value):
    actual = number(text)
    assert (value is None and actual is None) or (
        value is not None and actual is not None and abs(actual - value) < 0.005001
    ), (text, value)


def check(root, it=False):
    listing = json.loads((root / "Pruefsummen.json").read_bytes())
    status = json.loads((root / "Pruefstand.json").read_bytes())
    assert status["approved"] is False
    file = root / "Pruefstand.html"
    raw = file.read_bytes()
    assert listing[file.name] == sha256(raw).hexdigest()
    text = raw.decode("utf-8")
    page = Overview()
    page.feed(text)
    page.close()
    assert page.lang == ("it" if it else "de")
    assert "default-src 'none'" in page.csp and "base-uri 'none'" in page.csp
    assert ("Nessuna certificazione" if it else "Keine Zertifizierung") in text
    assert page.targets <= set(page.ids)
    assert page.ids["project"] == status["project"]
    assert {"Pruefstand.json", "Verzeichnis/Logo.png", "Berechnung/Jahreswerte.csv"} <= page.files
    for name in sorted(page.files | {"Verzeichnis/Inter-Regular.ttf", "Verzeichnis/Montserrat-SemiBold.ttf",
                                     "Verzeichnis/Inter-Lizenz.txt", "Verzeichnis/Montserrat-Lizenz.txt"}):
        assert sha256((root / name).read_bytes()).hexdigest() == listing[name], name
    for record in status["variants"]:
        key = record["folder"]
        assert key in page.targets
        assert record["name"] in page.ids[key + "-name"]
        assert record["input_sha256"] in text
        for path in ("Berechnung/{}/Berechnung.pdf", "Plaene/{}/Einreichplan.pdf",
                     "Plaene/{}/Anschluesse.pdf", "Plaene/{}/KlimaHaus.pdf",
                     "Belege/{}/Unterlagen.csv", "Berechnung/{}/Methodenvergleich.csv"):
            name = path.format(key)
            assert (name in page.files) == (name in listing), name
        sub = root / "Berechnung" / key
        report = json.loads((sub / "Statik.json").read_bytes())
        sums = Counter(item["outcome"] for item in record["review"])
        assert int(page.ids[key + "-failed"]) == sums["failed"]
        assert int(page.ids[key + "-open"]) == sum(sums.values()) - sums["met"] - sums["failed"]
        rating = report["values"].get("rating") or report["errors"].get("rating", "–")
        assert page.ids[key + "-class"] == rating
        if record.get("fem") and record["fem"]["compared"] == 0:
            assert ("Sotto il limite nessun confronto" if it else "Unter Grenzwert kein Vergleich") in text
        budget = report["review"].get("economics") or {}
        entered = bool(budget.get("items") or budget.get("running"))
        near(page.ids[key + "-cost"], budget.get("total") if entered else None)
        with (sub / "Methodenvergleich.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            rows = list(csv.reader(stream, delimiter=";"))[1:]
        assert len(rows) == 2
        for row, item in zip(rows, ("heat", "cool")):
            near(page.ids[f"{key}-{item}"], report["values"].get(item))
            for pos, part in enumerate(("static", "excel", "hourly"), 3):
                near(page.ids[f"{key}-{item}-{part}"], float(row[pos].replace(",", ".")) if row[pos] else None)
        cmp = record["comparison"]
        source = f"Berechnung/{key}/ProCasaClima/Abgleich.csv"
        if cmp:
            assert cmp["source_sha256"] in text and source in page.files
            assert str(cmp["evaluated"]) in page.ids[key + "-comparison"]
        else:
            assert source not in page.files
            assert ("Nessun confronto" if it else "Kein Vergleich") in page.ids[key + "-comparison"]
    print("BP-DOSSIER-OVERVIEW", page.lang, len(status["variants"]), len(page.files), "OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folder", type=Path)
    cli.add_argument("--it", action="store_true")
    args = cli.parse_args()
    check(args.folder, args.it)
