# Windows- und Linux-Pakete erstellen

Die öffentlichen Pakete stammen aus einem frischen Checkout desselben geprüften Commits. Sie enthalten die Anwendung mit integriertem Solver, drei synthetische Studien, die Galerie und die Lizenzhinweise. Die optionalen Programme für KIONOV.plan sowie Excel-Dateien gehören nicht zum Programm-Download. Im Quellbaum liegen zusätzlich frei lizenzierte Messdaten für die [Validierung](../Validierung/README.md). Die CSV-Auszüge genügen für die Akustiktests. Excel-Originaldateien und die native Plandatenbank bleiben außerhalb des öffentlichen Repositorys und aller Release-Anhänge.

Alle Beispiele in dieser Anleitung starten im Ordner `Buildingphysics-Rust`. Du brauchst Python ab 3.11, Git, Rust mit Cargo und `rust-docs` sowie eine passende C-Toolchain für SQLite. Die [Entwicklungsanleitung](../../CONTRIBUTING.md) beschreibt die normalen lokalen Builds. Benutze für eine Veröffentlichung einen leeren Paketordner. Die Skripte ersetzen keine abweichenden Archive.

## 1. Anwendungen bauen

Nutze auf jedem System dieselbe Rust-Version und die eingecheckten Lockfiles. `--remap-path-prefix` hält lokale Benutzernamen und Build-Verzeichnisse aus der Anwendung heraus. Die spezielleren Pfade stehen zuletzt. Passe die Zuordnungen an, wenn du ein eigenes `CARGO_HOME`, `RUSTUP_HOME` oder ein externes Zielverzeichnis benutzt.

### Windows mit PowerShell und MinGW-w64

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
rustup component add rust-docs
$repo = (Resolve-Path ..).Path
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$HOME=/home/build"
    "--remap-path-prefix=$HOME\.cargo=/cargo"
    "--remap-path-prefix=$HOME\.rustup=/rust"
    "--remap-path-prefix=$repo=/src/buildingphysics"
) -join [char]31
cargo build --release --locked --bin kionov-buildingphysics
if ($LASTEXITCODE) { throw "Windows-Build fehlgeschlagen" }
Copy-Item -LiteralPath target/release/kionov-buildingphysics.exe -Destination KIONOV-buildingphysics.exe
```

### Linux mit musl

Verwende einen x86-64-Rechner mit `musl-gcc`. Eine native Build-Umgebung mit glibc genügt für die Entwicklung. Für das öffentliche portable Paket wird das musl-Ziel verwendet.

```sh
set -eu
rustup component add rust-docs
rustup target add x86_64-unknown-linux-musl
export CC_x86_64_unknown_linux_musl=musl-gcc
repo=$(cd .. && pwd -P)
export CARGO_ENCODED_RUSTFLAGS="$(printf '%s\037%s\037%s\037%s' \
    "--remap-path-prefix=$HOME=/home/build" \
    "--remap-path-prefix=$HOME/.cargo=/cargo" \
    "--remap-path-prefix=$HOME/.rustup=/rust" \
    "--remap-path-prefix=$repo=/src/buildingphysics")"
cargo build --release --locked --target x86_64-unknown-linux-musl --manifest-path Linux/Portable/Cargo.toml
cp Linux/Portable/target/x86_64-unknown-linux-musl/release/kionov-buildingphysics Linux/KIONOV-buildingphysics
(cd Linux && sha256sum KIONOV-buildingphysics > KIONOV-buildingphysics.sha256)
```

Beim ersten Release wurde die Linux-Anwendung unter Windows mit Zig als C-Compiler für musl gebaut und in einem eigenen Arch-Linux-System geprüft. Das lokale [Cross-Build-Skript](../Linux/Bauen-portabel.ps1) setzt zusätzliche Werkzeuge voraus. Die obigen nativen Befehle brauchen keinen zweiten Projekt-Checkout.

## 2. Abhängigkeiten und Beispiele prüfen

Lege die geprüften Programme unter `KIONOV-buildingphysics.exe` und `Linux/KIONOV-buildingphysics` sowie die Linux-Prüfsumme im selben Checkout ab. Vergleiche die SHA-256-Werte beim Übertragen zwischen Build-Rechnern. Die Lizenzprüfung greift offline auf die in Cargo gespeicherten Crates und die Lizenzdatei der Rust-Standardbibliothek zu. Fehlende Archive kannst du vor der Paketprüfung laden.

```sh
cargo fetch --locked --target x86_64-pc-windows-gnu
cargo fetch --locked --manifest-path Linux/Portable/Cargo.toml --target x86_64-unknown-linux-musl
cargo fetch --locked --manifest-path Solver64/Cargo.toml --target x86_64-pc-windows-gnu --target x86_64-unknown-linux-musl
python -B tests/check_public_package.py
python -B tests/check_plan_writer_package.py
python -B tests/check_plan_build.py
```

Prüfe geänderte Musterstudien inhaltlich, bevor du ihre SHA-256-Werte anpasst. Die drei Beispiele für die Desktop-Pakete sind in [bundle.py](bundle.py) hinterlegt, die beiden zusätzlichen Anschlussstudien für den Quellbaum in [source.py](source.py). Vor dem Packen gleicht das Skript die Lizenzen und Repository-Adressen der fünf Cargo-Pakete und des eingebundenen 3D-Moduls sowie die vollständigen AGPL- und Apache-Lizenztexte ab. Bei geänderten Abhängigkeiten prüfe die Lizenzangaben und die Herkunft der ergänzenden Dateien in [third-party](third-party) anhand der [Quellenübersicht](../../THIRD_PARTY_NOTICES.md).

## 3. Packen und testen

```sh
python -B Pakete.py --public
python -B tests/check_public_package.py Pakete/KIONOV.buildingphysics-0.6.0-Windows-x86_64.zip Pakete/KIONOV.buildingphysics-0.6.0-Linux-x86_64.tar.gz
```

Mit `--platform windows` oder `--platform linux` lässt sich ein einzelnes Paket erzeugen. Das Flag `--public` wählt den öffentlichen Dateiumfang. Ohne das Flag werden lokale Entwicklungspakete mit separaten Plan-Werkzeugen erwartet.

Verwende für die Ausführungstests nur die von dir erstellten, geprüften Archive. Unter Windows braucht jeder Testlauf einen eigenen Namen. Ein direkter Programmstart mit `--probe-solver` und einem neuen Ausgabeordner testet zusätzlich die interaktive Bedienung auf den mitgelieferten Beispieldaten.

**Windows**

```powershell
New-Item -ItemType Directory -Force -Path Testlaeufe | Out-Null
python -B tests/paket_windows.py Windows-Release01
```

**Linux**

```sh
python3 -B tests/paket_linux.py Pakete/KIONOV.buildingphysics-0.6.0-Linux-x86_64.tar.gz
```

Die Tests entpacken die Archive in getrennte Verzeichnisse, prüfen die Dateien, rechnen Beispiele nach und kontrollieren den Solver. Öffne zusätzlich die App auf beiden Systemen. Prüfe den Sprachwechsel, die Hilfe und die KlimaHaus-Ansicht und vergleiche die Galerie mit den aktuellen Bildschirmaufnahmen.

### Fenster unter Grat prüfen

Für den optionalen Test auf dem Grat-Systemabbild braucht der Windows-Testrechner zusätzlich `pycdlib` und `Pillow`. Das Programm selbst benötigt diese Python-Pakete nicht. Mit `python -B tests/test_grat_frames.py` lassen sich die Bildprüfungen ohne laufende virtuelle Maschine testen.

Bei `Linux/Offline-Test.py --grat` wartet der Test auf zwei aufeinanderfolgende Ansichten mit der Navigation und den Arbeitsflächenfarben aus [style.rs](../src/ui/style.rs). Danach liest er beide PNG-Dateien, prüft die Farbflächen und vergleicht die Pixel im Anwendungsfenster. Eine leere Ansicht, eine andere PNG-Komprimierung oder eine Bewegung in der Systemleiste genügt nicht für den Sprachnachweis. Kontrolliere die sichtbaren Beschriftungen in `Grat.png` und `Italiano.png` zusätzlich.

## 4. Quellarchiv und Prüfsummen erzeugen

```sh
python -B release/source.py "$(git rev-parse HEAD)"
```

Der Befehl erwartet das saubere Git-Arbeitsverzeichnis und beide geprüften Pakete. Er baut die Archive zum Vergleich im Speicher nach und kontrolliert den Inhalt des Quellarchivs gegen den Git-Stand. Im Ordner `Pakete` stehen anschließend das ZIP für Windows, die tar.gz-Dateien für Linux und den Quellcode sowie `SHA256SUMS`. Die Prüfsummen beziehen sich auf die drei benannten Release-Anhänge. GitHub erzeugt zusätzlich eigene Quellarchive.

Der Release-Tag `v0.6.0` muss auf den geprüften Commit zeigen. Gib im Beschreibungstext die getesteten Systeme, den Stand der fachlichen Prüfung und die bekannten Einschränkungen an. Prüfe die drei veröffentlichten Dateien noch einmal gegen `SHA256SUMS`. Programme und Prüfordner bleiben außerhalb des Git-Verlaufs.
