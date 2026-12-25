# Bauen und prüfen

**Alpha 12** · [Einbaudetails und Dreijahrestest](Beispiel/Details12/README.md) · Start mit `Einbaudetails.cmd` oder `sh Linux/Einbaudetails.sh`.

**KIONOV.buildingphysics · 0.6.0 · Lokaler Entwicklungsstand**

Zum Ausprobieren reichen die Windows-Programmdatei (`KIONOV-buildingphysics.exe`) oder die [portable Linux-Ausgabe](Linux/Start.sh). Die folgenden Befehle sind für die Entwicklung bestimmt. Alle Pfade beziehen sich auf `Buildingphysics-Rust` im Stammverzeichnis dieses Repositorys.

## Bauteilbibliothek

Die beiden Programme binden dieselben Rust-Dateien in [Bibliothek](../Bibliothek) ein. `bauteile.rs` prüft Typen, Einheiten, Geometrie und Fassungen. `auswahl.rs` enthält den gemeinsamen egui-Dialog. Plan speichert die Zuordnungen im Bauwerksmodell. `src/parts.rs` übernimmt sie in die Studie und behandelt die Abweichungen je Variante. [Prüfprotokoll der Bibliothek](Bauteile-Abnahme.md) und [Gemeinsames Modell](Gemeinsames-Modell.md) beschreiben die Einstiege.

```powershell
cargo test --release --offline --locked --test components
cargo test --release --offline --locked --lib library_flow
cargo run --release --offline --locked --example bauteile -- Testlaeufe/Neue-Bauteile
python -B tests/components_windows.py Vergleich-Neu
```

Die Zielordner der beiden letzten Befehle müssen neu sein. Die Plan-Prüfung benötigt den passenden Reader. `--bp-components-test` erzeugt ausschließlich synthetische Stände. `--heat` berechnet die Hülle beider Varianten in Verbindung mit `--save` oder `--export`. `--components` startet die Oberfläche im Bereich Bauteile. Bei der eingebetteten Beispielstudie wird kein direkter Speicherpfad übernommen.

## Windows x86-64

Ein Doppelklick auf `KIONOV-buildingphysics.exe` öffnet das Muster mit den fünf internen Verfahren. [Beispiel-Start.cmd](Beispiel-Start.cmd) öffnet den gespeicherten Stand einschließlich beider Hygro3D-Ergebnisse. [Avvia-IT.cmd](Avvia-IT.cmd) startet auf Italienisch. [Grafik-ohne-OpenGL.cmd](Grafik-ohne-OpenGL.cmd) verwendet CPU-Zeichnung und Windows GDI. Diese Hilfsprogramme ändern keine Installation und keine Registrierung.

Der Windows-Build nutzt `stable-x86_64-pc-windows-gnu` und MinGW. [Bauen.ps1](Bauen.ps1) setzt den Suchpfad im eigenen Prozess und stellt ihn anschließend wieder her. Gib den Werkzeugordner mit `KIONOV_MINGW_BIN` an. Bei einer benachbarten PLAN-Arbeitskopie wird auch `KIONOV-plan/Plan-Rust/target/tools/ucrt64/bin` unterstützt. Die [optionalen PLAN-Komponenten](KlimaHaus.md#plan-komponenten-bauen) verwenden `KIONOV_PLAN_ROOT` für abweichende Verzeichnisse. Die App läuft ohne diesen Entwicklungsordner.

```powershell
.\Bauen.ps1 -Jobs 2
.\Bauen.ps1 -Tests -Bedienpruefung -Jobs 2
```

`-Tests` führt die regulären Rust-Tests aus. `-Bedienpruefung` startet die gebaute EXE mit synthetischen Maus- und Tastatureingaben im egui-Kontext. Sie schreibt Protokoll und PNG-Aufnahmen in einen neuen Ordner unter `Testlaeufe`. Die Bedienprobe startet ohne Feuchterechnung. Die gesonderte Prüfung des Betriebssystemfensters erfolgt mit `--native-probe`.

Für den optionalen Abgleich mit der originalen Solver-64-EXE über `KIONOV_BP_REFERENCE_64` und dem lokalen Wetterarchiv werden zusätzlich die entsprechend markierten Tests eingeschlossen.

```powershell
.\Bauen.ps1 -SolverTests -MitSolver -Jobs 2
```

`-SolverTests` schließt die normalerweise ausgelassenen Tests ein. `-MitSolver` führt die Bedienprüfung mit zwei separaten Hygro3D-Läufen aus. Für die eigenen Versuche werden jeweils eigene Ordner angelegt. Eine neue Fassung von Hygro3D soll erst nach Abgleich der Programmdatei und der Eingabe- und Ausgabestruktur aufgenommen werden. Das Ersetzen der hinterlegten Prüfsumme allein ist keine Validierung.

## Linux x86-64 und Grat

### Vorgebaute portable Ausgabe

Im Ordner `Linux` liegen die statisch gebundene musl-Programmdatei, ihre Prüfsumme und das Startskript. Die folgenden Befehle gelten nach der Übernahme in einen lokalen Ordner einer Linux-Maschine.

```sh
cd Linux
sha256sum -c KIONOV-buildingphysics.sha256
chmod +x KIONOV-buildingphysics
sh Start.sh --version
sh Start.sh
```

`sh Start.sh --it` öffnet die italienische Oberfläche. Ein Projektpfad kann direkt folgen. Das Beispiel lässt sich aus dem vollständigen Projektverzeichnis mit `sh Linux/Start.sh Beispiel/Haus-am-Hof.kionovbp` öffnen.

Die portable Ausgabe zeichnet dieselben egui-Elemente auf der CPU. Sie verwendet einen lokalen X11-Socket mit 24-Bit-Farben im 32-Bit-Pixelformat. Unter Wayland setzt sie ein erreichbares Xwayland voraus. Die eigene Eingabe unterstützt den lokalen Tastaturlayout-Auszug und eine anwendungsinterne Zwischenablage. Eine vollständige Desktop-Zwischenablage, IME und alle länderspezifischen Sondertasten sind noch zu prüfen. Bei einem fehlenden Display funktionieren die Stapelbefehle weiter.

`Linux/Start.sh` wählt `$XDG_DATA_HOME/KIONOV/buildingphysics` oder `$HOME/.local/share/KIONOV/buildingphysics` als beschreibbaren Arbeitsordner. `KIONOV_BP_HOME` hat Vorrang. Auch neue Feuchteläufe nutzen den eingebetteten Solver 64. Der lokale Datenordner muss Programme ausführen dürfen.

### Erneut bauen

- Auf diesem Windows-Rechner baut `.\Linux\Bauen-portabel.ps1 -Jobs 1` die portable Linux-Fassung mit dem lokal vorhandenen Rust-Ziel `x86_64-unknown-linux-musl` und `rust-lld`. Die gebündelte SQLite-Bibliothek für `.kplan` benötigt einen passenden C-Compiler und Archivierer. Der Windows-Bau nutzt standardmäßig Zig aus den lokalen Plan-Werkzeugen und `kplan-ar.exe` oder `llvm-ar.exe`. Eigene Werkzeuge können über `KIONOV_ZIG_BIN` bzw. `CC_x86_64_unknown_linux_musl` und `AR_x86_64_unknown_linux_musl` angegeben werden. Das Manifest [Linux/Portable/Cargo.toml](Linux/Portable/Cargo.toml) nutzt dieselbe Rust-Bibliothek ohne die eframe-Fensterintegration. Die Ausgabe und ihre Prüfsumme entstehen im Ordner `Linux`.
- Die alternative native eframe-Konfiguration [Linux/Cargo.toml](Linux/Cargo.toml) bindet Wayland und X11 ein. `sh Linux/Bauen.sh --probe` baut und prüft diese Konfiguration auf einem entsprechend ausgestatteten Linux-Entwicklungsrechner. Für diese Variante fehlen hier Teile des plattformspezifischen Cargo-Caches. Die ausgelieferte Linux-Datei stammt aus dem portablen Build.
- Die Manifeste verwenden getrennte Sperrdateien. Alle Skripte bauen mit `--offline`. Es gibt keinen Paketdownload, Installer, Registrierungseintrag oder automatischen Einbau in ein Grat-Image.

## Projekt und Stapelbetrieb

Unter Windows wartet `| Out-Null` in PowerShell auf das Ende des Programms mit grafischem Subsystem. Den Rückgabewert anschließend über `$LASTEXITCODE` prüfen. Ausgabeordner und Zieldateien müssen jeweils neu sein.

```powershell
$app = '.\KIONOV-buildingphysics.exe'
& $app 'Beispiel\Haus-am-Hof.kionovbp' --de --export 'Lokal\Bericht-DE' | Out-Null
& $app 'Beispiel\Haus-am-Hof.kionovbp' --it --calculate --save 'Lokal\Studie-IT.kionovbp' | Out-Null
```

| Option | Wirkung |
| --- | --- |
| `[Dateipfad]` | Öffnet `.kionovbp`, einen Analyseexport `KIONOV.plan Studie 1` oder ein unterstütztes früheres Pilotprojekt. Ohne Eingabedatei wird das mitgelieferte Muster vorbereitet. |
| `--de` oder `--it` | Setzt die Arbeits- oder Berichtssprache. Ohne Angabe gilt die Projektsprache. |
| `--software` | Verwendet unter Windows den eigenen CPU- und GDI-Pfad. Die portable Linux-Ausgabe zeichnet immer auf der CPU. |
| `--save Datei.kionovbp` | Speichert mit Prüfsumme in eine neue Datei und beendet die App. |
| `--export Ordner` | Exportiert den gültigen Stand als PDF, CSV und JSON. Bei einer Eingabedatei werden fehlende Resultate ohne `--calculate` nicht ergänzt. |
| `--calculate` | Rechnet mit `--save` oder `--export` alle anwendbaren internen Verfahren für alle Varianten neu. Licht und Schall beziehen sich auf den ausgewählten Raum. Fehlende Voraussetzungen können den Vorgang stoppen. |
| `--hygro` | Startet zusätzlich einen neuen lokalen Feuchtelauf der ausgewählten Variante. Benötigt `--save` oder `--export`. |
| `--probe Ordner` | Prüft die Oberfläche mit dem mitgelieferten Projekt und erzeugt neue Ansichten in beiden Sprachen. |
| `--probe-solver Ordner` | Bezieht die 2D- und 3D-Entwicklungsläufe ein. |
| `--native-probe Datei.png` | Öffnet ein echtes Programmfenster, schreibt dessen eigene Ansicht und schließt es wieder. |
| `--version` | Gibt die Programmversion aus, sofern der aufrufende Prozess die Ausgabe entgegennimmt. |

Die Schalter `--probe` und `--probe-solver` sind eigenständige Aufrufe. Die Rückgabe ist bei Erfolg 0. Fehler landen zusätzlich in `Fehler.txt` im lokalen Arbeitsordner. Ohne Vorgabe von `KIONOV_BP_HOME` verwendet das Windows-Programm den Ordner `Lokal` neben der EXE. Eine Eingabedatei bestimmt niemals das auszuführende Solverprogramm.

## Prüfumgebung und Auslieferung

Die örtliche [VM-Prüfung](Linux/Offline-Test.py) nutzt eine eigene kurzlebige Testplatte mit einem überprüften Arch-Grundabbild. Sie setzt QEMU mit WHPX und die örtlich vorhandene Python-Bibliothek pycdlib voraus. Das Skript arbeitet ohne Netzwerkkarte, Freigaben oder Eingriff in die laufende Grat-VM. Der erste Parameter ist ein bislang unbenutzter Testname, der zweite ein vorhandener Windows-Bedienlauf. Ein Lauf erzeugt `environment.json` und `console.log`. Der Vergleich prüft alle Zahlen, Listen und Schlüssel der zehn internen Resultate und zwei Windows-Bildprüfsummen. Eine getrennte Anzeigeprobe prüft Fenstergrößen und F1. Die Option `--grat` verwendet zusätzlich das per Prüfsumme ausgewählte Test-ISO für eine isolierte grafische Sitzung. Informationen zur tatsächlich getesteten Konfiguration stehen in [Pruefung.md](Pruefung.md).

Nach einer erfolgreichen vollständigen Bedienprüfung kann `.\Ansichten.ps1 -Lauf UI-07` die eingebundenen Bilder der [lokalen Vorschau](Einblick.html) aktualisieren. Der Laufname bezeichnet dabei den Ordner unter `Testlaeufe`. Die Bilder stammen aus den App-Funktionen und bleiben unabhängig von den früheren Mock-ups.

Für die Weiterentwicklung sind die [Softwarearchitektur](Architektur.md), [Verfahrensgrenzen](Verfahren.md) und [Prüfergebnisse](Pruefung.md) maßgeblich. Eine signierte Installation und eine Freigabe formeller Nachweise stehen aus.

## Reproduzierbare Abschlussprüfung

Mit `python -B Pakete.py --public` entstehen die beiden öffentlichen Programmarchive im Ordner `Pakete`. Das Skript liest alle enthaltenen Dateien zur Kontrolle zurück und bewahrt abweichende gleichnamige Archive. Die [Anleitung zur Veröffentlichung](release/README.md) beschreibt die Voraussetzungen, die Bildung der Prüfsummen und den separaten Quellcode. Für zusätzliche lokale Tests mit den optionalen PLAN-Programmen einen eigenen Ausgabeordner verwenden.

Die zusätzlichen Prüfskripte benötigen Python ab 3.11. Für die Text- und Seitenprüfung der PDFs wird pypdf verwendet. Die Browserprüfung nutzt die vorhandene lokale Installation von Playwright und Chromium im Offlinemodus. Namen wie `Windows-08` stehen für jeweils neue Testordner. `UI-07` steht in diesem Beispiel für den bereits vorhandenen Lauf der Bedienprüfung einschließlich Feuchteläufen.

```powershell
python -B Pakete.py --public
New-Item -ItemType Directory -Force -Path Testlaeufe | Out-Null
python -B tests/paket_windows.py Windows-08
python -B tests/import_windows.py Import-08
node tests/ansichten.cjs Galerie-03
python -B Linux/Offline-Test.py Linux-08 UI-07
python -B Linux/Offline-Test.py Grat-04 UI-07 --grat --package
python -B tests/ausgaben.py UI-07 Linux-08 Grat-04
```

Die VM-Aufrufe werden nacheinander ausgeführt. Die letzte Variante entpackt das geprüfte lokale Linux-Archiv ausschließlich im separaten Gast, verifiziert alle enthaltenen Prüfsummen und öffnet `Beispiel.sh` sowie `Esempio.sh` unter Niri. Ein abweichendes Grat-Abbild wird abgewiesen, bis dessen Identität und Kompatibilität neu geprüft worden sind. Wenn ein Start scheitert, helfen die Einträge nach `BP-BEGIN` in `console.log` bei der Zuordnung. Ohne Netzwerkkarte kann die Grundinstallation vor dem Test auf einen Netzwerkdienst warten. Hinweise zur Uhrzeitsynchronisation oder zum deaktivierten seriellen Anmeldefenster sind getrennt von den Programmergebnissen zu lesen.

Ein erfolgreicher Test benötigt die positiven Markierungen des Gasts, die Zahlenvergleiche und die erwarteten Bildprüfsummen. Eine regulär beendete VM allein reicht dafür nicht aus. Die Kopie des Projektstands und das beschreibbare virtuelle Laufwerk sind temporär. Das Originalprojekt und bestehende VMs bleiben unangetastet.
