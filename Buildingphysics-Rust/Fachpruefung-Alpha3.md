# KIONOV.buildingphysics · Fachprüfung 0.6.0-alpha.3

> Dieser Bericht dokumentiert einen früheren Testlauf. Pfade unter `Testlaeufe/` verweisen auf lokale Protokolle und Bilder. Die [Anleitung zum Nachprüfen](../CONTRIBUTING.md) beschreibt die Tests im aktuellen Quellstand.

13. Dezember 2026 · [Südtirol und Alto Adige](Suedtirol-IT-BZ.md) · [Plan-Import starten](Plan-Suedtirol.cmd) · [Bisherige Abnahme](Abnahme-Alpha2.md)

**Ergebnis.** Die untersuchten Rechenwege sind für weitere Entwicklungsversuche geeignet. Das grobe Netz unterschätzt am untersuchten Anschluss die Wärmebrückenkennwerte und die niedrigste Oberflächentemperatur. Es gibt keine fachliche Freigabe für Nachweise. 50 Tests im Gesamtlauf (`Testlaeufe/Fachtest3.txt`) und ein ergänzender 3D-Test (`Testlaeufe/Anker4.txt`) bestanden. Die numerischen Verfahren der App wurden für diese Untersuchung unverändert gelassen.

## KIONOV.plan als Datenquelle

1. In KIONOV.plan den aktuellen Grundriss über **Analyse** als JSON exportieren. Vor der Übergabe Quelle und Version der Eingaben in den Gruppen Hülle und Sonnenstand ergänzen. Ein vorhandener Dateistand wird von Plan nicht überschrieben.
2. Unter Windows [Plan-Suedtirol.cmd](Plan-Suedtirol.cmd) starten und die JSON-Datei wählen oder darauf ziehen. Unter Linux im Paket `sh Plan-Suedtirol.sh "/pfad/Analyse.json" --it` verwenden. Der normale JSON-Import funktioniert ohne die Vorwahl Südtirol.
3. Unter **Standort und Nutzung** Gemeinde, Koordinaten, Nordrichtung, Zeitversatz, Stichtag, Gebäudenutzung und Art des Vorhabens kontrollieren. Für den BZ-Einstieg sind Italien und die autonome Provinz Bozen gesetzt. Die Gemeinde bleibt bewusst offen. Ohne vollständige Sonnenangaben erscheinen Orientierungswerte als Vorgaben. Die Ausrichtung muss dann bestätigt werden.
4. Unter **Prüfstand** offene Punkte klären. Schichten, Wetterreihe, Anschlussgeometrie, Belegung und Messdaten ergänzen. Als eigene `.kionovbp`-Datei speichern. Bei einer neuen Planrevision ein neues Projekt importieren. Es gibt noch keinen automatischen Abgleich mit manuell bearbeiteten Varianten oder Rückschreiben in CAD.

| Daten | Übernahme |
|---|---|
| Geometrie | Räume, Flächen, Öffnungen, Geschosse, Kennungen, Revision, offene Geometrie und Fragen. Der aktuelle Export beschreibt Y nach unten. Die Schnittstelle spiegelt die Y-Koordinaten von Konturen, Achsen, Flächen, Normalen und Öffnungen. Ältere Muster mit Y nach oben bleiben erhalten. |
| Hülle | Dokumentierte U-Werte für Fenster, Türen, Boden und Dach in beiden Varianten. Die Dämmstärken A/B und der Restwiderstand bleiben Quellangaben. Aus zwei Zahlen lässt sich kein belastbarer Schichtaufbau für Wärme- und Feuchtetransport ableiten. |
| Sonne | Breite, Länge, Norden und Zeitversatz als Gruppe. Datum und Ortszeit werden bei vollständiger Angabe für Tageslicht verwendet. Aus einem Sommerzeitversatz folgt kein ganzjähriger Zeitzonenverlauf. |
| Herkunft | SHA-256 der Datei, Eingabegruppen mit Quellen, Versionen, Sonnenstandsdatum und gegebenenfalls Plan-Prüfsummen in `project.plan_inputs` bzw. `project.source`. Der Import gleicht vorhandene Eingabesignaturen und Modellbezüge ab. Dies belegt keine Echtheit der CAD-Quelle. |
| Fehlende Angaben | Bei unvollständiger Hülle bleiben einzelne Vorgaben der App stehen. Das Nutzungsprofil kann nicht aus der Nutzungsdauer abgeleitet werden. Klimamittel ergeben keine Wetterzeitreihe. Die App übernimmt keine Plan-Ergebnisse als eigene Berechnungen. |

Exportdefinition in Plan (`../Plan-Rust/src/analyse.rs`) · [Rust-Adapter](src/plan.rs) · [Vertragstest](tests/plan_bz.py) · Prüfprotokoll (`Testlaeufe/Plan-BZ-01/OK.txt`) · Italienische Windows-Ansicht (`Testlaeufe/Alpha3/Plan-IT.png`)

Die Testdatei bildet das lokale Plan-Format synthetisch nach. Die App hat neun Zonen und 35 Flächen übernommen. Veralteter Stand, veränderte signierte Eingaben, falsche Einheit und widersprüchlicher Azimut wurden beim BZ-Einstieg abgewiesen. Der Test lief unter Windows und der Import mit Kontrolle von Provinz, Nordwinkel und Fensterwert auch im isolierten Grat-Gast (`Testlaeufe/Grat-Alpha3/console.log`). Die Bildschirmprobe unter Windows blieb beim automatischen Schließen am Schutz ungespeicherter Importe hängen. Nur ihr eigener Testprozess wurde beendet. Die separat gespeicherte Projektdatei ließ sich wieder öffnen. Ein frischer Export aus einer laufenden Plan-Sitzung und der Windows-Dateiauswahldialog stehen als Praxistest aus.

## Wärmebrücken

Ein 0,60 m breiter Ausschnitt aus 300 mm Ziegel und 60 mm Klimaplatte enthält einen 60 mm breiten Streifen. Im 3D-Modell durchstößt ein quadratischer Anker mit 24 mm Seitenlänge den Aufbau. Innen 20 °C, außen −5 °C. Die Werte beziehen sich auf Variante A. Trotz kleiner Flussbilanzreste kann der lokale Gitterfehler groß sein.

| 2D-Vergleich | App Ψ in W/(m·K) | Unabhängige FEM Ψ | Betrag der Differenz |
|---|---:|---:|---:|
| Auflösung 12, FEM 30 mm | 0,107020 | 0,123318 | 0,016298 |
| 24, FEM 15 mm | 0,111250 | 0,119087 | 0,007837 |
| 48, FEM 7,5 mm | 0,114078 | 0,117463 | 0,003384 |
| 72, FEM 5 mm | 0,115104 | 0,117045 | 0,001942 |

[Eigene bilineare Finite-Elemente-Rechnung](tests/elemente.rs) mit Symmetrie, integrierten Wärmeübergängen und direkter Bandzerlegung. Die feinsten Ergebnisse unterscheiden sich um 1,66 % bezogen auf die FEM. Beide Gitter sind endlich. Der Unterschied ist keine gesicherte Fehlerschranke.

| 3D-Vergleich | Zellen oder Knoten | χ in W/K | T min in °C |
|---|---:|---:|---:|
| App 12 | 2.340 | 0,005800 | 6,634 |
| App 24 | 15.600 | 0,006051 | 7,013 |
| App 60 | 223.260 | 0,006395 | 7,265 |
| App 42 lokal verfeinert | 123.970 | 0,006457 | 7,288 |
| Unabhängiges Viertelmodell, 6 mm | 127.551 | 0,006662 | 7,483 |
| Unabhängiges Viertelmodell, 4 mm | 427.427 | 0,006601 | 7,438 |

[Das separate Knotennetz](tests/punkt.rs) bestimmt χ aus zwei Rechnungen mit und ohne Anker auf identischen Gittern. Die beiden feinsten unabhängigen Ergebnisse unterscheiden sich noch um 0,000061 W/K und 0,044 K. Gegenüber dem 4-mm-Vergleich liegen die lokal verfeinerten App-Werte um 2,18 % und 0,150 K niedriger. Für diesen Anschluss liefert die lokale Verfeinerung bei geringerem Aufwand die bessere Annäherung. Vor einer Entscheidung im Grenzbereich weiter verfeinern und Bezugsmaße abstimmen. Die Testgrenzen im Code sind interne Regressionskontrollen.

## Energie, Raumklima und Licht

[Rechenfälle](tests/referenz.rs) · Ausgabe (`Testlaeufe/Fachtest3.txt`)

- Zwei gekoppelte Räume starten bei 25 und 15 °C. Die analytische Lösung zerlegt die Bewegung in Mittelwert und Temperaturdifferenz. Der maximale Stundenfehler über beide Räume und 24 Stunden sinkt bei 60, 30, 15 und 7,5 Minuten von 0,442 über 0,226 und 0,114 auf 0,057 K.
- Bei 20 °C, 60 m³, zwei Personen und einem kontinuierlichen Außenluftvolumenstrom von 30 m³/h erreicht das Modell nach 24 Stunden 59,326 % relative Feuchte und 1.619,993 ppm CO₂. Die unabhängige Stoffbilanz verwendet 17,28 g/m³ als Näherung für die Sättigungsdichte.
- Der direkte Sonnenanteil am zentralen Messpunkt beträgt 38.760, 19.380 und 0 lx bei 0, 50 und 100 % Abschirmung. Alle 25 Punkte je Stufe wurden geprüft. Die ursprüngliche Erwartung am rechten Fensterrand wurde wegen der Abweichung zwischen 12 UTC und Sonnenmittag korrigiert. Sonnenhöhe näherungsweise 43,5°, interne Toleranz 1,5 % an besonnten Punkten. Ergänzend liegt die diffuse Fensterintegration vor. Mehrfachreflexionen und dynamische Abschattung bleiben offen.

## Akustik und Messvergleich

Im Modellraum wurden vier Änderungen um jeweils 10 dB getrennt untersucht. Bei 500 Hz erhöht sich die Pegeldifferenz bei verbesserter Trennwand um 7,404 dB und bei Verbesserung aller Flanken um 0,371 dB. Der Anlagenpegel sinkt mit Luftschalldämpfung um 9,986 dB und bei zusätzlicher Körperschalldämpfung um 0,0014 dB. Das Ergebnis gilt für die hier gewählten Weganteile. Im Beispiel dominiert der Luftweg der Anlage. Über sieben Oktaven wurde die Veränderung mit der energetischen Summe verglichen.

**Keine realen Messdaten im geprüften Bestand.** Die beigelegte Produktdatei enthält ausdrücklich Musterwerte. Sie ist kein unabhängiger Messbericht. Das Vergleichsprogramm (`Akustikvergleich.exe`) liest eine zusätzliche Beobachtungsdatei ein. [Quelltext](examples/akustikvergleich.rs) · [CSV-Vorlage](fixtures/Messungen.csv) · Synthetischer Funktionstest (`Testlaeufe/Messvergleich-01/OK.txt`)

```powershell
Get-FileHash .\Projekt.kionovbp -Algorithm SHA256
.\Akustikvergleich.exe .\Projekt.kionovbp .\Messungen.csv .\Vergleich.csv
```

UTF-8, Komma als Trennzeichen, Dezimalpunkt. Eine Zeile je Oktave und Größe. Für reale Messungen `kind=measurement`, für Funktionstests `synthetic`. `source` bezeichnet das Messprotokoll, `setup` den dokumentierten Aufbau einschließlich Sende- und Empfangspositionen und Betriebszustand. Projektdatei mit Kleinbuchstaben-Hash, Variantenname, Zonen-ID, Hz, Größe, Einheit, Messwert und Unsicherheit in derselben Einheit angeben. Zulässig sind T30 in s und D, L_impact, L_plant, L_air, L_solid, L_indoor, R_glass, R_facade in dB. Nur deckungsgleiche Messgrößen vergleichen. Ein bewerteter Einzahlwert kann keine Oktavreihe ersetzen. Die Unsicherheit wird ausgewiesen und ergibt keine automatische Toleranz.

Das Programm prüft den aktuellen Rechenstand und schreibt Modell minus Messwert. Es verweigert doppelte Zeilen, falsche Projektbezüge und die Verwendung des mitgelieferten Beispiels als reale Messung. Die tatsächliche Herkunft, Kalibrierung und Eignung des Aufbaus müssen am Protokoll geprüft werden.

Windows-Paketprüfung (`Testlaeufe/Windows-Alpha3/Pruefprotokoll.txt`) · Linux-Paket unter Grat (`Testlaeufe/Grat-Alpha3/environment.json`) · Bestandsimporte (`Testlaeufe/Import-Alpha3/Pruefprotokoll.txt`)
