# Detailmodelle · Prüfung vom 14. Dezember 2026

**KIONOV.buildingphysics 0.6.0-alpha.10** · [Anleitung und Annahmen](../../Anschlussfeuchte.md) · [Materialdaten](../../fixtures/Tampere/README.md)

## Haus am Hof

[Ergebnisse der 120 Anschlüsse](Anschlussfeuchte-DE.csv) · [Ausgangsfall](../Anschlussfeuchte/README.md)

| Typ | Ausgangsfall | Mit Testaufbauten |
| --- | ---: | ---: |
| Innen- und Außenecken | 12 | 12 |
| Fensterlaibungen | 0 | 30 |
| Fensterstürze | 0 | 15 |
| Fensterbänke | 0 | 15 |
| Sockel | 0 | 12 |
| Deckenränder | 0 | 11 |
| **Berechnet** | **12** | **95** |
| Offen | 108 | 25 |

Das unveränderte Beispiel bleibt bei zwölf berechenbaren Linien. Der erweiterte Fall nutzt synthetische Aufbauten. 72 zusätzliche Linien entfallen auf die neuen Fenster- und Sockelmodelle, elf auf die ergänzte Geschossdecke. Ohne passende Aufbauten bleiben elf Innenwandanschlüsse, zehn Dachränder und vier Türanschlüsse offen.

![Variante B mit ausdrücklich ausgewiesenem Testmaterial](Fenster-Sockel.png)

Das Testfenster verwendet eine Ziegelkennlinie als numerischen Platzhalter. Die rechnerischen Feuchtespitzen sind keine Aussage über ein reales Fenster. Temperatur und Feuchte sind getrennte Extrema an Materialzellen. Der Beispielzeitraum umfasst nur 24 Stunden.

## Balkon

[Tabella dei nodi](Umidita-nodi-IT.csv) · [Vista in italiano](Balcone.png)

Im zweiten Modell wurden 14 von 30 Linien berechnet. Eine davon ist die durchgehende Balkonplatte. Der Test prüft die aus der Plankontur abgeleitete Auskragung von 1,50 m, die Plattenstärke von 20 cm und die Bewitterung von Oberseite, Stirnseite und Unterseite. Die übrigen berechneten Linien sind acht Ecken und fünf Deckenränder.

## Technische Prüfungen

- Windows, Rust im Release-Modus. 98 Tests im vollständigen Lauf und zusätzlich ein Test für den Produktwechsel W-02 in einer verknüpften Planrevision. Die lokale Modellannahme bleibt erhalten, die bisherige Rechnung wird ungültig und das neue Netz enthält FI A2.
- Alle zehn Tampere-Mittelkurven wurden in einzelnen 24-Stunden-Versuchen mit Solver 64 gerechnet. [Materialtest](../../tests/material_profiles.rs) prüft den Import und die Zuordnung aller zehn Produkte. [Detailtests](../../tests/ham_details.rs) prüfen die Randflächen und das Verhalten bei unpassenden Rahmenmaßen.
- Das entpackte Windows-Paket wurde ohne externe Solverinstallation getestet. In [der Gegenrechnung](../../tests/joint_reference.py) mit der ursprünglichen Windows-EXE stimmten 24.561 Zellwertsätze in 25 unterschiedlichen Schnitten des Hauses und 13.401 Zellwertsätze in neun Schnitten des Balkongebäudes exakt überein. Verglichen wurden auch Bilanzen und Zeitschritte.
- Das Linux-Paket lief in einer isolierten Grat-Sitzung ohne Netzwerk. Die Rechnungen ergaben dieselbe Anzahl berechneter Linien je Typ. Bilanzgrenzen und Berichtsausgabe wurden im Gast geprüft. Die vollständige Gegenrechnung aller Zellwerte fand unter Windows statt.
- Die Übereinstimmung bei identischen Eingaben prüft die technische Integration. Geometrien und Ersatzmaterialien wurden nicht unabhängig durch Messungen validiert. Eine bauphysikalische Freigabe für Nachweise ist offen.

## Reproduktion unter Windows

Im Quellverzeichnis die Pakete erstellen und für den Referenztest die Variable KIONOV_BP_REFERENCE_64 gemäß [Solveranleitung](../../Hygro3D.md) setzen. Der Testordner muss neu sein.

```powershell
cargo test --release --locked --test ham_details --test material_profiles
python -B tests/paket_windows.py Windows-Details10
python -B tests/joint_reference.py Testlaeufe/Windows-Details10 Details
python -B tests/joint_reference.py Testlaeufe/Windows-Details10 Balcony
```
