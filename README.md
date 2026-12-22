# KIONOV.buildingphysics

[PLAN-Original und Berechnungsmodell in 3D vergleichen](Buildingphysics-Rust/Ansicht3D.md)

**Bauphysik für Windows und Linux** · [Deutsch](Buildingphysics-Rust/README.md) · [Italiano](Buildingphysics-Rust/Leggimi.md) · [Releases](https://github.com/KION-OV/KIONOV.buildingphysics/releases) · [Mitentwickeln](CONTRIBUTING.md)

Wie ändern sich Wärmeverluste, Feuchte und Energiebedarf, wenn ein Fenster anders eingebaut wird? Mit KIONOV.buildingphysics kannst du am selben Gebäude mehrere Entwürfe untersuchen. Ausgangsvariante A bleibt als Vergleich erhalten. In Variante B änderst du zum Beispiel den Wandaufbau, die Lage des Fensters oder die Anlagentechnik.

Die Desktop-App rechnet lokal. Die Oberfläche lässt sich zwischen Deutsch und Italienisch umschalten. **Version 0.6.0-alpha.12** ist der erste öffentliche Vorabstand. Die Beispielrechnungen sind technische Prüfungen. Sie ersetzen weder eine fachliche Freigabe noch eine Zertifizierung.

![Das Beispiel Haus am Hof mit ausgewähltem Fenster und Varianten A und B](Buildingphysics-Rust/Einblick/01-Gebaeude.png)

Auf `main` kannst du [Planungsstudien zu Haus am Hof öffnen](Buildingphysics-Rust/KlimaHaus.md#haus-am-hof-als-eigene-kopie-öffnen), die Stundenwerte der gewählten Klimastation berücksichtigen und [zwei Rückimporte aus ProCasaClima vergleichen](Buildingphysics-Rust/KlimaHaus.md#zwei-rückimporte-vergleichen). Die Jahresbilanz zeigt die Heizwärmeklasse neben der Rechenklasse. Die [Kontrollrechnung mit Excel](Buildingphysics-Rust/KlimaHaus.md#excel-kopie-aus-der-app-prüfen) läuft unter Windows auch nach dem Start aus PowerShell 7. Diese Erweiterungen sind im Quellcode verfügbar. Beim [Rückimport mit Originalabgleich](Buildingphysics-Rust/KlimaHaus.md#ergebnis-von-importa-lesen) siehst du, ob ProCasaClima die Station neu geladen hat. Die [Quellenprüfung](Buildingphysics-Rust/KlimaHaus.md#stundenquelle-beim-rückimport-prüfen) unterscheidet die Werte der leeren Vorlage von den Stunden der gewählten Station. Die [Nature-Auswertung](Buildingphysics-Rust/KlimaHaus.md#icc-nach-produkt) führt vom ICC bis zur einzelnen Materialschicht. Vor der Übergabe siehst du in der [Feldzuordnung](Buildingphysics-Rust/KlimaHaus.md#feldzuordnung-vor-dem-export), welche Eingaben bei Excel und beim Launcher noch zu prüfen sind.

Die folgenden Downloads enthalten Alpha 12.

## Fertige Downloads

| System | Paket für die erste öffentliche Version | Start nach dem Entpacken |
| --- | --- | --- |
| Windows x86-64 | [ZIP herunterladen](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0-alpha.12/KIONOV.buildingphysics-0.6.0-alpha.12-Windows-x86_64.zip) | `KIONOV-buildingphysics.exe` oder `Bauteile.cmd` |
| Linux x86-64 mit X11 oder XWayland | [tar.gz herunterladen](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0-alpha.12/KIONOV.buildingphysics-0.6.0-alpha.12-Linux-x86_64.tar.gz) | Im entpackten Ordner `sh Start.sh` oder `sh Bauteile.sh` |

Der [Quellcode mit Bauanleitung](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0-alpha.12/KIONOV.buildingphysics-0.6.0-alpha.12-Source.tar.gz) gehört zu denselben Programmen. Das Archiv enthält den geprüften Git-Stand ohne die Versionshistorie.

Lade die [SHA-256-Prüfsummen](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0-alpha.12/SHA256SUMS) in denselben Ordner. Vergleiche unter Windows die Ausgabe von `Get-FileHash .\KIONOV.buildingphysics-0.6.0-alpha.12-Windows-x86_64.zip` mit der entsprechenden Zeile. Unter Linux prüft `sha256sum --check --ignore-missing SHA256SUMS` die vorhandenen Archive. Entpacke anschließend das gesamte Paket in einen neuen Ordner. Die Programme sind vorab veröffentlichte, unsignierte Builds.

Für den ersten Vergleich öffne die Bauteile, wechsle zur Variante B und ändere die Dicke einer Schicht. Unter **Varianten** kannst du beide Stände vergleichen. Speichere das Ergebnis als eigene Studie. Für die Beispiele sind Excel und KIONOV.plan optional.

## Aus dem Quellcode starten

1. Installiere [Rust stable mit Cargo](https://rustup.rs/) und einen C-Compiler für SQLite. Unter Windows funktioniert die GNU-Toolchain mit MinGW-w64. Für den portablen Linux-Start brauchst du X11 oder XWayland und eine laufende grafische Sitzung.
2. Klone das ganze Repository. Die Anwendung greift auf den benachbarten Ordner `Bibliothek` zu.
3. Starte im Ordner `Buildingphysics-Rust` den Befehl für dein System. Der erste Build lädt die Abhängigkeiten und baut den eingebetteten Hygrothermik-Solver.

```sh
git clone https://github.com/KION-OV/KIONOV.buildingphysics.git
cd KIONOV.buildingphysics/Buildingphysics-Rust
```

**Windows mit PowerShell**

```powershell
cargo run --release --locked --bin kionov-buildingphysics -- Beispiel/Bauteile.kionovbp --de
```

**Linux mit X11 oder XWayland**

```sh
cargo run --manifest-path Linux/Portable/Cargo.toml --release --locked -- Beispiel/Bauteile.kionovbp --de
```

Für Italienisch ersetze `--de` durch `--it`. Zum Speichern deiner eigenen Studien verwendet die App die Endung `.kionovbp`. [Weitere Build-Optionen und Tests](CONTRIBUTING.md)

## Was lässt sich untersuchen?

| Fragestellung | Einstieg |
| --- | --- |
| Wie unterscheiden sich die Schichten zweier Wände? | [Bauteile und Materialbibliothek](Bibliothek/Bibliothek.md) · [Glaserdiagramm](Buildingphysics-Rust/Glaserdiagramm.md) |
| Welche Rolle spielen Fenster, Sockel oder Balkon? | [Wärmebrücken](Buildingphysics-Rust/Anschluesse.md) · [Anschlussfeuchte](Buildingphysics-Rust/Anschlussfeuchte.md) · [Einbaudetails](Buildingphysics-Rust/Beispiel/Details12/README.md) |
| Wie verläuft der Wärme- und Feuchtetransport? | [Hygro3D und Solver 64](Buildingphysics-Rust/Hygro3D.md) · [Konvergenz](Buildingphysics-Rust/Konvergenz.md) |
| Wie verändern sich Energiebedarf, Behaglichkeit, Tageslicht und Akustik? | [Verfahren und Grenzen](Buildingphysics-Rust/Verfahren.md) · [Messdaten](Buildingphysics-Rust/Validierung/README.md) |
| Welche Daten überstehen einen Rückimport aus ProCasaClima? | [KlimaHaus-Rechnung und Übergabe](Buildingphysics-Rust/KlimaHaus.md) · [Vergleich](Buildingphysics-Rust/KlimaHaus-Vergleich.md) |

## KlimaHaus und KIONOV.plan

Für den Einstieg in die KlimaHaus-Ansicht hänge an einen der Startbefehle `--klimahaus --kh-residential-example` an. Das Beispiel enthält Annahmen zu Gebäude und Nutzung. Für den vollständigen lokalen Abgleich mit ProCasaClima 1.3.7 brauchst du eine eigene passende Arbeitsmappe. Das Rechenblatt liest die gespeicherten Tabellen und wertet Formeln lokal aus. Es führt keine VBA-Makros aus.

Im Entwicklungsstand auf `main` findest du unter **Öffnen → KlimaHaus-Beispiele → Planungsstudien** sechs Variantenpaare. In [Nature mit mehr Zuluft und PV](Buildingphysics-Rust/KlimaHaus.md#nature-mit-mehr-zuluft-und-pv) kannst du die Auswirkungen auf die Winterklasse, die monatliche Kälteversorgung und die Kosten über 30 Jahre vergleichen. [Nature mit Sockel und Einbau](Buildingphysics-Rust/KlimaHaus.md#nature-mit-sockel-und-einbau) zeigt für jede Variante 120 Anschlüsse. Die Temperaturprüfung und der Wärmeverlust in der Jahresbilanz lassen sich getrennt verfolgen. Für die Jahresbilanz mit [Stationsdaten](Buildingphysics-Rust/KlimaHaus.md#stundenklima-aus-procasaclima-verwenden) gehört der lokale Ordner `clima` neben die eigene 1.3.7-Vorlage. Die Jahresbilanz führt bei einem [ungedeckten Kühlbedarf im Monatsmodell](Buildingphysics-Rust/KlimaHaus.md#monatliche-kühlleistung-nachprüfen) direkt zur Leistung und den berücksichtigten Stunden. Für den Jahresvergleich im separaten Stundenmodell kannst du unter [Wetterjahr](Buildingphysics-Rust/KlimaHaus.md#wetterjahr-für-das-stundenmodell-wählen) eine eigene Stundenreihe für Bozen laden. Im Stundenmodell kannst du [Nachtlüftung und Verschattung auf die Sommermonate begrenzen](Buildingphysics-Rust/KlimaHaus.md#sommerbetrieb-im-stundenmodell) und die Auswirkungen auf den Heiz- und Kühlbedarf vergleichen.

Für den offiziellen Export brauchst du unter Windows eine gesonderte ProCasaClima-Installation und Excel Desktop. Der [ältere Excel-Entwurf](Buildingphysics-Rust/KlimaHaus-Vergleich.md) benötigt zusätzlich PowerShell ab 7.2. **Für die geprüften Beispiele mit Kostenfeldern verwende ESPORTA und IMPORTA in Excel.** Beim Import über den Launcher gingen in den untersuchten Fällen Kostenangaben verloren. Vergleiche die zurückgelesenen Eingaben und Ergebnisse vor jeder Weiterverwendung. Prüfe auch das [Stundenklima](Buildingphysics-Rust/KlimaHaus.md#stundenklima-beim-export-vergleichen) in der gespeicherten XLSM. Schon bei identischen XLSX-Eingaben können sich Energiebedarf und Kosten je nach Stundenreihe ändern.

PDF und DXF lassen sich aus dem Modell ableiten. Die [Gebäudehülle](Buildingphysics-Rust/Einblick/23-KlimaHaus.png), der [Schnitt](Buildingphysics-Rust/Einblick/KH-Schnitt.png) und die [Fassade](Buildingphysics-Rust/Einblick/KH-Fassade.png) sind am Beispiel direkt einsehbar. Die Anbindung für native `.kplan`-Dateien benötigt je nach Richtung einen separaten PlanReader oder PlanWriter. Für die Beispiele und den Start der App brauchst du KIONOV.plan nicht. [Datenmodell und Schnittstellen](Buildingphysics-Rust/Gemeinsames-Modell.md)

![Bemaßter Grundriss von Haus am Hof in der KlimaHaus-Ansicht](Buildingphysics-Rust/Einblick/KH-Grundriss.png)

## Lizenz

Der eigene Code der App, des Solvers und des Rechenblatts steht unter [GNU AGPL Version 3](LICENSE) (`AGPL-3.0-only`). Für die gemeinsame [Bauteilbibliothek](Bibliothek/LICENSE) gilt `Apache-2.0`. Bei der Weitergabe einer Programmversion muss der zugehörige Quellcode nach den Bedingungen der AGPL zugänglich sein. Wer eine geänderte Fassung über ein Netzwerk interaktiv anbietet, muss den Nutzern dieser Fassung den Quellcode kostenlos zugänglich machen.

Für eingebundene Software und Daten, Schriften und Symbole gelten die [jeweiligen Lizenzen und Quellenhinweise](THIRD_PARTY_NOTICES.md). Die Lizenz der App verpflichtet dich nicht, deine Projektdateien zu veröffentlichen.

## Am Projekt mitarbeiten

[Entwicklungsumgebung](CONTRIBUTING.md) · [Architektur](Buildingphysics-Rust/Architektur.md) · [Änderungen](CHANGELOG.md) · [Sicherheit](SECURITY.md) · [Lizenzen und Datenquellen](THIRD_PARTY_NOTICES.md)

Für einen Fehlerbericht genügen ein kleines synthetisches Beispiel, die verwendete Version und die Abweichung vom erwarteten Ergebnis. Halte reale Bauvorhaben und lizenzierte Originalmappen aus öffentlichen Issues heraus.
