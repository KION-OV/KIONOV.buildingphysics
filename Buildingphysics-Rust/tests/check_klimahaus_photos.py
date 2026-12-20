"""Build five harmless PDF fixtures and check mapping to the actual plan schedule."""
from pathlib import Path
import argparse
import csv
import hashlib
import json


def read(path):
    return json.loads(path.read_bytes())


def fixture(n):
    stream = f"BT /F1 14 Tf 40 410 Td (KIONOV  -  TEST  {n}  -  NO SITE EVIDENCE) Tj ET\n".encode()
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 450 500] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"endstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    content = b"%PDF-1.4\n"
    xref = b"xref\n0 6\n0000000000 65535 f \n"
    for i, body in enumerate(objects, 1):
        xref += b"%010d 00000 n \n" % len(content)
        content += b"%d 0 obj\n" % i + body + b"\nendobj\n"
    return content + xref + b"trailer << /Size 6 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % len(content)


def verify(base, doc, pdf):
    folder = doc["folder"]
    first = folder == "V01"
    expected = ({
        "A.N1a#1.pdf": ("position", "J-0001", "KH-09-001", 1),
        "A.N1a#2.pdf": ("detail", "", "KH-09-001", 2),
        "Rohbau#12.pdf": ("phase", "", "", 3),
    } if first else {
        "VMC#3.pdf": ("plant", "", "", 4),
        "G.N11c#1.pdf": ("position", "J-0065", "KH-11-032", 5),
    })
    drawings = read(base / "Plaene" / folder / "Anschluesse" / "Anschluesse.json")
    attachments = doc["attachments"]
    entries = [e for e in attachments["evidence"] if e["requirement"] == "doc-18"]
    p = base / "Belege" / folder
    photos = p / "Fotodokumentation"
    assert {q.name for q in photos.iterdir()} == set(expected)
    details = {q["code"] for q in drawings["details"]}
    places = {q["id"]: q for q in drawings["lines"]}
    listed, = [d for d in attachments["documents"] if d["id"] == "doc-18"]
    assert listed["working"] == f"Belege/{folder}/Fotoverzeichnis.pdf"
    assert set(listed["files"]) == {e["path"] for e in entries}
    assert len(entries) == len(expected)
    with (p / "Fotoverzeichnis.csv").open(encoding="utf-8-sig", newline="") as stream:
        records = {row[0]: row for row in list(csv.reader(stream, delimiter=";"))[1:]}
    assert len(records) == len(expected)
    if pdf:
        import fitz
        with fitz.open(p / "Fotoverzeichnis.pdf") as file:
            body = " ".join(page.get_text() for page in file)
        assert "Fotoverzeichnis" in body or "Elenco delle foto" in body
    for item in entries:
        name = Path(item["path"]).name
        subject, place, code, serial = expected[name]
        data = item["photo"]
        assert item["content_approved"] is False
        assert data["binding"]["subject"] == subject and data["issue"] is None
        assert item["scope"] == doc["review_scope"]
        assert (photos / name).read_bytes() == fixture(serial)
        assert item["sha256"] == hashlib.sha256(fixture(serial)).hexdigest()
        assert data["position"] == place and data["detail"] == code
        if code:
            assert code in details
            assert data["binding"]["type_hash"] in {v["type_hash"] for v in places.values() if v["detail"] == code}
        if place:
            record = places[place]
            assert record["location_hash"] == data["binding"]["location_hash"]
            assert data["surfaces"] == record["surfaces"] and data["zones"] == record["zones"]
            assert data["rooms"] == [f"R{n+1}" for n in record["line"]["zones"]]
            assert data["sheets"] == [x["code"] for x in drawings["positions"] if place in x["ids"]]
            assert data["sheets"]
        else:
            assert not data["surfaces"] and not data["zones"] and not data["sheets"]
        stem = name.removesuffix(".pdf")
        line = records[stem]
        assert line[2:5] == [code, place, " / ".join(data["sheets"])]
        assert line[9] == f"Fotodokumentation/{name}" and line[11] == item["sha256"]
        if pdf:
            for word in [name, place, code, *data["sheets"], *data["rooms"]]:
                assert word in body, word
    print("BP-PHOTOS", folder, len(entries), sorted(expected))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--prepare", action="store_true")
    parser.add_argument("--pdf", action="store_true")
    args = parser.parse_args()
    if args.prepare:
        args.folder.mkdir(exist_ok=False, parents=True)
        for i in range(1, 6):
            (args.folder / f"Test-{i}.pdf").write_bytes(fixture(i))
    else:
        status = read(args.folder / "Pruefstand.json")
        assert len(status["variants"]) == 2 and not status["approved"]
        for entry in status["variants"]:
            verify(args.folder, entry, args.pdf)
