# Hygro3D · Solver 64 in KIONOV.buildingphysics

## Sofort rechnen

Unter Windows **Hygrothermik.cmd** öffnen. Unter Linux im entpackten Paket **sh Hygrothermik.sh** aufrufen. Im Quellordner liegen die Linux-Starter unter Linux. Im Arbeitsbereich **Hygrothermik** den Aufbau, die Materialkurven, das Wetter und die Randbedingungen prüfen. Unter **Simulation starten** den 2D-Schnitt berechnen. Für einen 3D-Lauf in Entwurf B auf 3D umstellen und die Tiefe und Auflösung prüfen. Für den Vergleich jeder Variante eine eigene Rechnung starten.

**Igrotermia.cmd** oppure **sh Igrotermia.sh** apre il progetto di esempio in italiano. In **Igrotermia** controllare stratigrafia, curve dei materiali, periodo, pioggia battente e condizioni al contorno. Scegliere **Avvia simulazione**. Per una prova 3D passare alla proposta B e impostare il volume. Il solutore funziona in locale. Una simulazione salvata con una versione diversa rimane consultabile. Per un confronto aggiornato ricalcolare entrambe le varianti. L'esempio non costituisce un'attestazione di conformità.

Die App benötigt beim Rechnen weder eine Internetverbindung noch eine separate Solver-Installation. Beim ersten Lauf schreibt sie das mitgelieferte Programm in den lokalen Datenordner unter `Solver/<SHA-256>/`. Der Datenträger muss das Ausführen von Programmen erlauben. Vor jedem Start wird die Datei geprüft. Bei einer abweichenden Prüfsumme den betroffenen Ordner prüfen und eine unveränderte Programmkopie verwenden. Das Programm führt keine Solverdatei aus einem Projekt aus.

## Rechenweg

1. Der Rust-Build kompiliert den eingefrorenen Quellstand für das Zielsystem als eigene Konsolenanwendung und bettet sie ein. Der Rechenkern bleibt pro Lauf in einem separaten Prozess. Der Desktop des ursprünglichen Werkzeugs wird nicht gestartet.
2. Die Eingabe enthält den aktiven Schichtaufbau, Stoffkurven, Zellmaße, das Zeitfenster und Klima einschließlich Schlagregen. Die Raumgeometrie des gesamten Gebäudes wird nicht als vollständiges 3D-Feuchtenetz interpretiert. Gerechnet wird der ausgewählte Bauteilausschnitt. Erforderlich sind vollständige passende Feuchtekennlinien. Fehlende Kurven oder parallele Materialpfade verhindern eine unpassende Rechnung.
3. Pro Start entsteht unter `Laeufe` ein eigener Ordner mit Eingabe, Wetter-CSV, Ablaufprotokoll und nach erfolgreicher Prüfung dem Ergebnis. Geprüft werden Netz, Zuordnung von Material und Wetter, Zeitreihe, Endzeit und Dateiprüfsummen. Ein Abbruch betrifft ausschließlich den eigenen Prozess. Vorherige Ergebnisse bleiben erhalten.
4. Der Ergebnisdatensatz hält den SHA-256 des tatsächlich verwendeten Programms fest. Das lokale Laufprotokoll nennt zusätzlich den Quellstand. Die Hashwerte von Windows, Linux und der ursprünglichen Windows-Desktopanwendung unterscheiden sich. Gespeicherte Resultate bleiben mit ihrem ursprünglichen Solverstand gekennzeichnet.
5. Die Umgebungsvariablen `KIONOV_BP_SOLVER` und `KIONOV_BP_SOLVER_SHA256` sind eine gemeinsame, optionale Vorgabe für einen externen Prüfstand. Bei unvollständiger oder falscher Vorgabe wird der Start abgelehnt. Beide Variablen entfernen, um den mitgelieferten Stand zu verwenden.

## Reproduzierbarkeit

Die Quelle ist der am 13. Dezember 2026 dokumentierte Solver 64 aus dem Balkenkopf-Prüfpaket. Die Nummer bezeichnet den Entwicklungsstand. Die Prüfsummen identifizieren die verwendeten Originale.

| Artefakt | SHA-256 |
|---|---|
| solver-64-stand.zip | `e33129d0c0d906ed3e4f435398914680b16a00cf8d23df75c86b9cc5b3b0b7f5` |
| Hygro3D-Balkenkopf64.exe | `74e12a189591a5723b7f75e8019e259d2a3a547f59b987d94d72f25781daf859` |
| Hygro3D-Balkenkopf-Vorab.zip | `37f7925cc6eb885ee78c845b972d7d797c11e1164cd45b88f59fccc9fe497eda` |

Im Quellprojekt enthält `Solver64` die unveränderten Rust-Dateien des archivierten Stands sowie die zum Bauen und für die eingebetteten Referenzen benötigten Dateien aus dem zugehörigen Paket. Das eigene Cargo-Manifest und Lockfile sind auf den lokalen Rechenkern zugeschnitten. Die Daten- und Lizenzhinweise der Vorlagen gelten weiter, darunter [OpenHAM](Solver64/fixtures/OpenHAM-LICENSE.txt). Die [Lizenz- und Quellenübersicht](../THIRD_PARTY_NOTICES.md) ordnet die eingebetteten Dateien den jeweiligen Originalen zu.

```sh
cargo build --locked --release --bin kionov-buildingphysics
cargo test --locked --release --test solver -- --nocapture
```

Der Zusatztest `compare_reference64` verwendet die Original-EXE über `KIONOV_BP_REFERENCE_64`. Er prüft deren fest hinterlegte Prüfsumme und vergleicht auf identischen Eingaben die Feldwerte für Temperatur, relative Feuchte und Wassergehalt, die Gesamtwassermenge, den Regeneintrag und die Bilanzreste. Für den Vergleich unter Windows `cargo test --release --locked --test solver compare_reference64 -- --ignored --nocapture` mit gesetztem Referenzpfad ausführen.

Die Überprüfung der Anbindung bewertet die Übereinstimmung mit dem Referenzprogramm. Die unabhängige Freigabe realer Messfälle, Materialdaten und regionaler Nachweisverfahren bleibt eine eigene fachliche Aufgabe. Die App verwendet derzeit das feste Raster im Format v2. Adaptive Netze und die spezialisierten Laborabläufe der separaten Forschungsanwendung sind nicht Teil dieses Arbeitsablaufs.
