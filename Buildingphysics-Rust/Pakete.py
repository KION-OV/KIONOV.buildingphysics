"""Make verified local portable packages, exclusively from the listed application files."""
from pathlib import Path
import argparse
import gzip
import hashlib
import io
import json
import re
import tarfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
APP = "KIONOV.buildingphysics-" + VERSION
SUB = "KIONOV.buildingphysics"
STAMP = (2026, 12, 12, 12, 0, 0)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(name):
    item = ROOT / name
    if not item.is_file() or item.is_symlink() or not item.resolve().is_relative_to(ROOT):
        raise ValueError(f"Bad input {name}")
    return item.read_bytes()


def checksum_list(files):
    return "".join(f"{sha(data)}  {name}\n" for name, data in sorted(files.items())).encode()


def include_writer(files, windows):
    name = "KIONOV-PlanWriter" + (".exe" if windows else "")
    prefix = "" if windows else "Linux/"
    paths = [ROOT / (prefix + name + suffix) for suffix in ("", ".sha256")]
    if not any(path.exists() or path.is_symlink() for path in paths):
        return
    binary = read(prefix + name)
    checksum = read(prefix + name + ".sha256")
    if windows:
        pe = int.from_bytes(binary[60:64], "little")
        valid = binary.startswith(b"MZ") and binary[pe:pe + 6] == b"PE\0\0\x64\x86"
    else:
        valid = binary.startswith(b"\x7fELF\x02\x01") and binary[18:20] == b"\x3e\x00"
    if not valid or checksum.decode("ascii").rstrip() != f"{sha(binary)}  {name}":
        raise ValueError(f"Check {prefix}{name} and its checksum")
    files[name] = binary
    files[name + ".sha256"] = checksum


def manual(windows, italian):
    if italian:
        start = (
            "Estrai l’intera cartella su un disco locale. Apri **Avvia-IT.cmd**. "
            "In caso di problemi con OpenGL usa **Grafik-ohne-OpenGL.cmd** e seleziona IT. Per aggiungere i collegamenti al desktop e al menu Start esegui `.\\Verknuepfungen.ps1` in PowerShell."
            if windows else
            "Estrai la cartella su un disco locale. Esegui `sh Start.sh --it` in una sessione X11 o Xwayland. "
            "Per aprire direttamente l’esempio con i risultati usa `sh Esempio.sh`."
        )
        return f"""# KIONOV.buildingphysics · {VERSION}

{start}

Apri **{ "KlimaHaus.cmd" if windows else "KlimaHaus.sh" }** per il [calcolo CasaClima](KlimaHaus.md). Seleziona il modello locale ProCasaClima 1.3.7. Il modello non è incluso. Senza un file si apre una copia con quattro persone e un giorno di prova. Il confronto orario annuale richiede un anno meteo completo. In **Località climatica e uso** controlla la **Quota edificio s.l.m.**. Se coincide con quella di riferimento, scegli **Usa quota di riferimento**. Il dislivello in G18 sarà di 0 m. Vedi [esempio residenziale](KlimaHaus.md#wohnhaus-mit-bestätigter-höhenlage).

In **CasaClima → Tavole** scegli **Salva tutte le tavole in .kplan** per creare le copie di lavoro di tutte le varianti con KIONOV-PlanWriter. Se il programma opzionale non è presente, **Salva tutto per KIONOV.plan** crea le copie in JSON. Apri **Planverzeichnis.html** nella cartella di destinazione per trovare le copie, i DXF e le rispettive pagine PDF.

Le tavole sono disponibili anche senza il modello. In **Tavole → Pianta** scegli **Apri in KIONOV.plan** o **Crea copia di lavoro**. Con **Verifica modifiche da Plan** seleziona la copia modificata in formato `.kplan` o il progetto completo esportato in JSON. Se parti da un’analisi collegata, in **Piani e scala → Verifica piano** puoi associare la revisione salvata. Controlla misure e locali prima di applicare le modifiche, poi ricalcola le varianti interessate.

Per provare entrambe le app in Windows usa **Plan-und-Bauphysik.cmd**. Crea la copia locale `Arbeit/Bibliothek.kplan` solo al primo avvio. In KIONOV.plan apri la pianta e scegli **Modell → Bauteilbibliothek**. Salva e controlla la nuova revisione nello studio.

Per provare una casa con più tipi di parete apri **Elementi.cmd** in Windows oppure **sh Elementi.sh** su Linux. In Elementi scegli una riga e apri la libreria. La proposta B è modificabile. Per il confronto apri Isolamento termico. Vedi [Libreria](Bibliothek/Bibliothek.md#italiano) e [Anteprima degli elementi](Einblick.html#Bauteilliste). La [relazione della variante B](Beispiel/Bauteile/Italiano/Relazione-IT.pdf) presenta tutte le superfici e le stratigrafie.

Su Windows trascina il file .kplan salvato su Plan-Suedtirol.cmd. Su Linux con KIONOV-PlanReader usa `sh Plan-Suedtirol.sh Casa.kplan --it`. Senza il lettore usa la proiezione aggiornata .bp-plan.json. Salva lo studio .kionovbp e riaprilo per ricevere le revisioni salvate. Un normale JSON resta una copia statica. Risolvi i conflitti nel pannello di verifica e ripeti i calcoli interessati.

Per l’Alto Adige apri l’analisi di KIONOV.plan con Plan-Suedtirol.cmd oppure su Linux con `sh Plan-Suedtirol.sh Analisi.json --it`. Verifica il comune e i dati importati. L’applicazione lavora offline. **Ctrl+O** apre il progetto **Beispiel/Haus-am-Hof-IT.kionovbp** con i risultati 2D e 3D già calcolati. Seleziona la variante B e apri Igrotermia. Trascina il modello, usa la rotella per lo zoom e seleziona una cella nella sezione. In Acustica trovi i sei ambiti. Con **Ctrl+K** cerca un elemento, con **Ctrl+N** crea un nuovo progetto. **F1** mostra i comandi e le fonti.

Il riferimento A rimane invariato. Crea una copia di lavoro prima di modificare il file di esempio. Le condizioni meteo coprono 24 ore. I dati dei prodotti e i profili d’uso sono ipotesi. La validazione è in corso. Le 39 verifiche per DE, AT e IT restano aperte. Le relazioni sono documenti di lavoro.

**Dettagli-posa.cmd**, **Tutti-nodi.cmd**, **Finestre-Basamento.cmd** e **Balcone.cmd** aprono esempi sintetici. Su Linux usare gli script .sh corrispondenti.

**Umidita-nodi.cmd** o **sh Umidita-nodi.sh** apre [l’analisi dei nodi da Plan](Anschlussfeuchte.md).

Apri **Igrotermia.cmd** o **sh Igrotermia.sh** e scegli «Avvia simulazione». Il solutore 64 integrato viene eseguito in un processo locale. Vedi [Metodo e limiti](Hygro3D.md). I dati di progetto e le relazioni JSON possono contenere percorsi locali. Pacchetto di sviluppo per uso locale.

[Anteprima](Einblick.html) · [PDF](Beispiel/Italiano/Relazione-IT.pdf) · [Metodi e limiti in tedesco](Verfahren.md) · [Deutsch](README.md)
""".encode()
    start = (
        "Den gesamten Ordner lokal entpacken. **KIONOV-buildingphysics.exe** öffnet die App. "
        "**Beispiel-Start.cmd** öffnet das vorbereitete Projekt. Bei Problemen mit OpenGL **Grafik-ohne-OpenGL.cmd** wählen. In PowerShell legt `.\\Verknuepfungen.ps1` die Einträge auf dem Desktop und im Startmenü an."
        if windows else
        "Den Ordner lokal entpacken und in einer X11- oder Xwayland-Sitzung `sh Start.sh` ausführen. "
        "Mit `sh Beispiel.sh` öffnet sich das vorbereitete Projekt. Die portable Ausgabe zeichnet auf der CPU."
    )
    return f"""# KIONOV.buildingphysics · {VERSION}

{start}

**{ "KlimaHaus.cmd" if windows else "KlimaHaus.sh" }** öffnet die [KlimaHaus-Berechnung](KlimaHaus.md). Für den statischen Nachweis die eigene lokale Vorlage für ProCasaClima 1.3.7 wählen. Sie wird nicht mitgeliefert. Ohne Datei öffnet sich eine Kopie mit vier Personen und einem Beispieltag. Der jährliche Stundenvergleich braucht ein vollständiges Wetterjahr. Unter **Klimastandort und Nutzung** die **Seehöhe am Gebäude** prüfen. Bei gleicher Höhenlage **Bezugshöhe verwenden** wählen. Dann beträgt die Höhendifferenz in G18 genau 0 m. Siehe [Wohnhaus](KlimaHaus.md#wohnhaus-mit-bestätigter-höhenlage).

Unter **KlimaHaus → Pläne** erzeugt **Alle Pläne als .kplan speichern** die Arbeitskopien für alle Varianten mit dem optionalen KIONOV-PlanWriter. Ohne Writer erstellt **Alle für KIONOV.plan speichern** die Kopien als JSON. **Planverzeichnis.html** im Ausgabeordner verknüpft die Arbeitskopien mit den DXF-Dateien und PDF-Seiten.

Die Pläne lassen sich auch ohne Vorlage bearbeiten. Unter **Pläne → Grundriss** mit **In KIONOV.plan öffnen** oder **Arbeitskopie erstellen** eine Kopie anlegen. Unter **Änderungen aus Plan prüfen** die bearbeitete `.kplan` oder den vollständigen JSON-Export wählen. Wer von einer verknüpften Analyse ausgeht, kann unter **Geschosse und Treppe → Geschossplan prüfen** die gespeicherte Planrevision zuordnen. Vor der Übernahme Maße und Raumbezüge prüfen. Anschließend die betroffenen Varianten neu rechnen.

**Plan-und-Bauphysik.cmd** öffnet unter Windows beide Apps mit derselben Arbeitskopie `Arbeit/Bibliothek.kplan`. Im Grundriss über **Modell → Bauteilbibliothek** eine Zuordnung ändern und den Plan speichern. Den neuen Stand in der Studie prüfen.

**Bauteile.cmd** in Windows oder **sh Bauteile.sh** in Linux öffnet das Haus mit mehreren Wandtypen. Unter Bauteile die gewünschte Zeile auswählen und die Bibliothek öffnen. In B lassen sich Aufbauten austauschen. Unter Wärmeschutz die Hülle prüfen. Siehe [Bibliothek](Bibliothek/Bibliothek.md) und [Bauteilansichten](Einblick.html#Bauteilliste). Die [Auswertung der Variante B](Beispiel/Bauteile/Deutsch/Arbeitsbericht-DE.pdf) enthält alle Flächen und Aufbauten.

Unter Windows die gespeicherte .kplan-Datei auf Plan-Suedtirol.cmd ziehen. Unter Linux mit KIONOV-PlanReader `sh Plan-Suedtirol.sh Haus.kplan` aufrufen. Ohne den Leser die aktualisierte .bp-plan.json verwenden. Die Studie als .kionovbp speichern und wieder öffnen. Die App übernimmt gespeicherte Planänderungen. Ein einfacher JSON-Export bleibt eine Momentaufnahme. Bei Konflikten den Prüfstand öffnen und betroffene Berechnungen nach der Klärung neu starten.

Für Südtirol die Analyse aus KIONOV.plan über Plan-Suedtirol.cmd oder unter Linux mit `sh Plan-Suedtirol.sh Analyse.json` öffnen. Gemeinde und Eingaben im Prüfstand kontrollieren. Die App läuft offline. **Strg+O** öffnet **Beispiel/Haus-am-Hof.kionovbp** mit den berechneten 2D- und 3D-Feldern. In B die Hygrothermik öffnen, die Zeit wählen und einen Punkt im Schnitt anklicken. Die 3D-Ansicht lässt sich mit der Maus drehen. Im Bereich Akustik stehen sechs Untersuchungen zur Wahl. **Strg+K** öffnet die Suche, **Strg+N** ein eigenes Gebäude oder Bauteil. **F1** zeigt Bedienung und Quellen.

Die Referenz A bleibt erhalten. Für eigene Versuche eine Arbeitskopie des Beispiels verwenden. Die Wetterprobe umfasst 24 Stunden. Produkt- und Nutzungswerte sind Annahmen. Die Validierung läuft separat. Alle 39 Prüfthemen für DE, AT und IT sind fachlich offen. Die Ausgabe ist ein Arbeitsbericht.

**Einbaudetails.cmd**, **Alle-Anschluesse.cmd**, **Fenster-Sockel.cmd** und **Balkon.cmd** öffnen die synthetischen Testfälle. Unter Linux die gleichnamigen .sh-Dateien verwenden.

**Anschlussfeuchte.cmd** oder **sh Anschlussfeuchte.sh** öffnet die [Feuchteprüfung der Plananschlüsse](Anschlussfeuchte.md).

Mit **Hygrothermik.cmd** oder **sh Hygrothermik.sh** öffnest du das Beispiel. „Simulation starten“ nutzt den integrierten Solver 64 in einem eigenen lokalen Prozess. Siehe [Rechenkern und Grenzen](Hygro3D.md). Die Projektdateien und JSON-Berichte können lokale Pfade enthalten. Entwicklungspaket für lokale Versuche.

[Ansichten](Einblick.html) · [PDF](Beispiel/Deutsch/Arbeitsbericht-DE.pdf) · [Verfahren und Grenzen](Verfahren.md) · [Italiano](Leggimi.md)
""".encode()


def files_for(windows, *, public=False):
    names = [
        "KlimaHaus.md", "KlimaHaus-Vergleich.md", "KlimaHaus-Quellen.json",
        "Beispiel/KlimaHaus-Monatsbilanz.json", "Beispiel/KlimaHaus-Prueffaelle.json", "Beispiel/KlimaHaus-Luft.json", "Beispiel/KlimaHaus-Schall.json", "Beispiel/KlimaHaus-Luftdichtheit.json",
        "Beispiel/KlimaHaus-Wohnen.json", "Beispiel/KlimaHaus-Sonnenschutz.json",
        "Beispiel/KlimaHaus-Sommer.json",
        "Beispiel/KlimaHaus-Kennwerte.json",
        "Beispiel/KlimaHaus-Ansuchen.json",
        "Beispiel/KlimaHaus-Bestand-Ansuchen.json",
        "Beispiel/KlimaHaus-Bestand-Verfahren.json",
        "Beispiel/KlimaHaus-Erneuerung.json",
        "Beispiel/KlimaHaus-Erklaerungen.json",
        "Beispiel/KlimaHaus-Fernwaerme.json",
        "Beispiel/KlimaHaus-Erneuerbare.json",
        "Beispiel/KlimaHaus-Solaranlagen.json",
        "Beispiel/KlimaHaus-Ertragspruefung.json",
        "Beispiel/KlimaHaus-Parkplatz.json",
        "Beispiel/KlimaHaus-Referenzenergie.json",
        "Beispiel/KlimaHaus-Kraft-Waerme.json",
        "Beispiel/KlimaHaus-Kosten.json", "Beispiel/KlimaHaus-Umweltbilanz.json",
        "Beispiel/KlimaHaus-Nature-Produkte.json",
        "Beispiel/KlimaHaus-Hinterlueftung.json",
        "Beispiel/KlimaHaus-Verkleidungen.json",
        "Beispiel/KlimaHaus-Dachbekleidung.json",
        "Beispiel/KlimaHaus-Planmasse.json",
        "Beispiel/KlimaHaus-Wassermanagement.json",
        "Beispiel/KlimaHaus-Grundstueck.json",
        "Beispiel/KlimaHaus-Treppenraum.json",
        "Beispiel/KlimaHaus-Dachgauben.json",
        "Beispiel/KlimaHaus-Nebenraeume.json",
        "Beispiel/KlimaHaus-Luftraum.json",
        "Beispiel/KlimaHaus-Mobilitaet.json",
        "Beispiel/KlimaHaus-Automation.json",
        "Beispiel/KlimaHaus-Kompaktgeraet.json",
        "Beispiel/KlimaHaus-Lueftung.json",
        "Beispiel/KlimaHaus-Hilfsenergie.json",
        "Beispiel/KlimaHaus-Heizkessel.json",
        "Beispiel/KlimaHaus-Waermeerzeuger.json",
        "Beispiel/KlimaHaus-Feuchte.json",
        "Beispiel/KlimaHaus-Bauphasen.json",
        "Beispiel/KlimaHaus-Hohlraum.json",
        "Beispiel/KlimaHaus-Erdreich.json",
        "Beispiel/KlimaHaus-Details.json",
        "Einblick.html", "Verfahren.md","Hygro3D.md","Anschlussfeuchte.md","fixtures/Hygro-Aufbauten.json","fixtures/Produkte.json","fixtures/Tampere/Pfade.json","fixtures/Tampere/Bibliothek.json","fixtures/Tampere/README.md","Anschluesse.md","Solver64/fixtures/OpenHAM-LICENSE.txt", "assets/Icon.png", "assets/Logo.png",
        "assets/Inter-Regular.ttf", "assets/Inter-SemiBold.ttf", "assets/Montserrat-SemiBold.ttf", "assets/Montserrat-Regular.ttf",
        "assets/Inter-Lizenz.txt", "assets/Montserrat-Lizenz.txt", "assets/Lucide-Lizenz.txt",
        "fixtures/Bozen-24h.csv", "fixtures/Pruefdaten-Akustik.csv",
        "Beispiel/Haus-am-Hof.kionovbp", "Beispiel/Haus-am-Hof-IT.kionovbp",
        "Beispiel/Bauteile.kionovbp", "Beispiel/Plan/Stand-1.bp-plan.json","Beispiel/Plan/Stand-2.bp-plan.json",
    ]
    for language in ("Deutsch/Arbeitsbericht-DE", "Italiano/Relazione-IT"):
        names.append("Beispiel/"+("Deutsch/Anschluesse-DE.csv" if language.startswith("Deutsch") else "Italiano/Nodi-IT.csv"))
        names.extend(f"Beispiel/{language}.{ext}" for ext in ("csv", "json", "pdf"))
    for folder,files in [
        ("Deutsch", ("Arbeitsbericht-DE","Bauteilbibliothek.json","Bauteile-DE.csv","Schallwerte-DE.csv","Schichten-DE.csv","Anschluesse-DE.csv")),
        ("Italiano", ("Relazione-IT","Libreria-elementi.json","Elementi-IT.csv","Dati-acustici-IT.csv","Strati-IT.csv","Nodi-IT.csv")),
    ]:
        names.extend(f"Beispiel/Bauteile/{folder}/{entry}" for entry in
                     [files[0]+"."+ext for ext in ("csv","json","pdf")]+list(files[1:]))
    views = json.loads(re.search(r"const data=(.+?);\s*const names=", read("Einblick.html").decode(), re.S)[1])
    for _, key, *_ in views:
        if not re.fullmatch(r"[a-zA-Z0-9_-]+", key):
            raise ValueError("Invalid image name")
        names.extend((f"Einblick/{key}.png", f"Einblick/IT/{key}.png"))
    files = {path: read(path) for path in names}
    for item in ("Beispiele.json","Bauteile.json","Bibliothek.md"):
        files["Bibliothek/"+item]=(ROOT.parent/"Bibliothek"/item).read_bytes()
    files.update({"README.md": manual(windows, False), "Leggimi.md": manual(windows, True)})
    if windows:
        for path in ("Verknuepfungen.ps1", "KlimaHaus.cmd", "KlimaHaus.ps1", "KlimaHaus-Excel.ps1", "KlimaHaus-Statik.ps1", "KlimaHaus-Projekt.ps1", "Bauteile.cmd","Elementi.cmd","Anschluesse.cmd","Nodi.cmd","Hygrothermik.cmd","Igrotermia.cmd","Anschlussfeuchte.cmd","Umidita-nodi.cmd","Fenster-Sockel.cmd","Finestre-Basamento.cmd","Balkon.cmd","Balcone.cmd","Alle-Anschluesse.cmd","Tutti-nodi.cmd","Einbaudetails.cmd","Dettagli-posa.cmd", "KIONOV-buildingphysics.exe", "Beispiel-Start.cmd", "Plan-Suedtirol.cmd", "Grafik-ohne-OpenGL.cmd", "Avvia-IT.cmd"):
            files[path] = read(path)
        if not public:
            for path in ("Plan-und-Bauphysik.cmd", "Beispiel/Plan/Bauteile.kplan", "KIONOV-PlanReader.exe"):
                files[path] = read(path)
    else:
        for path in ("KIONOV-buildingphysics", "KIONOV-buildingphysics.sha256", "Start.sh", "Plan-Suedtirol.sh", "KlimaHaus.sh"):
            files[path] = read("Linux/" + path)
        reader = "KIONOV-PlanReader"
        if not public and any((ROOT / "Linux" / name).exists() for name in (reader, reader + ".sha256")):
            binary = read("Linux/" + reader)
            signature = read("Linux/" + reader + ".sha256")
            if (not binary.startswith(b"\x7fELF\x02\x01") or binary[18:20] != b"\x3e\x00"
                    or signature.decode("ascii").split() != [sha(binary), reader]):
                raise ValueError("Check Linux/KIONOV-PlanReader and its checksum")
            files[reader] = binary
            files[reader + ".sha256"] = signature
            files["Beispiel/Plan/Bauteile.kplan"] = read("Beispiel/Plan/Bauteile.kplan")
        for path in ["Bauteile.sh","Elementi.sh","Anschluesse.sh","Nodi.sh","Hygrothermik.sh","Igrotermia.sh","Anschlussfeuchte.sh","Umidita-nodi.sh","Fenster-Sockel.sh","Finestre-Basamento.sh","Balkon.sh","Balcone.sh","Alle-Anschluesse.sh","Tutti-nodi.sh","Einbaudetails.sh","Dettagli-posa.sh"]:
            files[path]=read("Linux/"+path)
        for path, suffix, lang in [("Beispiel.sh", "", "de"), ("Esempio.sh", "-IT", "it")]:
            files[path] = ('#!/bin/sh\nset -eu\ncd "$(dirname "$0")"\n'
                           f'exec sh ./Start.sh "Beispiel/Haus-am-Hof{suffix}.kionovbp" --{lang}\n').encode()
    # Packages never search for local developer workspaces or official projects.
    example = "Beispiel/Bauteile.kionovbp"
    if windows:
        files["KlimaHaus.cmd"] = (
            '@echo off\r\nsetlocal\r\nset "study=%~f1"\r\npushd "%~dp0"\r\n'
            'if defined study (\r\n'
            '    start "" "KIONOV-buildingphysics.exe" "%study%" --klimahaus --de\r\n'
            ') else (\r\n'
            '    start "" "KIONOV-buildingphysics.exe" "Beispiel\\Bauteile.kionovbp" --klimahaus --kh-residential-example --de\r\n'
            ')\r\npopd\r\nendlocal\r\n'
        ).encode()
    else:
        files["KlimaHaus.sh"] = (
            '#!/bin/sh\nset -eu\nhere=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)\n'
            'if [ "$#" -gt 0 ]; then exec sh "$here/Start.sh" "$1" --klimahaus; fi\n'
            'exec sh "$here/Start.sh" "$here/' + example + '" --klimahaus --kh-residential-example\n'
        ).encode()
        files = {path: data.replace(b"\r\n", b"\n") if path.endswith(".sh") else data
                 for path, data in files.items()}
    if any(n.lower().endswith((".xlsm", ".xlsx", ".xls", ".xlsb")) for n in files):
        raise ValueError("Workbooks must not be included")
    if public:
        from release.bundle import add_notices
        for name in ("KlimaHaus-Sockel", "KlimaHaus-Wohnen-Aussen", "KlimaHaus-Zusatz-B"):
            path = f"Beispiel/{name}.json"
            files[path] = read(path)
        add_notices(files, windows, VERSION)
    else:
        include_writer(files, windows)
    files["Pruefsummen.sha256"] = checksum_list(files)
    return files


def package(windows, output=None, *, public=False):
    kind = "Windows-x86_64.zip" if windows else "Linux-x86_64.tar.gz"
    out = (output or ROOT / "Pakete") / (APP + "-" + kind)
    out.parent.mkdir(exist_ok=True)
    files = files_for(windows, public=public)
    with io.BytesIO() as buf:
        if windows:
            with zipfile.ZipFile(buf, "w") as archive:
                for name, data in sorted(files.items()):
                    info = zipfile.ZipInfo(SUB + "/" + name, STAMP)
                    info.create_system = 0
                    archive.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=5)
        else:
            with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0, compresslevel=5) as gz:
                with tarfile.open(fileobj=gz, mode="w") as archive:
                    for name, data in sorted(files.items()):
                        info = tarfile.TarInfo(SUB + "/" + name)
                        info.size = len(data)
                        info.mode = 0o755 if name.endswith(".sh") or name in ("KIONOV-buildingphysics", "KIONOV-PlanReader", "KIONOV-PlanWriter") else 0o644
                        info.mtime = 1797076800
                        archive.addfile(info, io.BytesIO(data))
        payload = buf.getvalue()
    if windows:
        with zipfile.ZipFile(io.BytesIO(payload)) as archive:
            assert len(archive.namelist()) == len(files)
            for name, data in files.items():
                assert archive.read(SUB + "/" + name) == data
    else:
        with tarfile.open(fileobj=io.BytesIO(payload), mode="r:gz") as archive:
            assert len(archive.getmembers()) == len(files)
            for info in archive.getmembers():
                assert info.isfile() and archive.extractfile(info).read() == files[info.name.split("/", 1)[1]]
                if info.name.endswith((".sh", "/KIONOV-buildingphysics", "/KIONOV-PlanReader", "/KIONOV-PlanWriter")):
                    assert info.mode == 0o755
    if out.exists():
        if sha(out.read_bytes()) != sha(payload):
            raise FileExistsError(out)
    else:
        with out.open("xb") as f:
            f.write(payload)
    print(out.name, len(files), "files verified", len(payload), "bytes", sha(out.read_bytes()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="Destination for this local build")
    parser.add_argument("--public", action="store_true",
                        help="Package only the public application, notices and synthetic examples")
    parser.add_argument("--platform", choices=("both", "windows", "linux"), default="both")
    options = parser.parse_args()
    if options.platform != "linux":
        package(True, options.output, public=options.public)
    if options.platform != "windows":
        package(False, options.output, public=options.public)
