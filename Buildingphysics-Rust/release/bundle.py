"""Public release boundary. Never ship private Plan helpers or local user data."""

import json
import posixpath
import re
from urllib.parse import quote, unquote, urlsplit
import tomllib
from hashlib import sha256
from pathlib import Path, PurePosixPath

from .licenses import license_files

ROOT = Path(__file__).resolve().parents[2]
REPO = "https://github.com/KION-OV/KIONOV.buildingphysics"
# A saved working copy can keep both its original sample ID and the example flag.
# Review the entire file before accepting an updated example for distribution.
STUDIES = {
    "Beispiel/Bauteile.kionovbp": (
        "DEMO-HUELLE-6", "a8707edd56e37ff827c74fec7cb0256f19bc34d156dbe36ba72b3116cde0c004",
    ),
    "Beispiel/Haus-am-Hof.kionovbp": (
        "KIONOV-MUSTER-HOF", "52a917bbe925108ce5b29af31055cb17fc758d864ddc7cb08f8cabfe8544e997",
    ),
    "Beispiel/Haus-am-Hof-IT.kionovbp": (
        "KIONOV-MUSTER-HOF", "5f6e6fb0ae022f59584d485cb85f611ecbd626458ca544a91f0f5f763579bcf3",
    ),
}
FORBIDDEN_SUFFIXES = {
    ".kplan", ".mdb", ".sqlite", ".sqlite3", ".db", ".bak", ".key", ".pem", ".log",
    ".xls", ".xlsm", ".xlsx", ".xlsb", ".xlam", ".xltx", ".xltm", ".vba", ".bas", ".pdb",
}


def check_payload(files, windows):
    program = "KIONOV-buildingphysics" + (".exe" if windows else "")
    if len(files) != len({name.casefold() for name in files}):
        raise ValueError("File names collide on a case-insensitive system")
    for name, body in files.items():
        path = PurePosixPath(name)
        if (not path.parts or path.is_absolute() or ".." in path.parts or path.as_posix() != name
                or any(c in name for c in ("\\", ":", "\r", "\n"))):
            raise ValueError(f"Bad release path {name!r}")
        if (path.suffix.lower() in FORBIDDEN_SUFFIXES or "planreader" in name.lower()
                or "planwriter" in name.lower() or any(p.startswith(".") for p in path.parts)):
            raise ValueError(f"Not a public distribution file: {name}")
        if name != program and (
            path.suffix.lower() in {".exe", ".dll", ".so"}
            or body.startswith((b"MZ", b"\x7fELF", b"SQLite format 3\0", b"PK\x03\x04"))
        ):
            raise ValueError(f"Unexpected program: {name}")
        if path.suffix.lower() == ".kionovbp":
            if name not in STUDIES or sha256(body).hexdigest() != STUDIES[name][1]:
                raise ValueError(f"Unreviewed sample file: {name}")
            study = json.loads(body)["data"]
            project = study["project"]
            if (project.get("sample") is not True
                    or study.get("link") or project.get("uid") != STUDIES[name][0]):
                raise ValueError(f"Unexpected study: {name}")
    binary = files[program]
    if windows:
        pe = int.from_bytes(binary[60:64], "little")
        valid = binary.startswith(b"MZ") and pe >= 64 and binary[pe:pe + 6] == b"PE\0\0\x64\x86"
    else:
        valid = binary.startswith(b"\x7fELF\x02\x01") and binary[18:20] == b"\x3e\x00"
    if not valid:
        raise ValueError("Expected the x86-64 application")
    personal = rb"(?i)[a-z]:[\\/]+users[\\/]|/home/[^/]+/\.cargo/|/Users/[^/]+/\.cargo/"
    if re.search(personal, binary) or re.search(personal, binary.replace(b"\0", b"")):
        raise ValueError("Build contains personal paths. Remap the Rust path prefixes.")
    signature = program + ".sha256"
    expected = f"{sha256(binary).hexdigest()}  {program}\n".encode("ascii")
    if files.get(signature, expected) != expected:
        raise ValueError("Binary checksum mismatch")
    files[signature] = expected


def document(name):
    file = ROOT / name
    if not file.is_file() or file.resolve() != file or file.is_symlink():
        raise ValueError(f"Invalid release document: {name}")
    return file.read_bytes()


def fix_links(files, tag):
    """Keep local manuals readable offline and point code references at this release."""
    root_docs = {"SECURITY.md", "THIRD_PARTY_NOTICES.md"}
    for name in files:
        if not name.endswith(".md"):
            continue
        folder = posixpath.dirname(name)
        repo_dir = folder if name in root_docs or name.startswith("Bibliothek/") else (
            posixpath.join("Buildingphysics-Rust", folder)
        )

        def link(match):
            url = urlsplit(match[1])
            if url.scheme or url.netloc or not url.path:
                if (url.scheme and url.scheme != "https") or (url.netloc and not url.scheme):
                    raise ValueError(f"Unexpected external link in {name}")
                return match[0]
            dest = unquote(url.path)
            suffix = ("?" + url.query if url.query else "") + ("#" + url.fragment if url.fragment else "")
            local = posixpath.normpath(posixpath.join(folder, dest))
            src = posixpath.normpath(posixpath.join(repo_dir, dest))
            if src.startswith(("../", "/")) or "\\" in src or ":" in src:
                raise ValueError(f"Unexpected source path in {name}")
            for candidate in (local, src.removeprefix("Buildingphysics-Rust/")):
                if candidate in files:
                    return "](" + quote(posixpath.relpath(candidate, folder or ".")) + suffix + ")"
            path = ROOT / src
            if not path.exists() or path.resolve() != path:
                raise ValueError(f"Missing documentation target in {name}: {src}")
            kind = "tree" if path.is_dir() else "blob"
            return f"]({REPO}/{kind}/{tag}/{quote(src)}{suffix})"

        files[name] = re.sub(r"\]\(([^)]+)\)", link, files[name].decode("utf-8")).encode("utf-8")


def project_licenses(version):
    """Match the application manifests, separately versioned crates and full license texts."""
    apps = ("Cargo.toml", "Linux/Portable/Cargo.toml", "Linux/Cargo.toml")
    for manifest in (*apps, "Solver64/Cargo.toml", "Rechenblatt/Cargo.toml"):
        meta = tomllib.loads(document("Buildingphysics-Rust/" + manifest).decode("utf-8"))["package"]
        if meta.get("license") != "AGPL-3.0-only" or meta.get("repository") != REPO:
            raise ValueError(f"Inconsistent release metadata in {manifest}")
        if manifest in apps and meta["version"] != version:
            raise ValueError(f"Inconsistent release version in {manifest}")
    expected = {
        "LICENSE": "8486a10c4393cee1c25392769ddd3b2d6c242d6ec7928e1414efff7dfb2f07ef",
        "Bibliothek/LICENSE": "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4",
    }
    texts = {name: document(name) for name in expected}
    engine = "Buildingphysics-Rust/module/ansicht3d/"
    view = tomllib.loads(document(engine + "Cargo.toml").decode("utf-8"))["package"]
    app = tomllib.loads(document("Buildingphysics-Rust/Cargo.toml").decode("utf-8"))
    dep = app["dependencies"]["ansicht3d"]
    if (view.get("name") != "kionov-ansicht3d" or dep.get("package") != view["name"]
            or dep.get("path") != "module/ansicht3d" or dep.get("version") != "=" + view["version"]
            or view.get("license") != "AGPL-3.0-only" or
            document(engine + "LICENSE").replace(b"\r\n", b"\n") != texts["LICENSE"].replace(b"\r\n", b"\n")):
        raise ValueError("Inconsistent source or license for KIONOV.ansicht3d")
    for name, data in texts.items():
        if sha256(data.replace(b"\r\n", b"\n")).hexdigest() != expected[name]:
            raise ValueError(f"Unexpected license text in {name}")
    return texts


def add_notices(files, windows, version):
    check_payload(files, windows)
    if set(STUDIES) != {name for name in files if name.lower().endswith(".kionovbp")}:
        raise ValueError("Incomplete set of public studies")
    files.update(project_licenses(version))
    files.update(license_files(windows))
    tag = "v" + version
    for name in ("THIRD_PARTY_NOTICES.md", "SECURITY.md"):
        files[name] = document(name)
    files["SOURCE.txt"] = (
        f"KIONOV.buildingphysics {version} / {tag}\n"
        f"Corresponding source and build instructions\n{REPO}/tree/{tag}\n"
        f"{REPO}/releases/download/{tag}/KIONOV.buildingphysics-{version}-Source.tar.gz\n"
        f"{REPO}/blob/{tag}/Buildingphysics-Rust/release/README.md\n\n"
        "See LICENSE, THIRD_PARTY_NOTICES.md, Licenses/Cargo.txt and Licenses/Rust.html.\n"
        "No warranty. No official certification.\n"
    ).encode("utf-8")
    for code, name in (("de", "README.md"), ("it", "Leggimi.md")):
        files[name] = manual(code, version, windows).encode("utf-8")
    fix_links(files, tag)
    check_payload(files, windows)


def manual(code, version, windows):
    if code == "it":
        start = (
            "Estrai l’intera cartella e apri **Avvia-IT.cmd**. Per avviare l’esempio con i componenti "
            "apri **Elementi.cmd**."
            if windows else
            "Estrai l’archivio e apri un terminale nella cartella estratta. Avvia `sh Start.sh --it` "
            "oppure `sh Elementi.sh` in una sessione X11 o XWayland."
        )
        return f"""# KIONOV.buildingphysics · {version}

{start}

## Prima prova

Seleziona la proposta B e modifica lo spessore di uno strato in **Elementi**. Confronta le varianti e salva lo studio con un nuovo nome. Gli esempi servono per le verifiche tecniche. La certificazione spetta all’Agenzia CasaClima.

## CasaClima

Apri **CasaClima → Calcolo**. Per la verifica statica completa seleziona il tuo modello autorizzato di ProCasaClima 1.3.7. Il calcolo locale funziona anche su Linux. L’esportazione ufficiale richiede ProCasaClima ed Excel per Windows. Per la [bozza Excel precedente](KlimaHaus-Vergleich.md) serve anche PowerShell 7.2 o successivo. Per le prove con i costi usa ESPORTA e IMPORTA in Excel e controlla i dati dopo l’importazione.

Per la platea F2 conserva anche la cartella XLSM originale. Con **Confronta pavimento, clima e testi** verifica i dati prima del salvataggio. Su entrambi i sistemi puoi [confrontare gli esiti del reimport](KlimaHaus.md#bodenplatte-f2-und-mobilität-prüfen) e controllare il clima orario.

Nelle finestre strette apri prima **Proprietà**. Con **Dossier con allegati → Apri riepilogo** puoi consultare i risultati delle varianti e i documenti mancanti. L’app verifica i file prima di aprire la pagina locale `Pruefstand.html`.

Puoi esportare i disegni in PDF e DXF. Per scambiare il modello usa una copia JSON. Per i file .kplan servono i [componenti di KIONOV.plan](KlimaHaus.md#plan-komponenten-bauen). Il pacchetto non include KIONOV.plan né software o modelli dell’Agenzia CasaClima.

[Anteprima](Einblick.html) · [Relazione](Beispiel/Italiano/Relazione-IT.pdf) · [Sorgenti](SOURCE.txt) · [Licenze](THIRD_PARTY_NOTICES.md) · [Deutsch](README.md)
"""
    start = (
        "Entpacke den ganzen Ordner. Öffne **KIONOV-buildingphysics.exe** oder starte **Bauteile.cmd** "
        "für das vorbereitete Beispiel. Bei Grafikproblemen gibt es **Grafik-ohne-OpenGL.cmd**."
        if windows else
        "Entpacke das Archiv. Öffne im entpackten Ordner ein Terminal und starte `sh Start.sh` "
        "oder `sh Bauteile.sh` in einer X11- oder XWayland-Sitzung."
    )
    return f"""# KIONOV.buildingphysics · {version}

{start}

## Erster Vergleich

Wähle Variante B und ändere unter **Bauteile** die Dicke einer Schicht. Vergleiche die Varianten und speichere die Studie unter einem neuen Namen. Die Beispiele dienen der technischen Prüfung. Über die Zertifizierung entscheidet die KlimaHaus-Agentur.

## KlimaHaus

Öffne **KlimaHaus → Statik**. Für die vollständige statische Prüfung wähle deine eigene lizenzierte ProCasaClima-Vorlage 1.3.7. Die lokale Rechnung funktioniert auch unter Linux. Der offizielle Export erfordert ProCasaClima und Excel für Windows. Der [ältere Excel-Entwurf](KlimaHaus-Vergleich.md) benötigt zusätzlich PowerShell ab 7.2. Verwende bei Kostenfeldern ESPORTA und IMPORTA in Excel und prüfe anschließend die übertragenen Eingaben.

Bei einer Bodenplatte F2 bewahre die ursprüngliche XLSM auf. Wähle **Bodenplatte, Klima und Texte abgleichen**, bevor du den Import speicherst. Auf beiden Systemen kannst du [das Ergebnis des Rückimports prüfen](KlimaHaus.md#bodenplatte-f2-und-mobilität-prüfen) und das Stundenklima vergleichen.

Im schmalen Fenster öffne zuerst **Eigenschaften**. Unter **Projektmappe mit Belegen → Prüfstand öffnen** findest du die Ergebnisse der Varianten und die noch offenen Nachweise. Die App prüft die Dateien, bevor sie die lokale Seite `Pruefstand.html` öffnet.

Zeichnungen kannst du als PDF und DXF ausgeben. Für den Modellaustausch steht JSON zur Verfügung. Für .kplan-Dateien brauchst du die [PLAN-Komponenten](KlimaHaus.md#plan-komponenten-bauen). Das Paket enthält weder KIONOV.plan noch Software oder Vorlagen der KlimaHaus-Agentur.

[Ansichten](Einblick.html) · [Arbeitsbericht](Beispiel/Deutsch/Arbeitsbericht-DE.pdf) · [KlimaHaus](KlimaHaus.md) · [Quellcode](SOURCE.txt) · [Lizenzen](THIRD_PARTY_NOTICES.md) · [Italiano](Leggimi.md)
"""
