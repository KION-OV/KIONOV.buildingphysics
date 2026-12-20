# Haus am Hof · Anschlussfeuchte

Integrationsprüfung vom 14. Dezember 2026 mit KIONOV.buildingphysics 0.6.0-alpha.9 und Solver 64.

[Auswertung DE](Anschlussfeuchte-DE.csv) · [Tabella IT](Umidita-nodi-IT.csv) · [Ansicht IT](Risultato-IT.png) · [Rechenmodell und Grenzen](../../Anschlussfeuchte.md)

![Anschlussliste mit den Kennwerten für W-01 und W-02](Ergebnis-DE.png)

## Beispiel

Die 24 Stunden Wetter aus Bozen vom 5. Dezember 2020 dienen zur Funktionsprüfung. Im Beispiel wurden 120 Linien erkannt. Zehn Außenecken und zwei Innenecken waren mit der Standardwand berechenbar. Für 108 Details fehlen geeignete Geometrien oder Schichtaufbauten. Fünf unterschiedliche Kombinationen aus Schnitt und Orientierung decken die zwölf Ecklinien ab. Ihre Rechenergebnisse dürfen nicht als unabhängige Messungen interpretiert werden.

| Auswertung über alle 12 Ecken | Windows x86_64 | Linux x86_64 auf Grat |
| --- | ---: | ---: |
| Höchste relative Feuchte der raumseitigen Randzellen | 67,9923762864 % | 67,9923762872 % |
| Niedrigste Temperatur dieser Randzellen | 15,4324986200 °C | 15,4324986200 °C |

Das Maximum der Feuchte und das Minimum der Temperatur sind getrennte Kennwerte. Es handelt sich um Materialzellen, die den Innenraum berühren. Berücksichtigt wurden die Ausgaben alle drei Stunden nach dem Start. Das Ergebnis erlaubt keine Aussage zur Schimmelfreiheit.

## Reproduzieren

- Alle 95 Rust-Tests einschließlich der Referenzvergleiche liefen unter Windows durch. [Fachtests](../../tests/joint_hygro.rs) prüfen unter anderem unterschiedliche Wandaufbauten, Innenwand, Decke und Flachdach. Der [Bedienungstest](../../src/ui/probe.rs) übergibt eine neue Planrevision mit geändertem Aufbau W-02, prüft die automatische Neuberechnung und bricht einen weiteren Lauf ab.
- Die Windows-Paketprüfung mit `python -B tests/paket_windows.py Windows-JointHAM-A` erzeugt einen neuen Testordner. Die Variable `KIONOV_BP_REFERENCE_64` bezeichnet die geprüfte Original-EXE. Der anschließende Aufruf `python -B tests/joint_reference.py Testlaeufe/Windows-JointHAM-A` verglich in den fünf Schnitten 6.525 Zellwertsätze einschließlich Anfangszeitpunkt sowie Bilanzen und Zeitschritte. Alle verglichenen Zahlen stimmten exakt überein. Das prüft die numerische Wiedergabe der erzeugten Eingaben. Eine unabhängige Prüfung der Geometrie oder Materialwahl ist damit noch offen.
- Das Linux-Paket lief in einer isolierten Grat-Sitzung ohne Netzwerk. Geprüft wurden Umfang, Extremwerte und Bilanzreste. Die vollständige zellweise Gegenrechnung mit der Original-EXE erfolgte unter Windows.
- Die CSV-Dateien zeigen die tatsächlich erzeugten Laufkennungen. Vollständige lokale Feldarchive und ausführbare Dateien sind nicht Teil des Git-Repositorys.
