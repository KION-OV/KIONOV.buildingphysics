# Haus am Hof · 120 Anschlüsse

KIONOV.buildingphysics 0.6.0-alpha.11 · 14. Dezember 2026

**Rechentest mit synthetischen Aufbauten.** Die Ergebnisse beschreiben 24 Stunden mit Beispielwetter und Ausgaben alle drei Stunden. Als Ersatz für Fensterrahmen und Türprofile dient keramischer Ziegel. Die hohen Feuchtewerte dieser Blöcke sind keine Bewertung eines realen Produkts. Die Auswertung erfasst Extremwerte raumseitiger Materialzellen ab der ersten Ausgabe nach dem Start. Sie liefert weder einen Langzeit- noch einen Schimmelnachweis.

[Annahmen und Primärquellen](../../Anschlussfeuchte.md) · [Produktwerte](../../fixtures/Produkte.json) · [Alle Ergebnisse DE](Anschlussfeuchte-DE.csv) · [Risultati IT](Umidita-nodi-IT.csv)

## Vergleich

| Fall | Berechnet | Offen |
| --- | ---: | ---: |
| [Ausgangsfall](../Anschlussfeuchte/README.md) | 12 | 108 |
| [Mit Fenstern, Sockeln und Decken](../Details10/README.md) | 95 | 25 |
| Mit weiteren Testaufbauten und Türmodell | 120 | 0 |

Die 25 zusätzlichen Linien umfassen neun T-Stöße und zwei Innenwände an einspringenden Ecken, zehn Flachdachränder, zwei Türlaibungen, einen Sturz und eine Schwelle. Die Geschosse bleiben getrennt. Für jede Linie gibt die CSV die Bauteile und die Laufkennung an. Gleiche Querschnitte mit gleichen Randbedingungen verweisen innerhalb eines Laufs auf dasselbe Ergebnis. Die lokalen Bilanzen überlappender Anschlüsse sind nicht addierbar.

![Ergebnisse nach erneutem Öffnen](Full-de.png)

## Reproduzieren

Windows über **Alle-Anschluesse.cmd**, Linux im entpackten Paket über **sh Alle-Anschluesse.sh** starten. In Variante B **Anschlüsse untersuchen** wählen. Über **Detailannahmen → Herstellerdaten** lässt sich prüfen, welche Ersatzmodelle die App bei einer Produktauswahl sperrt. Bei GENEO betrifft dies 60 Fensterlinien, bei EXTOSEAL 15 Fensterbänke und eine Türschwelle. Der separate Balkonfall unter **Balkon.cmd** enthält einen auskragenden Anschluss. Isokorb schließt dort das durchgehende Plattenmodell aus. Die Angaben gelten je Variante. Die bewusst vereinfachten Beispiele verwenden keine der drei Produktzuordnungen.

Für die Kommandozeile in einem freien Ausgabeordner mit dem jeweiligen Programm ausführen.

```text
KIONOV-buildingphysics.exe --joint-hygro --all-joints-example --save Full.kionovbp --export Full
KIONOV-buildingphysics.exe Full.kionovbp --it --export FullIT
```

Der [Rust-Test](../../tests/sections11.rs) prüft die Randbedingungen und einen verknüpften Planexport. Beim Wechsel der Außenwand W-2 zu HAM-A2 verwirft die App die alte Rechnung und behält die Türannahmen. Die unterschiedlichen Außenwandaufbauten verhindern danach eine automatische Berechnung von I-10 an der Ecke.

## Italiano

Avviare **Tutti-nodi.cmd** o **sh Tutti-nodi.sh** e scegliere **Analizza nodi** nella variante B. Le 25 linee aggiuntive comprendono 11 tramezzi, 10 bordi di tetto piano, 2 spallette della porta, un architrave e una soglia. Le 120 linee corrispondono a 36 sezioni da calcolare. I dati dei produttori selezionati sospendono i modelli equivalenti coinvolti. Il laterizio usato al posto dei profili è un materiale di prova. Gli estremi nelle celle interne durante 24 ore non costituiscono una verifica del prodotto, del rischio di muffa o del comportamento a lungo termine.

![Risultati dopo la riapertura](Full-it.png)

## Geprüfter Stand

- Windows x86-64 und Linux x86-64 in einer isolierten VM mit Grat-Systemabbild, Arch-Kernel und virtuellem Wayland-Desktop. Beide Sprachen wurden mit den Startern und im Export geprüft. Keine Aussage über andere Betriebssysteme oder die produktive Grat-Installation.
- [Windows-Pakettest](../../tests/paket_windows.py) und [Grat-Test](../../Linux/Offline-Test.py) prüfen 12, 95 und 120 berechnete Linien sowie den separaten Balkonfall mit 14 von 30 Linien.
- [Direkter Vergleich](../../tests/joint_reference.py) unter Windows mit der separaten Version von Solver 64 für den Fall Full. Alle 36 Schnitte, 36.810 gespeicherte Zellzustände und die Bilanzen stimmen überein. Das prüft die Anbindung an denselben Solver. Eine unabhängige bauphysikalische Validierung der idealisierten Schnitte steht aus.
- 99 reguläre Rust-Tests und vier separat ausgeführte Zusatztests für Wetterarchiv, Jahreslauf, Solverreferenz und Zeitschritt.
