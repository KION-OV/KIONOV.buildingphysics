# Hygro3D · Integrationsprüfung vom 13. Dezember 2026

KIONOV.buildingphysics 0.6.0-alpha.8 · Windows x86_64 und Linux x86_64 auf Grat

Die [Anleitung](Hygro3D.md) beschreibt den Start und die Herkunft des Rechenkerns. Alle 93 Rust-Dateien des eingefrorenen Stands stimmen byteweise mit dem Archiv überein. Das Originalprogramm dient nur dem Vergleich.

## Windows

[Referenztest](tests/solver.rs) mit der ursprünglichen Windows-EXE und dem integrierten Solver 64 bei gleichem Wetter und Aufbau. Die Werte beziehen sich auf alle gespeicherten Zellen über die gespeicherten Zeitpunkte.

| Fall | Raster | Zellwertsätze | Max. Differenz Temperatur, relative Feuchte, Wassergehalt | Differenz Wasser- und Wärmebilanz |
| --- | --- | ---: | --- | --- |
| Schnitt | 12 × 6 × 1 | 648 | jeweils 0 | 0 kg und 0 J |
| Volumen | 12 × 6 × 4 | 2.592 | jeweils 0 | 0 kg und 0 J |

Auch Zeitpunkte, Anzahl der akzeptierten Schritte und Gesamtwassermengen stimmen überein. 91 Rust-Tests bestanden, einschließlich Referenzvergleich, Abbruch und Schutz vor einem veränderten Solver. Für die Wiederholung im App-Verzeichnis die Referenzvariable wie in der Anleitung setzen und `cargo test --release --locked --offline --no-fail-fast -- --include-ignored --test-threads=2` mit bereits verfügbarem Cargo-Cache ausführen.

Im frisch entpackten Windows-Paket wurde ohne externen Solver gerechnet. Die deutschen und italienischen Beispielberichte ließen sich reproduzieren. Eine fehlerhafte externe Solver-Vorgabe wurde abgewiesen.

## Linux auf Grat

Die [Offline-Prüfung](Linux/Offline-Test.py) lief in einer isolierten VM ohne Netzwerk. Der integrierte Solver berechnete den 24-Stunden-Fall in 48 Schritten. Die Gesamtwassermenge betrug 1,3961513882089802 kg gegenüber 1,3961513882095717 kg unter Windows. Auch die Bilanzprüfungen, beide Sprachversionen der Bauteilansicht, zwei Planstände und zehn Ergebnisvergleiche der übrigen Fachbereiche bestanden. Den vollständigen zellweisen 2D- und 3D-Vergleich mit der Original-EXE haben wir unter Windows durchgeführt.

## Grenzen

Geprüft ist die Anbindung für die beschriebenen Beispiele. Für ein konkretes Bauteil bleiben Materialkennlinien, Wetter, Geometrie und Randbedingungen fachlich zu beurteilen. Die Prüfung erteilt keine Freigabe für einen baurechtlichen Nachweis.
