# DELPHIN-Materialvergleich und Sättigungsprüfung

Die beiden Rust-Programme nutzen die Solver-Auswahl und SHA-256-Prüfung der App. Sie laufen lokal über die Kommandozeile. Die Eingaben bleiben unverändert. Jeder Aufruf benötigt einen neuen Zielordner. Die Ausgaben enthalten unter Umständen lizenzierte Materialdaten und lokale Pfade. Nur mit dafür freigegebenen Dateien arbeiten und die Ergebnisse im lokalen Projekt belassen.

## Materialdaten zuordnen

Beispiel für ein vorhandenes 2D-Projekt mit vier Materialplätzen, gezählt ab null

```text
cargo run --release --locked --bin m6vergleich -- dach.hygro.json Vergleich 0:inverse:Platte.m6 1:rh:Daemmung.m6 2:inverse:Holz.m6 3:inverse:Holz.m6
```

Der Index bezeichnet den Eintrag in materials. Die Auswahl der passenden Materialrichtung und des richtigen Produkts bleibt eine fachliche Entscheidung. Nicht genannte Plätze bleiben erhalten. Relative M6-Pfade beziehen sich auf das Arbeitsverzeichnis. Wetter- und Profilpfade des Projekts werden absolut aufgelöst. Die Materialplätze werden vollständig ersetzt. Vorherige projektspezifische Eigenschaften dieses Platzes werden dadurch verworfen.

| Modus | Verwendung |
| --- | --- |
| strict | Die Quelldatei wird bytegleich zur regulären M6-Prüfung des Workers gegeben. Dessen Importhinweise beachten. |
| inverse | Nur für zwei vorhandene Desorptionstabellen mit übereinstimmenden Endpunkten. Nutzt die streng eindeutige pC(Theta_l)_de in umgekehrter Reihenfolge als Grundlage für Theta_l(pC)_de. Die Vorwärtswerte werden nicht sortiert oder geglättet. Das Protokoll nennt Anstiege und die größte Differenz an den ursprünglichen Stützstellen in kg/m³. |
| rh | Nur für eine einzelne streng steigende Theta_l(RH) mit relativer Feuchte von 0 bis 1, WATER_TIGHT und KLEFF = 0 s. Umrechnung bei 293,15 K mit ρ Rᵥ T = 1000 × 461,5 × 293,15. Die linearen Abschnitte über relativer Feuchte werden auf der logarithmischen Saugdruckachse mit bis zu 1/150 Dekade Schrittweite abgetastet. Nass- und Trockenendpunkte bei pC 0 und 12, Flüssigleitfähigkeit näherungsweise 10⁻⁵⁵ s. |

Die abgeleiteten M6-Tabellen dienen dem Vergleich. Nur die vom Worker unterstützten Größen werden in das Rechenmodell übernommen. Identische Tabellen garantieren keine identische Interpolation oder automatische Materialmodellwahl. Einheiten, Umkehrbarkeit, Sonderkennzeichen, Richtungen und Transportfunktionen vor Freigabe prüfen. Insbesondere sind Rohdaten einer nicht eindeutigen Vorwärtstabelle und eine aus der Inversen abgeleitete Tabelle verschiedene Modellannahmen.

Erst nach erfolgreicher Prüfung aller ausgewählten Dateien wird model.hygro.json geschrieben. import.json enthält Quell- und Ausgabeprüfsummen, Umrechnungsdaten und Hinweise. Pro Material gibt es eine M6-Arbeitsdatei und das Prüfprotokoll des Workers. Die gesonderte Gitter- und Zeitstudie kann das resultierende Projekt über das Feld project laden, siehe [Konvergenz](Konvergenz.md).

## Sättigung untersuchen

```text
cargo run --release --locked --bin saettigung -- Vergleich/model.hygro.json Bilanz
```

Für gekoppelte, feste Netze und eine externe, lückenlose Stunden-CSV mit erster Spalte time_utc im ISO-Format. Die gesamte Datei bildet den Rechenzeitraum. Für die Diagnose ersetzen Feldaufnahmen die ursprünglichen Sensoren in den Laufkopien. Die tatsächliche Ausgabehäufigkeit kann durch die Speichergrenze des Workers reduziert sein.

1. Das Programm beginnt mit dem Projektzeitschritt und prüft bei Bedarf kleinere Werte aus 60, 30, 15 und 5 Minuten. Jeder Versuch startet mit den ursprünglichen Anfangsbedingungen.
2. Pro Stufe steht zunächst der Standardlauf an. Bei numerischem Abbruch oder verletzter Bilanz wird für kompatible Projekte zusätzlich der bestehende Druckansatz des Solvers aufgerufen. Ist mixed_pressure vorgegeben, bleiben alle Versuche im Druckmodus. Dort wird oberhalb der Sättigung Flüssigwasserdruck zur zusätzlichen Zustandsgröße. Die Speicherkurve bleibt unverändert. Der Wechsel wird im Ergebnis ausgewiesen.
3. Bei einem datierten Konvergenzfehler wird der Zeitraum bis zur Stunde vor dem Fehler separat nachgerechnet, sofern möglich. diagnostic_prefix nennt den höchsten Anteil am jeweiligen Kurvenende in den gespeicherten Zuständen, mit Zellnummer, Ausdehnung, Zeitpunkt, Temperatur und Restkapazität. Die Nähe zum Kurvenende ist ein Hinweis. Sie beweist weder die Fehlerursache noch einen Schaden.
4. status.json enthält die Versuche und den ersten numerisch akzeptierten Lauf unter accepted. Die technischen Prüfgrenzen für den gesamten modellierten Ausschnitt betragen 10⁻⁵ kg Wasserbilanz, 2 J Wärmebilanz und 10⁻⁶ kg/m³ Kennlinienüberschreitung. Zusätzlich werden die Druckangaben auf Konsistenz geprüft. near_limit markiert ab 99 % der Speicherkapazität, unabhängig von der relativen Luftfeuchte. Bei Fehlerstatus, fehlender Datei oder leerem accepted liegt kein verwendbarer Gesamtlauf vor.

Diese Prüfung ersetzt weder die räumliche und zeitliche Konvergenzstudie noch die fachliche Freigabe. Die Prüffälle enthalten eine analytische Wassersäule mit 20 mm Druckhöhe, vier Zellen und 171,675 Pa im ersten Zellzentrum.

```text
cargo test --release --locked --bin m6vergleich --bin saettigung --bin konvergenz
```
