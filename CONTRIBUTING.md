# An KIONOV.buildingphysics mitarbeiten

## Öffentlicher Quellstand

Die Entwicklung läuft in [KION-OV/KIONOV.buildingphysics](https://github.com/KION-OV/KIONOV.buildingphysics). Neue Zweige gehen von dessen aktuellem `main` aus. Für die gemeinsame 3D-Ansicht gilt die im Repository festgehaltene Version von [KIONOV.ansicht3d](https://github.com/KION-OV/ansicht3d). Änderungen am allgemeinen 3D-Kern bitte dort einreichen. So bleibt jede Anwendung eigenständig baubar.

Wer direkt mit Schreibzugriff am Hauptrepository arbeitet, kann nach dem Push im Projektstamm `node Buildingphysics-Rust/tests/GitHub-Stand.cjs` ausführen. Die Prüfung benötigt Git, Node.js und die angemeldete GitHub CLI. Sie vergleicht Lese- und Schreibziel von `origin`, Sichtbarkeit, alle lokalen Zweigspitzen, Arbeitsbaum und Stash mit dem erwarteten Stand. Sie lädt keine Dateien hoch. Für Beiträge aus einem Fork genügt der normale Pull Request.

Ein guter erster Beitrag ist ein reproduzierbarer Prüffall. Wenn sich zwei Rechenwege unterscheiden, beschreibe den Eingabestand, die Einheit, den erwarteten Wert und die fachlich begründete Toleranz. Bei Änderungen an der Oberfläche sind die Schritte vom Start der App bis zur betroffenen Ansicht hilfreich.

## Arbeitsumgebung

Klone das vollständige Repository. Die Befehle in diesem Abschnitt laufen in `Buildingphysics-Rust`. Verwende eine aktuelle stabile Rust-Toolchain mit Cargo und einem C-Compiler für SQLite. Das Projekt verwendet Rust 2024. Die erste öffentliche Ausgabe wurde mit Rust 1.100.1 gebaut. Die Lockfiles gehören zum Quellstand.

### Windows

Auf einem Windows-x64-System mit MinGW-w64 und rustup kannst du die GNU-Toolchain im aktuellen Terminal wählen. Achte darauf, dass der Ordner mit `gcc.exe` und `ar.exe` im Suchpfad steht.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
cargo build --release --locked --bin kionov-buildingphysics
cargo run --release --locked --bin kionov-buildingphysics -- Beispiel/Bauteile.kionovbp --de
```

Der direkte Build legt die Anwendung in `target/release` ab. Die vorhandenen `.cmd`-Starter erwarten `KIONOV-buildingphysics.exe` im App-Ordner. [Bauen.ps1](Buildingphysics-Rust/Bauen.ps1) ist für eine bereits eingerichtete Offline-Umgebung gedacht. Für eine separate MinGW-Installation kann `KIONOV_MINGW_BIN` auf deren `bin`-Ordner zeigen.

### Linux

Die portable Variante zeichnet per Software in ein lokales X11-Fenster. Sie läuft auch über XWayland. Für den Build genügen Rust, Linker und C-Werkzeuge. Zum Öffnen eines Fensters muss die Sitzung ein lokales Display bereitstellen.

```sh
cargo build --release --locked --manifest-path Linux/Portable/Cargo.toml
cargo run --release --locked --manifest-path Linux/Portable/Cargo.toml -- Beispiel/Bauteile.kionovbp --it
```

Die zweite Variante verwendet eframe mit Wayland und X11. Installiere die Entwicklungsbibliotheken deiner Distribution für Grafik und Fensterverwaltung, darunter OpenGL, X11, Wayland und xkbcommon, sowie pkg-config. Verwende dann das separate Manifest.

```sh
cargo build --release --locked --manifest-path Linux/Cargo.toml
cargo run --release --locked --manifest-path Linux/Cargo.toml -- --de
```

Die Skripte für die lokalen Offline-Tests setzen zusätzliche Testdaten und teilweise eine virtuelle Maschine voraus. Für normale Beiträge genügt der direkte Cargo-Aufruf.

## Code finden

| Bereich | Einstieg |
| --- | --- |
| Programmstart, Sprachen und Argumente | [src/entry.rs](Buildingphysics-Rust/src/entry.rs) |
| Studien und Gebäudemodell | [src/model.rs](Buildingphysics-Rust/src/model.rs) und [Gemeinsames Modell](Buildingphysics-Rust/Gemeinsames-Modell.md) |
| Varianten, Oberflächen und Ansichten | [src/ui](Buildingphysics-Rust/src/ui) |
| Bauphysikalische Rechenwege | [src/engine](Buildingphysics-Rust/src/engine) |
| Statische KlimaHaus-Rechnung und Rückimport | [src/klimahaus/static137](Buildingphysics-Rust/src/klimahaus/static137) |
| Planableitung | [src/klimahaus/cad](Buildingphysics-Rust/src/klimahaus/cad) |
| Lokale Open-XML-Auswertung | [Rechenblatt](Buildingphysics-Rust/Rechenblatt) |
| Eingebetteter Rechenkern | [Solver64](Buildingphysics-Rust/Solver64) und [build.rs](Buildingphysics-Rust/build.rs) |
| Gemeinsame Bauteildefinitionen | [Bibliothek](Bibliothek/Bibliothek.md) |

Die App baut den Solver für dasselbe Zielsystem und bettet ihn ein. Bei der ersten Rechnung wird er unter seinem SHA-256-Wert im lokalen Datenverzeichnis abgelegt. Das Verzeichnis muss beschreibbar sein und das Ausführen des Solvers erlauben. Für getrennte Testläufe kannst du `KIONOV_BP_HOME` auf einen leeren lokalen Ordner setzen.

Für die Desktop-App, den Solver und das Rechenblatt reicht dieser Checkout. Der optionale Adapter in [Linux/PlanReader](Buildingphysics-Rust/Linux/PlanReader) hat einen eigenen Cargo-Arbeitsbereich und benötigt zusätzlich die [öffentlichen PLAN-Quellen](Buildingphysics-Rust/KlimaHaus.md#plan-komponenten-bauen). Für native Lese- und Schreibtests mit `.kplan` brauchst du die separaten Werkzeuge und einen passenden lokalen Testplan. Verwende für öffentlich reproduzierbare Modellfehler die mitgelieferten JSON- und Studienbeispiele.

## Änderungen prüfen

1. Starte mit einem kleinen, selbst erstellten oder mitgelieferten Beispiel. Sichere bei einem Fehler zuerst den reproduzierbaren Fall.
2. Prüfe an den betroffenen Datenformaten auch das erneute Öffnen älterer Studien. Ändere das Format nur mit dokumentierter Migrationsstrategie. Die Bauteilbibliothek wird auch von KIONOV.plan verwendet.
3. Nenne für eine fachliche Änderung die Quelle, das Verfahren, die Einheit, den Referenzwert und die Toleranz. Trenne Berechnungen, gespeicherte Excel-Ergebnisse und Messwerte voneinander.
4. Prüfe UI-Änderungen in Deutsch und Italienisch sowie mit schmalem Fenster. Notiere, welches Betriebssystem du tatsächlich getestet hast.

### Tests ohne externe Arbeitsmappen

```sh
cargo test --locked --release -p kionov-rechenblatt --tests
python -B tests/test_klimahaus_jahr.py
python -B tests/test_klimahaus_platforms.py
```

Die Python-Tests benötigen Python ab 3.11. Sie prüfen die Zuordnung zu Projekt und Variante sowie den Umgang mit fehlenden oder fehlerhaften Formelergebnissen anhand kleiner synthetischer Dateien. Der letzte Test prüft die Vergleichsregeln für Projektmappen auf Windows und Linux.

Unter Windows kannst du die App-Tests und den eingebetteten Solver so prüfen.

```powershell
cargo test --locked --release --lib
cargo test --locked --release --test solver
```

Für Linux kannst du den Rechenkern und das gemeinsam genutzte UI ohne die Windows-Fensterbibliothek testen.

```sh
cargo test --locked --release --lib --no-default-features
```

Die App-Tests nutzen den eingebetteten Solver. Ein sauberer Build kann daher einige Zeit dauern. Cargo kennzeichnet gesonderte Integrationsprüfungen als `ignored`. Einzelne Tests erwarten eine grafische Sitzung, eigene lizenzierte Dateien oder eine lokale Installation. Starte nur die benötigten Zusatztests mit den jeweils beschriebenen Voraussetzungen.

Die [KlimaHaus-Anleitung](Buildingphysics-Rust/KlimaHaus.md) erläutert, wie sich Rückimporte lokal nachrechnen lassen. Lade keine Originalmappen, Projektverzeichnisse oder vollständigen Vergleichsberichte in ein Issue. Für Probleme mit Formeln genügt häufig ein selbst erstelltes kleines Blatt mit derselben Zellstruktur.

## Öffentliche Pakete prüfen

Die [Anleitung für Releases](Buildingphysics-Rust/release/README.md) beschreibt den Bau der Programme, die Auswahl der Dateien und die Prüfung der Archive. Für Änderungen am Rechenkern genügt der Test des betroffenen Bereichs im eigenen Entwicklungszweig.

## Einen Beitrag einreichen

- Erstelle einen Branch von `main` und halte den Pull Request auf eine nachvollziehbare Änderung begrenzt.
- Formatiere geänderte Rust-Dateien mit rustfmt. Vermeide großflächige Formatänderungen außerhalb deines Beitrags.
- Füge passende Tests und bei sichtbaren Änderungen ein kurzes Beispiel in der Dokumentation hinzu. Gib die ausgeführten Befehle und verbliebene Einschränkungen an.
- Verwende ausschließlich Material, das du unter den [jeweiligen Bedingungen](THIRD_PARTY_NOTICES.md) beitragen darfst. Belege die Quelle und Nutzungsrechte neuer Daten.
- Halte Zugangsdaten, personenbezogene Daten, Originalprojekte, Programmpakete und lokale Prüfergebnisse aus Git heraus. Für vertrauliche Funde gilt [SECURITY.md](SECURITY.md).
