"""Independent check of both local PDF copies. Never writes to the original."""
from pathlib import Path
import argparse
import csv
import hashlib
import json
from zipfile import ZipFile

import fitz
from pypdf import PdfReader


def read(path):
    return json.loads(path.read_bytes())


def check(root, blank):
    source = blank.read_bytes()
    original_sha = hashlib.sha256(source).hexdigest()
    sources = read(Path(__file__).resolve().parents[1] / "KlimaHaus-Quellen.json")
    assert original_sha == next(q for q in sources if q["id"] == "1299")["files"][0]["sha256"]
    original = PdfReader(blank)
    names = original.get_fields()
    assert len(names) == 43
    assert names["CodiceCertificazione"]["/V"].startswith("B2 ")
    for variant, name in (("V01", "A"), ("V02", "B")):
        path = root / "Belege" / variant / "Ansuchen"
        meta = read(path / "Ansuchen.json")
        calc = read(root / "Berechnung" / variant / "Statik.json")
        form = path / "Ansuchen-Entwurf.pdf"
        summary = meta["report"]
        assert meta["example"] and meta["variant"] == name
        assert meta["scope"] == calc["review"]["application_scope"]
        assert meta["inputs"] == calc["input_sha256"]
        assert not meta["sent"] and not meta["approved"]
        assert meta["form"]["original_sha256"] == original_sha
        assert meta["form"]["sha256"] == hashlib.sha256(form.read_bytes()).hexdigest()
        assert form.read_bytes().startswith(source)
        assert not meta["form"]["skipped"] and not meta["form"]["signed"]
        assert summary["code"] == "N1" and summary["fee"]["net_cents"] == 90000
        assert summary["fee"]["area"] > 152 and summary["fee"]["area"] < 153
        assert not summary["missing_fields"] and not summary["invalid_fields"]
        assert summary["form_ready"] and meta["form"]["suap"]
        assert meta["pec"]["max_bytes"] == 15000000 and meta["pec"]["qualified_signature"]
        assert meta["pec"]["subject"].endswith(name + " – N1")
        checks = {i["id"]: i["outcome"] for i in summary["checks"]}
        for k in ("j8", "province", "bonus", "target", "recipient", "template"):
            assert checks[k] == "met", (k, checks)
        assert checks["area"] == ("met" if variant == "V01" else "review")
        assert checks["suap"] == "review"
        docs = {d["id"]: d for d in meta["documents"]}
        assert len(docs) == len(meta["documents"])
        assert "doc-12" not in docs and "app-b3" not in docs
        assert len(docs["doc-04"]["files"]) == 1
        assert (root / docs["doc-01"]["working"]).resolve() == form.resolve()
        assert not docs["doc-01"]["files"]
        with (path / "Unterlagen.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            rows = list(csv.reader(stream, delimiter=";"))[1:]
        assert {r[0] for r in rows} == set(docs)
        for row in rows:
            assert row[4] == docs[row[0]]["state"]
            if row[5]:
                assert (root / row[5]).is_file(), row[5]
        archive = meta["archive"]
        assert archive["file"] == "Ansuchen-Entwurf.zip" and not archive["signed"]
        assert 0 < archive["bytes"] == (path / archive["file"]).stat().st_size <= 15000000
        assert archive["within_unsigned_limit"] and "doc-01" in archive["missing"]
        with ZipFile(path / archive["file"]) as z:
            assert z.testzip() is None
            assert len(z.namelist()) == len(archive["entries"]) == 5
            assert sum(x.endswith(".xlsx") for x in z.namelist()) == 1
            assert {x for x in z.namelist() if x.startswith("Entwurf/")} == {
                "Entwurf/Ansuchen-Entwurf.pdf", "Entwurf/Einreichplan.pdf",
                "Entwurf/KlimaHaus.pdf", "Entwurf/Anschluesse.pdf"}
            assert not any(x.endswith((".xlsm", ".kionovbp")) for x in z.namelist())
            for item in archive["entries"]:
                blob = z.read(item["name"])
                assert blob == (root / item["source"]).read_bytes()
                assert hashlib.sha256(blob).hexdigest() == item["sha256"]
                assert all(docs[k]["phase"] == 1 for k in item["ids"])
                for key, file in [("doc-05", "Einreichplan.pdf"), ("doc-06", "KlimaHaus.pdf"),
                                  ("doc-07", "Anschluesse.pdf")]:
                    if item["name"] == "Entwurf/" + file:
                        assert item["ids"] == [key] and item["draft"]
                        assert docs[key]["working"] == item["source"] == f"Plaene/{variant}/{file}"
                        assert key in archive["missing"] and not docs[key]["files"]
        data = PdfReader(form)
        assert len(data.pages) == len(original.pages) == 5
        fields = data.get_fields()
        assert set(names) == set(fields)
        values = {n: v.get("/V", "") for n, v in fields.items()}
        assert values["CodiceCertificazione"].startswith("N1 ")
        assert values["SUAP"] == "/6"
        assert values["Persona"] == ("/PersPrivata" if name == "A" else "/PersGiuridica")
        assert values["Comune  Gemeinde"] == "Bolzano"
        plan = read(root / "Berechnung" / variant / "Eingabeplan.json")
        title = plan["Eingaben"]["Allg. Daten - dati generali!E13"]
        assert title in {"KIONOV Haus am Hof " + name, "KIONOV Hof Wohnen " + name}
        assert values["Denominazione  Bezeichnung"] == title
        assert values["DataInizio"] == "11/01/2027" and values["DataFine"] == "04/04/2028"
        assert "€" in values["NoteBemerkungen"]
        assert values["nomeNamePRIV"] == ("Éva" if name == "A" else "")
        assert values["denominazioneJUR"] == ("" if name == "A" else "Impresa di prova & C. (Süd)")
        assert values["Tel_2"] == ("" if name == "A" else "+39 000 0000001")
        for key in ("Splitpayment", "IlDichiarante", "DataRichiesta"):
            assert not values[key]
        with fitz.open(blank) as base, fitz.open(form) as doc:
            for xref in (114, 118, 134, 135, 140):
                assert base.xref_object(xref) == doc.xref_object(xref)
        assert data.get_object(1070)["/AS"] == "/Off" and data.get_object(1076)["/AS"] == "/6"
        assert list(data.get_object(1067)["/I"]) == [1]
        assert "/DV" not in data.get_object(1067)
        with fitz.open(form) as doc:
            assert sum(len(list(p.widgets())) for p in doc) == 46
            text = "\n".join(p.get_text() for p in doc)
            assert title in text
            assert "Éva" in text if name == "A" else "Impresa di prova" in text
            assert "N1 " in text
            assert "11/01/2027" in text and "04/04/2028" in text
            assert "Nessun invio" in text
        with fitz.open(path / "Pruefliste.pdf") as doc:
            text = " ".join(p.get_text() for p in doc)
            assert "N1" in text and "900,00 €" in text and "15 MB" in text
            assert "doc-01" in text and "doc-04" in text
        print("BP-APPLICATION", variant, len(fields), len(docs), meta["form"]["text_fields"])
    assert blank.read_bytes() == source


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("blank", type=Path)
    args = parser.parse_args()
    check(args.root, args.blank)
