# Akustik · Messdaten und Aussagekraft

Die Rust-Tests verwenden die mitgelieferten Dateien `Labor.csv` und `Aachen.csv`. Die Messdaten gehören nur zum Quellbaum. Beide Zenodo-Datensätze stehen unter [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## CSV-Auszüge aus den Originaldaten nachrechnen

1. Lade aus [Datensatz 18846230](https://zenodo.org/records/18846230) die Dateien `Ruido_Aereo_10140_M01.xlsx` und `Ruido_Aereo_10140_M02.xlsx` in den Unterordner `Zenodo-18846230` von `Validierung`.
2. Lege aus [Datensatz 23312556](https://zenodo.org/records/23312556) die Dateien `Nikolauskapelle_Source1_Results_20260205.xlsx`, `Nikolauskapelle-Source2_Results_20260205.xlsx` und `Nikolauskapelle_Source3_Results_20260205.xlsx` in `Validierung/Zenodo-23312556`.
3. Starte im Ordner `Buildingphysics-Rust` den Befehl `python Validierung/zenodo.py`. Das Skript prüft zuerst alle fünf SHA-256-Prüfsummen und erzeugt beide Auszüge lokal neu. Mit `git diff -- Validierung/Aachen.csv Validierung/Labor.csv` erkennst du Abweichungen.

Die öffentlich archivierten Originalmappen aus Datensatz 18846230 enthalten auch Excel-Metadaten zu Speicherorten und Druckern. Eine Mappe hat eine externe Verknüpfung. Zur Nachprüfung liest [zenodo.py](zenodo.py) gespeicherte Werte aus dem Dateiformat, ohne Excel zu starten oder Verknüpfungen zu aktualisieren. Die [Quellenübersicht](../../THIRD_PARTY_NOTICES.md) nennt die Urheber und Lizenzen.

## Luftschall an Fenstern

David Caballol, María Ángeles Navacerrada, Daniel de la Prida, Alexander Díaz-Chyla und Antonio Pedrero, [Comparative laboratory analysis of window sound insulation across glazing types](https://zenodo.org/records/18846230), 2026. M01 und M02, Blatt R, Zeilen 17 bis 37. Labor.csv enthält die Terzfrequenz, Pegel, Nachhallzeit, Prüffläche, äquivalente Absorptionsfläche und das Schalldämmmaß.

`cargo test --release --offline --locked --test labormessung -- --nocapture` rekonstruiert mit der Funktion der App den Empfangspegel aus L1, R und S/A. Alle 42 Werte stimmen auf 10⁻⁸ dB überein. Das prüft Vorzeichen, Einheiten und Rechenweg. R stammt aus derselben Messung. Überträgt man R von M01 auf M02, beträgt der mittlere absolute Unterschied 0,896 dB und der größte 5,434 dB bei 80 Hz. Das beschreibt die Unterschiede der Reihen. Eine Vorhersage des Schalldämmmaßes aus einem Glasaufbau bleibt offen.

## Raumakustik

Martin Zerwas und Selin Kayku, [St. Nicholas Chapel, Aachen Cathedral](https://zenodo.org/records/23312556), zugehöriger Artikel laut LICENSE in Acta Acustica angekündigt, dort auch [DOI der ursprünglichen Ausgabe](https://doi.org/10.5281/zenodo.20428705). Im Quellbaum liegen Positions-, Abstands- und Materialtabellen sowie die Quellenhinweise. Aachen.csv enthält T30 aus Parameters für sechs ausgewählte Terzbänder mit Originaldatei und Zeile. Nur positive endliche Werte werden ausgewertet. Die 80 Zeilen je Frequenz umfassen verschiedene Messkonfigurationen.

| Terzmitte in Hz | 125 | 250 | 500 | 1000 | 2000 | 4000 |
|---|---:|---:|---:|---:|---:|---:|
| Median T30 in s | 4,565 | 4,688 | 4,749 | 4,507 | 3,451 | 2,079 |

Vor dem Modellvergleich Volumen, Flächen, Absorptionsdaten und Quellarten unabhängig festlegen. Pro Konfiguration vergleichen und den Median nur als Übersicht verwenden. Kein Rückschluss auf Trittschall oder Flankenübertragung.

## Noch offen

[TUAS Floor Sound Insulation, Version 1](https://data.mendeley.com/datasets/y83p8mpryd/1) ist als Quelle für Decken vorgemerkt. Nur Metadaten liegen vor. Der Dateidownload wurde durch eine Zugriffsprüfung blockiert. Für Flankenwege fehlen weiter getrennt gemessene Beiträge mit dokumentierten Stoßstellen. Keine fachliche Freigabe auf Grundlage dieser Teilprüfungen.
