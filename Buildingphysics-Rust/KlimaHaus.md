# KlimaHaus in KIONOV.buildingphysics

Unter **Auswertung → KlimaHaus → Statik** die Variante wählen. Ein eigenes Projekt lässt sich als erstes Argument an [KlimaHaus.cmd](KlimaHaus.cmd) unter Windows oder `sh Linux/KlimaHaus.sh` unter Linux übergeben. Die Startdateien im portablen Paket öffnen ohne Argument das [Wohnbeispiel](#wohnhaus-mit-bestätigter-höhenlage) als neue Studie. Die statische Rechnung benötigt eine lokal verfügbare, lizenzierte Vorlage 1.3.7. Die mitgelieferten 24 Wetterstunden erlauben einen Tageslauf. Der Jahresvergleich im Stundenmodell bleibt dabei leer.

Im Entwicklungsordner bevorzugt der Windows-Start `Haus-am-Hof-Wohnen-Vier-Excel.kionovbp` mit den lokalen Referenzen, dann `Haus-am-Hof-Wohnen-Vier.kionovbp` ohne Referenzen. Beide verwenden das vollständige Wetterjahr und vier Bewohner. Ersatzweise öffnet er die frühere Studie `Haus-am-Hof-Bezugshoehe.kionovbp` oder die Grundstudie, sofern vorhanden. Das Linux-Skript nutzt zuerst eine explizit neben dem Skript bereitgestellte `Haus-am-Hof.kionovbp`, dann die Vier-Personen-Studie ohne Windows-Referenzen und anschließend das Paketbeispiel.

## Gebäudehülle am Modell prüfen

Öffne **KlimaHaus → Hülle** und wähle A oder B. Die Tabelle zeigt für jede Teilfläche den zugehörigen Raum, die Fläche, den U-Wert und das Produkt U × A. Eine Außenwand an zwei Räumen kann mit derselben Kennung mehrfach erscheinen. Vergleiche die Teilflächen mit dem Grundriss.

Die Seitenleiste zeigt die Konturfläche, das Nettovolumen und das Verhältnis der Hüllfläche zum Konturvolumen (S/V). Die Summe U × A berücksichtigt hier weder Wärmebrücken noch Temperaturkorrekturen. Unter **Prüfpunkte** stehen offene Angaben etwa zur Nordrichtung, zur Nutzung oder zur Dicke von Boden und Dach. Die Erklärungen verwenden dieselben Bezeichnungen wie die Planunterlagen.

Unter **Pläne** kannst du Grundriss, Schnitt und Fassade direkt am Modell prüfen. Diese Ansichten stehen auch ohne Excel und ohne geladene ProCasaClima-Vorlage zur Verfügung.

## Haus am Hof als eigene Kopie öffnen

Unter **Öffnen → KlimaHaus-Beispiele** eine Studie wählen. Die App startet in der Jahresbilanz. Bei den Außenmaßen ist A ausgewählt, bei den anderen Beispielen B. Bei ungespeicherten Änderungen bleibt das bisherige Projekt bis zur Bestätigung geöffnet. Jede Studie startet ohne Projektpfad, hochgeladene Belege oder Excel-Referenz. Unter **Speichern** eine neue Datei anlegen. Die Originalvorlage bleibt unverändert.

| Beispiel | Annahmen | Option für die Kommandozeile |
| --- | --- | --- |
| Wohnen | Neubau in Bozen mit vier Personen | `--kh-residential-example` |
| Umbau | Bestand und Sanierung mit Zuordnung der Planänderungen | `--kh-renovation-example` |
| Nature | Wasserbilanz und Solaranlagen auf dem 35° geneigten Dach | `--kh-nature-example` |
| KlimaHaus R | Größere Sanierung erster Stufe, Bestand vor 2005, Kesselvergleich über 30 Jahre | `--kh-r-example` |
| KlimaHaus R · Sockel und Wärmebrücken | R Solar mit detaillierter Bodenplatte F2 und konservativem Ansatz für 122 Anschlüsse | `--kh-r-a11-example` |
| Nature mit zentraler Lüftung | Eine private Wohnung in Bozen, zwei unterschiedliche Betriebspunkte und Auslegung nach Raumvolumen | `--kh-nature-ventilation <Geräteliste>` |

Unter **Planungsstudien** stehen sechs weitere Variantenpaare zur Wahl. Haben die App und die lokale Vorlage Zugriff auf `clima/clima_Bolzano.csv`, ist **Stationsdaten für Bozen aus ProCasaClima 1.3.7 laden** vorausgewählt. Diese Option betrifft beide Varianten. Das Wetterjahr der separaten Stundenrechnung ist unabhängig davon wählbar.

| Planungsstudie | Inhalt | Option für die Kommandozeile |
| --- | --- | --- |
| Außenmaße und Gebäudehülle | L-förmiges Wohnhaus, Geschossdecken und Bodenplatte | `--kh-exterior-example` |
| Entwurf mit Sonnenschutz | Außenjalousien, Dämmung, Fenster, Nachtlüftung und PV | `--kh-design-example` |
| Fachplanung mit Anlagen und Kosten | Wärmepumpe, Lüftung, Bauteilmengen und 30 Jahre Kosten | `--kh-engineering-example` |
| Fachplanung mit Nature und Wasser | Dieselbe Planung mit Grundstück, Sanitärdaten und Ökobilanz über 100 Jahre | `--kh-balance-example` |
| [Nature · PV, Lüftung und Kühlung](#nature-mit-mehr-zuluft-und-pv) | Ein zusätzliches PV-Modul, mehr Zuluft und eine höhere elektrische Kühlleistung in B | `--kh-nature-systems-example` |
| [Nature · Sockel und Einbau A.11](#nature-mit-sockel-und-einbau) | Bodenplatte F2, Auflager, Fenster und Tür mit Ersatzwerten für 120 Wärmebrücken | `--kh-nature-details-example` |

Für eine neue lokale Kopie kann man die Bauteilstudie mit einem der sechs Schalter öffnen. Zur Berechnung mit den [Stundenwerten aus der Station](#stundenklima-aus-procasaclima-verwenden) den Schalter `--kh-station-hours` ergänzen. Speichern und Export sind zwei Aufrufe.

```powershell
& $bp ./Beispiel/Bauteile.kionovbp --kh-balance-example --kh-station-hours --save ./Bilanz.kionovbp --de
& $bp ./Bilanz.kionovbp --kh-dossier ./Bilanz-Mappe --de
```

Die Jahresbilanz in **Statik** verwendet den gewählten Klimastandort in der lokal lizenzierten ProCasaClima-Vorlage. Das separate Stundenmodell verteilt vier Personen rechnerisch gleichmäßig auf neun Zonen. Das mitgelieferte Wetter enthält nur einen Tag. Liegt im geöffneten Beispiel für Bozen ein bestätigtes vollständiges UTC-Wetterjahr vor, bietet der Dialog dessen Übernahme an. Die Auswahl lässt sich vor dem Projektwechsel abwählen. Die App prüft die lückenlose Stundenfolge vom 1. Januar um 01 Uhr bis zum folgenden 1. Januar um 00 Uhr, einschließlich Schaltjahren. Aus dem offenen Projekt übernimmt sie dabei nur das Wetter. Ein anderer Standort oder ein unterjähriger Datensatz ist als Quelle ausgeschlossen.

### Wetterjahr für das Stundenmodell wählen

Unter **Öffnen → KlimaHaus-Beispiele → Wetterjahr** eine lokale CSV für Bozen eintragen und **CSV prüfen** wählen. Windows bietet zusätzlich die Dateiauswahl an. Die App listet vollständige Kalenderjahre auf. Ein Klick auf das Jahr führt zur vorherigen Auswahl zurück. Dort steht bei **Separate Stundenrechnung**, aus welchem Jahr und welcher Quelle die Daten stammen. Die erste Auswahl lädt noch kein Beispiel. Erst mit dem Klick auf eine Studie entstehen die beiden neuen Varianten.

* Die Datei verwendet das Format von [Bozen-24h.csv](fixtures/Bozen-24h.csv) mit Komma als Feldtrenner und Dezimalpunkt. Pflichtfelder sind `time_utc`, `temperature_c`, `rh_pct`, `rain_mm`, `wind_ms` und `wind_from_deg`. Für die solaren Gewinne zusätzlich `ghi_wm2`, `dni_wm2` und `dhi_wm2` gemeinsam angeben.
* Jede Zeile benennt das Ende einer Stunde in UTC. Für 2024 reicht die Folge von `2024-01-01T01:00:00Z` bis einschließlich `2025-01-01T00:00:00Z`. Das ergibt 8.784 Stunden. Ein gewöhnliches Jahr hat 8.760 Stunden. Zusätzliche Stunden vor und nach einem Jahr sind erlaubt. Lücken, doppelte Stunden oder ungültige Messwerte machen die Serie unbrauchbar.
* Die CSV enthält keinen Ortsnachweis. Prüfe selbst, ob der Datensatz für Bozen geeignet ist. Die Kopie enthält die gewählten Stunden, den Dateinamen und die SHA-256-Prüfsumme der ausgewählten, einheitlich ausgegebenen CSV-Zeilen einschließlich Kopfzeile. Der vollständige Pfad bleibt lokal.
* Ein abgewähltes Jahr führt zum mitgelieferten Tag. Für ein bereits geöffnetes, passendes Beispiel kann man zum ursprünglich zugeordneten Wetterjahr zurückkehren. Die Stunden der ProCasaClima-Station werden separat in **Planungsstudien** gewählt.

Die Option `--kh-weather-year JAHR CSV` gilt für genau ein KlimaHaus-Beispiel und wirkt auf beide Varianten. Folgende Aufrufe erzeugen den Entwurf mit Sonnenschutz. Die eigene Datei `Bozen.csv` muss das gewählte Jahr enthalten.

```powershell
.\KIONOV-buildingphysics.exe Beispiel\Bauteile.kionovbp --kh-design-example --kh-weather-year 2024 .\Bozen.csv --save .\Entwurf-2024.kionovbp --de
```

```sh
sh Linux/Start.sh Beispiel/Bauteile.kionovbp --kh-design-example --kh-weather-year 2024 ./Bozen.csv --save ./Entwurf-2024.kionovbp --it
```

Für den [offiziellen Stationsdatensatz](#stundenklima-aus-procasaclima-verwenden) beim Speichern zusätzlich `--kh-station-hours` angeben. Die ProCasaClima-Station verwendet weiterhin ihre eigenen 8.760 Stunden, auch wenn das lokale Wetterjahr den 29. Februar enthält.

Der [Offline-Test](tests/check_klimahaus_hourly_year.py) erzeugt seine eigene synthetische Serie. Er prüft beide Jahreslängen, die Februarstunden und die unveränderten statischen Eingaben. Ungültige Kombinationen dürfen keine Zieldatei hinterlassen. Mit `--generator` prüft er zusätzlich das kompilierte Beispiel `klimahaus_jahr` und die Prüfsumme der ausgegebenen CSV.

### Rechenbeispiele und Prüfgrenzen

Beide Studien verwenden ein Wohnhaus in Bozen auf 262 m, vier Personen, neun geregelte Zonen und 0 m Höhenversatz zur Station. Im Neubau ist Norden im Modell oben. Die Varianten unterscheiden sich auch bei den Bauteilen und Anlagen. Im Sanierungsbeispiel ändert sich zudem die Annahme zur öffentlichen Nutzung. Die Kostendifferenz lässt sich daher keinem einzelnen Austausch zuordnen.

| Studie | Variante | Heizwärme kWh/a | Sensible Kühlung kWh/a | Gesamtkosten über 30 Jahre |
| --- | --- | ---: | ---: | ---: |
| Nature mit Bodenplatte F2 | A | 22.950,93 | 1.278,40 | 148.156,61 € |
| Nature mit Bodenplatte F2 | B | 22.098,48 | 49,06 | 169.319,99 € |
| KlimaHaus R mit Bodenplatte F2 | A | 24.821,79 | 1.088,02 | 181.246,42 € |
| KlimaHaus R mit Bodenplatte F2 | B | 25.666,44 | 358,66 | 178.297,08 € |

- **Neubau** · Flachdach, Wärmepumpe, PV mit 4,0 bzw. 6,0 kWp und 25° Neigung. Für 120 Anschlüsse gilt konservativ ψ = 1 W/(m·K). Beide Varianten erreichen in diesem Rechenbeispiel Klasse F. Die Deckungsanteile von 53,38 % und 56,37 % liegen unter 60 %. Der ICC beträgt 389 und 514. Der [Nature-Richtlinie 2026](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf) zufolge sind für diesen Fall unter anderem Klasse A und ein ICC von höchstens 250 zu prüfen. Produktnachweise und Prüfberichte bleiben offen.
- **Sanierung** · Bestandskessel in A und angenommener Pelletkessel in B, Satteldach mit Gauben, Solarthermie und PV mit 3,0 bzw. 4,4 kWp. Für 122 Anschlüsse gilt der konservative Ansatz. Beide Varianten erreichen Klasse G. Für KlimaHaus R bleibt die Anforderung der Klasse B offen. Der alternative Nachweis bei dokumentierten Bindungen ist im Beispiel nicht belegt. Bei Kessel A liegt der angesetzte Wirkungsgrad von 92,1 % unter dem rechnerischen Grenzwert. Maßgeblich für die Prüfung sind die Abschnitte 5.3 und 7.1.1 der [technischen Richtlinie](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf).

**Rechenwege vergleichen** · Die lokale Statik und vier in Excel neu berechnete Entwurfskopien der Vorlage 1.3.7 stimmen bei 9.039 ausgewählten Ergebnissen überein. Je Fall wurden 811.598 Formelpositionen geprüft. Darin enthalten sind auch übereinstimmende Leerwerte und Fehlerzustände. Die Entwurfskopien wurden mit deaktivierten Makros gerechnet. Der gesonderte [Test von ESPORTA und IMPORTA](#bodenplatte-f2-und-mobilität-prüfen) verwendet die Makros in zwei registrierten Beispielprojekten. Die Zertifizierung bleibt Aufgabe der Agentur.

**Wie genau ist die Übereinstimmung?** Von 8.695 Zahlen unter den 9.039 ausgewählten Ergebnissen unterscheiden sich 14 in den letzten Nachkommastellen. Die größte absolute Differenz beträgt rund 7,11 × 10⁻¹⁵ in der jeweiligen Einheit. Der [Kennwertvergleich](src/klimahaus/static137/reference.rs) verwendet 10⁻⁷ als absolute und 10⁻⁹ als relative Toleranz. Der [Vergleich aller ausgewerteten Formelzellen](#zellvergleich-mit-procasaclima) hat eigene Grenzen.

**Welche Zellen bleiben ohne verwertbaren Wert?** In den vier Entwurfskopien sind 247.173 der 3.246.392 geprüften Formelpositionen auf beiden Seiten leer. 257.134 enthalten denselben Tabellenfehler. Davon entfallen 218.364 auf das Hilfsblatt für die italienischen Klimadaten. Eine übereinstimmende Fehlermeldung belegt keinen Zahlenwert. Für die verwendete Station Bozen wurden die 8.760 Stunden gesondert abgeglichen. Der [Test der 8.104 Ortsauswahlen](#klimastandort-in-italien) prüft Namen und Bezugshöhen. Für einen anderen Standort sind die verwendeten Klimawerte und die Jahresbilanz nochmals zu prüfen.

Die statische Bilanz nutzt für diese Ergebnisse das Stationsprofil Bozen. Für den getrennten lokalen Stundenlauf wurde das Wetterjahr 2022 verwendet. Unter **Ansätze** und in `Methodenansaetze.csv` steht der wirksame Wert aus `HWB-Qh!J15` neben der Summe der linearen und punktförmigen Wärmebrücken des Stundenmodells. Der statische Wert enthält bereits die Korrekturen der Arbeitsmappe. Er darf nicht nochmals als Zuschlag in die Statik eingehen.

Ein Rechenversuch für Neubau A zeigt die Größenordnung. Die Stundenrechnung mit 0 W/K für Wärmebrücken ergibt 1.700 kWh Heizbedarf. Wird versuchsweise der wirksame Gesamtwert von 268,17 W/K als Verlust an die Außenluft nach Zonenfläche verteilt, ergeben sich 13.785 kWh. Mit zusätzlicher Angleichung der Grundlüftung von 16,08 auf 30,43 W/K sind es 14.489 kWh. Die verbleibende Differenz von 8.462 kWh umfasst weitere Unterschiede, darunter Wetter, Erdreich und Bilanzverfahren. Für die Planung sind die tatsächlichen Längen, ψ-Werte, Bezugstemperaturen und Punktverluste erforderlich.

Die beiden Dateien lassen sich mit einer lokalen Wetterdatei neu erstellen. Die Option `--kh-weather-year 2022 $wetter` weglassen, wenn nur die statische Jahresrechnung und der mitgelieferte Beispieltag benötigt werden. Die Vorlagen- und Klimadateien bleiben lokal.

```powershell
& $bp ./Beispiel/Bauteile.kionovbp --kh-nature-details-example --kh-weather-year 2022 $wetter --kh-station-hours --save ./Neubau.kionovbp --de
& $bp ./Beispiel/Bauteile.kionovbp --kh-r-a11-example --kh-weather-year 2022 $wetter --kh-station-hours --save ./Sanierung.kionovbp --de
& $bp ./Neubau.kionovbp --kh-template $vorlage --kh-dossier ./Neubau --de
& $bp ./Sanierung.kionovbp --kh-template $vorlage --kh-dossier ./Sanierung --de
& $bp --kh-verify-dossier ./Neubau
& $bp --kh-verify-dossier ./Sanierung
```

### Annahmen für Nature und R

Im Beispiel Nature mit Solarthermie und in KlimaHaus R ist A als öffentliches Gebäude und B als privat angesetzt. Die PV-Anlagen haben 3,00 bzw. 4,40 kWp. Das separate Lüftungsbeispiel nutzt die [Geräteliste der Agentur](https://www.klimahaus.it/de/liste-wohnraumlueftungsgeraete--10-1179.html) vom 22.12.2026. Beim ersten Aufruf die lokale Datei auswählen oder ihren Pfad eingeben. Die App prüft die SHA-256-Prüfsumme und verwendet den zweiten Betriebspunkt in den Zeilen 35 und 36. Sie erkennt auch die Ausgabe vom 05.11.2026 mit den Zeilen 33 und 34. Die Makros werden nicht ausgeführt. Neuere Ausgaben brauchen eine eigene Prüfung.

| Lüftung | A | B |
| --- | ---: | ---: |
| Volumenstrom im Prüfpunkt und in der Auslegung | 245 m³/h | 315 m³/h |
| Erforderlicher Volumenstrom | 246,31 m³/h | 270,96 m³/h |
| Anteil des maximalen Volumenstroms | 70 % | 70 % |
| Wärmerückgewinnung | 81 % | 91 % |

Das Stundenmodell des Lüftungsbeispiels verwendet den angegebenen Volumenstrom ohne zusätzliche Nachtlüftung. A verfehlt das Volumenstromkriterium. B erreicht es. Beide Fälle lassen die Lüftungsführung, die realen Messprotokolle und den baulichen Radonschutz zur Prüfung offen. Das Beispiel enthält die Gemeinde Bozen und den modellierten Bodenkontakt. Die Ergebnisse sind für die technische Prüfung bestimmt.

Für die Kommandozeile das unveränderte `Beispiel/Bauteile.kionovbp` oder dessen Fassung mit zugeordnetem Wetterjahr und einen freien Ausgabepfad verwenden. Es ist immer genau eine Beispieloption zulässig. Die Prüfung umfasst das Gebäudemodell und die Projektstruktur. Das Programm lädt bei diesem Einstieg keine extern verknüpfte Zeichnung nach.

```powershell
.\KIONOV-buildingphysics.exe Beispiel\Bauteile.kionovbp --kh-nature-example --save Nature.kionovbp --de
.\KIONOV-buildingphysics.exe Beispiel\Bauteile.kionovbp --kh-r-example --save Sanierung.kionovbp --de
.\KIONOV-buildingphysics.exe Beispiel\Bauteile.kionovbp --kh-nature-ventilation "$env:KIONOV_KH_VMC" --save Luft.kionovbp --de
```

```sh
sh Linux/Start.sh Beispiel/Bauteile.kionovbp --kh-r-example --save Sanierung.kionovbp --it
```

## Was lokal läuft

Die Rust-Bibliothek [Rechenblatt](Rechenblatt/src/lib.rs) liest die unveränderte, leere Vorlage in der Version **1.3.7**. Sie wertet die benötigten Formeln mit den Eingaben der Variante selbst aus. Sie startet weder Excel noch VBA. Gespeicherte Formelergebnisse in der Projektmappe dienen ausschließlich dem Abgleich. Der Export der Statik berechnet zusätzlich die hinterlegten statischen Blattbereiche und listet nicht auswertbare Funktionen und Fehlwerte getrennt auf. Die dynamische Simulation von ProCasaClima ist ausgenommen.

Die lokale Berechnung braucht eine rechtmäßig verfügbare Vorlage. Die Datei enthält auch die für die Standortauswahl verwendeten Tabellen. Die Vorlage, Klimadatenbank, Herstellerprogramme und privaten Projektdateien sind nicht im Quellpaket enthalten. Maßgeblich sind die [Lizenzbedingungen der Agentur](https://www.agenziacasaclima.it/it/certificazione-edifici/procasaclima-termini-di-licenza-1607.html).

- **Windows** findet die Datei normalerweise unter `%USERPROFILE%\Documents\CasaClima\ProCasaClima\template\ProCasaClima 2022 V.1.3.7.xlsm`. Entscheidend ist die interne Version.
- **Linux** sucht unter anderem unter `~/.local/share/kionov/klimahaus/` nach demselben Dateinamen.
- In der App lässt sich **Vorlage 1.3.7 wählen**. Alternativ die Variable `KIONOV_KH_TEMPLATE` auf die vollständige Datei setzen. Die Kommandozeile unterstützt `--kh-template`.

Ohne Vorlage bleiben Stundenrechnung, Planableitung und [ältere Monatsabschätzung](KlimaHaus-Vergleich.md) zugänglich. Die Stundenrechnung verwendet ein konkretes Wetterjahr und ihr eigenes Modell. Ihre Ergebnisse dürfen auch beim gleichen Gebäude von den statischen Kennzahlen abweichen.

## Vom Modell bis zur Prüfung

1. **Modell und Hinweise** prüfen. Beheizte Zonen und angrenzende Bereiche, Nordrichtung, Außenmaße, Fundamentbezug und Aufbau der Hüllflächen festlegen. Jede Variante erhält einen eindeutigen Projektnamen für ProCasaClima.
2. Unter **Klimastandort und Nutzung** **Klimastandort in Italien suchen** öffnen oder Verzeichnis und Ort einzeln wählen. Die Auswahllisten stammen aus der lokalen Vorlage. Die rechtliche Vorprüfung bezieht sich auf Südtirol. Bei anderen Standorten gelten die dortigen Anforderungen.
3. Unter **Anlagen** Heizung, Warmwasser, Kühlung, Lüftung, PV, Solarthermie und Beleuchtung festlegen. Pro Lüftungsgerät die richtige Zeile wählen. Zusammengehörige Eingaben mit **Übernehmen** prüfen und für die gewählte Variante setzen. Über **Eingabefelder** sind zusätzlich einzelne editierbare Zellen zugänglich, etwa für Verschattung. Ein leeres Feld kann eine fehlende Angabe bedeuten. Eingaben aus dem Beispiel sind Annahmen.
4. **Jahresbilanz**, **Gebäude und Lasten**, **Monatswerte** und **Rechenprotokoll** prüfen. Heiz- und Kühlperiode bei der Summenbildung berücksichtigen. Zur **Wirtschaftlichkeit** eigene Investitionen, Betriebskosten und Randbedingungen verwenden.
5. Unter **Anforderungen** Ziel, Eingriffsart, Antragsdatum und gegebenenfalls Bonus festlegen. Für **KlimaHaus R** Sanierungsnachweise prüfen. Für **Nature** die Produktangaben mit Einheit, Bezugsgröße und Quelle unter **Umweltdaten der Produkte** ergänzen. Einen Materialwert nur bei passender Zuordnung und Revision übernehmen. Wasser, Luftqualität, Radon, Licht und Akustik gesondert beurteilen.
6. Fehlende Unterlagen zuordnen und den Stand speichern. Eine Prüfposition kann einen berechneten Grenzwert, eine Planerangabe, eine angehängte Datei oder eine noch ausstehende Fachentscheidung betreffen. Die Übereinstimmung der Dateiprüfsumme sagt nichts über die inhaltliche Eignung eines Belegs aus.

### Offene Prüfpunkte in der Jahresbilanz

Die **Rechenklasse** stammt aus der Energiebilanz. Direkt darunter zeigt **Prüfpunkte** die verfehlten und offenen Anforderungen der gewählten Variante. **Verfehlt** bedeutet, dass ein Grenzwert oder eine Bedingung nicht eingehalten ist. **Offen** umfasst fehlende Werte und Belege, fachliche Prüfungen und mögliche Ausnahmen. Über eine Ausnahme entscheidet die zuständige Stelle. Die seitlichen **Modellhinweise** betreffen einen eigenen Satz von Eingabe- und Geometrieprüfungen.

**Prüfpunkte** öffnet die Liste mit Handlungsbedarf, beginnend mit den verfehlten Anforderungen. Wenn diese Liste leer wäre, zeigt die App alle Prüfpunkte. Der Statusfilter nennt die Gesamtzahlen der Variante. Das Suchfeld grenzt die Auswahl über Bezeichnung, Kennung, Wert, Status, Quelle und Abschnitt ein. Mehrere Wörter müssen alle vorkommen. Eine Zeile öffnet genau diesen Prüfpunkt mit Ergebnis und Belegen. **Zurück zur Liste** behält Status und Suche bei.

Für viele Prüfpunkte öffnet ein Link die zugehörigen Eingaben. Bei Gerätekennungen wie WP-H und V1, bei Heiz-, Kühl- und Warmwasserleitungen oder beim Sonnenschutz eines Fensters wird die betroffene Position vorausgewählt. **Zurück zum Prüfpunkt** führt von den Eingaben zum zuletzt geöffneten Ergebnis. Erst **Übernehmen und prüfen** aktualisiert die Berechnung.

Im lokalen Beispiel **Entwurf B** stehen 0 verfehlte und 48 offene Prüfpunkte neben Klasse A0. Es fehlen 22 Werte und 8 Belege. Zwei Punkte erfordern eine fachliche Prüfung und 16 betreffen mögliche Ausnahmen. Die Zahl der Prüfpunkte ist keine Zahl von einzureichenden Dateien.

#### Entwürfe der Anforderungen

Noch nicht übernommene Eingaben bleiben beim Wechsel zwischen A und B getrennt. Das gilt auch für unvollständige Zahlen und Datumsangaben. **Zum Entwurf** öffnet die zuletzt bearbeitete Eingabe der aktiven Variante. In der Prüfliste führt **Eingaben weiterbearbeiten** zurück. Die Ergebniswerte beziehen sich bis zur Übernahme auf den letzten Rechenstand.

Solange eine Variante einen solchen Entwurf enthält, warten der Export der statischen Berechnung und die Projektmappe auf **Übernehmen und prüfen** oder **Änderungen verwerfen**. Vor dem Zuordnen eines Belegs zum aktuellen Prüfpunkt zuerst den Entwurf derselben Variante abschließen. Hat sich die Berechnungsgrundlage inzwischen geändert, kann der ältere Entwurf den neuen Stand nicht überschreiben.

Der Entwurf bleibt nur während der Arbeit am geöffneten Projekt im Arbeitsspeicher. Vor dem Schließen die gewünschten Änderungen übernehmen und die Studie speichern.

## Eingaben und Variantenvergleich

### Klimastandort in Italien

Unter **Klimastandort und Nutzung → Klimastandort in Italien suchen** den Ortsnamen oder das Provinzkürzel eingeben. Die Eingabe „Meran“ findet auch „Merano“. Mit „Samone TN“ lässt sich der Eintrag für Trient auf 673 m von dem für Turin auf 247 m unterscheiden. Die Suche ignoriert Leerzeichen, Satzzeichen und Akzente. Vor der Auswahl auf Schreibweise, Provinz und Bezugshöhe achten. Cagno und Cagnò sind zwei verschiedene Orte.

Die unveränderte lokale Vorlage 1.3.7 enthält 8.104 auswählbare Einträge. 7.769 stehen im allgemeinen Italien-Verzeichnis, 116 in Südtirol und 219 in Friaul-Julisch Venetien. Die Einteilung folgt der Vorlage. Sie enthält auch historische Gemeindenamen und Provinzen. Bei manueller Wahl einer der fünf Provinzen BZ, GO, PN, TS oder UD wechselt das Formular in das zugehörige regionale Verzeichnis. Den Ort dort ausdrücklich wählen.

- Die Auswahl im Sucher ändert zunächst nur den Entwurf der aktuellen Variante. Bei einem Ortswechsel wird die alte Höhendifferenz verworfen. Die Seehöhe am Gebäude eingeben oder **Bezugshöhe verwenden** wählen. Dann **Übernehmen und berechnen**. Ein bloßes Schließen der Suche oder erneutes Wählen desselben Eintrags lässt die bisherige Höhe stehen.
- Die Ortsnummern in I15 bis I17 gehören zu den Listen der Datei. Sie sind keine ISTAT-Codes. Die App prüft die Auswahl mit dem berechneten Ortsnamen J17 und der Bezugshöhe F18. Bei Widerspruch bleibt die Jahresrechnung unvollständig. In `Statik.json` enthält `locality` den geprüften Ortsschlüssel mit Provinz. Der unveränderte Wert von J17 steht weiterhin unter `values.climate`.
- Die Wahl eines Klimaorts ändert weder das Wetterjahr noch den Projektstandort. Bei zehn gleichnamigen Ortspaaren reicht der Name allein für einen Vergleich mit der Stundenrechnung nicht aus. Wenn das Wetter tatsächlich zum selben Ort gehört, unter **Standort und Nutzung** im Projekt den Ort mit Provinz eintragen, etwa „Samone (TN)“. Bei fehlendem Ortsbezug bleiben die Differenzen leer. Auch bei gleicher Gemeinde können sich Monatsklima und Wetterreihe unterscheiden.

Für die synthetische Kontrolle mit der lokalen Vorlage wurden Ortsname J17 und Höhe F18 bei allen 8.104 Auswahlen in 110 Provinzen einzeln nachgerechnet. Der separat aufrufbare Test `all_italian_choices` prüft üblicherweise die gesamte Auswahl und 236 Höhen. Mit `KIONOV_KH_ALL_HEIGHTS=1` prüft er jede Höhe. Die Übereinstimmung mit der Auswahl der Vorlage ist kein unabhängiger Nachweis für die Höhenlage des Grundstücks.

### Weitere Eingaben

Im Menü des Arbeitsbereichs liegen **Kosten ansetzen**, **Grundstück und Wasser**, **Erdreich im Detail**, **Raumklima** und **Eigene Klimadaten**. Prozentwerte in den geführten Formularen als Prozentzahl eingeben, etwa 91,5 für einen Verteilungswirkungsgrad von 91,5 %. Die App berücksichtigt das Zahlenformat des Zielfelds. Herstellerlisten behalten ihre Beschriftungen aus der lokalen Vorlage. Bei der Kostenberechnung die einzelnen Investitionen und Betriebskosten einschließlich Nutzungsdauer prüfen. Die überschlägige Monatsrechnung mit Projektwetter und die frühere Kostenschätzung liegen unter **Schätzung**.

Für eigene Wetterreihen stehen 20 Stationszeilen zur Verfügung. Koordinaten, Stations- und Ortshöhe, Temperaturgradient, Heizgradtage, Auslegungsdaten, Wind sowie die Monatsreihen für Temperatur, Einstrahlung, Dampfdruck und Heiztage eingeben. Die Strahlungswerte stehen in MJ/m². Vorhandene Werte der eigenen Zeilen prüfen. Danach den Ort unter **Klimastandort und Nutzung** auswählen. Im Objektblatt müssen die beiden Auswahlnummern I16 und I17 bei eigenen Klimadaten übereinstimmen. Sonst könnten Name und Temperaturreihe zu verschiedenen Orten gehören. Bei leerer Klimazone die Zuordnung für den Nachweis gesondert klären.

Unter **Vergleich → Jahr** stehen bei rein lokalen Studien die Jahreswerte beider Verfahren nebeneinander. Die Differenz ist die Stundenrechnung abzüglich Statik. Die breite Ansicht zerlegt sie in den Anteil innerhalb der Saison und den Bedarf außerhalb der Saison. Die kompakte Ansicht zeigt die relative Änderung zur statischen Bilanz, sofern deren Wert positiv ist. Die Monatsansichten nennen die jeweilige Bezugsgröße. Eine fehlerhafte Zuordnung zu einer gewählten Excel-Mappe führt zu einem Hinweis und unterdrückt die Jahresdifferenz zu dieser Mappe.

Unter **Vergleich** zeigt die App bei gespeicherten XLSM-Referenzen die statische Rechnung, Excel und das vollständige Projektwetterjahr im selben Arbeitsbereich. Beide Differenzen beziehen sich auf Excel. Die Stundenwerte werden nur bei aktuellem Rechenstand und 8.760 oder 8.784 Wetterstunden ausgewiesen. Zu einer älteren Studie mit geprüftem Begleitordner bleibt deren ursprünglicher Vergleich verfügbar.

## Jahres- und Monatsvergleich

Unter **KlimaHaus → Vergleich** führt **Jahr** alle Varianten auf. **Heizmonate** und **Kühlmonate** beziehen sich auf die oben ausgewählte Variante. Das Beispiel zeigt 2022 als Wetterjahr. Ein anderes vollständiges UTC-Kalenderjahr ist ebenfalls möglich. Die Prüfung umfasst die Zeitstempel aller 8.760 oder 8.784 Stunden, die korrekte Zuordnung zum Monat, die zwölf Monatssummen und den Stand der Eingaben. Die Zeitstempel markieren das Intervallende. Die Stunde bis zum 1. Januar um 00 Uhr UTC gehört zum Dezember des Vorjahres.

Die Monatsansicht und die Seite **Statik und Stundenrechnung** im PDF berechnen die Differenz als Stundenwert abzüglich der genannten Basis. Mit einer passenden Vergleichsmappe ist das Excel. Ohne ausgewählte Mappe dient die lokale Statik als Basis. Bei einer fehlerhaften Zuordnung, fehlenden Monatswerten oder einer widersprüchlichen Summe wird keine Differenz aus einer Ersatzquelle gebildet. Bei abweichendem oder ungeklärtem Ortsbezug bleiben die Stundenwerte sichtbar, die Differenz entfällt. Ein gleicher Ortsname sagt nichts über das verwendete Wetterjahr aus.

- Zur statischen Jahresheizung zählen Oktober bis April, zur sensiblen Kühlung Mai bis September. In diesen Monaten wird der Unterschied der beiden Verfahren ausgewiesen.
- In den übrigen Monaten zählt nur der jeweilige Stundenbedarf zur Jahresdifferenz. Ein Punkt kennzeichnet die Monate außerhalb der Saison. Ein Strich steht für einen fehlenden Wert.
- `Methodenmonate.csv` enthält alle 24 Monatszeilen je Variante. Die ungekürzten Bedarfswerte und die in der Jahressumme berücksichtigten Anteile stehen getrennt nebeneinander. Die Tabelle nennt die Zellen, die Temperaturmittel, den Ortsabgleich und die Kennungen für Eingaben, Excel und Wetter. Die Jahressumme ergibt sich aus den ungerundeten Monatsbeiträgen.
- `Methodenvergleich.csv` führt die jährlichen Differenzen zur Excel-Bilanz, den Ortsabgleich in Spalte 13 sowie Klimastandort, Projektort und Wetterdatei in 14 bis 16. Ohne Vergleichsmappe bleiben die Differenzen zu Excel leer. In Spalte 17 steht die verwendete Basis für den Jahresvergleich. Die Spalten 18 bis 21 zeigen den Unterschied in der Saison, den Bedarf außerhalb der Saison, die Summe in kWh und den Anteil an der Basis in Prozent. Sie verwenden dieselbe Vorzeichenregel wie die Monatstabelle und das PDF. Bei fehlendem Wetterjahr, abweichendem oder unbekanntem Ort sowie unvollständiger Vergleichsreihe bleiben diese Spalten leer.

### Zellvergleich mit ProCasaClima

Unter **Statik → Excel-Abgleich** eine gespeicherte Projektmappe auswählen oder die verknüpfte Variante öffnen. Die App rechnet mit der lokalen Vorlage und den Eingaben der Variante. Erst danach liest sie die Vergleichsmappe. Bei einem Wechsel des Projekts, der Variante oder der Eingaben ist ein neuer Vergleich erforderlich.

- **Kennwerte** führt die vereinbarten Ergebniszellen mit den Ergebnissen beider Programme und der Differenz auf. Eine nicht verfügbare Kennzahl bleibt offen.
- **Statische Blätter** zählt alle berechneten Formeln der 71 statischen Blätter. **Hilfszellen** umfasst 15 weitere Blätter vollständig, darunter die Klima-, Konstruktions-, Berichts- und Exportdaten. Auf weiteren Blättern zählen nur tatsächlich genutzte Bezüge. Die Reihenfolge der Blätter darf sich unterscheiden.
- **Gleiche Werte** umfasst Zahlen innerhalb der Toleranz, übereinstimmende Wahrheitswerte und identische nichtleere Texte. Für Zahlen darf die absolute Differenz höchstens das Maximum aus 0,0000001 und dem 0,0000000001-Fachen des größeren Betrags erreichen. Die CSV nennt alle übereinstimmenden Zahlen und die Teilmenge, die nur innerhalb der Toleranz übereinstimmt. Ein logischer Wert und eine Zahl bleiben verschiedene Typen.
- **Leer** umfasst beidseits leere Textresultate. **Gleiche Fehler** zählt übereinstimmende Tabellenfehler wie `#N/A`. Beide Spalten bleiben bei den nutzbaren Werten unberücksichtigt. Für einen fachlichen Nachweis sind die erforderlichen Kennwerte separat zu prüfen.
- **Zellabweichungen** zeigt Unterschiede bei Werten, Typen und Formeln. Fehlende gespeicherte Ergebnisse, zusätzliche Formeln auf vollständig geprüften Blättern sowie Fehler des lokalen Rechenkerns bleiben offen. Bei einem fehlenden Ergebnis die richtige Projektmappe in ProCasaClima vollständig berechnen, speichern und erneut vergleichen.
- **Zahlen** zeigt bei Abweichungen zwischen den Dezimalzahlen im Eingabeplan und in der Projektmappe beide Werte. Die Tabelle unterscheidet den direkten Vergleich und, falls möglich, die zusätzliche Rundungsprobe.
- **Formeln** stellt die Formelpositionen der Projektmappe denen der lokalen Vorlage gegenüber. Die App prüft unabhängig von den gespeicherten Ergebnissen, ob Formeln fehlen, hinzugekommen sind oder sich geändert haben. Sie vergleicht den Formeltext, die Verschiebung zum Ursprung gemeinsam genutzter Formeln und den Matrixmodus. Auch ein anderer Formeltext mit demselben Ergebnis fällt auf. Fortlaufende Excel-Gruppennummern spielen keine Rolle.

Der Ordner `ProCasaClima` enthält `Abgleich.json`, `Zellvergleich.csv` und `Zellabweichungen.csv`. Die Summen zählen alle Unterschiede. Die Liste zeigt je Blatt die ersten acht betroffenen Adressen in Zeilenfolge und bei Zahlen die Differenz KIONOV minus ProCasaClima. Die Prüfsumme bindet die gewählte Datei an die Variante. Der Strukturvergleich speichert pro Blatt bis zu acht betroffene Adressen mit dem Grund der Abweichung. Er übernimmt keine Formeltexte.

### Formelstruktur der Mappe

Bei der geprüften Version 1.3.7 umfasst die Strukturprüfung 811.612 Formelpositionen auf Ebene der gesamten Mappe. Sie bezieht auch die Verwaltungszellen ein, deren Werte sich bei jedem Öffnen ändern können. Der getrennte Ergebnisvergleich prüft 811.598 Positionen. Eine wachsende dynamische Matrix hat eine Formel am Ursprung. Zusätzliche Ausgabezellen sind abhängig von der Eingabe. Eine darin überlagerte eigene Formel führt zum Prüfhinweis.

**Fehlende Matrixwerte** entstehen, wenn die lokale Rechnung für eine dynamische Formel mehr Ausgabezellen benötigt, als die Vergleichsmappe gespeichert hat. Im umgekehrten Fall zeigt die App **zusätzliche Matrixwerte**. Beides zählt im Ergebnisvergleich als Abweichung. Ob die Ursprungsformel selbst fehlt oder geändert wurde, steht im Strukturvergleich.

In den Zellberichten bleiben `missing_formula` und `additional_formula` die Gesamtzahlen der fehlenden bzw. zusätzlichen Ergebnispositionen. Die optionalen Zähler `missing_spill` und `additional_spill` enthalten die jeweiligen Teilmengen der dynamischen Matrixwerte. Bei einem abweichenden Matrixbereich folgen in `Zellvergleich.csv` zwei zusätzliche Spalten für diese Teilmengen. Sie sind in den Summen bereits enthalten. Die Beispiele in `Zellabweichungen.csv` nennen den Grund für die jeweilige Position. Für eine getrennte Auswertung älterer Berichte die Mappen erneut vergleichen.

Die App vergleicht zusätzlich Blattnamen und Reihenfolge, das Datumssystem, 580 im Rechenkern verwendbare definierte Namen mit Geltungsbereich sowie die Bereiche, Kopf- und Summenzeilen und Spalten der elf Tabellen. Von Excel verwaltete Namen mit den Präfixen `_xlnm.` und `_xleta.` bleiben außen vor. Die Prüfung umfasst keine VBA-Module, Signaturen, Formatierung, externen Datenverbindungen oder Vollständigkeit des Imports.

Die Strukturprüfung umfasst auch 8.692 Listenbereiche und verknüpfte Steuerelemente. Der Leser erfasst die 73 klassischen und acht erweiterten Listenregeln der Vorlage. Eine Regel kann für viele getrennte Bereiche gelten. Die zusätzlichen Regeln betreffen unter anderem die Aufbauten in vier Bauteiltabellen und die Auswahl der Wärmebrücken. In der Modellrechnung wird ein eingetragener Wert gegen die aktuelle Auswahl geprüft. Bei den externen Mappen bleibt die Prüfung der gespeicherten Werte und der Herkunft getrennt.

Ein Abgleich kann nur dann als übereinstimmend gelten, wenn die Formelstruktur geprüft wurde und übereinstimmt. Das gilt auch für die Rundungsprobe. Ältere Prüfberichte ohne diesen Befund lassen sich anhand der gespeicherten Originaldatei erneut erstellen. Bei einer Abweichung zeigt die Einzelprüfung **Gespeicherte XLSM nachrechnen → Formeln** die betroffenen Blätter und Zellen. Bei einem Vergleich von Original und Rückimport stehen beide Strukturprüfungen in `Importvergleich.json`.

Die Berechnung verwendet Minimum und Maximum längerer, unveränderter Zellbereiche innerhalb desselben Rechenlaufs wieder. Sie verwirft diese Ergebnisse bei einer geänderten Eingabe. Bei dynamischen Ausgaben, Fehlern im Bereich oder gemischten Argumenten findet keine gemeinsame Auswertung statt.
Für wiederkehrende Abfragen derselben Datenspalte merkt sie sich bei numerischen Suchwerten die gefundene Zeile oder die Zeilen mit übereinstimmendem ersten Kriterium. Die weiteren Bedingungen, Zielspalten und Summen werden für jede Formel in der bisherigen Reihenfolge ausgewertet. Das gilt beim Monatsvergleich auch für wiederholte Einträge und Lücken in einer Stundenreihe.

Den Bericht mit `python tests/check_klimahaus_cells.py <Ordner>` prüfen. Als Ordner eignet sich die vollständige Projektmappe oder das Ergebnis von `--kh-static`. Bei bekannten Abweichungen kontrolliert `--allow-differences` die Zählung und die Zuordnung zu den Blättern. Mit `--allow-precision-control` ist eine getrennt nachgewiesene frühere Dezimalumwandlung im Test zulässig. Der direkte Abgleich behält seine eigenen Abweichungen.

### Wachsende Ergebnisse in Excel

Bei einer [dynamischen Matrix](https://support.microsoft.com/en-us/excel/dynamic-array-formulas-and-spilled-array-behavior) kann dieselbe Formel je nach Eingabe eine einzelne Zelle oder einen ganzen Bereich belegen. Die App erkennt die [Kennzeichnung der Ausgangszelle](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-xlsx/d1ef676d-d970-4ddd-b642-62f5e0c291e0) in der lokalen Datei. Der Rechenkern bestimmt die Ausdehnung aus dem aktuellen Ergebnis. Bei einer verkleinerten Matrix entfallen die früheren Folgezellen. Bei einem blockierten Bereich bleiben die Nachbarzellen bestehen. Für klassische Matrixformeln gilt weiterhin die feste Bereichsgröße.

In den acht registrierten Vergleichsmappen des Beispielhauses füllt das Ergebnis auf Blatt `1` die Zellen AR29 bis AR34. Die leere Vorlage enthält nur die Ausgangszelle. Der Prüfbericht zählt alle sechs Ergebnisse. Auf den 71 statischen Blättern umfasst der Vergleich so 367.238 Zellen je Beispiel. Auf den 15 vollständigen Hilfsblättern kommen 444.359 Zellen hinzu. Eine weitere Zelle wird als Bezug benötigt. In Summe prüft die Vollrechnung in diesen Projekten je 811.598 Zellen. Die Zahl schließt leere Texte und übereinstimmende Tabellenfehler ein. Die Jahresrechnung löst keine dynamische Simulation aus.

Bei älteren Formeln kann ein Bereich in einer einzelnen Zeile oder Spalte ausgewertet werden. Findet die [implizite Schnittmenge](https://support.microsoft.com/en-us/excel/implicit-intersection-operator) keine passende Zelle, entsteht ein Tabellenfehler. [Fehlerprüfungen in Excel](https://support.microsoft.com/en-gb/excel/functions/is-functions) können diesen Wert auswerten. Der Rechenkern behandelt diesen Fall getrennt von einer Matrixberechnung. Ein nicht unterstützter Rechenschritt bleibt ein Fehler des Rechenkerns.

### Exakte Zahlenübergabe und ältere Vergleichsmappen

`Eingabeplan.json` enthält die lesbaren Eingaben sowie für jede Zahl das IEEE-754-Bitmuster in `Zahlen64`. Die Prüfsumme schließt beides ein. Die beiden Windows-Skripte prüfen vor der Übergabe Adresse, Typ, Wertebereich und Übereinstimmung. Zahlen, Texte, Wahrheitswerte und leere Zellen bleiben getrennt. Das frühere Format ohne diese Spalte ist weiterhin lesbar.

Beim Einlesen älterer Pläne konnte Windows PowerShell 5.1 durch einen Zwischenschritt über `System.Decimal` einzelne Zahlen um einen darstellbaren Schritt verschieben. In den acht geprüften Mappen betrifft das 45 Zahlen. Bei Wohnen A weichen dadurch zwei numerische Exporttexte in `Radix!C48` und `Radix!C49` ab. Beim Fernwärmefall B betrifft das `Radix!C58` und `Radix!C141`. Die ausgewählten Jahres- und Monatswerte stimmen innerhalb der angegebenen Toleranzen überein.

Die Rundungsprobe wird ausschließlich aus dem lokalen Eingabeplan berechnet. Sie ist nur bei vollständig nachvollziehbarer Konvertierung, passenden Fachwerten und einzeln geprüften Änderungen innerhalb derselben numerischen Exportfelder möglich. Dabei bleiben **Zellabweichungen** und `matches_available` des direkten Abgleichs unverändert. Nur bei einer vollständigen Übereinstimmung der getrennten Rechnung kann eine solche Mappe als Vergleich mit Rundungsprobe zugeordnet werden. Die Rundungsprobe erteilt keine Exportfreigabe. Unter `ProCasaClima` stehen die Zahlen in `Zahlenuebergabe.csv` und die getrennten Zellergebnisse im Ordner `Rundungsprobe`. Eine generelle Toleranz für abweichende Texte gibt es nicht.

`tests/check_klimahaus_plan_numbers.ps1` prüft die Zahlenumwandlung beider Skripte isoliert. Über `-Plans` kann eine Liste lokal erzeugter Eingabepläne geprüft werden. Der Test öffnet kein Excel und führt keine Makros aus.

### Potenzen und kleine Differenzen

Die Rechenbibliothek verwendet für `^` und `POWER` dieselbe Auswertung. Ganzzahlige Potenzen entstehen durch wiederholtes Quadrieren. Bei gebrochenen positiven Exponenten werden Logarithmus, Multiplikation und Exponentialfunktion getrennt ausgewertet. Für die Quadratwurzel gibt es einen eigenen Zweig. Negative Exponenten verwenden den Kehrwert. Logarithmus und Exponentialfunktion führen zusätzliche Stellen bis zur Rundung der jeweiligen Funktion mit. So bleiben die Ergebnisse für die Folgeoperation von der Mathematikbibliothek des Betriebssystems unabhängig.

Der Unterschied ist bei nahezu gleichen Zahlen relevant. In den beiden R-Projekten wechselten acht interne Monatswerte zwischen 0 und 5, obwohl die vorher verglichenen Jahreskennzahlen übereinstimmten. Eine pauschale Rundung kleiner Zahlen auf null würde auch positive Werte unterdrücken, die Excel im nächsten Rechenschritt berücksichtigt.

Für die isolierte Gegenprobe genügt ein leeres Excel. Das Skript berechnet 704 Zahlenpaare und speichert nur Zahlen. Die Arbeitsmappe wird ohne Speichern geschlossen. Einen neuen Dateinamen verwenden.

```powershell
$env:KIONOV_TEST_POWERS = Join-Path $env:TEMP ("Potenzen-" + [guid]::NewGuid() + ".txt")
& ./Rechenblatt/tests/Excel-Potenzen.ps1 -OutputFile $env:KIONOV_TEST_POWERS
cargo test --release --locked --offline -p kionov-rechenblatt --test calculation -- values_from_blank_workbook --ignored --nocapture
```

Der Test prüft Funktions- und Operatorschreibweise, Logarithmus und Exponentialfunktion. Im lokalen Windows-Test stimmten 703 Potenzen exakt mit Excel überein. Bei 1.500,1 hoch 9,264821 lagen die Ergebnisse einen darstellbaren Schritt auseinander. Die Einzeltests für Null, negative Basen, Überlauf und die Vorzeichen bei Wurzeln laufen auch ohne Excel.

Für lokale Diagnosen prüft das Beispielprogramm `check` mit `--compare=<Datei>` die gespeicherten Werte einer zweiten Mappe nach Blattname und Zelladresse. `--require-match` verlangt mindestens eine berechnete Zelle, vollständig übernommene Eingaben und eine erfolgreiche Prüfung. Die Zahlen in diesem Diagnoseprogramm enthalten auch identische Fehlwerte und leere Zellergebnisse. Nur die ausgefüllten fachlichen Kennzahlen in `Abgleich.csv` zählen als Ergebnisvergleich.

### Rundung in den Bauteilschichten

Bei der Wirtschaftlichkeitsvariante A wichen zwei Rechentexte in `Radix!C66` und `Radix!C94` von den in Excel gespeicherten Werten ab. Das trat bereits im Original auf und wiederholte sich in der importierten Mappe. Deshalb blieb die Prüfkopie zunächst gesperrt. Die erste Abweichung lag in der Schichtberechnung der Bauteile. Dort wirken sich sehr kleine Unterschiede bei den Winkelfunktionen über mehrere Blätter auf die letzte Ziffer im Text aus.

Die lokale Rechnung wertet `SIN` und `COS` für Winkel bis 64 Radiant im Betrag mit derselben Reihenentwicklung auf beiden Systemen aus. Bei größeren Winkeln wird die Mathematikbibliothek des Systems verwendet. Für `COSH` und für `SINH` ab einem Betrag von 1 berücksichtigt sie die getrennte Rundung der beiden Exponentialwerte. Bei kleinen Argumenten verwendet `SINH` eine Reihe, bei sehr großen Argumenten vermeiden beide Funktionen einen vorzeitigen Überlauf. Die Texte werden weiterhin exakt verglichen. Die Toleranzen für Zahlen bleiben unverändert.

Für eine Gegenprobe unter Windows eine leere Excel-Instanz vom Skript erzeugen lassen. Der Test benötigt keine Projektdaten und speichert nur Zahlen. Die Datei enthält je Zeile den Eingabewert und die sechs Funktionswerte für Sinus, Kosinus, hyperbolischen Sinus und Kosinus sowie die beiden Exponentialwerte.

```powershell
$env:KIONOV_EXCEL_MATH = Join-Path $env:TEMP ("Funktionen-" + [guid]::NewGuid() + ".txt")
& ./Rechenblatt/tests/Excel-Funktionen.ps1 -OutputFile $env:KIONOV_EXCEL_MATH
cargo test --release --locked --offline -p kionov-rechenblatt --lib -- compare_blank_excel_functions --ignored --nocapture
```

Der lokale Vergleich mit Excel 16.0.20625 umfasste 3.880 Eingaben mit beiden Vorzeichen. Exakt gleich waren 3.858 Werte bei `SIN`, 3.868 bei `COS`, 3.336 bei `SINH` und 3.866 bei `COSH`. Bei den übrigen Ergebnissen betrug die Abweichung höchstens 8,89 × 10⁻¹⁶, für die Winkelfunktionen absolut und für die hyperbolischen Funktionen relativ. Diese Grenze gilt nur für den Funktionstest. Die regulären Tests für Grenzwerte und exportierte Zahlentexte laufen auch ohne Excel.

Im Vergleich der Rechenverfahren an 17 synthetischen Fällen wurden Original und Import jeweils mit ihren eigenen gespeicherten Werten verglichen. Von 27.594.332 geprüften Formelwerten stimmten 27.560.398 exakt überein. 33.934 Zahlen lagen innerhalb der vorhandenen Toleranz. Die vier Textabweichungen an den zwei oben genannten Adressen entfielen. Dieser Test prüft die Nachrechnung beider Stände. Die [Übertragungsverluste zwischen den beiden Ständen](#import-im-launcher-nachprüfen) bleiben gesondert sichtbar.

### Bezugshöhe und Seehöhe

Unter **Klimastandort und Nutzung** die **Seehöhe am Gebäude** in Metern eingeben. Die App zeigt dazu die Bezugshöhe des gewählten Ortes (F18). In die ProCasaClima-Zelle G18 gehört die vorzeichenbehaftete Differenz, also Gebäudehöhe abzüglich Bezugshöhe. Das gilt auch bei eigener Klimareihe. Bei einem Ortswechsel die Gebäudehöhe neu angeben oder **Bezugshöhe verwenden** wählen. Im vollständigen Zelleditor bleibt G18 ein Differenzwert. Bei gleicher Höhenlage ausdrücklich 0 m eintragen.

| Klimastandort | Bezug F18 | Gebäude über Meer | Eingabe G18 |
|---|---:|---:|---:|
| Bozen | 262 m | 262 m | 0 m |
| Graun | 1.520 m | 1.420 m | −100 m |
| Graun | 1.520 m | 1.620 m | +100 m |

**Ältere Berechnungen prüfen.** Frühere Fassungen bezeichneten G18 im Standortformular fälschlich als absolute Höhe. Im Bozner Beispiel führte die frühere automatische Eingabe von 262 m zu einer effektiven Höhe von 524 m. Im Grauner Beispiel ergaben 1.520 m in G18 rechnerisch 3.040 m. Damit können sich Heizwärme, Kühlung, Auslegung, Anlagen, Kosten und weitere Kennwerte ändern. Den Vergleich und die betroffenen Nachweise mit der geprüften Höhenlage neu erstellen. Die App behält ausdrücklich gespeicherte G18-Werte bei und weist auf eine mögliche Doppelzählung hin, wenn G18 und die von null verschiedene Bezugshöhe übereinstimmen. Andere Werte können ebenfalls falsch sein. Die Beispielvorgabe für Bozen ist jetzt 0 m. Ältere Excel-Verknüpfungen mit einem abweichenden Eingabestand müssen erneut geprüft werden.

Bei der Prüfung mit ProCasaClima 1.3.7 ergaben sich für das Büro in Bozen bei 262 m Gebäudehöhe 4.304,85 kWh Heizwärme und 5.889,39 kWh sensible Kühlung. Die Stundenrechnung im Bozner Wetterjahr 2022 lieferte 4.686,68 und 5.038,71 kWh. Die früheren Excel- und Launcher-Testfälle mit G18 = 262 m bleiben zum Nachvollziehen des Dateiaustauschs erhalten. Ihre Rechenergebnisse dürfen nicht als Nachweis für eine Gebäudehöhe von 262 m verwendet werden.

### Wohnhaus mit bestätigter Höhenlage

Die beiden Fälle [Wohnen A und B](Beispiel/KlimaHaus-Wohnen.json) verwenden das [Wohnhaus in Bozen](#prüfgebäude-und-grenzen) mit 262 m Seehöhe. In den neu angelegten Launcher-Projekten `KIONOV Hof Wohnen A` und `KIONOV Hof Wohnen B` steht G18 auf 0 m. Die Tabelle bezieht sich auf den lokalen Rechenlauf mit den vollständigen Eingaben und auf den Abgleich mit den getrennten Originalmappen.

| Prüfung | A | B |
|---|---:|---:|
| Eingaben in der Originalmappe | 646 | 789 |
| Übereinstimmende ausgefüllte Rücklesewerte | 2.052 | 2.059 |
| Nicht auswertbare Kennwerte | 9 | 9 |
| Abweichende Rücklesewerte | 0 | 0 |
| Geänderte Projektfelder nach dem Rückimport | 24 von 2.478 | 25 von 2.619 |
| Unveränderte auswertbare Kennwerte nach dem Rückimport | 145 | 145 |

Beide offiziellen XLSX-Dateien enthalten 16 Blätter, die numerische 0 in `Daten!C53` und den Fehler `#N/A` in `Costi-Benefici!B546`. Die Exportprüfung ordnet alle 646 bzw. 789 Eingaben zu, davon 641 und 783 direkt und die restlichen über Typbezeichnungen. Nach dem Import in zwei weitere leere Projekte ändern sich Typbezeichnungen, Schalter und unbelegte Erdreichfelder. Die vollständige Neuberechnung in Excel bestätigt für die 154 beobachteten Kennwerte je Variante 145 gleiche Werte, drei leere Ausgaben und sechs Fehlerwerte aus Wasser und Ökobilanz. Die neun nicht auswertbaren Kennwerte zählen bei keinem Vergleich als Treffer. Das Wohnbeispiel hat keine ausgefüllte Wirtschaftlichkeit. Für die Kosten sind die [eigenen Importprüfungen](#formate-und-datenverluste-beim-import) maßgeblich.

Der Schalter `--kh-residential-example` erzeugt aus der mitgelieferten Bauteilstudie oder ihrer lokalen Fassung mit Wetterjahr die beiden Varianten mit vier Personen. Er setzt die Belegung für die Stundenrechnung, lädt die [statischen Wohnvorgaben](Beispiel/KlimaHaus-Wohnen.json) und berechnet die zehn lokalen Ergebnisse neu. Er setzt das synthetische Grundprojekt mit neun Zonen je Variante ohne lokale Zonenprofile, bestehende KlimaHaus-Einstellungen oder externe Verknüpfung voraus. Beim Öffnen bleibt der Speicherpfad leer. Für eine Kopie einen neuen Namen angeben. Ohne Wetterjahr enthalten nur die statischen Ergebnisse ein vollständiges Jahr.

```text
KIONOV-buildingphysics Beispiel/Bauteile.kionovbp --kh-residential-example --save Wohnen.kionovbp
KIONOV-buildingphysics Wohnen.kionovbp --kh-static Wohnhaus
python tests/check_klimahaus_residential_example.py Wohnen.kionovbp Wohnhaus
```

Für die Grundstudie mit 8.760 Stunden im Prüfbefehl `--year` ergänzen. Sind beide lokalen Referenzen verbunden, zusätzlich `--references` angeben. `Linux/Offline-Test.py` prüft mit `--planning --planning-residential` den Paketfall und das Wetterjahr aus `KIONOV_KH_RESIDENTIAL_BASE` getrennt im Arch-Gast. Die Jahresdatei und die Excel-Projekte bleiben lokal.

Der lokale Prüflauf `python tests/check_klimahaus_heat_exchange.py PROGRAMM home` verwendet eine temporäre Kopie mit beiden Originalverknüpfungen. Die Pfade in `KIONOV_KH_HEAT_HOME_STUDY`, `KIONOV_KH_HEAT_HOME_EXCEL` und je Variante in `KIONOV_KH_HEAT_HOME_SOURCE_A`, `KIONOV_KH_HEAT_HOME_EXPORT_A` und `KIONOV_KH_HEAT_HOME_RETURNED_A` bezeichnen die synthetische Studie, den Ordner der Excel-Prüfwerte und die privaten Original-, Export- und Importdateien. Für B das letzte Zeichen ersetzen. Der Fall `height` mit dem Präfix `KIONOV_KH_HEAT_HEIGHT_` prüft Büro und Hotel. Zusätzlich die Netzliste über `KIONOV_KH_NETWORK` und die Lüftungsliste über `KIONOV_KH_VMC` angeben. Der Prüflauf liest beide Listen in einer leeren Arbeitsumgebung neu ein und vergleicht die Einstellungen mit der gespeicherten Studie. Die Prüfläufe vergleichen Modellstand, Eingaben, zwölf Monate, Höhenbezug, Originalwerte und Importauswirkungen getrennt.

### Vergleich mit den korrigierten Eingaben

Im synthetischen Büro A und Hotel B stimmen 1.035 und 1.319 Eingabefelder sowie 2.325 und 2.336 ausgefüllte Rücklesewerte mit den originalen, in Excel neu berechneten Projekten überein. Das bestätigt den getesteten Rechenweg. Die fachliche Vorprüfung enthält weiterhin offene Punkte. A verfehlt auch die Sommerprüfung. Bei beiden Projekten sind die PV-Prüfung und die Nature-Produktanforderungen separat zu bearbeiten.

Beide offiziellen Launcher-Exporte enthalten in `Daten!C53` die numerische 0 für die Höhendifferenz. Diese 0 kommt nach dem Rückimport in G18 an. Trotzdem weichen im Büro zehn und im Hotel neun von jeweils 154 beobachteten Werten ab. Alle 154 stimmen wieder überein, wenn die ursprünglichen Eingaben für die Kontrollrechnung eingesetzt werden. Der Fehlerwert `#N/A` in `Costi-Benefici!B546` und fehlende Übertragungen bleiben im Export sichtbar. Ein erfolgreicher Vergleich mit der Ausgangsmappe genügt daher nicht zur Freigabe des Rückimports.

Ausgehend vom [abgestimmten Satteldach](#abgestimmtes-satteldach) lässt sich das Beispiel mit den separat bezogenen Verzeichnissen für Fernwärme und Lüftung nachstellen. Die Dateinamen der Verzeichnisse durch die lokalen Pfade ersetzen.

```text
python tests/check_klimahaus_profiles.py Hoehe Hoehe.json --generate
KIONOV-buildingphysics Dach-2.kionovbp --kh-settings Hoehe.json --kh-network A 1365.zip 72 100 12 --kh-network B 1365.zip 5 1 20 --kh-vmc A 1 VMC.xlsm 1 5 1 --kh-vmc B 1 VMC.xlsm 3 5 1 --save Hoehe.kionovbp
KIONOV-buildingphysics Hoehe.kionovbp --kh-static Standort
python tests/check_klimahaus_profiles.py Hoehe Standort
```

Für den Höhenvergleich in der isolierten schreibgeschützten Excel-Sitzung prüft `tests/check_klimahaus_return_excel.ps1` mit `-CheckElevations -NoCopies` die fünf Standorte der beiden Beispiele mit −100, 0 und +100 m. Die Kontrollwerte bleiben lokal. Für den Rust-Test die Pfade in `KIONOV_KH_HEAT_HEIGHT_STUDY`, `KIONOV_KH_HEAT_HEIGHT_SOURCE_A`, `KIONOV_KH_HEAT_HEIGHT_SOURCE_B` und das Ausgabeverzeichnis in `KIONOV_KH_HEIGHT_CONTROL` setzen. `cargo test --release --lib signed_offsets_match_read_only_excel -- --ignored` vergleicht alle 90 Zahlen einschließlich Auslegungstemperatur, Januar, Juli, Heizwärme und Kühlung. `tests/check_klimahaus_archive.py` reproduziert die früheren Austauschtests nur mit expliziten historischen Eingaben und separaten Kopien.

### Zwei Standorte im Fernwärmebeispiel

Die Wetterreihe gilt je Studie. In der Studie für Bozen passt der Ort zu Büro A. Für das Hotel B gibt es eine getrennte Studie für die Gemeinde Graun. A behält dort seine statischen Angaben für Bozen. Seine Stundenwerte für Graun erscheinen ohne Differenz zur Statik. In der Bozner Studie gilt dasselbe für B. Die 2.354 Eingabefelder und 4.661 Vergleichswerte der zwei offiziellen Projektmappen blieben beim Wechsel des Stundenwetters identisch.

Für das fiktive Hotel ist Reschen auf 1.520 m angenommen. [NASA POWER](https://power.larc.nasa.gov/docs/services/api/temporal/hourly/) liefert am gewählten [Gemeindepunkt](https://www.saperecomune.it/trentino-alto-adige/curon-venosta) mit 46,8078° N, 10,5422° E für 2022 ein Raster auf 2.008,4 m. Das Beispiel verwendet die [Stundenwerte in UTC](https://power.larc.nasa.gov/api/temporal/hourly/point?parameters=T2M,RH2M,WS10M,WD10M,PRECTOTCORR,ALLSKY_SFC_SW_DNI,ALLSKY_SFC_SW_DIFF,ALLSKY_SFC_SW_DWN&community=SB&longitude=10.5422&latitude=46.8078&start=20220101&end=20221231&format=JSON&time-standard=UTC) ohne Höhenkorrektur. Diese Daten sind keine Messung am Haus. Die statische Rechnung verwendet weiterhin den Klimastandort Curon und die Gebäudehöhe von 1.520 m.

| Variante B, Graun 2022 | Statik und Excel | Stundenrechnung | Stundenrechnung minus Excel |
|---|---:|---:|---:|
| Heizwärme | 9.756,53 kWh | 24.988,90 kWh | +15.232,38 kWh |
| Sensible Kühlung | 839,95 kWh | 0,00 kWh | −839,95 kWh |

Durch die Rundung auf zwei Stellen kann die Summe der beiden gerundeten Beiträge um 0,01 kWh abweichen. Im Heizzeitraum Oktober bis April ergibt sich eine Differenz von +10.193,03 kWh. Von Mai bis September liefert die Stundenrechnung weitere 5.039,34 kWh Heizbedarf. Das erklärt den rechnerischen Anteil außerhalb der statischen Heizperiode. Der Einfluss der Höhenlage allein ist daraus nicht bestimmbar. Die Nutzungsansätze, Lüftung und Wetterreihen unterscheiden sich ebenfalls.

Auf beiden Plattformen erstellt `cargo run --release --example klimahaus_standort -- Hoehe.kionovbp Graun-POWER-2022-UTC.json Graun-UTC` aus dem synthetischen Fernwärmebeispiel ohne Excel-Verknüpfung (Namen `KIONOV Hof Hoehe Solar A` und `KIONOV Hof Hoehe Solar B`, jeweils G18 = 0) und der lokal gespeicherten NASA-Antwort einen neuen Ordner. `Wetterquelle.json` enthält die Herkunft, Höhen und Prüfsummen. Die acht Wettergrößen werden den jeweiligen UTC-Stundenenden zugeordnet. Mit `Graun-Eingaben.kionovbp` und denselben zwei Originalreferenzen für Hoehe A und B die Jahresrechnung neu speichern und die Projektmappe erzeugen. `tests/check_klimahaus_standort.py` prüft alle 70.080 Werte, die Zeitstempel, die beiden Ortszuordnungen und die unveränderten statischen Vergleiche. Die Option `--generator` prüft zusätzlich fehlerhafte Wetterangaben und den Schutz vorhandener Ordner. Wetterarchive und Projektmappen bleiben lokal.

### Nutzung und Lüftung vergleichen

Unter **KlimaHaus → Vergleich → Ansätze** steht links die Statik des gewählten Gebäudes. Die rechte Spalte fasst die Profile der temperaturgeregelten Zonen zusammen. Auch ohne Jahreslauf lassen sich die Eingaben vergleichen. Die Kennzeichnung „Jahreslauf“ setzt einen zum Modell passenden Stundenlauf mit vollständigem UTC-Wetterjahr voraus.

- F10 und F12 liefern die Nettofläche und das Nettovolumen. F13 gibt die angesetzte Personenzahl an. Im Stundenprofil zählt die höchste gleichzeitige Belegung. Ein Raum von 8 bis 18 Uhr und ein Raum von 18 bis 23 Uhr teilen sich keine Belegungsstunde. Beginn und Ende zur selben Uhrzeit bezeichnen ganztägige Nutzung.
- Das Stundenmodell berücksichtigt nur geregelte Innenräume in dieser Übersicht. Unbeheizte Nebenräume, außen liegende und frei schwingende Zonen bleiben in der Raumliste mit dem Kennzeichen 0 erhalten. Der stündliche Rechenlauf berücksichtigt ihre thermische Kopplung weiterhin.
- Bei der Lüftung stehen die Winter- und Sommerwerte aus J19 neben der Grundlüftung des Stundenmodells. Dieses multipliziert je Zone 0,335 Wh/(m³·K) mit Volumen, Luftwechsel und dem nach der Wärmerückgewinnung verbleibenden Anteil. Die obere Grenze umfasst die mögliche zusätzliche Lüftung außerhalb der Nutzungszeit. Sie tritt nur bei geeigneten Temperaturen ein.
- Die internen Gewinne des Stundenprofils setzen sich aus 75 W je anwesender Person und der flächenbezogenen Leistung während der Nutzungsstunden zusammen. Auf großen Arbeitsflächen und im PDF zeigt eine zweite Tabelle die Zeitabschnitte des Tages. Das Monatsprofil des Warmwassers ändert die Zonenzeiten nicht.
- `Methodenansaetze.csv` enthält den Vergleich mit den Quellen, `Methodenzonen.csv` die Raumdaten. Beide nennen die Kennung der Stundenrechnung. Die Spalte zum Stundenlauf enthält `year` bei passendem Jahreslauf und `inputs` beim reinen Eingabevergleich.

Bei der Variante B aus dem synthetischen Büro- und Hotelvergleich stimmen Nettofläche und Nettovolumen mit 152,77 m² und 677,40 m³ überein. Das Hotel hat zwölf Betten und F13 steht auf zwölf Personen. Im Stundenmodell sind von 8 bis 18 Uhr neun Personen gleichzeitig anwesend. Im November ist die Belegung für Warmwasser auf null gesetzt. Der tägliche Raumzeitplan gilt auch dann. Der winterliche Lüftungswert beträgt 36,97 W/K in der Statik und 102,12 W/K für die Grundlüftung der Zonen. Diese Eingaben erklären die unterschiedlichen Randbedingungen. Der Anteil jeder einzelnen Ursache an der Bedarfsdifferenz lässt sich daraus allein nicht bestimmen.

### Sommerbetrieb im Stundenmodell

Im **Entwurf mit Sonnenschutz** sind in B 38 % Verschattung und bis zu 1,5 zusätzliche Luftwechsel pro Stunde eingetragen. Beide Einstellungen gelten zunächst das ganze Jahr. Für einen Vergleich mit Sommerbetrieb eine Kopie der Studie anlegen und dasselbe Wetterjahr verwenden.

1. Variante B wählen und unter **Räume und Zonen → Eigenschaften** das Nutzungsprofil öffnen. Das gemeinsame Profil gilt für alle Räume ohne eigenes Profil. Für einen einzelnen Raum zuerst **Eigenes Profil für diesen Raum** einschalten.
2. Unter **Zeitraum der Stundenrechnung** die Nachtlüftung, die Verschattung oder beides auf Mai bis September begrenzen. Der Zeitraum gilt vom 1. Mai einschließlich bis zum 1. Oktober ausschließlich. Maßgeblich ist die Stundenmitte mit dem festen UTC-Versatz des Projektstandorts. Die Monatstabellen der Ergebnisse gruppieren weiterhin nach UTC.
3. Energie neu berechnen. In **KlimaHaus → Vergleich → Ansätze** zeigt die App je Einstellung, wie viele geregelte Zonen sie verwenden. Die Vergleichstabelle zeigt weiterhin die maximal mögliche Zusatzlüftung. Das PDF nennt den Zeitraum. In `Methodenzonen.csv` stehen ab Spalte 21 die Verschattung in Prozent und die beiden Zeiträume in der Reihenfolge Nachtlüftung und Verschattung. `all` bedeutet ganzjähriger Betrieb, `may_sep` begrenzt ihn auf Mai bis September. Ältere Tabellen mit 20 Spalten beschreiben ganzjährigen Betrieb.

Zusatzlüftung kann nur außerhalb der Nutzungszeit wirken, wenn die Außenluft kühler ist und die vorherige Raumtemperatur über dem Heizsollwert liegt. Die Grundlüftung bleibt aktiv. Die zusätzliche Verschattung verringert den solaren Gewinn der Fenster. Bei ganzjährig genutzten Räumen kann mehr Wintersonne die Heizung entlasten und zugleich den Kühlbedarf erhöhen.

Die Schalter ändern die lokale Stundenrechnung für Energie und Raumklima. Der statische Sonnenschutz, die ProCasaClima-Klimastation und die Tageslichtszene behalten ihre eigenen Eingaben. Die bisherigen Excel-Belege bleiben zugeordnet, wenn ausschließlich die Zeiträume in vorhandenen Profilen geändert werden. Für den neuen Vergleich müssen Stundenrechnung und Bericht aktuell sein.

#### Rechenprobe am synthetischen Wohnhaus

Der Test `summer_profile_residential_year` erwartet unter `KIONOV_KH_TEST_STUDY` den gespeicherten Entwurf mit beiden Varianten, einem vollständigen Wetterjahr und ohne Belege oder Excel-Referenzen. In einem neuen Ordner `KIONOV_KH_TEST_DIR` speichert er die Kopie `Sommerbetrieb.kionovbp` und die vier Kombinationen in `Stunden.json`. In Variante A müssen Modell und bisherige Ergebnisse gleich bleiben. Die Gegenrechnung prüft solare Gewinne und CO₂-Konzentrationen in neun Räumen für alle 8.760 Stunden.

```sh
cargo test --release --locked --lib summer_profile_residential_year -- --ignored --nocapture
python tests/check_klimahaus_hourly_controls.py "$KIONOV_KH_TEST_STUDY" "$KIONOV_KH_TEST_DIR/Sommerbetrieb.kionovbp" "$KIONOV_KH_TEST_DIR/Stunden.json"
```

### Höhenbezug der Vergleichsfälle prüfen

Unter Windows vergleicht `python tests/check_klimahaus_elevation_excel.py <Programm> <Haus-am-Hof.kionovbp> <neuer-Ordner>` Sonnenschutz, Anschlussdetails, Feuchte, Bauteilkennwerte, Erneuerbare, Kosten, Fernwärme, Luftraum, Nebenräume und Treppenraum für A und B mit Excel. Ausgangspunkt ist die unveränderte synthetische Studie ohne Anlageneinstellungen. `KIONOV_KH_TEMPLATE` und `KIONOV_KH_NETWORK` verweisen auf die eigene lizenzierte 1.3.7-Vorlage und die örtlich hinterlegte Netztabelle. Der Test verwendet temporäre Kopien bei ausgeschalteten Makros. Er prüft die Jahres- und Monatswerte der Arbeitsmappe. Die Plausibilitätskontrollen, die Feuchtebilanz der Schichtpfade und die Prüfung der FEM-Randbedingungen erfolgen separat in buildingphysics.

Bei den ersten sieben Beispielen in 14 Rechnungen stimmen 29.144 vergleichbare Werte innerhalb der Prüftoleranz überein. Je Fall bleiben neun Einträge zu Nature und Wasser ohne vergleichbaren Wert. Bei Erneuerbare B fehlt zusätzlich die Projektart aus `Dati gen_DLH6!G5`. Diese 127 Einträge zählen nicht als Übereinstimmungen. Die Auswertung gilt für diese Eingabefälle. Die Prüfung des offiziellen Launcher-Exports erfolgt getrennt.

Für das geneigte Dach mit Gauben die synthetische Studie `Dach-1` und `--cases dormers` verwenden. Für die abgestimmten Bauteilhöhen und das Wassermanagement eignen sich `Dach-2` und `--cases aligned water`. Die drei Dachfälle und die drei weiteren Beispiele Luftraum, Nebenräume und Treppenraum liefern insgesamt 25.082 übereinstimmende Werte und 66 nicht auswertbare Felder. Bei `aligned` und `water` liegen für A und B jeweils alle 2.172 bzw. 2.179 Vergleichswerte vor, einschließlich der in anderen Beispielen fehlenden Nature- und Wasserwerte. Auch das sind Berechnungen in temporären Excel-Kopien. Für eine Prüfung des offiziellen Imports wird zusätzlich das Exportpaket aus dem Launcher benötigt.

Mit `--cases cladding` und der ursprünglichen Wohnstudie vergleicht die Excel-Probe auch den Aufbau mit Hinterlüftung und Bekleidungen. Bei 262 m stimmen alle 4.351 Werte überein. A ergibt 3.856,90 kWh Heizwärme und 5.100,28 kWh sensible Kühlung, B 4.469,90 und 2.827,37 kWh. Die früheren Heizwärmewerte von 4.494,62 und 5.178,60 kWh gehören zum Versuch mit 524 m.

Unter Windows und Linux prüft `python tests/check_klimahaus_historical_height.py <Programm> <Haus-am-Hof.kionovbp>` die Beispiele einschließlich der Bekleidungen mit der alten Höhenannahme in temporären Kopien. Für den getrennten Dachtest steht `--cases dormers` bzw. `--cases aligned` mit der entsprechenden Dachstudie zur Verfügung. Die Warnung `height-repeat` muss dabei erscheinen. Insbesondere zählen die für 262 m angesetzten Randbedingungen der Fensterbank bei 524 m nicht mehr als passend.

### Historische Vergleichsrechnung am Beispiel Sockel

Diese Versuchsreihe verwendet die frühere, versehentlich doppelt angesetzte Höhe von 524 m. Sie dokumentiert die ursprünglichen Vergleichsmappen. Für Bozen auf Gemeindeamtshöhe gelten 262 m und G18 = 0 m. Damit beträgt die statische Januartemperatur −0,50 °C. In der folgenden historischen Rechnung liegt sie bei −1,97 °C. Das Wetterjahr 2022 liefert für die 744 Stunden des Januars im Mittel +6,45 °C. Bei A fallen von 2.584 kWh weniger Heizwärme rund 1.986 kWh auf November, Dezember und Januar. Bei B summieren sich −871,84 kWh während der Heizperiode und +153,66 kWh außerhalb zu −718,18 kWh.

Der zusätzliche Test `examples/klimahaus_temperatur.rs` liest die Beispielstudie mit beiden geprüften Vergleichsmappen. Er bestätigt zuerst die gespeicherten Stundenwerte durch eine erneute Berechnung. Für jede weitere Spalte wird in einer Kopie im Arbeitsspeicher **eine weitere Annahme** geändert. Die Ergebnisse sind in kWh angegeben.

| Sockel | Excel | Stundenjahr | Temperatur angepasst | Ohne Nachtlüftung | Mit saisonalem Hᵥ | Ohne Verschattung |
|---|---:|---:|---:|---:|---:|---:|
| A · Heizen | 5.798,18 | 3.214,02 | 7.134,63 | 7.134,63 | 4.266,87 | 4.266,87 |
| A · Kühlen | 3.227,84 | 5.389,84 | 3.322,27 | 3.322,27 | 3.598,61 | 3.598,61 |
| B · Heizen | 5.865,50 | 5.147,32 | 9.577,85 | 8.509,02 | 5.349,66 | 4.339,77 |
| B · Kühlen | 1.491,22 | 2.104,71 | 449,23 | 1.390,77 | 1.564,83 | 3.487,16 |

1. Alle Stunden eines Monats erhalten dieselbe Temperaturverschiebung bis zum jeweiligen statischen Monatsmittel. Die Temperaturschwankungen innerhalb des Monats, die Einstrahlung und die relative Feuchte werden im Übrigen beibehalten.
2. Die zusätzliche Nachtlüftung entfällt. Bei A ist sie bereits null. B hat im Ausgangsprofil einen zusätzlichen Luftwechsel von 1,5 pro Stunde.
3. Der Grundluftwechsel von 0,45 pro Stunde ohne Wärmerückgewinnung entspricht 66,27 W/K. Zwei getrennte Testläufe setzen über die Zonenvolumina einen äquivalenten konstanten Lüftungswärmeverlust an. Für die Heizspalte gilt der Winterwert von 26,43 W/K, für die Kühlspalte der Sommerwert von 50,25 W/K. Das sind zwei getrennte Sensitivitätstests. Sie ergeben kein gemeinsames Betriebsprofil.
4. Zum Schluss entfällt der pauschale Verschattungsanteil von 38 % bei B. Die verbliebenen Abweichungen hängen unter anderem von den Wärmegewinnen, dem Ansatz für den Boden und den Systemgrenzen ab. Im Stundenmodell gilt für den Boden im Beispiel konstant 10 °C. Die separat untersuchten Sockelanschlüsse werden dort nicht als zusätzliche zeitabhängige Wärmeflüsse angesetzt.

Diese schrittweisen Änderungen zeigen die Empfindlichkeit des Stundenmodells in der angegebenen Reihenfolge. Ihre Beiträge hängen voneinander ab. Kein Test verändert die Recheneingaben der Studie, die Mappen oder das Ergebnis von ProCasaClima.

```powershell
cargo run --release --example klimahaus_temperatur -- ./Sockel.kionovbp
& $bp ./Sockel.kionovbp --kh-static ./Sockelvergleich --de
python tests/check_klimahaus_methods.py ./Sockelvergleich --study ./Sockel.kionovbp
```

Der Zusatz `--study` gleicht die CSV mit den gespeicherten Stunden und allen Temperaturwerten der Beispielstudie ab. Auf einem System ohne PyMuPDF beschränkt `--energy-only` die Prüfung auf die Energiedaten.

## Treppen und Lufträume

Unter **Statik → Lufträume** einen unteren und oberen beheizten Raum mit gemeinsamer Decke wählen. **Hinzufügen** schlägt ein freies Rechteck vor. Die Ecken im Plan verschieben oder die X- und Y-Werte in Metern eingeben. Ein Klick in die Zeichnung fügt nach dem gewählten Punkt eine Ecke ein. Die Kontur schließt sich automatisch. Die Außenmaße nach dem Übernehmen unter **Modell und Hinweise** prüfen und bestätigen. Die Varianten behalten getrennte Entwürfe während der Bearbeitung. Nur übernommene Werte gelangen mit **Speichern** in die Studie.

Nach [Anlage 8, Anhang A.2 und A.3](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=43) bleibt die Treppenprojektion je beheiztem Geschoss in der Bruttogeschossfläche. Die vom Plan gelieferte Nettofläche enthält bereits den Abzug der Treppenöffnung. Für einen zusätzlichen Luftraum zieht die App oben die Projektion ab. Im Dachgeschoss berücksichtigt sie beim Bruttoabzug nur den Anteil ab 1,50 m lichter Höhe. Außenvolumen und Dachfläche ändern sich dadurch nicht. Die geometrische Raumfläche und gegebenenfalls die innere Speichermasse verlieren die ganze Ausschnittsfläche.

Die Luft unterhalb und oberhalb der ehemaligen Decke ist im Raummodell schon enthalten. Als Modellannahme kommt nur der freie Querschnitt der Decke zum unteren Raum hinzu. Bei nur teilweise verbundenen Lüftungsbereichen den Bezug fachlich prüfen. Die lokale Tageslichtvorschau hat für betroffene Räume kein über zwei Geschosse gekoppeltes Rechenraster. Hier lässt sich der gesondert nachgewiesene Tageslichtfaktor erfassen. Stundenrechnung und vereinfachte Monatsrechnung des ursprünglichen Modells bleiben getrennt.

**Pläne → Lufträume** oder **Prüfpläne** zeigt oben den Ausschnitt und unten die gestrichelte Projektion. KH-25, `Deckenoeffnungen.csv` und `Raumflaechen.csv` führen die Ansätze zusammen. In KIONOV.plan bleiben die ursprünglichen Geschossdecken und das zugehörige Raumbuch bestehen. Zusätzliche Öffnungen sind bearbeitbare Linien. Die Beschriftung `R6-KH12.13` gibt die verbleibende Nettofläche des Raums in m² an. Die Verknüpfungen in `KH-02-*-IDs.json` enthalten Modellfläche, Einzelabzug und KlimaHaus-Fläche in voller Genauigkeit. Nach Planänderungen die Geometrie in der Variante aktualisieren und neu ausgeben.

Das separate Beispiel `Beispiel/KlimaHaus-Luftraum.json` nimmt für beide Varianten eine Gründungsplatte F2 und Berechnung mit innerer Speichermasse an. Gegenüber dem Außenmaß von 190,6592 m² sinkt die Bruttogeschossfläche um 3 m² oder 4 m². Bei 0,33 m Deckenhöhe nimmt das Luftvolumen um 0,99 beziehungsweise 1,32 m³ zu. Die CAD-Höhe weicht in den Beispielen weiterhin von der summierten Schichtdicke ab. Der Vergleich mit frisch berechneten Excel-Kopien kontrolliert die Auswertung der Eingaben. Die geometrische Richtigkeit wird zusätzlich mit Polygonen und dem Plankern geprüft.

Der zusätzliche Luftraum muss vollständig in beiden lichten Raumkonturen liegen. Wände, sich selbst schneidende Konturen, eine zweite Erfassung der Treppe und beantragte Abzüge über mehrere Raumgrenzen hinweg werden zurückgewiesen. Das Eingabeformat `voids` enthält pro Öffnung `lower`, `upper` als stabile Raumkennungen, `points` als geordnete X/Y-Punkte in Modellmetern und optional `note`.

## Nebenräume und Temperaturfaktoren

**Statik → Nebenräume** ordnet die Berechnung je Variante den stabilen Raumkennungen aus dem Modell zu. Die Reiter zeigen die Raumzuordnung, die berechneten Wärmeverluste und den Treppenraum. Änderungen zunächst prüfen, dann **Übernehmen** wählen. Über **Aus Modell übernehmen** entfällt die Sonderzuordnung des ausgewählten Raums. Nach einem Wechsel der Bilanzgrenze die Flächen und Bauteiltypen unter **Modell und Hinweise** prüfen. Das ursprüngliche Raumbuch und die separate Stundenrechnung bleiben unverändert.

Für die Anwendung gelten [Anlage 8, Anhang A.6 bis A.8](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=49) und die [italienische Fassung](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva-tecnica_nuovo-risanamento-esistente_allegato-8_it.pdf#page=48).

- **A.6** gilt für Sanierungen und Sanierungen mit Erweiterung. Zeitweise beheizte Räume außerhalb der Bilanz erfordern eine passende Nutzung ohne ständige Belegung und einen unabhängig absperrbaren Heizkreis. Dafür gilt fi = 0,50. Die Erklärung per E-Mail an die Agentur, das Foto der Nutzung und das Foto des Heizkreises oder Ventils stehen einzeln in den Unterlagen. Die App verschickt keine Nachrichten.
- **A.7** nimmt bei zulässigen innenliegenden Nebenräumen die äußeren Bauteile und das Bruttovolumen in die Bilanz auf. Die Bruttogeschossfläche dieses Raums entfällt. Heizräume, Garagen und Räume mit vorgeschriebener ständiger natürlicher Lüftung sind ausgeschlossen. Als Modellannahme bleiben die Nettofläche und das Nettovolumen außerhalb der beheizten Werte. Die Feuchteschutzprüfung nutzt die äußeren Bauteile, die Zuordnung für Lüftung und Tageslicht die beheizten Räume.
- **A.8** verwendet die Zuordnung aus Tabelle A5. Bei abweichender Heizzeit und Temperatur lässt sich fi = (20 − Ti) / (20 − Te) mit Ti im Nebenraum und Te außen in °C ansetzen. Die Eingabe prüft Te ≤ Ti < 20 °C. Den verwendeten Temperaturbezug dokumentieren. Bei einer belüfteten Garage und einem offenen Untergeschoss gilt fi = 1. Den Aufbau und die Oberflächenwiderstände für Außenluft gesondert prüfen.

Die Zuordnung trennt Abschnitte einer Wand nach angrenzendem Raum. Die Öffnungen behalten die Kennung ihrer jeweiligen Trennfläche. Die Prüfung kontrolliert die Nettofläche nach Abzug der Öffnungen, den U-Wert, den wirksamen Faktor und H = A × U × fi für jedes Bauteil. **Wärmeverlust** zeigt auch vorhandene Modellpositionen ohne eigene Zuordnung. In der Berechnung stehen `Nebenraeume.csv` und `Temperaturfaktoren.csv` neben `Oeffnungsbilanz.csv`. Der Plan **KH-26** markiert die Räume und verknüpft ihre Kennungen mit dem Bericht. Die bearbeitbaren Linien und die Zuordnung zu den Modellräumen liegen im Ordner `Nebenraeume`.

Im separaten Beispiel `Beispiel/KlimaHaus-Nebenraeume.json` bleiben die alten Namen „Arbeitszimmer“ und „Bad“ als Modellbezug erhalten. Für A wird eine Umnutzung zu Hobbywerkstatt und Abstellraum angenommen. In B liegt das erste Lager innerhalb der Hülle, das zweite hat eine abweichende Heizzeit und 14 °C bei angenommenen −4 °C außen. Die Annahmen enthalten weder eine Eigentümererklärung noch Fotobelege. Die Flächen bei versetzten Geschossen und die abweichenden Deckendicken sind weiterhin zu prüfen.

```powershell
& $bp $projekt --kh-settings Beispiel/KlimaHaus-Nebenraeume.json --kh-dossier ./Nebenraumtest --de
python tests/check_klimahaus_adjacent.py ./Nebenraumtest --pdf
```

## Treppenraum und Aufzugsschacht

Unter **Statik → Nebenräume → Treppenraum** die gemeinsame Decke zwischen einem unbeheizten und dem darüberliegenden beheizten Raum wählen. Bei vorhandenen Treppendaten aus KIONOV.plan schlägt die App den Lauf einschließlich der überdeckten Stufen und des modellierten Rands vor. Unter **Fläche** die Begrenzung des tatsächlichen Treppenraums einschließlich der Podeste prüfen und anpassen. Bei einem Schacht ohne Treppe die zugehörige Kontur zeichnen. Die ganze Decke lässt sich bei deckungsgleichen Räumen mit eindeutiger Zuordnung übernehmen. Geometrie, Türen und Ausführung vor dem Bestätigen vor Ort oder anhand der Ausführungsunterlagen prüfen.

Die drei Fälle folgen [Anlage 8, Anhang A.5](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=46) und der [italienischen Fassung](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva-tecnica_nuovo-risanamento-esistente_allegato-8_it.pdf#page=45).

- **Typ 1** erfordert trennende Türen mit umlaufender Dichtung zu allen unbeheizten Untergeschossen. Für die Wände zu unbeheizten Bereichen gilt U ≤ 0,8 W/(m²K). Den höchsten U-Wert eintragen. Im Mehrfamilienhaus müssen zusätzlich die Wohnungseingangstüren luftdicht sein.
- **Typ 2** setzt eine umlaufend gedichtete Trenntür im untersten beheizten Geschoss voraus. Er gilt bei einer Sanierung und beim Neubau eines Einfamilien- oder Reihenhauses. Bei Erweiterungen zusätzlich die Sanierung angeben, falls sie tatsächlich erfolgt.
- **Typ 3** bezeichnet den Sanierungsfall ohne trennende Tür in beiden Geschossen. Die App zieht die zugehörige Fläche von der Decke ab und führt sie in `T-diff` als eigenes fiktives Bauteil mit U = 2,0 W/(m²K) und fi = 1. In Version 1.3.7 bildet eine masselose Rechenschicht mit R = 0,16 m²K/W zusammen mit den Oberflächenwiderständen des Typs 25 den geforderten Wert ab. Diese Annahme liefert keinen konstruktiven oder bauphysikalischen Nachweis der Schichten.

Bei Typ 1 und 2 bleibt die Fläche Teil der Decke gegen unbeheizten Raum mit fi = 0,5. Der angezeigte Anteil in W/K steckt bereits im Gesamtwert. **KH-27** zeigt dieselbe Position unten und oben. Die Türkennungen beschreiben die an den jeweils gewählten Raum angrenzenden Türen im Modell. Ihre Trennwirkung, Dichtung und Luftdichtheit sind gesonderte Angaben. `Treppenraeume.csv` und `Berechnung.pdf` verbinden die Flächen mit der Zeile in `T-diff`. Eine widersprüchliche oder fehlende Bestätigung hält die Jahresprüfung offen. Derzeit setzt jede Position ein eindeutiges Raumpaar voraus. Über mehrere Räume verteilte Treppenläufe müssen im Modell gesondert abgegrenzt werden.

`Beispiel/KlimaHaus-Treppenraum.json` setzt für das Haus am Hof das untere Geschoss versuchsweise als unbeheiztes Lager an. Die Öffnung von 3,4944 m², der modellierte Lauf mit 4,5696 m² und der angenommene Treppenraum mit 7,2 m² sind drei verschiedene Größen. In A mit Typ 2 beträgt der Anteil 2,682 W/K. In B mit Typ 3 bleiben 34,3826 m² der ursprünglich 41,5826 m² großen Decke übrig. Für die übrigen 7,2 m² entstehen 14,4 W/K. Die gesamte Trennfläche bleibt in beiden Varianten 95,3296 m². Die angenommenen Nutzungen und Türen gehören ausschließlich zu diesem Rechenbeispiel.

## Dachgauben

Bei einem gedämmten Steildach unter **Statik → Dachgauben** die Dachfläche über dem Raum wählen. Unter **Umriss** den vorgeschlagenen Grundriss anpassen. Jede Kontur muss ganz über einem Raum auf einer Dachseite liegen. Die App berechnet aus dem Grundriss und der Neigung den bereits in der Dachfläche enthaltenen Anteil. Jede Gaube einzeln bestätigen und unter **Gesamtprüfung** die Gesamtzahl am Gebäude angeben. Die Erfassung erfolgt von Hand. Das Modell liefert die Dachfläche, den Raum, die Neigung und die Ausrichtung.

Die vereinfachte Energiebilanz nach [Anlage 8, A.9](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=52) und [Allegato 8, A.9](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva-tecnica_nuovo-risanamento-esistente_allegato-8_it.pdf#page=51) gilt nur für das ganze Gebäude in den Klimazonen E und F. Unter **Gaubenseiten** einen gemeinsamen U-Wert oder einen Wert je Seitenaufbau eintragen. Jeder muss mit dem in der Rechnung ausgewiesenen Dachwert übereinstimmen. Zusätzlich ist der wärmebrückenfreie Anschluss an das Dach zu belegen. Unter **Verglasung** den Sonnenschutz für jedes Fenster erfassen. Der Winkel folgt zunächst dem Gefälle. Seitliche Fenster im Modell im Uhrzeigersinn ab der positiven Y-Achse angeben. Die Nordausnahme folgt der Nordrichtung des Projekts und dem Richtungssektor der Berechnung. In Zone F entfällt die Anforderung für alle Gaubenfenster.

Wenn alle Voraussetzungen erfüllt sind, bleibt das Dach als durchgehende opake Fläche in der Energiebilanz. Eine fehlende oder widersprüchliche Angabe hält die Jahresprüfung offen. Für die detaillierte Alternative müssen die tatsächlichen Bauteile der Gaube, Fenster und Anschlüsse gesondert modelliert werden. **KH-28** zeigt die Projektionen und den gestrichelten First. `Dachgauben.csv` und `Gaubenfenster.csv` verknüpfen die Kennungen mit Dachzeile, Konstruktion, Raum und Nachweis. In KIONOV.plan lässt sich das Satteldach in **KH-02** als Dachkörper bearbeiten. Die Ansicht **KH-28** enthält die Gaubenumrisse als Linien. Nach Änderungen in KIONOV.plan die Modellzuordnung und Angaben in buildingphysics neu prüfen. Der Rückweg für ein gedämmtes Dach über einem Geschoss mit Treppenöffnung ist im Plan-Analysemodell eingeschränkt.

Für [Nature 2026, 6.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=19) zählt die tatsächlich transparente Fläche. Daher gibt es bei jedem Gaubenfenster Angaben zu Flügelzahl, Glasfläche und Quelle der Leistungserklärung. **KH-15** übernimmt nur die Gauben mit Fenstern in den ausgewählten Räumen. Fehlt dort eine Glasfläche, bleibt das Verhältnis zur Bodenfläche offen. Der Anteil an der vertikalen Außenfläche und das Tageslichtraster werden für die vereinfachte Dachgeometrie nicht hergeleitet.

Der Prüffall `Beispiel/KlimaHaus-Dachgauben.json` setzt die unten beschriebene Studie `Dach.kionovbp` mit 35° voraus. Er enthält zwei Gauben je Variante. Die Fenster- und Anschlusswerte sind Annahmen. Für die Lichtprüfung wird R6 mit 16,1336 m² versuchsweise als Hauptwohnraum angesetzt. Zusammen mit F-54 ergeben sich in A 3,2539 m² und in B 3,5239 m² Glasfläche. Die Rechnung ersetzt weder eine Leistungserklärung noch einen Nachweis des Anschlusses.

## Wärmeleitfähigkeit und Bestandskennwerte

Unter **Statik → Bauteilkennwerte** in der bearbeitbaren Variante ein vorhandenes Bauteil hinzufügen. Unter **Positionen** die betroffenen Wände, Decken, Fenster oder Türen anhand der Plan-ID, Geschosse und Räume auswählen. **Kennwerte** zeigt die Werte der Ausgangsversion und den gewählten Ansatz. Unter **Nachweis** die Quelle festhalten, die Zuordnung bestätigen und **Übernehmen** wählen. Änderungen am Entwurf setzen die Bestätigung zurück. Das Entfernen und anschließende Übernehmen stellt die vorherigen Zuordnungen wieder her. A bleibt im Bauteileditor die Referenz. Die Kommandozeile kann die Annahmen für eine neue Prüffallkopie beider Varianten in einem Schritt einlesen.

Die Regeln folgen [Anlage 8, Anhang C](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=58) und der [italienischen Ausgabe](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva-tecnica_nuovo-risanamento-esistente_allegato-8_it.pdf#page=57). Tabellenwerte gelten für vorhandene Bauteile ohne spezifischen Nachweis. Beim Neubau eine belegte Wärmeleitfähigkeit aus der KlimaHaus-Datenbank oder der CE-Kennzeichnung bzw. Leistungserklärung eintragen. Zu einem gemessenen Bestandswert gehört die entsprechende Prüfquelle. Die App prüft die Eingaben, kann die Identität eines Materials und die Richtigkeit eines externen Nachweises aber nicht selbst bestätigen.

- **C1 und C3** legen λ je Material fest, auch in parallelen Schichten. Bei der zweischaligen Mauer ist die Luftschicht im Ersatzwert enthalten. Für Hochlochziegel überlappen sich die deutschen Angaben für 1979. Die App verwendet ab 1979 die eindeutige italienische Zuordnung mit 0,37 W/(m·K) und weist auf die Abweichung hin. Ab 2000 sind es 0,18 W/(m·K).
- **C2** prüft die tatsächliche Dämmdicke an der angegebenen Position. Hintereinander liegende Dämmschichten werden summiert. Ein paralleler Materialstreifen vergrößert die Dicke nicht. Für die sich berührenden Zeiträume 1995, 2000 und 2005 zeigt die App beide Grenzen, sofern sie verschieden sind. Ohne weiteren Nachweis verwendet sie vorsorglich die kleinere. Bei höheren Dicken oder fehlendem Zeitraum einen eigenen Beleg zuordnen. Oberseitige Dämmung nach C2 setzt eine Fußbodenheizung voraus. Die Bestätigung beim Audit bleibt getrennt.
- **C4** setzt den Türtyp nach Konstruktion an. Die Einheiten der Dickenangaben in der veröffentlichten Tabelle sind widersprüchlich. Daher erfolgt keine automatische Auswahl aus einer gemessenen Gesamtdicke.
- **C5 bis C8** berücksichtigen Glasart, Baujahr, Scheibenzwischenraum, thermische Trennung, Kammern und Rahmendicke. Nur tabellierte Werte sind auswählbar. Dreifachglas setzt in dieser Eingabe zwei identische Zwischenräume voraus. Die Rahmendicke für Uf hat keinen Einfluss auf die sichtbare Breite. Die App behält den Randverbund und den Lichttransmissionsgrad aus dem Modell bei. Ein erklärtes Uw muss ausdrücklich zurückgenommen werden, bevor die Einzelwerte die Rechnung bestimmen.

Jede neue Bauteilversion gehört nur zur Variante. Statische Berechnung und Stundenrechnung verwenden dieselbe Zuordnung. Vor dem Methodenvergleich das Stundenjahr für die geänderte Variante neu rechnen. Die gemeinsame Bibliothek, die Ausgangsversionen und die Zuordnungen außerhalb der Auswahl bleiben erhalten. Bei neuen Versionen Umweltdeklarationen, Anschluss- und Schallschutznachweise prüfen. `Bauteilkennwerte.csv`, `Bestandsdaemmung.csv` und der Berechnungsbericht zeigen Ausgangswert, Ansatz und Zellbezug. `Beispiel/KlimaHaus-Kennwerte.json` enthält ausschließlich angenommene Werte, Quellen und Bestätigungen für das Haus am Hof.

## Erdreich im Detail

Unter **Eingaben → Zuordnung zum Modell** die Außenmaße aus den Wandachsen ableiten und die Gründung prüfen. Für den detaillierten Weg bei Bodenplatte oder Kellerdecke den Typ 11 und bei zugehörigen erdberührten Wänden Typ 9 auswählen. Die vereinfachten Typen benötigen diese Detailblätter nicht. Nach dem Übernehmen im Arbeitsbereich **Erdreich im Detail** die Boden- und Grundwasserdaten und die passende der vier Berechnungsarten prüfen. Die Zuordnung folgt den Flächen und dem Aufbau. Bei ProCasaClima 1.3.7 stehen pro Art zwei verschiedene Bezugsaufbauten zur Verfügung.

- Bei **Bodenplatte** gegebenenfalls Widerstand, Dicke und Ausdehnung der Randdämmung zusammen angeben.
- Bei **belüftetem Hohlraum** die Höhenlage, U-Werte der unteren Fläche und Randwände, Öffnungsfläche je Meter Umfang, Windgeschwindigkeit und Abschirmung ergänzen. Die Wanddicke der beheizten Hülle mit dem Rand des Hohlraums abgleichen.
- Bei **beheiztem Keller** die Einbindetiefe und Übergangswiderstände kontrollieren. Für einen einzigen zugeordneten Wandaufbau wird der U-Wert aus seiner aktuellen Schichtenrechnung übernommen. Bei bekanntem Rse oder Rsi kann der jeweils andere Widerstand aus der Summe ermittelt werden. Gemischte Wandaufbauten benötigen eine fachliche Zuordnung.
- Bei **unbeheiztem Keller** den Luftwechsel und die U-Werte beider Wandbereiche und des Kellerbodens sowie Höhen und Tiefen ergänzen. Die Luftmenge basiert auf den eindeutig zugeordneten Raumvolumina. Die automatische Zuordnung setzt übereinstimmende Außenkanten und Wanddicken voraus. Bei Versätzen Umfang und Luftvolumen gesondert angeben. Anschlüsse, die nur unbeheizte Zonen betreffen, bleiben in der Zeichnung sichtbar und gehen nicht in die Wärmebilanz der beheizten Hülle ein.

Teilflächen mit demselben Bezugsaufbau werden für das Detailblatt summiert. Einträge in **Erdreich.csv** zeigen die Teilflächen, den Außenumfang, die ψ-Werte, die Längen der zugeordneten Wärmebrücken sowie die Leitwerte und den Grundwassereinfluss. Ein fehlender Grundwasserabstand kann in der Vorlage einen Divisionsfehler bis zur Jahresbilanz verursachen. Die App kennzeichnet solche Rechnungen als unvollständig. Eine manuelle Eingabe bleibt als solche nachvollziehbar.

Der ergänzende Plan **KH-21** zeigt die zugehörigen Räume und die äußeren Randsegmente als PDF, DXF und KIONOV.plan. Der Umfang der Fläche und die maßgebenden Anschlusslängen können abweichen. Beim Testhaus verläuft der äußere Rand über 41,44 m. Die Wandachsen sind 40 m lang, davon entfallen 1,10 m auf die separat geführte Eingangsschwelle. Bei Kellern müssen zusätzlich die vertikalen Anschlüsse und der Deckenknoten geprüft werden. Hinweise zu Außenmaß, Temperaturkorrektur und Wärmebrücken stehen in [Anlage 8, Anhang A](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=45).

Die Prüffälle `Beispiel/KlimaHaus-Erdreich.json` und `Beispiel/KlimaHaus-Hohlraum.json` verwenden fiktive Boden-, Grundwasser- und Windwerte. `cargo run --release --example klimahaus_keller -- Haus-am-Hof.kionovbp Keller.kionovbp` erzeugt eine getrennte Studie mit geschlossener Kellerdecke für beide Betriebszustände. Als Ziel eine neue Datei wählen. Für den Linux-Test kann `KIONOV_KH_BASEMENT_TEST` auf diese Datei zeigen. Die Prüffälle setzen den pauschalen Wert nach A.11 an. Ihre Jahreswerte sind nicht auf die beiden ursprünglichen Varianten übertragbar.

## PV und Solarthermie

**KlimaHaus → Anlagen → Solaranlagen** führt den Strom und die Wärme der jeweiligen Variante getrennt. Im Menü der Jahresbilanz ist dieselbe Seite unter **Anlagen** erreichbar.

1. Im Gebäudemodell Nordrichtung, Geschosse und Außenmaße prüfen. Unter **Grundfläche** die horizontale Projektion mit dem Projektplan vergleichen. Die App vereinigt die Außenkonturen ab dem Erdgeschoss, einschließlich überstehender Teile und abzüglich durchgehender Innenhöfe. Öffnungen in Zwischendecken ziehen keine Grundfläche ab. Das Modell der thermischen Hülle kann unbeheizte Anbauten auslassen. Den Ansatz ohne Nebengebäude fachlich prüfen und nur bei Übereinstimmung für J40 verwenden.
2. Unter **Dachbelegung** ein Feld für Photovoltaik oder Solarthermie anlegen. Raster, Außenabmessungen, Nettofläche und Leistung gelten je Modul. Der Azimut zählt ab Süden, mit −90° im Osten und +90° im Westen. Reihenabstände folgen auf dem geneigten Dach der Dachfläche, auf dem Flachdach dem Grundriss. Der Randabstand gilt horizontal. Bei einem geneigten Dach die Seite wählen, beim Flachdach die Dachart und die Montagehöhen angeben.
3. **Automatisch** sucht die erste freie Position auf dem obersten Dach. **Mittelpunkt setzen** fixiert das Feld per Klick im Plan oder durch X und Y in Metern. Feste Felder haben Vorrang. Die Suche prüft Umriss, Aussparungen, Gauben, First und andere Felder. Sie optimiert weder Ertrag noch nutzbare Gesamtfläche. Dachfenster, Kamine und sonstige Hindernisse ohne erfassten Umriss, Verschattung, Wartungswege, Brand- und Absturzschutz sowie Tragfähigkeit im Fachplan prüfen.
4. ProCasaClima 1.3.7 stellt je Technik einen Azimut und eine Neigung bereit. Mehrere gleich ausgerichtete Felder werden addiert. Kollektoren benötigen dieselbe Nettofläche. Bei mehreren Firsten, mehreren Neigungen oder abweichender Lage die Anlagendaten separat ermitteln und über **Anlagentechnik** erfassen. Das Modell fasst abweichende Dachseiten nicht über einen fiktiven mittleren Winkel zusammen.
5. Für Solarwärme in **Anlagentechnik** die Nutzung (Warmwasser oder zusätzlich Heizungsunterstützung), den Kollektortyp und bei Bedarf die Kennwerte einstellen. Manuelle Konflikte mit den Feldern der Dachbelegung vor dem Übernehmen auflösen. Das Zurücksetzen der Belegung aktiviert wieder die übrigen Projekteingaben einschließlich der Vorgaben des Beispiels. Unter **Grundfläche** Plan und Datenblatt angeben und die Zuordnung bestätigen.
6. Unter **Monate** im Diagramm den Monat wählen. Der direkte Verbrauch ist das monatliche Minimum aus Erzeugung und Strombedarf. Der rechnerische Rückbezug gleicht monatliche Überschüsse und Bezüge auf Jahresbasis aus. Die Zelle I49 enthält den verbleibenden Überschuss. Die Bilanz belegt keine tatsächlichen Einspeiseleistungen. Solarwärme wird als erneuerbarer Beitrag genau einmal berücksichtigt.

Der Arbeitsbericht und die Dateien `Solarenergie.csv`, `Solarmonate.csv` und bei Modellbezug `Solaranlagen.csv` zeigen die Herkunft der Beträge. **KH-29** stellt jedes Modul mit denselben Koordinaten im PDF, auf den DXF-Ebenen KH-PV und KH-ST sowie als bearbeitbare Linien in KIONOV.plan dar. Änderungen im ausgegebenen Plan aktualisieren die Berechnung nicht automatisch.

Die Beispieldatei `Beispiel/KlimaHaus-Solaranlagen.json` ist für den synthetischen Prüffall mit 35° geneigtem Dach aus `examples/klimahaus_dach.rs` bestimmt. A setzt 20 Module zu je 250 Wp auf die Südseite, B zehn Module zu je 550 Wp auf die Westseite. Je zwei Kollektoren haben 2,2 m² Nettofläche. Die Geometrie und die engen Abstände sind frei gewählte Testgrößen. Für beide Varianten ergibt sich eine Gebäudeprojektion von 95,3296 m².

| Beispiel | ProCasaClima J41 | Installiert | Vorgabe aus der Fläche | Rechnerisch fehlend |
| --- | ---: | ---: | ---: | ---: |
| A · öffentlich | 5 kWp | 5,0 kWp | 5,243128 kWp | 0,243128 kWp |
| B · privat | 5 kWp | 5,5 kWp | 4,766480 kWp | 0 kWp |
| B · Nature | 5 kWp | 5,5 kWp | 5,719776 kWp | 0,219776 kWp |

Die Anzeige der Anwendung, die rechnerische Mindestleistung nach [Art. 4 Abs. 4–6 des D.LH. 6/2025](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=10) und die [Nature-Vorgabe unter 1.2](https://www.klimahaus.it/de/technische-richtlinie-klimahaus-nature-2026--10-1367.html) sind getrennt zu lesen. Für die geometrische Montageprüfung gilt der ergänzende Bezug auf [Anhang III C.3](https://www.gazzettaufficiale.it/eli/gu/2026/01/20/15/sg/pdf#page=56). Eine angenommene Montageart belegt die Ausführung nicht. Der spezifische Solarertrag aus dem Rechenmodell ersetzt den Ertragsnachweis für Ausnahmen nicht.

### Gauben, PV, Wassermanagement und Kosten zusammen prüfen

Als Ausgangspunkt dient das synthetische Haus am Hof mit dem abgestimmten 35°-Dach. Beide Varianten enthalten zwei Gauben, zwei thermische Kollektoren mit je 2,2 m² und eine 30-jährige Kostenrechnung. Für die geometrische Prüfung gilt im Beispiel ein angenommener Abstand von 20 mm. Die kleinere PV-Belegung lässt die Gauben frei.

| Beispiel | PV-Anlage | J41 | G45 | Fehlende Leistung nach Fläche | Fehlende Leistung für Nature |
|---|---|---|---|---|---|
| Nature A · öffentlich | 12 × 250 Wp Süd | 5 kWp | Nicht erfüllt | 2,243128 kWp | 2,719776 kWp |
| Nature B · privat | 8 × 550 Wp West | 4 kWp | Erfüllt | 0,366480 kWp | 1,319776 kWp |

Bei B reichen 4,4 kWp für die Anzeige in G45. Für 95,3296 m² ergeben sich nach Art. 4 Abs. 4 bei 50 W/m² mindestens 4,766480 kWp, für Nature bei 60 W/m² mindestens 5,719776 kWp. Die Differenzen beziehen sich jeweils auf die installierte Leistung. Sie werden nicht addiert. **PV-Leistung prüfen** führt von der Jahresbilanz zu den einzelnen Anforderungen. Der Bericht und `Solarenergie.csv` zeigen den Programmwert und im Fall einer abweichenden Bewertung den Hinweis `PV-check`. Ein bestandener Rechenabgleich kann mit einer verfehlten Anforderung einhergehen.

Der zweite Fall nimmt bei gleichem Dach eine Sanierung ersten Grades eines Gebäudes vor 2005 an. A enthält einen Bestandskessel, B einen Pelletkessel. Ein Eingriff in die Dachkonstruktion ist im Beispiel nicht angesetzt. G45 zeigt für beide Varianten keine Anforderung. Der Nachweis zur Heizung für KlimaHaus R bleibt offen. Alle Annahmen gelten ausschließlich für die Prüfung der Software.

```powershell
cargo run --release --example klimahaus_dach -- $projekt ./Dach-2.kionovbp 35 --abgestimmt
foreach ($ziel in 'Nature', 'R') {
    python tests/check_klimahaus_combination.py $ziel "./$ziel.json" --generate
    & $bp ./Dach-2.kionovbp --kh-settings "./$ziel.json" --save "./Haus-$ziel.kionovbp"
    & $bp "./Haus-$ziel.kionovbp" --kh-dossier "./Projekt-$ziel" --de
    python tests/check_klimahaus_combination.py $ziel "./Projekt-$ziel" --pdf
}
```

Vor dem Aufruf `$projekt` auf die ursprüngliche Beispieldatei und `$bp` auf den Pfad zur App setzen. Neue Zieldateien und leere Zielverzeichnisse verwenden. Ohne PyMuPDF den Schalter `--pdf` weglassen. Für den zusätzlichen Excel-Test zuerst beide separat in Excel berechneten Arbeitskopien mit `--kh-reference` an die passende Studie binden, das Dossier neu erzeugen und dem Prüfskript `--excel <Ordner>` mit den lokalen Unterordnern `V01` und `V02` übergeben. Jede Mappe heißt dort `KIONOV-Entwurf.xlsm`. Die Tests prüfen unter anderem Ein- und Ausgaben, Montageflächen, Gaubenabstände, Wasserbilanz und Kosten.

### Fehlende Module auf dem belegten Dach ergänzen

Unter **KlimaHaus → Statik → Jahresbilanz → PV-Leistung prüfen** ein bestehendes PV-Feld als Modultyp auswählen. Für jedes verfehlte Flächenziel gibt es einen eigenen Vorschlag. Die App berechnet aus der ungerundeten Mindestleistung und der Leistung pro Modul, wie viele ganze Module fehlen. Sie sucht dafür freie Rechtecke auf dem Dach und prüft die Lage aller Felder erneut. Die bisherige Belegung, die Neigung und die Ausrichtung bleiben erhalten. Auf geneigten Dachflächen dürfen die neuen Module auf Wunsch um 90° in der Montageebene gedreht werden.

Die Suche berücksichtigt Dachränder, Aussparungen, Gauben, Firste, bestehende Kollektoren und die eingestellten Abstände. Sie probiert zuerst große Gruppen und endet nach begrenztem Aufwand. Wenn die Suche scheitert, kann eine andere Belegung trotzdem passen. Eine gemeinsame Anlage, eine Befreiung, ein Stellplatznachweis oder eine vom Modell abweichende Ausgangsleistung schließen diesen Vorschlag aus.

| Ziel auf dem Beispieldach | Variante A | Variante B |
|---|---|---|
| Art. 4 Abs. 4 | 9 neue Module, 5,25 kWp gesamt | 1 neues Modul, 4,95 kWp gesamt |
| Nature 1.2 | 11 neue Module, 5,75 kWp gesamt | 3 neue Module, 6,05 kWp gesamt |

Erst **Übernehmen** ändert die aktuelle Variante. Montage, Verschattung, Nachweise und die Kosten für die zusätzlichen Module sind anschließend zu prüfen. Die Bestätigung der Belegung wird zurückgesetzt. Für den neuen Stand ist ein neuer Excel-Abgleich nötig. Die unveränderten Investitionsannahmen der Beispiele erlauben keine Aussage zur Wirtschaftlichkeit des Zubaus.

Für den automatisierten Vergleich am synthetischen Haus am Hof jeweils von `Haus-Nature.kionovbp` aus dem vorherigen Beispiel ausgehen. Das Hilfsprogramm speichert eine eigene Studie ohne die bisherigen Excel-Verknüpfungen.

```powershell
cargo run --release --example klimahaus_pv -- ./Haus-Nature.kionovbp ./Haus-Zubau.kionovbp --nature
cargo run --release --example klimahaus_pv -- ./Haus-Nature.kionovbp ./Haus-Artikel4.kionovbp --art4
foreach ($ziel in 'Zubau', 'Artikel4') {
    & $bp "./Haus-$ziel.kionovbp" --kh-dossier "./Projekt-$ziel" --de
    python tests/check_klimahaus_combination.py $ziel "./Projekt-$ziel" --before ./Projekt-Nature --pdf
    python tests/check_klimahaus_solar.py "./Projekt-$ziel" --general --pdf
}
```

Der Schalter `--before` prüft die Ausgangsgeometrie und die Lage jedes bisherigen Feldes. Für `--excel` jeweils die neu berechneten Arbeitskopien für genau dieses Ziel verwenden. Der Arch-Linux-Test kann die Solarfelder aus den beiden Beispielstudien auf die frisch erzeugte Variante übertragen. Dazu die Dateien als `Artikel4.kionovbp` und `Zubau.kionovbp` in einem eigenen Ordner ablegen und `KIONOV_KH_PV_PROPOSALS` auf diesen Ordner setzen. Der Test setzt den Dachvergleich mit `KIONOV_KH_ALIGNED_TEST` voraus.

### Ertragsausnahme mit PVGIS prüfen

Unter **Solaranlagen → PVGIS** lässt sich der JSON-Export für eine fest montierte, netzgekoppelte Anlage lokal einlesen. Die gewünschte Variante zuerst auswählen. Unter Linux den Dateipfad einfügen. Nach **Übernehmen** bleibt im Projekt die SHA-256-Prüfsumme der Datei. Die Kopie liegt im lokalen Datenordner unter `KlimaHaus/PVGIS`. Bei einem Rechnerwechsel dieselbe Datei erneut zuordnen. Die App ruft keine Standortdaten im Internet ab. Die Berechnung in ProCasaClima und die örtliche Vergleichsrechnung bleiben unverändert.

Der Import prüft zwölf fortlaufende Monate in kWh, die Jahressumme und die Eingaben für Anlage und Klimadaten. Die Differenz zwischen der Summe der auf zwei Stellen gerundeten Monate und dem gerundeten Jahreswert darf höchstens 0,065 kWh betragen. Das entspricht den Rundungsfehlern von 13 Werten. Die App vergleicht den Standort auf sechs Nachkommastellen, den Klimastandort und bei installierter PV die Neigung und den Azimut. Diese Genauigkeit ist eine technische Festlegung für die Dateizuordnung. Ohne festgelegte Anlage bleibt die Ausrichtung fachlich zu prüfen. Für **Ertragsausnahme prüfen** gelten die strengen Grenzen von unter 800 kWh/kWp im Landesverfahren und unter 900 kWh/kWp bei Nature. Ein Wert genau an der Grenze reicht nicht. Bei fehlender Kopie, anderer Prüfsumme, abweichendem Ort, widersprüchlicher Ausrichtung oder abweichender manueller Ertragsangabe bleibt die Regelprüfung aktiv.

[PVGIS der Europäischen Kommission](https://joint-research-centre.ec.europa.eu/photovoltaic-geographical-information-system-pvgis/using-pvgis-5/api-non-interactive-service_en) liefert für die beiden angenommenen Anlagen in Bozen bei 35° Neigung, je 1 kWp, gebäudeintegrierter Montage und 14 % Systemverlusten folgende Werte für die Datenreihe PVGIS-SARAH3 von 2005 bis 2023.

| Testdach | Ertrag ProCasaClima 1.3.7 | Ertrag PVGIS | Ertragsausnahme |
| --- | ---: | ---: | --- |
| [A · Süd](https://re.jrc.ec.europa.eu/api/v5_3/PVcalc?lat=46.5&lon=11.35&peakpower=1&loss=14&angle=35&aspect=0&mountingplace=building&outputformat=json) | 1.239,92 kWh/kWp | 1.314,33 kWh/kWp | Keine |
| [B · West](https://re.jrc.ec.europa.eu/api/v5_3/PVcalc?lat=46.5&lon=11.35&peakpower=1&loss=14&angle=35&aspect=90&mountingplace=building&outputformat=json) | 821,14 kWh/kWp | 985,70 kWh/kWp | Keine |

```text
--kh-settings Beispiel/KlimaHaus-Ertragspruefung.json --kh-pvgis A pvgis-test-su.json --kh-pvgis B pvgis-test-we.json
```

Die Schalter ergänzen den Aufruf des Dachbeispiels mit `--kh-dossier`, `--kh-static` oder `--save`. Das Beispiel enthält die Annahmen. Die beiden Originaldateien bleiben separat. Die Referenzwerte gelten für die in `tests/check_klimahaus_pvgis.py` benannten Dateistände. Neuere Datenstände können zu abweichenden Werten führen. Der Arbeitsbericht und `PVGIS.csv` zeigen beide Erträge mit ihren Bezugsleistungen. Die Prüfsumme identifiziert die gewählte Datei. Quelle, Annahmen und Montage sind fachlich zu prüfen. Den eigentlichen Nachweis unter **Anforderungen** zuordnen.

### Parkplatz und Referenzgebäude

Unter **Anlagen → Solaranlagen → Parkplatz** erfasst jede Variante die neue, direkt am Gebäude liegende Überdachung mit Fläche und Leistung. Nach [Art. 4 Abs. 4 Buchstabe d des D.LH. 6/2025](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=10) setzt die Prüfung ab 1. Januar 2030 dort 50 W/m² an. Bei Neubau oder größerer Renovierung lässt sich die gemeinsame Leistung wählen. Die Anforderungen von Gebäude und Parkplatz werden dann addiert. **In G42 enthalten** trennt den Parkplatzanteil aus der Modellleistung heraus und zählt ihn einmal. Eine zusätzlich angegebene Anlage außerhalb von G42 verändert die Jahresbilanz der Mappe nicht. Bei einer automatisch aus den Dachmodulen berechneten Leistung ist die Aufteilung zu belegen. Für Nature zählt der zusätzliche Erzeuger bei bestätigter Versorgung des Gebäudes. Die Aufteilung, Ausnahmen und offene Belege stehen im Arbeitsbericht und in `Parkplatz.csv`.

Unter **Statik → Erneuerbare Energien → Strom** lässt sich [Anhang III B.3, B.5 und C des nationalen Verfahrens](https://www.gazzettaufficiale.it/eli/gu/2026/01/20/15/sg/pdf#page=56) ergänzend prüfen. Zuerst Rechtsstand und Anwendbarkeit für das konkrete Vorhaben klären und bestätigen. Der [Hinweis der Agentur zur Anwendung in Südtirol](https://www.klimahaus.it/de/gebaeudezertifizierung/gesetzliche-bestimmungen-prov-bozen-1403.html) nennt ausdrücklich die Abschnitte A und B.1 des Anhangs. Aus dem Datum allein leitet die App keine automatische Geltung weiterer Abschnitte ab. Sie zeigt die nationale Zusatzprüfung und die Landesvorgaben getrennt. Leistung und Lage sind einzeln belegt. Freiland-PV erhält in dieser Zusatzprüfung keine Gutschrift. Weitere erneuerbare elektrische Leistung erfordert eine eigene fachliche Zuordnung. `Stromnachweis.csv` zeigt alle Anteile.

Unter **Referenz** für D.1–3 die Begründung und die nationalen Referenzwerte je Dienst eintragen. Das Referenzgebäude ist gesondert nachzuweisen. Die Vergleichsklimaspalte der Arbeitsmappe liefert diese Werte nicht. Für Neubau und Renovierung erster Stufe teilt KIONOV die vom Referenzerzeuger zu liefernde Wärme oder Kälte durch 1,54 für Heizung bzw. 1,28 für Kühlung und Warmwasser. Die nicht erneuerbare Primärenergie für Hilfsantriebe geht getrennt ein. Bei gleicher Nutzfläche muss der Projektwert die Referenz **unterschreiten**. Fehlende Angaben bleiben offen. `Referenzenergie.csv` und der Bericht führen beide Jahreswerte und die Flächenkennwerte. Der Vergleich ersetzt weder die Begründung im Fachbericht noch deren Prüfung. Ein Versand an Gemeinde oder GSE findet nicht statt.

Die synthetischen Profile `Beispiel/KlimaHaus-Parkplatz.json` und `Beispiel/KlimaHaus-Referenzenergie.json` lassen sich einzeln mit `--kh-settings` an der Dachstudie prüfen. Die gemeinsame Anlage A erreicht 6,25 von 6,243128 kWp. Bei B fehlen auf dem gesonderten Parkplatz 0,1 kWp. Im zweiten Profil liegt B mit 4.400,02 kWh/a knapp über dem Referenzwert von 4.400,00 kWh/a. Die Werte dienen dem Grenztest.

## Energiedienste und erneuerbare Anteile

Unter **Statik → Erneuerbare Energien** zeigt **Quoten** die Anzeige in ProCasaClima 1.3.7, die Anteile aus den ungerundeten Energiemengen und die getrennte Vorprüfung nach Anhang III. In **Energieflüsse** je Klimastandort und Dienst die aktiven Energieträger, Faktoren, Primärenergie und Emissionen prüfen. Der zweite Klimastandort liefert eine Vergleichsrechnung. Für ein staatliches Referenzgebäude ist eine eigene Berechnung erforderlich.

1. Unter **Klimastandort und Nutzung** öffentliches Gebäude (J6), Eingriffsart (J8) und gegebenenfalls Anlagenerneuerung (I8) wählen. Bei Neubau entfällt I8. Unter **Eingriff** Antragstag und nationale Zuordnung prüfen. Das Datum des Projektstands sagt nichts über die maßgebliche Gesetzesfassung aus.
2. Für den Bestand die gesamte wärmeübertragende Bruttofläche samt Fenstern, den betroffenen Anteil und den Umfang der Arbeiten an den Anlagen angeben. Der Vorschlag nach [D.M. 28.10.2025, Abschnitt 1.4.1](https://www.gazzettaufficiale.it/eli/gu/2025/12/05/283/sg/pdf#page=18) unterscheidet mehr als 25 % und mehr als 50 %. Die erste Stufe verlangt zusätzlich eine entsprechende Erneuerung der Heizung oder Kühlung für das ganze Gebäude. Ein reiner Erzeugertausch genügt dafür nicht. Erweiterungen und die Trennung von Neubau und Bestand gesondert beurteilen.
3. Unter **Ansatz** die Methode wählen. **Direktwerte** lassen Hilfsenergie und Beleuchtung als eigene Dienste stehen und zeigen die erneuerbaren Beiträge der Vorlage. Bisherige manuelle Prozentwerte in den Anforderungen bleiben erkennbar. **Modell mit Hilfsenergie** ordnet die direkten Verbräuche für H, C und W zu. Die Anteile von Lüftung und Solarhilfen ausdrücklich ergänzen oder die Aufteilung des gesamten Hilfsstroms selbst erklären. Bei 0 % bleibt der jeweilige Beitrag außerhalb der drei Dienste. Eine leere Angabe bleibt offen. Der jährliche Primärenergiemix der Hilfsgeräte wird proportional zum zugeordneten Strombedarf verteilt.
4. Die Anrechenbarkeit des erneuerbaren Netzanteils und der passiven Rückgewinnung einzeln entscheiden. Das Modell zieht ausgeschlossene Anteile sowie zusätzliche dienstbezogene Abzüge in kWh/a vom Zähler ab. Der Nenner bleibt der gesamte Primärenergiebedarf der gewählten Dienste. Bei **Fachbericht** stattdessen die nicht erneuerbare und erneuerbare Primärenergie jedes Dienstes einschließlich seiner Hilfsenergie erfassen. Abzüge nur ein einziges Mal ansetzen. Bei einem Wechsel auf eine Dienstebilanz die bisherigen Prozentangaben vor der Übernahme prüfen.
5. Unter **Beleg** Quellen und Annahmen dokumentieren, direkte Widerstandswärme, betroffene Einheiten und mögliche Netzausnahmen prüfen. Ein widersprüchlicher Netzeintrag lässt die reguläre Prüfung bestehen. Für Fernkälte und bei Sonderfällen der Wärmerückgewinnung die tatsächliche Zuteilung gesondert belegen. Den Bericht unter **Anforderungen** zuordnen. Belege, Einstellungen und Rechenergebnisse sind an die jeweilige Variante gebunden.

Die [Agenturhinweise nach den Urteilen 23/2026 und 30/2026](https://www.klimahaus.it/de/gebaeudezertifizierung/gesetzliche-bestimmungen-prov-bozen-1403.html) verweisen für die aufgehobenen Vorgaben ausdrücklich auf Art. 26 Abs. 1 und Anhang III A sowie B.1 des G.v.D. 199/2021. Die vorläufige Prüfung der [Fassung 2026](https://www.gazzettaufficiale.it/eli/gu/2026/01/20/15/sg/pdf#page=56) setzt eine Bestätigung der Anwendbarkeit voraus. Die ergänzenden staatlichen Bestimmungen und die weiterhin geltenden Landesvorgaben beim konkreten Vorhaben abgleichen. Für frühere Anträge die damals geltende Fassung gesondert bestimmen.

| Eingriffsart | Dienst oder Summe | Privat | Öffentlich nach B.5 |
|---|---|---:|---:|
| Neubau | W und getrennt H+C+W | 60 % | 65 % |
| Erste Stufe | W und getrennt H+C+W | 40 % | 45 % |
| Zweite Stufe oder Anlagenumbau | H+C | 15 % | 20 % |

H bezeichnet Heizung, C Kühlung und W Warmwasser. Bei mehreren Diensten werden erst die Energiemengen summiert. Eine Rundung der Anzeige beeinflusst das Ergebnis der Prüfung nicht. In der geprüften öffentlichen Neubaukopie zeigt 1.3.7 bei CO2!T29 und U29 jeweils 66 %. Die Zellen betreffen H+C und W. Bei der öffentlichen Sanierung erster Stufe stehen dort 44 % und 0 %. CO2!J39 bezieht weitere Dienste ein. Die Anzeige ersetzt deshalb keine national abgegrenzte Dienstebilanz.

`Beispiel/KlimaHaus-Erneuerbare.json` dient der technischen Prüfung am synthetischen Haus am Hof. A setzt bei der eigenen Vorprüfung die Netzanteile und passive Rückgewinnung ab und belässt den Lüftungsstrom separat. B enthält absichtlich frei gewählte Berichtswerte mit 44,999 % für Warmwasser. Beide Fälle demonstrieren Annahmen ohne Einreichfreigabe. Die vier Tabellen `Energiedienste.csv`, `Energietraeger.csv`, `Rueckgewinnung.csv` und `Erneuerbare.csv` begleiten die PDF-Seiten. `python tests/check_klimahaus_renewables.py <Dossier> --excel <Excel-Ordner> --pdf` kontrolliert auch die gespeicherten Werte der beiden eigenen Rechenkopien. Mit `--general` entfällt der Vergleich mit den Beispielannahmen.

## Fernwärmenetze in Südtirol

Unter **Anlagen → Fernwärmenetze → Quelle** das unveränderte ZIP der [Agentur für Energie Südtirol – KlimaHaus](https://www.klimahaus.it/de/reti-di-teleriscaldamento-dellalto-adige-fernwaermenetze-in-suedtirol--10-1365.html) oder die darin enthaltene XLSX-Datei auswählen. Diese Fassung unterstützt den [Tabellenstand 01.12.2026](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/tabella-reti-teleriscaldamento-versione-01122026.zip). Die Liste bleibt lokal auf dem Gerät. Beim Wechsel auf einen anderen Rechner die Quelle dort erneut zuordnen. Das Projekt behält den gewählten Datensatz. Fehlt das Original, bleibt die Berechnung vorläufig. Stimmen Datensatz und Original nicht überein, schlägt der Abgleich fehl.

1. Unter **Netz** die belieferte Gemeinde und das Netz wählen. Die Suche umfasst Name, Betreiber, Gemeinde und Netznummer. 73 Zuordnungen verteilen sich auf 65 Netze und 57 Gemeinden. Manche Gemeinden haben mehrere Netze und manche Netze versorgen mehrere Gemeinden.
2. Unter **Anschluss** die thermische Nennleistung der Übergabestation in kW eintragen. Im Anlagenformular weitere aktive Erzeuger sowie die Warmwasserbereitung prüfen. Die Netzauswahl schaltet andere Erzeuger nicht aus. Die Auswahl ersetzt widersprechende manuelle Fernwärmewerte erst nach ausdrücklicher Bestätigung. Danach **Übernehmen** und das Projekt speichern.
3. Unter **Bilanz** Bezug, Primärenergie und Emissionen für Heizung und Warmwasser prüfen. Für den Standort addiert die App die Zeilen 5 und 77 aus `Energieträger`. Zeilen 23 und 93 gehören zur Vergleichsrechnung. Die Jahresbilanz der gesamten Anlage kann weitere Energieträger enthalten. `Fernwaerme.csv`, `Fernwaermenetz.csv` und der Berechnungsbericht weisen die Herkunft je Wert aus.
4. Die Bestätigung des Betreibers zu Anschluss und Gültigkeit als Nachweis zuordnen. Das Merkmal „effizient“ allein belegt weder eine Vollversorgung noch einen bestimmten erneuerbaren Anteil. Die Ausnahmen nach [Nature 2026, 1.2](https://www.klimahaus.it/de/technische-richtlinie-klimahaus-nature-2026--10-1367.html) und [Anhang III Abschnitt B.4](https://www.gazzettaufficiale.it/eli/gu/2026/01/20/15/sg/pdf#page=56) getrennt prüfen.

Spalte F legt die Hauptenergiequelle in `L187` fest. Die Primärenergiefaktoren stehen je nach Herkunft in I/J (nationaler Referenzansatz) oder K/L (Zertifikat) und gehen einzeln nach `J189` und `K189`. Die App übernimmt den Emissionsfaktor aus G oder H nach `J190` und die Effizienzeinstufung aus N nach `L191`. Für COD 101 in Meran und Algund ergeben die Teilfaktoren 1,263 und 0,177 zusammen 1,440. In M steht 1,144. Diese beiden Zuordnungen bleiben klärungsbedürftig. Die sieben Abweichungen um 0,001 bei anderen Netzen liegen im Rundungsbereich der drei Angaben.

Für einen Test das Beispiel mit beiden Netzen zusammen laden. Die Nennleistungen und die Höhe des zweiten Standorts sind Annahmen. Es liegen keine Anschlussbestätigungen vor.

```powershell
.\KIONOV-buildingphysics.exe .\Haus-am-Hof.kionovbp --kh-settings .\Beispiel\KlimaHaus-Fernwaerme.json --kh-network A .\Netze.zip 72 100 12 --kh-network B .\Netze.zip 5 1 20 --kh-dossier .\Netztest
```

Die Argumente nach der Variante sind Quelldatei, Tabellenzeile, COD und kW. Das Beispiel prüft Bozen mit 12 kW sowie Reschen in der Gemeinde Graun mit 20 kW auf 1.520 m. Die frühere Probe zum Dateiaustausch verwendete noch doppelt angesetzte Höhen. Damals stimmten in ProCasaClima 1.3.7 654 und 797 übertragene Felder sowie 508 und 515 zurückgelesene Ergebnisse der beiden gesonderten Rechenkopien überein. Darunter sind je 32 Felder des Energieträgers und sieben Kennwerte aus `CO2`. Die Zuordnung von `K189` und `L191` beim **XLSX-Import im Launcher** ist davon getrennt zu prüfen.

## Wärmeerzeuger prüfen

Unter **Anlagen → Anlagentechnik** die Systeme für Heizung und Warmwasser auswählen. **Anlagenprüfung** führt die aktiven Geräte mit ihren Feldern zusammen. Dort lassen sich **Gerätedaten**, **Betriebspunkte** und der **Eingriff** erfassen oder kontrollieren. Für Geräte eines eigenen Warmwassersystems die getrennte Erzeugung einschalten. Ein zusätzliches Gerät aus der Nachweisprüfung verändert den Energiebedarf nicht. Seine Zuordnung zum Rechenblatt bleibt ausdrücklich offen. Unter **Anforderungen** zugehörige technische Belege je Gerät hinterlegen.

Bei Wärmepumpen die Datenquelle angeben. Datenbank, akkreditierter Prüfbericht und bereits reduzierte Angaben bleiben rechnerisch unverändert. Nur bei explizit gewählten ungeprüften Hersteller-Rohwerten übernimmt die Energiebilanz 70 % aus den vier COP- oder GUE-Feldern. Das Projekt behält die Ausgangswerte, der Eingabeplan enthält die tatsächlich verwendeten Kennzahlen. Die elektrische Aufnahmeleistung bleibt unverändert. Für einen schon reduzierten Satz die entsprechende Option wählen. Die Unterscheidung beruht auf der Angabe zur Quelle. Ohne Herkunftsangabe erfolgt kein automatischer Abzug.

Für die Vorprüfung nach [Anlage 8, 6.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=25) und [7.1 bis 7.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=32) zählen die passenden Quell- und Abgabetemperaturen. Fehlende Prüfpunkte in den Gerätedaten belegen. Für Luft/Wasser in Zone F muss der kalte Punkt auch im Rechenblatt stehen. Hoher Vorlauf oder Warmwasser erfordern eine gesonderte Drittbescheinigung. Für KlimaHaus R kommen die Heiz- und gegebenenfalls Kühlgrenzen der Tabellen 23 und 24 hinzu. Bei exakt 35 kW Luft/Wasser bleibt die Leistungsgruppe offen. Die [deutsche](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=35) und die [italienische Fassung](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva-tecnica_nuovo-risanamento-esistente_allegato-8_it.pdf#page=34) lassen die Gleichheit aus.

Bei bestehenden Verbrennungsgeräten in KlimaHaus R Einbaudatum, Typ, Nutzleistung und gemessenen Verbrennungswirkungsgrad angeben. Für Tabellen 19 und 21 wird die Nennleistung im Logarithmus bei 400 kW begrenzt. Für Biomasse gibt es davon getrennte Grenzen einschließlich der 500-kW-Schwelle. Bei ausschließlicher Elektroheizung werden die spezifische Heizlast und die Prioritätsregelung geprüft. Rücklauftemperatur, Warmwasser-Wärmepumpe mit COP ab 2,6 nach EN 16147 und Wasserbehandlung sind Empfehlungen. Eine fehlende oder ungünstige Empfehlung erzeugt keinen Pflichtverstoß.

**Betriebspunkte** zeigt Ausgang und Übernahme je Zelle. Der Arbeitsbericht sowie `Waermeerzeuger.csv` und `Waermepumpen.csv` trennen Rechnung, Empfehlungen und offene Belege. [Wärmepumpen](Beispiel/KlimaHaus-Waermeerzeuger.json) und [Kessel](Beispiel/KlimaHaus-Heizkessel.json) sind getrennte fiktive Sanierungsfälle. Die Excel-Gegenprobe umfasst die übertragenen Eingaben und Energieergebnisse. Die zusätzlichen Geräteprüfungen folgen den Richtlinientabellen. `python tests/check_klimahaus_generator.py <Berechnung> --pdf` kontrolliert den ersten Fall, mit zusätzlichem `--boiler` den zweiten.

## Wirtschaftlichkeit und Ersatzkäufe

### Kosten aus dem Modell übernehmen

Unter **Kosten ansetzen → Preise und Annahmen → Investition** eine Position wählen. **Menge verknüpfen** ersetzt bei der Übernahme die bisherige Menge in Spalte G. Einheitspreis, Text und Nutzungsdauer bleiben erhalten. Die Menge folgt ab dann der Geometrie oder Anlagenplanung der jeweiligen Variante. **Verknüpfung lösen** übernimmt die aktuelle Menge als festen Eintrag. Ist keine vollständige Menge mehr verfügbar, kann die Verknüpfung entfernt und eine eigene Menge eingetragen werden.

| Position | Berechnungsgrundlage |
| --- | --- |
| 7–10 | Außenwände abzüglich Fenster und Türen in m² |
| 12, 13 | Außentüren und Außenfenster einschließlich Rahmen in m² |
| 14 | Fensterfläche mit angegebenem Außensonnenschutz in m² bei vollständiger Zuordnung |
| 16–19 | Dachflächen der thermischen Hülle einschließlich geneigter Teilflächen in m² |
| 21, 22 | Bodenplatte gegen Erdreich in m² |
| 140, 154 | Nettokollektorfläche in m² und Spitzenleistung der PV-Anlage in kWp |

Vor dem Übernehmen den Preis je Einheit und den Leistungsumfang prüfen. Die Positionen bilden jeweils die gesamte genannte Größe ab. Teilmaßnahmen, Verschnitt, Leibungen, Überstände und zusätzliche Bauteile separat kalkulieren. Handmengen und Modellmengen dürfen dieselbe Zelle nicht gleichzeitig belegen. Ohne Auswahl bleiben alte Projekte unverändert. Eine fehlende oder widersprüchliche Zuordnung verhindert die Verwendung einer Teilmenge. Bei manueller Hülle stehen nur die modellierten Solaranlagen zur Verfügung.

Die Projektmappe dokumentiert jede übernommene Menge in `Kostenmengen.csv` mit Bauteilkennungen und vorzeichenrichtigen Anteilen. `Statik.json` enthält die ungerundeten Einzelwerte unter `review.economics.linked`. Beim Austausch mit ProCasaClima wird der aktuelle Zahlenwert übertragen. Die Verknüpfung bleibt Bestandteil des KIONOV-Projekts.

### Bilanz und Varianten

Unter **KlimaHaus → Statik → Kosten im Detail** stehen die Barwerte für Eigentümer und Nutzer, die Einzelpositionen und der Vergleich zur anderen Variante. **Kosten ansetzen** öffnet die Preisannahmen und die nummerierten Investitions- und Betriebspositionen. Die Positionsnummer entspricht der Zeile im jeweiligen Kostenblatt. Bei **Bearbeiten** an einer Position bleibt die Zeile ausgewählt. Leere Energiepreise und finanzielle Annahmen verwenden die in der eigenen Vorlage wirksamen Werte. Eine explizite Null bleibt als Eingabe erkennbar.

- **Bilanz** trennt Erstinvestition, Ersatz und Restwert von Betrieb, Energiekosten, Stromvergütung und steuerlicher Förderung. Die Vorlage liefert die Barwerte und die Gesamtkosten. KIONOV ergänzt den Betrag je m² Nettogrundfläche sowie die gleichwertige Annuität. Dazu wird der Gesamtbarwert durch die Summe der mit dem Realzins abgezinsten Jahresendzahlungen von jeweils einem Euro geteilt. Bei null Prozent entspricht der Divisor der Zahl der Jahre.
- **Ersatz** zeigt die unabhängige Kontrollrechnung je Kauf. Die Preisentwicklung für Produkte gilt bis zum jeweiligen Kaufjahr. Der Restwert ist der Anteil des letzten Kaufpreises, der auf die verbleibende wirtschaftliche Nutzungsdauer entfällt. Bei einem Ersatz genau am Enddatum heben sich Kauf und Restwert für diese Position auf. Die Abzinsung berücksichtigt das Jahr der Zahlung. Grundlagen für den linearen Restwert sind die [Delegierte Verordnung (EU) 2025/2273](https://eur-lex.europa.eu/eli/reg_del/2025/2273/oj) und die [Leitlinien der Kommission, Abschnitt 6.9](https://eur-lex.europa.eu/eli/C/2025/6439/oj/eng/pdf#page=29). Diese Einzelkontrolle ist keine vollständige Kostenoptimalitätsstudie eines Mitgliedstaats.
- **Strom** trennt den jährlichen und monatlichen Bedarf nach Diensten, den im Gebäude gedeckten Anteil und den Netzbezug. Die Basisbeträge für die Vergütungen stammen aus der Kostenrechnung. Ein technischer PV-Überschuss allein ist kein Vergütungsanspruch. Förderung und Laufzeit müssen zum Projekt passen.
- **Varianten** zeigt die Differenz der zweiten Auswahl zur aktiven Variante. Ein positiver Wert bedeutet Mehrkosten. Bei unterschiedlichen Preis- und Zinsannahmen, abweichender Laufzeit oder unvollständigen Kosten entfällt die Differenz. Die App prüft die eingegebenen Positionen rechnerisch. Vollständigkeit des Leistungsverzeichnisses, Gleichwertigkeit der Leistungen, Förderbescheide, Preise und Abgaben bleiben in der Verantwortung der Planung.
- **Stände** übernimmt die Kennwerte der aktuellen Berechnung in die nächste freie der zehn Vergleichszeilen. Vorhandene Stände werden nicht automatisch verändert. Ein geänderter Stand zählt als neue Eingabe für den Excel-Abgleich. **Prüfung** führt zu offenen Positionen und zeigt die einzelnen Faktoren der Barwertrechnung.

In **Betriebskosten** zählen die Zeilen 11, 15, 20, 23 und 26 in ProCasaClima 1.3.7 nur mit dem Produkt aus Arbeitsstunden und Stundensatz. Die Stunden selbst fehlen in der Stundensumme. Andere Beträge in denselben Zeilen gehen nicht in die Gesamtkosten ein. KIONOV lässt die Eingaben sichtbar, kennzeichnet die ausgelassenen Beträge in **Betriebskosten.csv** und im PDF und hält den Variantenvergleich offen. Unter **Prüfung** die genannte Zeile öffnen und die betroffenen Beträge in eine reguläre Position verschieben. Auch dann die Stunden nur einmal ansetzen.

Im statischen Export vergleicht **Kostenvergleich.csv** alle Varianten mit V01. Je Variante enthalten **Kostenannahmen.csv**, **Investitionen.csv** und **Betriebskosten.csv** die Ansätze. **Gesamtkosten.csv**, **Ersatzkalender.csv**, **Stromkosten.csv**, **Kostenstaende.csv** und **Kostenpruefung.csv** liefern die Beträge, Kontrollen und gespeicherten Werte. Wenn Investitionen oder Betriebskosten fehlen, bleibt die Teilsumme sichtbar. Fehlende Angaben wie eine vergessene Nutzungsdauer sind auch bei einer von der Vorlage ausgewiesenen Summe offen.

**Beispiel/KlimaHaus-Kosten.json** verwendet fiktive Bruttopreise für elf Investitionen und vier Betriebspositionen je Variante. Über 30 Jahre ergeben sich bei 262 m Seehöhe, 1,8 % Inflation und 3,9 % Marktzins rund 99.857,45 € für A und 116.022,53 € für B. Aus den ungerundeten Beträgen ergibt sich eine Differenz von 16.165,07 €. Die älteren Export- und Importversuche mit zusätzlichen 262 m in G18 ergaben 101.768,34 € für A und 117.895,40 € für B. Für diese früheren Beispiele wurden je 478 Ergebniszellen der Kostenblätter mit separat in Excel berechneten Arbeitsmappen verglichen. Weitere Fälle betreffen alle sechs Zeiträume von 5 bis 30 Jahren, Zinsen unter und auf Inflationsniveau, fallende Produktpreise und bewusst fehlende Angaben. Der Test `tests/check_klimahaus_costs.py` liest die Geldbeträge, den Ersatzkalender und bei Angabe von `--excel` die Ergebniszellen mit Dateiprüfsumme erneut ein. Bei den neu angelegten Kostenprojekten entfielen die ausgefüllten Angaben im offiziellen Import. Die [Probe mit den fehlenden Eingaben](#fehlende-eingaben-probeweise-ergänzen) zeigt die Auswirkungen je Quelle.

## Monatsnutzung und Warmwasser

**KlimaHaus → Statik → Klimastandort und Nutzung** blendet für fünf Gebäudenutzungen **Monatsnutzung und Warmwasser** ein. Die Auswahl der Tätigkeit steuert die Berechnung des Warmwasserbedarfs. Die Personenzahl im Gebäude und der Jahresansatz in der Nature-Wasserbilanz reichen dafür allein nicht aus. Für Hotels beschreibt die Agentur die Eingaben in [Tabelle 3 der Anleitung, Seite 9](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/linee-guida-climahotel-4.pdf#page=9). Hier wird ausschließlich der statische Bedarf in ProCasaClima geprüft. Das eigenständige Qualitätssiegel bleibt separat.

| Nutzung in den Objektdaten | Für jeden Monat | Auswahl für Warmwasser |
|---|---|---|
| Schule | Kinder | Schule oder Kindergarten und Kinderkrippe |
| Hotel | Betten für Gäste und Personal, mittlere Belegung in Prozent | 1 bis 4 Sterne mit oder ohne Wäscherei oder sonstige Unterkunft |
| Krankenhaus | Betten | Tagesklinik oder stationärer Aufenthalt |
| Gastronomie | Gäste pro Tag, tägliche Mahlzeiten pro Gast | Restaurant oder Catering und Selbstbedienung |
| Sport | Installierte Duschen | Sporthalle oder Umkleiden |

Die Eingabe in Prozent wird in den Objektdaten als Anteil von 0 bis 1 gespeichert. In der Gastronomie bleibt z. B. 1,5 als Zahl von Mahlzeiten erhalten. Die Schaltfläche **Januar in leere Felder kopieren** lässt eingetragene Werte einschließlich 0 stehen. Ein Monat mit geschlossenem Hotel braucht eine eingetragene Belegung von 0 %. Beim Wechsel der Nutzung werden die bisherigen Werte im Entwurf zurückgehalten. Zurückwechseln stellt sie vor dem Übernehmen wieder her. Nach dem Übernehmen ist die neue Nutzung für die gewählte Variante maßgeblich.

Die Eingaben stehen in den Objektdaten I6, F39 bis F50 und je nach Nutzung G39 bis G50 sowie in `Wasseranlagen-ACS!L8`. Ein nicht bestätigter Standardwert der Vorlage zählt als offene Eingabe. Ein fehlender Monat bleibt auch bei einem rechnerischen Ergebnis von 0 offen. KIONOV vergleicht H158 bis H169 der Monatsberechnung mit I10 der Warmwasseranlage. Sind die Eingaben unvollständig, die Ergebnisse ungültig oder die Summen verschieden, bleibt die Jahresrechnung unvollständig. `Statik.json` enthält unter `usage` die offenen Adressen. `Monatsnutzung.csv` und der Arbeitsbericht `Berechnung.pdf` dokumentieren die Tätigkeit, die Eingaben und den errechneten Bedarf je Monat.

Der synthetische Hotelfall unter `Beispiel/KlimaHaus-Kraft-Waerme.json` verwendet 12 Betten, 3 Sterne ohne Wäscherei und durchgehend 75 % Belegung. Das ergibt 5.729,59 kWh/a. Der kombinierte Saisonfall mit November als Schließmonat ergibt 5.323,55 kWh/a. In `tests/check_klimahaus_profiles.py` lassen sich die Testeinstellungen für Netz, KWK, Bildung und Freizeit mit `--generate` erzeugen. Grundlage ist das abgestimmte synthetische Dach. Der Test ergänzt die Lüftungsgeräte separat über den örtlichen Katalog und im Fall Netz die Fernwärme für Bozen und Reschen. Für Bildung und Freizeit sind keine Nature-Wasserprofile angenommen. Dort bleiben die zugehörigen Kennwerte offen. Die Klimastation der statischen Rechnung muss für den Vergleich mit der Stundenrechnung zum Wetterdatensatz passen.

## Licht, KWK und Kälte

Unter **Anlagen → Licht, KWK und Kälte** zeigen beide Varianten Monatsprofile, Jahreswerte, die BHKW-Lastkurve und den Abgleich der Teilsummen. **Bearbeiten** öffnet die zugehörigen Eingaben unter **Anlagentechnik**. Bei einer Änderung der Kälteerzeugung bleiben die Eingaben anderer Anlagentypen erhalten. Die Anzeigen folgen der ausgewählten Anlage. Die Vorschau im Programm, die CSV-Dateien und der Arbeitsbericht verwenden dieselbe lokale Rechnung.

- **Beleuchtung** vergleicht das gewählte Lichtprofil mit der Gebäudenutzung. Für mehrdeutige Nutzungen bleibt die Zuordnung offen. Die Standardberechnung mit Wohn- oder Nichtwohnprofil führt zu einem flächenbezogenen LENI. Eine ausdrückliche Jahresvorgabe in I12, auch 0 kWh/a, bestimmt dagegen den Bilanzwert J12. `Beleuchtung.csv` enthält alle zwölf Standardwerte sowie die tatsächliche monatliche Aufteilung des Jahresansatzes aus QS. Ein pauschaler Verbrauch ist als Annahme zu dokumentieren.
- **KWK** führt den erzeugten Strom aus wärmegeführter und kältegeführter Kraft-Wärme-Kopplung getrennt auf. Die Eingabe erfolgt in Prozent. KIONOV schreibt z. B. für 32 % im Heizungsblatt 32 und im Kühlungsblatt 0,32. `BHKW.csv` enthält die 49 Abschnitte des Heizungsmodells. G und O sind die Zeitkoordinaten der Lastkurve. Die Leistungswerte stehen in D/H bzw. L/P und die KWK-Wärme in J bzw. Q. Die Stundenkoordinaten sind keine addierbaren Betriebszeiten. Die separat berechnete Lastkurve des Vergleichsklimas kann von der bilanzierten Wärme abweichen. Den Deckungsanteil deshalb aus den Jahreswerten für Heizung und Warmwasser prüfen.
- **Kälte** berücksichtigt die fünf Varianten elektrische Kältemaschine, direkt befeuerte Absorption, Absorption mit KWK-Wärme, solare Absorption und sonstige oder kombinierte Anlagen. `Kaeltemonate.csv` enthält die Rohwerte beider Klimata und kennzeichnet Mai bis September für die Jahressumme. Ungedeckter Bedarf bleibt sichtbar, auch bei einer rechnerisch geschlossenen Bilanz. `Erzeugung.csv` und `Erzeugungspruefung.csv` zeigen Jahreswerte sowie Prüfungen. Die Prüfung umfasst den Abgleich der Monatssummen mit der Anlagenrechnung. Sie ersetzt keine Auslegung.
- `Solarwaerme.csv` trennt Warmwasser, Heizwärme, Solarwärme für den Absorber und erzeugte Kälte. Die Angabe I22 der Solarthermie umfasst Heizung und Warmwasser. Für die gesamte Nutzung kommt die an den Absorber gelieferte Wärme der Kühlperiode hinzu. Erzeugte Kälte ist separat ausgewiesen. Im Arbeitsbericht und in den Ansichten ist der thermische Bedarf auf die aktive Kühlperiode bezogen. `Solarmonate.csv` behält die Rohspalte O des Solarblatts auch außerhalb dieser Periode bei.

`Beispiel/KlimaHaus-Kraft-Waerme.json` setzt für das synthetische Büro acht Personen und ein Erdgas-BHKW mit 1 kW elektrischer Leistung an. Das Hotel mit zwölf Personen nutzt die Absorptionskälte zu einem vorgegebenen Anteil von 60 % und setzt 3.987 kWh/a Beleuchtung an. Für die Wasserbilanz gelten als Testwerte 783 mm Niederschlag und 5 m³ Speicher. Die Gebäudegeometrie des Prüffalls ist unverändert. Die Nutzungsprofile betreffen die statische Rechnung. Die lokale Stundenrechnung hat eigene Annahmen. Für die Umweltkennwerte sind gesonderte Produktnachweise erforderlich.

### Monatliche Kühlleistung nachprüfen

In der Jahresbilanz die Zeile **Ungedeckter Kühlbedarf** öffnen. Unter **Licht, KWK und Kälte → Monate** zeigt die App den ersten betroffenen Monat. Für einen zweiten Monat den Balken wählen. **Standort** und **Vergleichsklima** bezeichnen zwei eigene Rechnungen. Die Fehlmengen dürfen nicht addiert werden.

Für Mai bis September liest KIONOV die Rechenstunden aus Spalte N des Blatts `monatliche Berechnung`. Die Monatszeilen laufen am Standort von 162 bis 166 und im Vergleichsklima von 180 bis 184. Die folgenden Spalten bezeichnen die Zwischenergebnisse im Monatsblatt. Die Leistung steht im Blatt `Kühlanlagen - Raffrescamento`.

| Kälteerzeugung | Leistung | Faktor | Obergrenze | Erzeugung |
| --- | --- | --- | --- | --- |
| Elektrisch | J42 | OX | OY | OZ |
| Direkt befeuerte Absorption | J51 | PB | PC | PD |
| Absorption mit KWK | J61 | PF | PG | PH |
| Solare Absorption | J80 | PQ | PR | PW |
| Andere Anlagen und Kombinationen | J95 | QD | QE | QF |

Die Leistung multipliziert mit Faktor und Stunden ergibt die rechnerische Obergrenze der Hauptanlage in kWh. KIONOV vergleicht das Produkt mit der entsprechenden Zelle und kontrolliert die Monatsbilanz aus Bedarf, Hauptanlage, gegebenenfalls Zusatzanlage und Fehlmenge. Bei den ersten beiden Systemen begrenzt der Bedarf die Erzeugung zusätzlich. Bei kombinierten Systemen können Deckungsanteil und Wärmeangebot die verfügbare Kälte begrenzen. Die Spalte N enthält die Stunden aus dem Rechenmodell. Ein Rückschluss auf die gemessene Betriebszeit ist damit nicht möglich.

Im synthetischen Entwurf B mit der Station Bozen sind im Mai 48 Stunden und der Faktor 2,6 angesetzt. Die drei Rechnungen verwenden identische 805 weitere Eingaben. Die erste stammt aus dem registrierten ProCasaClima-Projekt. Die beiden Kontrollfälle wurden in getrennten Kopien der Vorlage 1.3.7 in Excel neu berechnet. Der Vergleich prüft jeweils 2.059 verfügbare Ergebniswerte und 811.598 Formelzellen.

| J42 elektrisch | Bedarf OV162 | Grenze OY162 | Erzeugt OZ162 | Offen QH162 | Aufwand PA162 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,60 kW | 242,259 kWh | 199,680 kWh | 199,680 kWh | 42,579 kWh | 76,800 kWh |
| 1,94 kW | 242,259 kWh | 242,112 kWh | 242,112 kWh | 0,147 kWh | 93,120 kWh |
| 1,95 kW | 242,259 kWh | 243,360 kWh | 242,259 kWh | 0,000 kWh | 93,177 kWh |

**Rechenprobe J42** erscheint nur bei einer Fehlmenge der elektrischen Kältemaschine und prüfbaren Werten für den gewählten Monat. Der Bedarf geteilt durch Faktor und Stunden ergibt 1,94118 kW. Auf volle Hundertstel aufgerundet sind das 1,95 kW. Der Wert gilt für die angegebenen Monatsbedingungen. Für die Auswahl eines Geräts ist eine eigene Kühllastberechnung erforderlich. **Elektrische Leistung J42 prüfen** öffnet die Eingaben, ohne eine Änderung zu übernehmen. Eine geänderte Kopie benötigt eine eigene Excel-Referenz und gegebenenfalls einen neuen offiziellen Export.

`Kaelteleistung.csv` und die PDF-Seite **Kühlleistung im Monatsmodell** enthalten die fünf Monate beider Klimata. Die CSV führt die Spalten und Zeilennummern sowie die Rechenprobe auf. `ok` bestätigt die Rechenprüfung und kann auch bei einer Fehlmenge erscheinen. `unavailable` bedeutet, dass die Grenze nicht belastbar berechnet werden konnte. Für ältere Berichte die Statik neu rechnen. `Kaeltemonate.csv` enthält weiterhin die zwölf Monate und die Jahressummen. Die zusätzlichen Zwischenwerte lassen sich mit `python tests/check_klimahaus_production.py <Ordner> --general --pdf --excel <Excel-Ordner>` in beiden Excel-Kopien prüfen. Der Excel-Ordner benötigt je eine `V01/KIONOV-Entwurf.xlsm` und `V02/KIONOV-Entwurf.xlsm`.

## Verteilung und elektrische Hilfsenergie

Unter **Anlagen → Hilfsenergie** die pauschale oder detaillierte Berechnung wählen. Bei Einzelgeräten die Leistung in Watt, Drehzahl und Betriebsweise je Zeile festlegen. Bei der Warmwasserzirkulation zählt die tägliche Laufzeit. Für die Speicher unter **Anlagentechnik** den Standort, das Volumen, die Dämmdicke in cm und die Betriebsdaten angeben.

Unter **Anlagenprüfung → Verteilung** die Regelung und die Leitungen je Dienst erfassen. Bei der Sanierung zwischen Bestand und Austausch, zwischen Einzelwohnung und Gesamtgebäude unterscheiden. Die Prüfung nach [Anlage 8, Abschnitte 6.2 bis 6.5](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=27) und [7.3 bis 7.6](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=38) trennt Empfehlungen und Mindestanforderungen. Zuordnung, Nachweise zur Ausführung und technische Ausnahmen fachlich bestätigen.

- Der Dämmwiderstand des Speichers folgt aus der Dicke in m geteilt durch die Wärmeleitfähigkeit. Wahlweise den deklarierten Widerstand erfassen. Abweichende Dicken oder widersprüchliche Angaben bleiben offen. Für die Aufstellung im Heizraum wird die Anforderung außerhalb des beheizten Bereichs angesetzt.
- Bei den Hilfsgeräten gehört der Beleg zur Zeile der Leistung, etwa E18. Die Pumpenklasse A ist in der Sanierung eine Alternative zum Effizienzindex. Die Unterbrechung der Zirkulation ist getrennt von der Drehzahl zu prüfen. Bei pauschaler Bilanz bleiben einzelne Geräte als Nachweis erfassbar.
- `Hilfsenergie.csv` enthält die Alternativwerte der beiden Standortspalten I und J in kWh/a. Die Werte derselben Zeile nicht addieren. Bei Einzelangaben enthalten `Hilfsgeraete.csv` die Geräte und `Verteilung.csv` die Prüfpunkte. Excel vergleicht die Energieergebnisse. Die zusätzlichen Geräteprüfungen folgen den Tabellen der Agentur.

[Der Hilfsenergie-Test](Beispiel/KlimaHaus-Hilfsenergie.json) bildet fiktive Grenzfälle ab. Mit `python tests/check_klimahaus_supply.py <Berechnung> --pdf` lassen sich Geräte, Warmwasserhilfsstrom, beide Standortspalten, Verteilung und die zugehörigen Excel-Vergleiche prüfen.

## Mobilität

Unter **Anforderungen → Mobilität** zuerst Lage und Anzahl der Autostellplätze eintragen. Das Blatt **Mobilität** verwendet die Anzahl in `C5`. Ein abweichender Wert in den freien Eingaben blockiert die Übernahme. Auf dem Blatt stehen die Vorgaben zum gewählten Fall. Die lokale Vorprüfung ermittelt die Stückzahlen separat und trifft keine Erklärungen im Namen der Fachperson.

Für einen Umbau angeben, ob der Parkplatz oder die für die Lage maßgebende Elektroinstallation betroffen ist. Vorverkabelte Plätze und übrige Plätze mit Schutzrohren getrennt zählen. Befinden sich auch bei den vorverkabelten Plätzen Schutzrohre, deren Teilmenge extra angeben. Der Prüftag unter **Gebäude** gilt auch für die Gebäudeautomation. Ohne eigenen Prüftag wird das Antragsdatum verwendet.

Die Prüfung nach [DLH 6/2025, Art. 5](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=13) unterscheidet die Vorgaben für das Bauvorhaben von den Fristen 2027 und 2033. Mindestzahlen werden auf ganze Plätze aufgerundet. Beim Wohnbau zählen Wohneinheiten und Klimazone. Bei anderer Nutzung werden mittlere Belegung und gesamte Nutzerkapazität getrennt geprüft. Bei fehlender oder unüblicher Erreichbarkeit mit dem Fahrrad ist eine Begründung erforderlich. Zu den Kosten nach Absatz 8 a unterscheiden sich die Sprachfassungen bei der Bezugsgröße. Der Prozentwert dient zur Prüfung durch eine Fachperson. Keine Ausnahme hebt die Rechenschritte automatisch auf.

`Mobilitaet.csv` enthält die Mengen und `Stellplatzpruefung.csv` die Kriterien. Der fiktive Versuch `Beispiel/KlimaHaus-Mobilitaet.json` zeigt absichtlich Abweichungen. Bei A sind fünf von sechs Fahrradplätzen vorhanden. Bei B genügen die drei Ladepunkte für die Bestandsvorgabe ab 2027. Für eine größere Renovierung des Büros mit 21 Autostellplätzen sind im gewählten Fall elf angesetzt. Die neun Vergleichsfelder je Blatt enthalten Bezeichnungen und Anforderungstexte.

## Gebäudeautomation

Unter **Anlagen → Gebäudeautomation** zwischen vereinfachtem und detailliertem Verfahren wählen. Die Übersicht und der Rechenbericht zeigen die wirksame Klasse und die Detailklasse getrennt für Heizung, Warmwasser, Kühlung, Lüftung und Beleuchtung. Bei Warmwasser hängt die Auswahl unter anderem vom Speicher ab. Die App verwendet die Listen der gewählten 1.3.7-Vorlage. Ist eine Liste leer, zuerst die Anlagendaten und das Verfahren prüfen. Die Klassen der Vorlage sind keine Bestätigung der installierten Funktionen.

Unter **Anlagen → Anlagenprüfung → BACS** die eingebauten Funktionen und den Prüftag erfassen. Bei leerem Prüftag gilt das Antragsdatum als Planstand. Die zeitliche Anwendbarkeit am konkreten Vorhaben und das Übergangsrecht bleiben zu klären. Die Prüfung verwendet [DLH 6/2025, Art. 2 sowie Art. 4 Abs. 3, 9 und 10](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=12). Sie trennt Raumregelung, Verbrauchsüberwachung von Mehrfamiliengebäuden, Gebäudeautomation und Beleuchtung bei Nichtwohngebäuden sowie Messung und Regelung der Raumluft. Bei Mischnutzung die überwiegende Nutzung festlegen. Bei Erweiterungen zusätzlich den Zuwachs an Nutzfläche angeben. Die nationale Sanierungsstufe und die lokale Einstufung einer größeren Renovierung sind getrennte Größen.

Für Nichtwohngebäude die maßgebende Nennleistung der betroffenen Systeme fachlich bestimmen. Bei mehr als 290 kW gilt die Ausstattungsfrist 31.12.2027, sonst bei mehr als 70 kW der 31.12.2029. Die Überwachung der Raumklimaqualität hat einen eigenen Stichtag. Fällt dieser vor die Pflicht zur Ausstattung, weist die App bei fehlender Anlage auf Prüfbedarf hin. Die Ausnahme bei negativer Kosten-Nutzen-Analyse erfordert einen technisch-wirtschaftlichen Bericht. Sie hebt die Einzelbefunde in der App nicht auf. Für die Zweckbestimmung nach Art. 23 des LG 9/2018 gilt die [gesetzliche Zuordnung](https://api-idap.landtag-bz.org/doc/IDAP_780826.pdf#page=79). Eine Lage im Landwirtschaftsgebiet allein reicht für die Einstufung als landwirtschaftliche Tätigkeit nicht aus.

`Gebaeudeautomation.csv` enthält 30 Funktionen und die fünf Dienstklassen. `Automationspruefung.csv` enthält die Feststellungen für den gewählten Stichtag. Im Beispiel [Gebäudeautomation](Beispiel/KlimaHaus-Automation.json) verwendet Variante A das vereinfachte Verfahren in einem angenommenen Mehrfamilienhaus. Die Reaktion auf externe Signale fehlt. Variante B dient als Grenztest für eine fiktive Büronutzung mit absichtlich überhöhter Nennleistung. Trotz Klasse B für alle fünf Dienste fehlen in diesem Test die Interoperabilität und die Messung und Regelung der Raumluftqualität.

```powershell
& $bp $projekt --kh-settings Beispiel/KlimaHaus-Automation.json --kh-static ./Automation --de
python tests/check_klimahaus_bacs.py ./Automation
```

## Mechanische Lüftung

Unter **Anlagen → Anlagentechnik → Lüftung** Anzahl und Nutzung je Zeile festlegen. Geräte V4 bis V6 enthalten eine Luft-Luft-Wärmepumpe. **Anlagenprüfung → Lüftung** ergänzt Bauart, Bemessung, Belege und die Prüfung nach [Anlage 8, 6.6](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=29) und [7.7](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=41). Die Lüftungsprüfung für Nature ist zusätzlich zu beachten.

Unter **Messpunkt** eine der folgenden Quellen auswählen. Unter Linux den Dateipfad angeben. Auf der Kommandozeile wählt `--kh-vmc A 1 <Liste.xlsm> 1 5 1` für Variante A, Gerät V1 die erste Tabelle, Zeile 5 und Messpunkt 1. Mit `--save` in eine neue Studie übernehmen oder mit `--kh-static` beziehungsweise `--kh-dossier` auswerten. Vor der Übernahme die Produktbezeichnung und den Messpunkt prüfen. Zeilennummern können sich mit neueren Listen ändern.

- Die aktuelle [Geräteliste der Agentur](https://www.klimahaus.it/de/liste-wohnraumlueftungsgeraete--10-1179.html) als lokale XLSM-Datei einlesen. Die App importiert die vier Produkttabellen ohne Makros. Sie speichert die eingelesene Datei einmal je Prüfsumme im lokalen Bereich `KlimaHaus/Lueftungslisten`. Nur der gewählte Prüfpunkt geht in die Studie ein. Die Liste gehört weder zum Programmpaket noch zum Dossier. Für die spätere Gegenprüfung am zweiten Rechner dieselbe Liste dort ebenfalls einlesen. Fehlt sie, bleibt der gespeicherte Punkt berechenbar und seine Herkunft offen. Ein neuer Listenstand ohne bekannte Prüfsumme muss fachlich geprüft werden.
- Unter den Messpunkten mit Hersteller und Modell den passenden Betriebspunkt wählen. Die App überträgt die ausgewiesenen Messwerte ohne Interpolation. Abweichende Prüf- und Auslegungsströme bleiben sichtbar. Fehlende Angaben wie `npd` ersetzen keinen Prüfbericht. Das Temperaturverhältnis gilt für den Sommer nur bei ausdrücklicher Auswahl. Die Betriebsart und den Bypass getrennt prüfen.
- Bei akkreditierter Prüfung die technischen Werte in der Anlagentechnik eingeben und den Prüfbericht zuordnen. Für Prototypen, Sonderanfertigungen und große Geräte die gesonderte Regel nach [Anhang B.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=55) prüfen.
- Bei fehlendem Prüfbericht **Ersatzwerte gemäß B.2** wählen. Die Rückgewinnung folgt aus der Geräteart und der Angabe zur Feuchteübertragung. Bei integrierter Wärmepumpe die thermischen Rohwerte vor Abzug angeben. Der Lauf mindert die Heizleistungen einmal um 10 %. Die elektrische Aufnahme bleibt unverändert.

Unter **Luftmenge** die Summe der Zuluftströme im Normalbetrieb eintragen. Im Umschaltbetrieb Typ B teilt die App diese Summe durch zwei. Bei manueller Eingabe im Anlagenblatt gilt dort bereits der gesamte wirksame Bemessungsvolumenstrom. Die Geräteanzahl wird für die Referenzkapazität berücksichtigt. Die Auswahl der beheizten Räume mit zugehöriger Zu- oder Abluft bestimmt das belüftete Volumen. Räume bei mehreren Geräten in einer Wohneinheit nur einmal zuordnen. Eine automatische Verkürzung der Wohnbetriebszeit auf zwölf Stunden erfordert die Bestätigung der intermittierenden Regelung mit Sensoren in jedem Raum.

`Lueftungsgeraete.csv` enthält neben dem Betriebspunkt den Datenursprung. `Lueftungspruefung.csv` trennt Empfehlungen und Mindestanforderungen. Als Muster dienen der [Vergleich von zentraler und dezentraler Lüftung](Beispiel/KlimaHaus-Lueftung.json) und das [Kompaktgerät](Beispiel/KlimaHaus-Kompaktgeraet.json). Beide enthalten fiktive Annahmen. Für die Gegenprobe `python tests/check_klimahaus_mechanical.py <Berechnung> --pdf` verwenden, beim Kompaktgerät zusätzlich `--pump`. Die gesonderten Tests der Geräteliste verwenden `KIONOV_KH_VMC` mit der am 5. November 2026 veröffentlichten Liste.

## Raumluft je Einheit

Unter **Anforderungen → Raumluft** jede Wohnung oder Gästeeinheit anlegen. Die zugehörigen beheizten Räume auswählen. Ein Raum kann nur einer Einheit angehören. Die Vorprüfung weist gemeinsam genutzte oder noch nicht zugeordnete Räume aus. Bei Nichtwohnnutzung bleibt die Lüftung mit Wärmerückgewinnung maßgeblich.

- **Lüftungsanlage** übernimmt die Gerätezeilen aus **Anlagen**. Je Einheit den zugeführten Außenluftstrom eintragen. Die Summe wird mit dem gesamten Auslegungsluftstrom der Zeile verglichen. Unter **Messwerte → Nature** die Referenz- und Maximalleistung je Einzelgerät in m³/h eintragen. Bei alternierendem Betrieb **Push-Pull** wählen. Dann zählt laut [Berechnungsvorlage der Agentur](https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html) die halbe Referenzkapazität. Die bereits aufgeteilten Außenluftmengen werden dabei nicht erneut halbiert. `Luftwechsel.csv` listet pro Einheit Nettovolumen, Sollwert, Geräteanteile und Luftwechsel auf.
- **Produktnachweis** verwendet die gemeinsame Liste unter **Produkte**. Verleimtes Holz, Innen- und Schalldämmungen sowie flüssige Innenbeschichtungen getrennt erfassen. Messverfahren, Einheit und Ausstellungsdatum prüfen. Bei einem Produktsiegel die Eignung für das konkrete Produkt belegen. Beigefügte Messwerte bleiben sichtbar. Die Frist von drei Jahren bezieht sich auf den angegebenen Prüfstichtag. Für die rechtzeitige Vorlage werden das Sendedatum und der Arbeitsbeginn verglichen.
- **Raumluftmessung** verwendet je Einheit die von der Agentur festgelegte Stoffauswahl. Je Messraum aktives oder passives Verfahren und Messwerte festhalten. `<0,5` bezeichnet einen Wert unter der Bestimmungsgrenze. Ein zu hoher Grenzwert des Messverfahrens lässt die Beurteilung offen. Messungen im Raum und Produktemissionen haben eigene Grenzwerte.

Unterlagen und Fotos im jeweiligen **Prüfergebnis** zuordnen. Ein Produktbericht, die Erklärung des Herstellers und der unterzeichnete Bericht zur Raumluft sind unterschiedliche Belege. [Der gesonderte Luft-Test](Beispiel/KlimaHaus-Luft.json) enthält ausschließlich synthetische Grenzfälle. In der [Nature-Testvariante B](Beispiel/KlimaHaus-Prueffaelle.json) versorgt eine Zeile alle neun Räume. 140 m³/h entsprechen bei den angegebenen 400 m³ einem Luftwechsel von 0,35/h. Die Räume haben zusammen 439,6031 m³. Daraus folgen rund 0,3185/h und ein Bedarf von 175,84 m³/h bei 0,4/h. Den Umfang der tatsächlich belüfteten Räume fachlich klären.

### Lüftung in der Zeichenhilfe 2026

**Pläne → DXF-Hilfe** verbindet das Aufmaß mit **Anforderungen → Raumluft**. Die optionale Tabelle dient der Luftwechselprüfung für Wohnungen und Gästeräume nach [Nature 2026, Abschnitt 4.1](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva_tecnica_casaclima_nature_2026_it.pdf#page=11). Arbeitsbereiche und andere Nichtwohnnutzungen getrennt prüfen. Dort gilt grundsätzlich mindestens 1,5 1/h mit Wärmerückgewinnung. Strengere örtliche Anforderungen gehen vor.

1. Einen Messpunkt der [Geräteliste der Agentur](https://www.klimahaus.it/de/liste-wohnraumlueftungsgeraete--10-1179.html) übernehmen. Gerätestückzahl und Auslegungsstrom eintragen. Im Bereich **Raumluft** den Einheiten die beheizten Räume und Gerätezeilen mit Luftmengen zuordnen.
2. Unter **Pläne → DXF-Hilfe** die zur Sprache passende ZIP-Datei der [deutschen](https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html) oder [italienischen](https://www.agenziacasaclima.it/it/disegno-casaclima-con-i-nuovi-tool-di-calcolo-dwg-xls--10-1225.html) Zeichenhilfe auswählen. Die App prüft die SHA-256 und legt das Archiv als lokale Prüfreferenz ab. Alternativ kann `KIONOV_KH_AID_DE` bzw. `KIONOV_KH_AID_IT` den ZIP-Pfad vorgeben. Die Variable hat Vorrang. Die App liest die Tabellen ohne Excel und führt keine Makros aus.
3. **DXF und Tabellen für alle Varianten** erzeugt `Lueftung.csv`. Die mittlere Raumhöhe folgt aus dem Nettovolumen geteilt durch die Nettofläche. Den Bedarf von 0,4 m³/h je m³ mit dem geplanten Außenluftstrom und der verfügbaren Referenzluftmenge prüfen. Auch die 70-Prozent-Grenze des maximalen Volumenstroms, die Wärmerückgewinnung bzw. CO₂-Regelung und die Zuordnung aller Räume sind gesondert zu beurteilen.
4. Nur bei eindeutiger Zuordnung entstehen `Lueftung-A2.tsv`, `Lueftung-E2.tsv` und `Lueftung-G2.tsv`. Beispielwerte in A–C, E und G der Arbeitskopie von Zeile 2 bis 89 leeren. Die Dateien in der genannten Reihenfolge als Werte ab A2, E2 und G2 einfügen. Die in F enthaltene Suchformel trotz ungesperrter Felder erhalten. Pivot-Tabelle M–O aktualisieren und die Summen pro Einheit mit der CSV vergleichen. Ein übertragbarer Datensatz kann energetische Anforderungen verfehlen.

Die Eingabebereiche enthalten 88 Zeilen. Bei mehreren Geräten einer Wohnung erscheint die Wohnung in A mehrfach, Fläche und Höhe stehen nur in ihrer ersten Zeile. Die Anzahl immer vollständig erfassen. Bei geprüftem Umschaltbetrieb ist die Halbierung in der übereinstimmenden Referenz der Zeichenhilfe bereits enthalten. Eine gemeinsame Gerätezeile für mehrere Einheiten lässt sich dort nicht eindeutig aufteilen. In diesem Fall bleibt der Mengenabgleich im Jahresbericht erhalten und die automatische Übergabe entfällt.

**Stand vom 17. Dezember 2026**

Beide Hilfsmappen führen 243 Gerätezeilen. 135 sind dort als aktuell markiert, 49 als verfallen und 59 zur Löschung. Die Markierung allein belegt keine Übereinstimmung mit der Geräteliste vom 5. November. Im deutschen Archiv unterscheiden sich die Referenzströme in den Zeilen 101 und 169 zwischen Gerätetabelle und Auswahlliste. Im italienischen Archiv unterscheiden sich die Namen in den Zeilen 58, 59, 78, 95 und 232. Für diese Fälle, nicht mehr aktuelle Einträge, unterbrochene Belegketten oder uneindeutige Modelle bleibt die Übertragung gesperrt. Mehrzeilige Modellnamen in der Auswahlliste müssen in der Arbeitskopie direkt gewählt werden.

Die getrennten Tests `planning_aid_ventilation` prüfen die drei Ausgabebereiche, die Formeln D, F und I–K und die unveränderten Quellen. Sie benötigen zusätzlich zur Zeichenhilfe und dem Beispieldatensatz in `KIONOV_KH_AID_LIGHT` die lokale Geräteliste in `KIONOV_KH_VMC`.

Der Test legt `Nature-VMC.kionovbp` im neuen Testordner ab. Das synthetische Haus enthält je Variante neun beheizte Räume in einer Wohnung und zwei zentrale Geräte aus den Zeilen 5 und 6 mit je einem Stück. Die gewählten Auslegungen von 110 und 95 m³/h verfehlen zusammen die geforderten 246,31 m³/h in A und 270,96 m³/h in B. Die Summe der Referenzströme von 320 m³/h allein würde den Mangel verdecken. Diese Kontrollstudie enthält keine vorigen Ergebnisse oder Excel-Referenzen.

Für den getrennten Linux-Test `KIONOV_KH_AID_TRIAL` auf diese Datei setzen. Mit `Linux/Offline-Test.py … --planning --planning-nature` prüft der Arch-Gast zuerst die Sperre ohne hinterlegte Geräteliste. Dann wird dieselbe Auswahl mit `--kh-vmc` registriert. `--kh-planning-aid` erstellt die Daten auf Deutsch und Italienisch. Die unabhängige Prüfung vergleicht Raumzuordnung, Glasflächen, Gerätestückzahlen, Bedarf und Referenzströme mit beiden Hilfsmappen. Für die Quellen gelten die aktuellen Prüfsummen aus `KlimaHaus-Quellen.json`.

## Grundstücksplan für Nature

**KlimaHaus → Statik → Grundstück und Wasser → Grundstücksplan** verknüpft die Flächen mit der Wasserbilanz. [KlimaHaus Nature 2026, Abschnitt 3.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=9) verlangt einen Plan der betroffenen Grundstücksflächen mit Befestigungsarten und Flächenangaben. Die dort verlangten Datenblätter für die Sanitärausstattung bleiben gesonderte Belege.

1. Im **Plan** die Grundstücksgrenze im örtlichen Koordinatensystem des Gebäudes zeichnen. Punkte der Reihe nach setzen. Die letzte Kante schließt automatisch. Mit **Punkte** die gemessenen X- und Y-Werte in Metern eintragen. Im Plan lassen sich die Eckpunkte ziehen, die Ansicht verschieben und die Umrisse einpassen.
2. Die Gebäudeprojektion entsteht aus der Vereinigung aller oberirdischen Außenkonturen. Überdeckungen zählen einmal. Offene Höfe bleiben frei. Dachüberstände als zusätzliche, angrenzende Dachflächen ergänzen. Für mehrere Dacharten die automatische Projektion abschalten und die gesamte Überdachung mit dem Aufmaß nachzeichnen. Auch dann prüft die App, ob alle oberirdischen Gebäudeflächen überdeckt sind.
3. Über **+ Teilfläche** Wege, Höfe, Grünflächen und weitere Beläge ergänzen. Ein Ausschluss benötigt eine Bezeichnung mit Begründung. Dieselbe Zeile der Wasserbilanz kann mehrere Teilflächen mit gleichem Belag und Ablauf zusammenfassen. Überlappungen, Lücken ohne zugewiesene Restfläche und Konturen außerhalb der Grenze verhindern die Übernahme.
4. Unter **Beläge** die Befestigung und die Regenwasserableitung je Zeile festlegen. Bei Gründächern zusätzlich die Substratdicke unter **Grundstücksflächen** angeben. **Bilanz** zeigt die Flächensumme und die einzelnen Planpositionen. Die gewichtete Fläche ist die Summe der horizontalen Flächen multipliziert mit den jeweiligen Abflussbeiwerten.
5. Mit **Übernehmen** neu berechnen und anschließend das Projekt speichern. Vorhandene manuelle Werte in den Flächenzeilen 14 bis 32 werden erst nach ausdrücklicher Auswahl ersetzt. Der umgekehrte Weg unter **Bilanz** übernimmt die letzten berechneten Flächen als Eingaben und entfernt die Zeichnung aus der Variante. Ein geänderter Stand erfordert eine neue Prüfung der Wasserangaben und des Excel-Vergleichs.

Entwürfe in den geführten Formularen bleiben beim Variantenwechsel während der Bearbeitung erhalten. Vor einem Export jeden offenen Entwurf in seiner Variante übernehmen oder verwerfen. Ein Entwurf, dessen Berechnungsgrundlage sich inzwischen geändert hat, kann den neuen Stand nicht überschreiben. Nur übernommene Änderungen gehören zur gespeicherten Projektdatei.

**KlimaHaus → Pläne → Prüfpläne** enthält das Blatt `KH-30-0` für das Beispiel. Die Projektmappe enthält unter `Plaene/V01/Grundstueck` und `Plaene/V02/Grundstueck` das PDF mit Maßstab, DXF, Flächenliste, editierbare Linien in KIONOV.plan und die Zuordnung der Linien zu den Teilflächen. Die Kennungen und die in Plan aus Linien aufgebauten Beschriftungen beziehen sich auf die jeweilige Revision. Änderungen in einer Zeichenkopie aktualisieren die Wasserbilanz nicht automatisch. In `Berechnung/V01/Grundstueck.csv` und dem entsprechenden Ordner der zweiten Variante stehen für jede Rechenzeile die zugehörigen Kennungen, Planfläche, Programmwert und Differenz. Vor der Einreichung die Zeichnung am Lageplan prüfen und unter **Anforderungen** zuordnen.

`Beispiel/KlimaHaus-Grundstueck.json` verwendet dieselben Wasserangaben wie das nachfolgende Beispiel und das Modell Dach-2 mit 35°. Die Grundstücksgrenze, 30 m² bewässerte Grünfläche und 32 m² Steinplatten sind fiktive Planangaben. Aus dem Modell folgen 95,3296 m² überdeckte Fläche. Von 420 m² verbleiben 262,6704 m² unbewässerte Grünfläche. Die Teilflächen lassen sich über die Kennungen W01 bis W04 kontrollieren.

### Änderungen am Grundstück aus KIONOV.plan übernehmen

1. Im Bereich **Pläne** das Blatt zum Grundstück wählen. Über **In KIONOV.plan öffnen** oder **Arbeitskopie erstellen** eine separate Kopie für die gewünschte Variante anlegen. Die Linien in der Projektmappe sind als Dokumentation bearbeitbar. Nur die Arbeitskopie enthält die Kennung für die Rückgabe.
2. In Plan die Grundstücksgrenze oder bestehende Teilflächen bearbeiten. Alle Linien einer Ecke gemeinsam verschieben. Auch gemeinsame Kanten benachbarter Flächen müssen geschlossen bleiben. Zusätzliche Flächen, neue Eckpunkte, Befestigungen und Abläufe im Grundstückseditor in buildingphysics erfassen. Änderungen an der Gebäudeprojektion setzen eine Änderung am Gebäudemodell voraus.
3. **Änderungen aus Plan prüfen** öffnet die Vorschau. Unter Windows die gespeicherte `.kplan` oder die vollständig exportierte Projekt-JSON auswählen. Unter Linux den Dateipfad zur `.kplan` oder zur JSON eintragen. Die Tabelle zeigt Koordinaten, Flächen und die betroffenen Zeilen der Wasserbilanz. Eine andere Variante, ein veralteter Planstand, gelöschte oder ersetzte Kanten, offene Umrisse und Überlappungen verhindern die Übernahme.
4. Bei **In Variante A übernehmen** gehört die Änderung ausschließlich zu A. Grundstücksplan und Wasserangaben anschließend fachlich kontrollieren. Die App löst den bisherigen Excel-Vergleich dieser Variante. Die Quelldateien bleiben erhalten. Die unter **Statik** angezeigte Rechnung arbeitet mit den neuen Flächen. Abspeichern und vor der Übergabe mit einer aktualisierten offiziellen Rechnung abgleichen.

```powershell
& $bp $projekt --kh-work-plan A KH-30-0 ./Bearbeitung-Lotto
& $bp $projekt --kh-plan-preview A ./Bearbeitung-Lotto/Neu.json ./Aenderungen-Lotto.json
& $bp $projekt --kh-plan-return A ./Bearbeitung-Lotto/Neu.json --save ./Entwurf-Lotto.kionovbp
```

Im Prüffall `tests/check_klimahaus_parcel_edit.py` wird die Grenze um 0,50 m und die Kante des Wegs um 1,00 m verschoben. Die beiden Varianten verwenden entgegengesetzte Richtungen. In A ergeben sich 430,5 m² Grundstück, 30 m² Weg und 145,08016 m² gewichtete Fläche. In B sind es 409,5 m² Grundstück, 34 m² Weg und 145,78016 m² gewichtete Fläche. Die Dachprojektion bleibt in beiden Varianten unverändert.

## Nature und Wasser

Unter **KlimaHaus → Statik → Grundstück und Wasser** ergänzen vier weitere Ansichten den Grundstücksplan.

- Unter **Nutzung und Regenwasser** die Nutzung, die mittlere Auslastung und die Niederschlagsdaten am Standort prüfen. Die Personenzahl übernimmt die Berechnung. Für Wohngebäude schreibt die [technische Richtlinie KlimaHaus Nature 2026, Kapitel 3](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=9) 350 Nutzungstage vor. **350 Tage einsetzen** legt eine Änderung im Formular an. Erst **Übernehmen** ändert das Projekt. Frühere Rechenbeispiele mit 365 Tagen behalten ihren Wert und zeigen eine offene Prüfung.
- Unter **Grundstücksflächen** die horizontalen Projektionen aller beregneten Flächen der betroffenen Parzelle mit Befestigung und Ablauf angeben. Große angrenzende Grünflächen und Wälder ausgrenzen. Die beiden Grünflächen ohne und mit Bewässerung stehen im ersten Formular. Die übrigen Flächen stehen in den Zeilen 16 bis 32. Die Tiefe des Gründachsubstrats in cm richtet sich nach Tabelle 2. Die Auswahl der Vorlage und die Richtlinie beschriften einzelne Grenzen unterschiedlich. Eine Tiefe zwischen zwei veröffentlichten Bereichen wird zur Prüfung vorgelegt.
- Unter **Sanitärausstattung** jede Produktgruppe mit Anzahl, Verbrauchsklasse und Nutzung von Grau- oder Abwasser eintragen. Dazu Hersteller, Modell und Durchfluss in l/min angeben. Beim WC sind Liter pro Vollspülung und die Spültechnik maßgebend. Das Datenblatt bleibt für die fachliche Prüfung erforderlich. Die Annahmen im Beispiel sind keine Produktnachweise.
- **Wasserbilanz Nature** stellt die Anzeige von ProCasaClima dem direkt aus den Jahressummen bestimmten Wert gegenüber. Bei widersprüchlicher Einordnung am Grenzwert von 30 % muss der Fall mit der Agentur geklärt werden. Die Vollständigkeit der Daten neu bestätigen, wenn die Eingaben in diesem Formular geändert wurden. Eine Bestätigung überstimmt weder die Kontrolle der Nutzungstage noch die Prüfung der Dokumente.

Die Berechnung verwendet die unveränderte lokale Vorlage. Zusätzliche Kontrollen betreffen die Flächensummen, die Abflussbeiwerte, die Aufteilung nach Ablauf, die Mengen der Sanitärobjekte und die Jahreswerte. Der Gesamtindex umfasst unter anderem Trinkwasserbedarf und Entsorgung. Er entspricht keinem gemessenen Trinkwasserverbrauch. Im Bericht stehen die wesentlichen Größen. Die Dateien `Wasserbilanz.csv`, `Befestigungen.csv` und `Sanitaer.csv` in jedem Berechnungsordner enthalten die Einzelwerte.

Unter **Anforderungen** den Grundstücksplan mit Befestigungsarten und Flächen sowie die technischen Datenblätter der geprüften Variante zuordnen. Für den lokalen Aufruf sind etwa `--kh-attachment A nature-water-data Grundstueck.pdf` und `--kh-attachment A nature-water-product-53 Dusche.pdf` möglich. Die Nummer ist die belegte Zeile in der Berechnung. Nach einer Änderung der technischen Angaben oder bei fehlenden Dateien muss die Zuordnung geprüft werden. Der Dateivergleich ersetzt die inhaltliche Prüfung nicht.

`Beispiel/KlimaHaus-Wassermanagement.json` gehört zum unten beschriebenen synthetischen Modell Dach-2 mit 35°. Die fiktive Parzelle hat 420 m². Die 95,3296 m² Dachprojektion und 32 m² Steinplatten ergeben zusammen mit den Grünflächen eine rechnerisch versiegelte Fläche von 145,43016 m². Variante A nutzt einen Speicher für die Bewässerung und einen Sickerschacht. Variante B nutzt Regenwasser im Haus und berücksichtigt Grauwasser sowie eine teilweise Behandlung vor Ort. Im Vergleich mit Excel 1.3.7 ergaben sich bei 350 Tagen und vier Personen 53 % und 63 %. Die direkten Verhältnisse ergeben 52,6983 % und 62,8635 % Verbesserung. Ein eigener Grenztest mit einer Standarddusche und 27 m² Steinplatten ergab 29,8649 % bei 30 % Programmanzeige.

## Planmaße und Aufbauten

Unter **KlimaHaus → Statik → Modell und Hinweise → Planmaße** je Geschoss das Bauteil auswählen. **Nur offene** filtert fehlende Aufbauten und Maßabweichungen. Die Kürzel verweisen auf die Wände und Decken im Plan. Bei gleichartigen Elementen stehen alle betroffenen Kürzel direkt unter der Auswahl. Der Bericht und `Berechnung/V01/Planmasse.csv` beziehungsweise `Berechnung/V02/Planmasse.csv` dokumentieren die Zuordnungen einzeln.

- **Gesamtstärke** umfasst den Aufbau der Bibliothek und die im Projekt ergänzten Bekleidungen. Im Hohlraum werden ohne Angabe keine Abmessungen oder Stoffwerte ergänzt.
- **Im Modell** steht für die Wandstärke im Achsmodell, den lichten Abstand zwischen der Deckenunterseite und dem Fußboden darüber oder die Dicke des gezeichneten Dachkörpers. Ein Strich kennzeichnet ein fehlendes Vergleichsmaß. Für ein freies Raumraster stammen die Abmessungen aus den zugeordneten Bauteilen.
- **Rechenmaß** gibt den verwendeten Bezug für die Außenabmessung an. Eine manuelle Eingabe für den Höhenbezug am Fundament kann von der Gesamtstärke abweichen. Den Anschlusstyp und die Lage der Bezugsebene nach [Anlage 8, Anhang A.3 und A.4, Seiten 43 bis 45](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=43) prüfen. Die Grenze von 2 mm ist eine interne Modellkontrolle in KIONOV.
- **Dachstärke** wird senkrecht zur Dachfläche gemessen. Die Umrechnung in die Vertikale erfolgt genau einmal. Mit **Zugeordnete Dachstärken verwenden** lässt sich ein manuelles Maß durch die jeweilige Dicke aus der Bibliothek ersetzen. Für zusätzliche Bekleidungen wird ein gemeinsames Gesamtmaß nur angeboten, wenn es zu allen Dachflächen passt. Änderungen betreffen den Rechenbezug. Zeichnungen, Werkplanung und veränderte Außenabmessungen im Quellmodell nachführen.
- **Übernehmen und berechnen** speichert die Eingaben in der ausgewählten Variante. Nach der Änderung des Höhenbezugs die Bruttoabmessungen bestätigen und die Vergleichsmappe aktualisieren. Beim Wechsel der Variante bleiben offene Eingaben für Modell und Standort in der aktuellen Sitzung verfügbar. Vor dem Export die Entwürfe übernehmen oder verwerfen.

### Abgestimmtes Satteldach

Das Beispiel [Planmaße](Beispiel/KlimaHaus-Planmasse.json) setzt ein separates Testmodell mit Kennung `Dach-2` voraus. Es lässt sich mit dem Beispielprogramm aus dem unveränderten synthetischen Haus am Hof erzeugen.

```text
cargo run --release --example klimahaus_dach -- Haus-am-Hof.kionovbp Dach-2.kionovbp 35 --abgestimmt
KIONOV-buildingphysics Dach-2.kionovbp --kh-settings Beispiel/KlimaHaus-Planmasse.json --calculate --save Dach-2-Test.kionovbp
KIONOV-buildingphysics Dach-2-Test.kionovbp --kh-dossier Dossier-Dach-2 --de
python tests/check_klimahaus_dormers.py Dossier-Dach-2 --aligned --pdf
python tests/check_klimahaus_dimensions.py Dossier-Dach-2 --mode aligned --pdf
```

Die neue Revision der Zwischendecke hat in A 50 mm und in B 55 mm Estrich. Beide ergeben 330 mm Gesamtstärke. Frühere Schalldämm- und Trittschallwerte werden bei diesen Revisionen entfernt. Der Dachkörper behält seine Unterkante auf 6,08 m. Aus 486,0 mm in A und 330,2 mm in B ergeben sich bei 35° lotrechte Maße von 593,30 und 403,10 mm. Vier Gauben in den beiden Varianten sind geometrische Prüffälle. Die Angaben zu Wasser, Umweltkennwerten und Anlagen sind fiktiv. Die maßliche Übereinstimmung belegt weder die Eignung des gewählten Dachaufbaus noch eine Zertifizierung.

In diesem historischen Prüfdatensatz sind für das Wohnen 365 Nutzungstage und für die Dachentwässerung 88 m² vorgegeben. Bei einem Nature-Projekt gelten für Wohnen 350 Tage und die horizontal projizierten, beregneten Flächen gemäß [Nature 2026, Kapitel 3](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=9). Die unveränderten Prüfdaten dienen dem Softwarevergleich.

## Bekleidungen im Anschlussdetail

Unter **KlimaHaus → Pläne → Details** die Anschlussposition oder den Typ wählen. Das Modell ordnet die hinterlüftete Konstruktion über Bauteil, Revision und Einbaulage zu. Außen liegende Schichten sind hellblau. Eine rote Linie kennzeichnet die erste thermisch wirksame Schicht. Wo zwei unterschiedliche Grenzen an einer Ecke oder einem Stoß aufeinandertreffen, ist der Versatz gesondert dargestellt. An einem Fenster bleibt die Einbaulage auf den ursprünglichen Wandaufbau bezogen. Die Maßkette von der neuen Außenkante bis zum Rahmen wächst um die Dicke der Bekleidung.

- `Anschluesse.pdf` benennt je Anschlussarm die Ergänzung, die gesamte außen liegende Dicke, die thermisch wirksame Dicke und den U-Wert. In `Plaene/V01/Anschluesse` und `Plaene/V02/Anschluesse` enthält `Schichtanschluesse.csv` die Zuordnung für alle betroffenen Details. Die Linien in DXF und KIONOV.plan sind über `KH-CLADDING`, `KH-THERMAL` und gegebenenfalls `KH-RETURN` auffindbar.
- `Anschlussreferenzen.csv` und das Detailblatt geben die zugeordneten Verfahren und Quellen wieder. Eine Einzelangabe zur Position hat Vorrang vor der Angabe für den Typ. Bei geändertem Aufbau müssen frühere ψ-Werte, Fotos und Nachweise auf ihre Gültigkeit für den neuen Anschluss geprüft werden. Der Programmteil für Nachweise zeigt die fachliche Bewertung.
- Die [Technische Richtlinie, Anlage 8, Seiten 8 und 9](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=8) sieht Angaben zu den verwendeten Anschlüssen oder Ausführungsdetails vor. Wo gefordert kommt ein Oberflächentemperaturnachweis hinzu. Die automatisch abgeleiteten Schnitte sind schematisch. Den Lüftungsquerschnitt, Befestigungen, Abdichtungen und Abschlüsse anhand der Planung ergänzen. Ein eingetragenes Katalogkürzel allein belegt die Übereinstimmung mit dem gebauten Anschluss nicht.

Für [Dachbekleidung und Gauben](Beispiel/KlimaHaus-Dachbekleidung.json) das synthetische Satteldach mit 35° aus `examples/klimahaus_dach.rs` als Quelle verwenden. Die 22 mm dicke Holzschalung zählt in beiden Varianten zur Ökobilanz. Die im Schnitt lotrechte Dachstärke ergibt sich aus der gesamten Aufbaudicke geteilt durch den Kosinus der Dachneigung. Die Projektion gilt auch am Ortgang. Dort verläuft die Schnittlinie parallel zum First. A ergibt 620,2 mm aus 508,0 mm, B ergibt 430,0 mm aus 352,2 mm. Die ursprüngliche Planstärke von 360 mm und die Zwischendecke von 330 mm sind absichtlich nicht auf die Bauteile abgestimmt. A hat einen Deckenaufbau von 340 mm, B von 325 mm. Das Modell zeigt beide Abweichungen zur Prüfung. Die Wangen der Gauben sind im Beispiel mit U = 0,151 beziehungsweise 0,191 W/(m²K) angenommen.

### Gegenprobe für Kühlkosten

Im Dachbeispiel A werden die 1.750,91 kWh Kühlstrom vollständig durch die im Haus angerechnete Erzeugung gedeckt. Ein verbleibender Rundungsrest von rund −1,42 × 10⁻¹⁴ € änderte zuvor die nachfolgende Division in der Kostenrechnung. Die Bibliothek behandelt die Auslöschung bei einer abschließenden Addition oder Subtraktion entsprechend dem [Hinweis von Microsoft zur Gleitkommarechnung](https://learn.microsoft.com/en-us/office/troubleshoot/excel/floating-point-arithmetic-inaccurate-result). Der in einer leeren Excel-Mappe überprüfte Grenzfall ist in [calculation.rs](Rechenblatt/tests/calculation.rs) nachgebildet. Der Test unterscheidet die letzte Rechenoperation von einer Zwischenrechnung in Klammern und prüft SUMME und MITTELWERT. Winzige eigenständige Beträge bleiben erhalten. Die Vergleichstoleranzen sind unverändert.

## Hinterlüftung und Bekleidungen

Unter **KlimaHaus → Statik → Hinterlüftung** zeigt **Übersicht** die Außenwände, Dächer, Dachschrägen und Decken über Außenluft. Die [Technische Richtlinie KlimaHaus Nature 2026, Seiten 5 und 6](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=5) verlangt auch Angaben zu Folien, Abdichtungen und Bekleidungen in der Ökobilanz. Die [italienische Fassung, Abschnitt 2.3](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva_tecnica_casaclima_nature_2026_it.pdf#page=6) beschreibt die energetische Ausnahme über das Kästchen am Schichtdickenfeld.

1. In **Schichten** den hinterlüfteten Bauteiltyp und die letzte Schicht außerhalb der Belüftungsebene angeben. Die Aufstellung läuft von außen nach innen. Mindestens eine thermisch wirksame Schicht muss erhalten bleiben. Die Anwendung ermittelt weder den Lüftungsquerschnitt noch den tatsächlichen Luftwechsel im Spalt. Die Zuordnung setzt eine fachlich bestätigte Hinterlüftung voraus.
2. Unter **Ergänzungen** Verkleidungen eintragen, die im Aufbau fehlen. Ein neues Material wird ganz außen angefügt. Dicke und Kennwerte anhand der Produktunterlagen eingeben. Nach **Übernehmen** die Nutzungsdauer und Umweltkennwerte unter **Umweltdaten der Produkte**, anschließend Belege und Herkunft unter **Nature-Produkte** zuordnen. Das Entfernen der letzten Verwendung einer Ergänzung löst deren Zuordnungen im Entwurf. Die Geometrie, die Produktrevision der Bibliothek und die Originalvorlagen bleiben erhalten.
3. Bruttoflächen, Anschlüsse und Volumen prüfen. Für geänderte Außenabmessungen das Quellmodell nachführen. Eine geänderte Variante braucht einen neuen Excel-Abgleich. Den Wärmeschutz und die Stundenrechnung bei geänderter thermischer Grenze neu rechnen. Bereits gespeicherte Kennwerte dieser beiden Module werden dann als veraltet behandelt.
4. Im PDF und in `Schichtgrenzen.csv` die Häkchen, Flächenmassen, Dicken und Übergangswiderstände kontrollieren. Die Hülle der Ökobilanz umfasst auch die äußeren Schichten. In der Monatsprüfung zum Feuchteschutz wird die aktive Schichtenfolge verwendet. Die Belüftung bleibt dort ein Prüfpunkt. Die eigenständige Prüfung ersetzt keinen instationären Feuchtenachweis.

Die Zuordnung folgt dem Produkt mit Revision und seiner jeweiligen Einbausituation. Für die Typen 2, 4, 6 und 8 wird außen derselbe Übergangswiderstand wie innen angesetzt. Die Wärmeleitfähigkeiten paralleler Materialien gehen einmal pfadweise und einmal als Flächenmittel je Schicht ein. Der Kehrwert des mittleren Widerstands wird für jedes Bauteil auf drei Nachkommastellen mit dem Wert des Rechenblatts verglichen. **Schichten** belegt die verknüpften Kästchen passend zur Reihenfolge von innen nach außen in ProCasaClima. Manuelle Einzelmarkierungen in den Tabellenfeldern werden separat gekennzeichnet. Sie ändern die lokale Stundenrechnung nicht.

Die fiktiven Vorlagen [Hinterlüftung](Beispiel/KlimaHaus-Hinterlueftung.json) und [zusätzliche Bekleidungen](Beispiel/KlimaHaus-Verkleidungen.json) unterscheiden sich durch eine 18-mm-Schalung mit 0,8-mm-Bahn an AW02 von A und eine 22-mm-Schalung am Dach DA02 von B einschließlich der zugehörigen Umweltangaben. Alle drei Ergänzungen liegen außerhalb der Belüftung.

| Variante | Heizwärme statisch / stündlich, kWh | Kühlung sensibel statisch / stündlich, kWh | GWP über 100 Jahre ohne / mit Ergänzung, kg CO₂e je m² |
|---|---:|---:|---:|
| A | 4.494,62 / 3.209,48 | 4.320,54 / 5.391,37 | 328,24 / 334,27 |
| B | 5.178,60 / 5.352,13 | 2.168,15 / 2.102,27 | 426,46 / 434,86 |

Beim Paarvergleich bleiben die statischen Heiz- und Kühlwerte und sämtliche gespeicherten Stundenwerte unverändert. `tests/check_klimahaus_cladding.py <Dossier> --extra --pdf --excel <Vergleichsordner>` leitet die beiden Widerstandsgrenzen, den U-Wert und die Schichtmassen aus den Eingabefeldern ab. Für das erste Beispiel `--extra` weglassen. Für separate Kontrollfälle mit manuellen Kästchen gibt es `--manual`. Die Tests prüfen die ausgewählten Modellfälle. Für die Erteilung eines Zertifikats ist die zuständige Agentur maßgeblich.

### ICC nach Produkt

Unter **KlimaHaus → Statik → Jahresbilanz → Ökobilanz im Detail → ICC nach Produkt** kannst du prüfen, welche Produkte den größten Einfluss auf den Nature-Wert haben. Öffne dazu die Planungsstudie **Nature · PV, Lüftung und Kühlung** und wähle Variante B. In schmalen Fenstern erreichst du die Liste auch über **Beiträge** in der Auswahlliste.

1. Wähle **ICC**, **GWP**, **AP** oder **PENRT**. Die Reihenfolge folgt der ausgewählten Größe über 100 Jahre. Der Balken eines Produkts fasst alle zugehörigen Positionen zusammen. Der Text darunter nennt die Position mit dem größten absoluten Beitrag. Negative Werte stehen links vom Nullpunkt.
2. Wähle die Produktrevision, zum Beispiel `BP01@2`. Du siehst Herstellung und Ersatz getrennt. Wähle eine Schicht oder eine Öffnung, um die Menge, die angesetzte Lebensdauer, die Quelle und die Eingabefelder zu prüfen. Über **Produktdaten bearbeiten** gelangst du zum verwendeten Datensatz.
3. Der **Rechenweg** unter der Produktliste zeigt die Punkte der drei Umweltindikatoren, den Mittelwert, die beiden Kürzungen und den Bonus. Das PDF führt die drei größten Einzelbeiträge auf. Die letzte Spalte in `Umweltbeitraege.csv` verweist auf die Datenzeilen in `Umweltbilanz.csv`. Die erste Position nach der Überschrift hat die Nummer 1.

Die App berechnet die Punkte aus den Mengen der thermischen Hülle einschließlich der Öffnungen. Für einen Produktbeitrag addiert sie PENRT in MJ geteilt durch 20, GWP in kg CO₂e und das 200-Fache des AP in kg SO₂e. Sie teilt diese Summe durch das Dreifache der beheizten Nettofläche in m². Die Summe der Produktbeiträge enthält noch keine Konstanten und keinen Bonus. Die drei Konstanten ergeben im Mittel −20 Punkte für das Gebäude. ProCasaClima 1.3.7 streicht die Nachkommastellen des Mittelwerts in `Nature!L34` und ein zweites Mal nach Addition des vorzeichenbehafteten Bonus aus `K49` in `L53`. Das gilt auch bei negativen Werten. Die Tabelle rundet nur für die Anzeige.

Die Rangliste setzt den vollständigen Abgleich der zehn Mengen- und Umweltwerte voraus. Die unabhängige Rechnung prüft zusätzlich die drei Teilwerte für Herstellung und Lebenszyklus sowie die beiden Zwischen- und Endergebnisse in Spalte K und L. Der Bonus stammt aus der abgeglichenen Produktrechnung. Fehlende Daten und widersprüchliche Ergebnisse bleiben offen. Die rechnerische Übereinstimmung bestätigt weder die Eignung eines gewählten Vergleichsmaterials noch die Produktnachweise.

| Haus am Hof · Technik | A | B |
| --- | ---: | ---: |
| Einzelpositionen / Produktrevisionen | 76 / 8 | 88 / 10 |
| Beiträge vor Konstanten | 409,90 | 534,21 |
| Mittelwert vor Kürzung | 389,9003 | 514,2074 |
| Bonus | 0 | 0 |
| ICC / Grenze | 389 / 250 | 514 / 250 |

Die Beispielwerte sind frei angenommene Materialdaten. Bei B entfallen 109,83 Punkte auf den Stahlbeton der Bodenplatte, 96,20 auf die Ziegelschicht von `AW01@1` und 95,66 auf den Stahlbeton von `AW03@1`. Das sind Rechenbeiträge. Für eine Materialänderung müssen auch Schichtdicken, Masse, Austausch, Wärmeschutz und Kosten neu geprüft werden. Der Abstand zur Grenze ist keine Einsparprognose.

Für ein konkretes Projekt gelten [Nature 2026, Kapitel 2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=5) und die [italienische Fassung](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva_tecnica_casaclima_nature_2026_it.pdf#page=5). Maßgebend sind die Daten der KlimaHaus-Datenbank, gegebenenfalls ein fachlich vergleichbares Material oder die nach Abschnitt 2.5 verwendbaren Werte einer gültigen Umweltproduktdeklaration. Bei einer EPD sind Bezugsgröße, Herstellungsphase A1–A3, Normfassung und gegebenenfalls der GWP-Prozesswert aus der Datenbank zu prüfen. Die getrennte Prüfung der Belege bleibt auch bei einem Wert von höchstens 250 Punkten erforderlich.

## Nature-Produkte und Bonuspunkte

Unter **KlimaHaus → Statik → Nature-Produkte** stehen die Ansichten **Punkte**, **Produkte**, **Gebäude** und **Belege** zur Verfügung. Beim Einstieg aus der Mengenliste öffnet **Produktnachweise** direkt die betreffende Zuordnung.

- **Produkte** erfasst die Quelle der Umweltkennwerte. Für Vergleichsmaterialien die Auswahl und die Dichte begründen. Für eine EPD die Laufzeit, den Stichtag des Antrags und die unabhängige Prüfung kontrollieren. Für EN 15804+A2 sind PENRT und ein ausdrücklich als kompatibel bestätigter GWP-GHG-Wert vorgesehen. AP und fehlende Werte benötigen einen Datenbankbezug. Die Zahlen werden in **Kennwerte bearbeiten** separat eingetragen. Die Anwendung liest aus dem EPD-Dokument keine Werte aus.
- **Zertifizierung und Herkunft** im Produkt unterscheidet den Zertifikatstyp und die regionale Herkunft. Bei Holz sind für die regionale Zuordnung Fällung, Verarbeitung und Lieferung zu erfassen, bei Ziegeln die vier Orte von der Lehmgewinnung bis zur Lieferung. Der Radius beträgt jeweils 500 km. Für Abbau, Verarbeitung und Lieferung von Naturstein gilt ein Radius von 200 km. Ein leeres Feld bleibt offen. Beim Wechsel der Materialgruppe sind die Standorte neu einzutragen. Fehlende Angaben oder ein Ort außerhalb des Radius verhindern das automatische Setzen der regionalen Markierung. Manuell belegte Felder bleiben erhalten und müssen bei einem Konflikt geprüft werden.
- **Gebäude** dokumentiert die Vollständigkeit der Hülle, die im ganzen Gebäude zu prüfenden Ausschlüsse und die Verbindung zur **Lieferbestätigung und Recyclinganteile** unter **Ansuchen → Zusatzblätter**. Die Betonprüfung berücksichtigt den gewichtsbezogenen Gesamtwert für Ortbeton und die separate Mindestquote der Fertigteile. Eine Kennzeichnung der Prüfpunkte ersetzt die baustellenbezogenen Belege nicht.
- **Belege** ordnet die vollständige EPD, Zertifikate, Herkunftsnachweise und Fotos dem jeweiligen Produkt zu. Zuerst die Eingaben übernehmen. Die Zuordnung gilt für die technische Revision der Variante. Ein anderer Stand oder eine fehlende bzw. veränderte Datei wird getrennt ausgewiesen. Eine erfolgreiche Dateiprüfung lässt die inhaltliche Kontrolle offen.
- **Punkte** zeigt die Berechnung über 100 Jahre, die beiden Gutschriften und die Begrenzung auf insgesamt 100 Punkte. Bei einer Änderung vor dem Export den Entwurf übernehmen oder verwerfen.

Für die Einstufung gelten die [deutsche Richtlinie Nature 2026, Abschnitte 2.3 bis 2.7](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=5) und die [italienische Fassung](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva_tecnica_casaclima_nature_2026_it.pdf#page=5). Die Materialgruppe, Entfernungen und Zertifikatsangaben sind Projektangaben. Ob ein Produkt für den jeweiligen Einsatz geeignet und zugelassen ist, muss fachlich geprüft werden.

### Abgleich der Bonuspunkte mit ProCasaClima 1.3.7

Die Zahl der eindeutigen Produktzuordnungen und die Zählwerte des Blatts Nature haben verschiedene Bezugsgrößen. Für die Flächenkontrolle werden die Einsätze jeder markierten Hauptschicht auf den einzelnen Nettoflächen der Hülle gezählt. Glas und Rahmen zählen mit ihrer jeweiligen Fläche. Die markierte Fläche geteilt durch die Hüllfläche ergibt den Anteil, der in Punkten gutgeschrieben wird. Wiederholte Hauptschichten zählen mehrfach. In den geprüften Fällen erzeugt der Nebenpfad innerhalb einer gemischten Schicht trotz Markierung keine eigene Bonusfläche. Die Mengenrechnung berücksichtigt weiterhin beide Materialanteile. Ist das fachlich relevant, die Zuordnung vor Einreichung mit der Agentur klären. Die Anwendung ändert das Ergebnis der Vorlage nicht.

Die Punktekontrolle folgt den beobachteten Werten von ProCasaClima 1.3.7. Für die Herstellung wird der Mittelwert der drei Teilpunkte mit Nachkommastellen verwendet. Für den Lebenszyklus entfallen die Nachkommastellen nach dem Mittelwert und danach erneut nach Abzug der Gutschrift. Im synthetischen Grenztest ergeben 251 Punkte vor der Gutschrift von 0,149739 Punkten den Endwert 250. Die Prüfung dieses Einzelkriteriums ist erfüllt. Der Test mit 253 Punkten ergibt 252 und verfehlt das Kriterium. Die Regel wurde auch bei negativen Zwischenwerten und bei der Obergrenze von 100 Bonuspunkten geprüft.

Das Arbeitsdossier führt `Nature-Produkte.csv`, `Nature-Belege.csv` und `Nature-Punkte.csv`. Bei einem ermittelbaren Bonus enthält `Nature-Bonusflaechen.csv` die einzelnen Markierungen, Flächen und Einsätze. Die Spalte **Ablage** in `Nature-Belege.csv` enthält die Kennung für `--kh-attachment A <Kennung> <Datei>`. Sie gilt nur für einen deklarierten Nachweis der angegebenen Variante. Vor der Weitergabe das vollständige Dossier und die dort registrierten Dateien prüfen.

`Beispiel/KlimaHaus-Nature-Produkte.json` verwendet dieselben fiktiven Annahmen wie das Beispiel zur Ökobilanz und ergänzt Produktangaben ohne echte Nachweisdokumente. In A entsprechen drei zertifizierte und sieben regionale Einsätze 50,4650 bzw. 97,4725 m². In B sind es acht und sechs Einsätze mit 30,2289 bzw. 3,7639 m². Die errechneten Gutschriften betragen 38,65 und 8,88 Punkte. Mit 268 bzw. 391 Punkten überschreiten beide Beispiele die Grenze von 250 Punkten. `tests/check_klimahaus_products.py` prüft die Flächen, Markierungen, Produktbezüge und mit `--excel` 15 Zahlen direkt in den separat neu berechneten Mappen. `tests/check_klimahaus_product_documents.py` prüft Zuordnungen und Änderungen in einem isolierten Ordner.

## Ökobilanz und Lebensdauer

Unter **KlimaHaus → Statik → Ökobilanz im Detail** stehen die Mengen der thermischen Hülle und der Abgleich mit dem Blatt Nature. **Nature und DLH** und **Umweltdaten der Produkte** führen ebenfalls dorthin. Die Produktzuordnung bleibt an die Revision gebunden.

1. Unter **Flächen** die Bruttoflächen, die Öffnungen und die verbleibenden opaken Flächen je Bauteil prüfen. Der Hüllfläche für Nature steht die beheizte Nettogeschossfläche für das GWP pro m² gegenüber. Innenwände und Decken vollständig innerhalb des beheizten Volumens zählen zur Speichermasse, ihre Schichten gehören nicht zur thermischen Hülle.
2. Unter **Mengen** eine Position wählen. Die Masse jeder Schicht ergibt sich aus Nettofläche, Dicke in Metern, Flächenanteil und Rohdichte. Auch bei derselben Materialkennung in mehreren Schichten bleibt der jeweilige Feldbezug erhalten. Für Fenster werden Glas und Rahmen in m² sowie der Randverbund in Metern ermittelt. Türen und als kompletter Abschluss erfasste Fenster zu Pufferzonen werden als Fläche geführt.
3. Über **Produktdaten bearbeiten** die Nutzungsdauer und die Werte für A1–A3 in der jeweiligen Funktionseinheit angeben. Wiederholte Positionen desselben Materials im selben Produkt erhalten gemeinsam die hinterlegten Werte. Abweichende Einzelwerte aus den Eingabefeldern vorher prüfen. Die Datei `Umweltdaten.csv` enthält den Bezug zu den Eingabefeldern und zur angegebenen Quelle.
4. Unter **Austausch** die angesetzte und die deklarierte Dauer vergleichen. Die Rechnung umfasst die Erstherstellung und jeden Ersatz vor Ablauf von 100 Jahren. Eine Schicht mit 25 Jahren Nutzungsdauer wird dreimal ersetzt. Beim Ersatz opaker Materialien geht der Prozesswert für das Treibhauspotenzial ein. Für Fenster wird wie in den geprüften Fällen von 1.3.7 das ganze Fenster im Austauschzyklus der Verglasung ersetzt. Der Vergleich je Einzelteil dient der Sensitivitätsprüfung.
5. Unter **Prüfung** die Hüllfläche, GWP, GWP der Prozesse, AP und PENRT für Herstellung und Gesamtzeitraum sowie das spezifische GWP kontrollieren. Die rechte Seite des Vergleichs stammt aus der lokal ausgewerteten Vorlage. **Excel-Abgleich** vergleicht zusätzlich mit einer neu gerechneten Projektmappe. Bei unvollständigen Produktdaten, einer manuellen Hülle oder einer unaufgelösten Zuordnung bleibt der eigenständige Nachweis offen.

Der Export legt `Umweltflaechen.csv`, `Umweltbilanz.csv` und `Umweltvergleich.csv` zur jeweiligen Variante ab. `Statik.json` enthält die Mengenrechnung unter `review.materials`. Der PDF-Bericht enthält bei Eingaben oder einschlägiger Anforderung auch die Einzelpositionen. Die Werte im Rechenblatt können bei fehlenden Angaben Teilsummen sein. Ein Gleichstand der Zahlen belegt weder die Vollständigkeit des Aufbaus noch die Zulässigkeit der Materialien.

Maßgeblich für die Produkte sind die [Richtlinie Nature 2026, Abschnitt 2](https://www.klimahaus.it/de/technische-richtlinie-klimahaus-nature-2026--10-1367.html) und die [italienische Fassung](https://www.agenziacasaclima.it/it/direttiva-tecnica-casaclima-nature-2026--10-1369.html). Oberflächen, Abdichtungen, Folien und Verkleidungen außerhalb der Belüftungsebene mitprüfen. Die Energiezuordnung allein deckt solche Produkte nicht in jedem Fall ab. Für GWP und Anforderungen an Neubauten sind [Art. 4 Abs. 3 Buchstabe e](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=10) und [Anlage 3 Nr. 5 zum DLH 6/2025](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=100) einschließlich der zum Einreichzeitpunkt geltenden Änderungen zu prüfen.

`Beispiel/KlimaHaus-Umweltbilanz.json` verwendet ausdrücklich angenommene Produkte für einen fiktiven Antrag 2030. Der Standort ist Bozen. Für 382,7692 m² Hüllfläche und 152,7692 m² beheizte Nettofläche ergeben sich in A 328,24 und in B 426,46 kg CO₂e/m² über 100 Jahre. Bei getrenntem Austausch wären es 335,28 und 408,98 kg CO₂e/m². Die tatsächlichen EPD und die fachliche Freigabe fehlen. Der Prüflauf `tests/check_klimahaus_materials.py` ermittelt die Mengen über die Wärmepfade einer jeden Schicht und gleicht sie mit den Bauteilmengen ab. Mit `--excel` prüft er zusätzlich alle zehn Werte direkt in den externen Vergleichsmappen.

## Radonschutz für Nature

Unter **Anforderungen** den Standort im Abschnitt **Radonschutz** kontrollieren und die Gemeinde bestätigen. Die Zuordnung gilt für die 116 Südtiroler Gemeinden nach der [Radonkarte der Provinz](https://umwelt.provinz.bz.it/de/strahlung/radonkarte). Bei einer als „zu vertiefen“ eingestuften Gemeinde braucht es weitere Messungen. In Radonvorsorgegebieten ist das örtliche Risiko gesondert zu beurteilen.

Die App schlägt anhand der erdberührten Bauteile vor, ob beheizte Räume am Erdreich liegen. Projektierte Basismaßnahmen, Abdichtung und gegebenenfalls Absaugung selbst angeben. Ein abweichender Bauzustand, ein Gutachten oder ein Messwert erfordert einen eigenen Nachweis. Die Vorprüfung trennt Flächeneinstufung, Ausführung und Unterlagen. Sie bestätigt keine Wirksamkeit vor Ort.

### Nature-Radon in der Zeichenhilfe 2026

**Statik → Anforderungen → Annahmen → Nature** zeigt unter **Radonschutz** die aktuelle Gemeinde mit ISTAT-Code. Gemeinde und Erdkontakt bestätigen. Der aufklappbare Abschnitt **Zeichenhilfe 2026 · Radon** zeigt die Zeilen der zur Sprache passenden Arbeitsmappe. Bei sichtbaren Fragen D6–D9 lassen sich die vier Angaben zur Lüftung einzeln eintragen. Das Öffnen des Abschnitts ändert keine Berechnung. Die Eingaben nach der Prüfung übernehmen und das Projekt speichern.

Die [Richtlinie Nature 2026, Abschnitt 5](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=17) und die [Landesliste](https://umwelt.provinz.bz.it/de/strahlung/radonkarte) bleiben die Grundlage der Vorprüfung. Die Vergleichszeile zeigt die Zuordnung vor Prüfung möglicher Ausnahmen nach Tabelle 8. Bei einem Vorsorgegebiet oder einer zu vertiefenden Gemeinde bleibt die örtliche Abklärung offen. Der Wert in D4 ist ein Tabellenwert. Die örtliche Messung und ein etwaiges Gutachten unter **Messwerte** und bei den Nachweisen erfassen.

Bei bestätigter Gemeinde und Angabe zum Erdkontakt erstellt **Pläne → DXF-Hilfe** zusätzlich `Radon-D3.tsv` und `Radon-D5.tsv`. In einer neuen Arbeitskopie des Blatts Nature-Radon D3 und D5–D9 leeren und die Dateien ab D3 bzw. D5 als Werte einfügen. Die Formeln in D4 und im Ergebnisfeld D13 (DE) bzw. D12 (IT) bleiben bestehen. Die exakte Schreibweise der Gemeinden einschließlich einzelner Leerzeichen am Ende ist für die Suche im Blatt wichtig. Offene oder ausgeblendete Lüftungsangaben bleiben im Export leer.

**Abgleich vom 17. Dezember 2026.** Die deutsch- und italienischsprachigen [Landeslisten](https://ambiente.provincia.bz.it/it/radiazioni/mappa-radon) stimmen für alle 116 Gemeinden überein. Aus der Prüfung der [deutschen](https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html) und [italienischen](https://www.agenziacasaclima.it/it/disegno-casaclima-con-i-nuovi-tool-di-calcolo-dwg-xls--10-1225.html) Zeichenhilfe ergeben sich zwei Besonderheiten.

- Die deutsche Tabelle hinterlegt 200 anstelle der italienischen 500 Bq/m³ für Tscherms (021020), Salurn (021076) und St. Leonhard in Passeier (021080). Sie schlägt deshalb geringere Maßnahmen vor. Die App kennzeichnet den Widerspruch, prüft alle drei als Risikogebiet und lässt für diese Orte die beiden deutschen Radondateien weg.
- In der italienischen Tabelle steht für Mühlwald (021088) und Wolkenstein (021089) jeweils SELVA. Die italienischen Radondateien entfallen, bis die Gemeinde im Ziel eindeutig zugeordnet werden kann.

`planning_aid_radon` prüft mit den beiden lokal bereitgestellten ZIP-Dateien die Zuordnung aller Gemeindeschlüssel und 7.424 Kombinationen in den Originalblättern. Dazu gehören die Formeln mit `WENNS` und die getrennten Eingabebereiche. Die Prüfung liest keine Makros zur Ausführung ein.

## Tageslicht für Nature

Unter **Anforderungen → Tageslicht** die maßgebenden Räume zuordnen. In Wohngebäuden ist der Hauptwohnraum jeder Wohneinheit relevant. Bei einer offenen Wohnküche gilt ein anderer Mindestanteil. Die Glasfläche berücksichtigt die Rahmenbreite der zugeordneten Fenster. Ohne geeignete Fensterdaten bleibt der Flächenvergleich offen. Bei geneigten Dächern ist die tatsächliche Raumgeometrie zusätzlich zu prüfen.

Die optionale Vorprüfung ermittelt den mittleren Tageslichtfaktor FLDm mit dem [traditionellen bedeckten CIE-Himmel](https://www.cie.co.at/publications/spatial-distribution-daylight-cie-standard-general-sky-0). Die [Definition des Tageslichtfaktors](https://cie.co.at/eilvterm/17-29-121) bezieht die Beleuchtungsstärke an einem Innenpunkt auf eine unverschattete horizontale Außenfläche. Direkte Sonnenstrahlung ist ausgeschlossen. Die Rechnung verwendet die Fenster, Außenwände, Reflexionsgrade, Verschattung und Arbeitshöhe des Modells. Die Bodenreflexion außen ist mit 20 % angesetzt. Objekte und Nachbargebäude außerhalb des Modells bleiben unberücksichtigt. Das lokale Raster allein löst keine Freigabe aus. Ein externer FLDm-Nachweis lässt sich je Raum getrennt eingeben und als Beleg zuordnen.

Bei mehrflügeligen Fenstern die tatsächliche Flügelzahl eintragen. Das Modell berücksichtigt gemäß der [Zeichenhilfe 2026](https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html) einen Zwischenrahmen je zusätzlichem Flügel. Bei raumübergreifenden Fenstern bleibt die Lage der Zwischenrahmen offen. Dafür die anteilige Glasfläche mit Beleg aus der Leistungserklärung (DoP) angeben. Eine deklarierte Fläche hat Vorrang. In `Tageslichtfenster.csv` stehen geometrische, deklarierte und angesetzte Fläche getrennt. Das Lichtmodell nutzt weiterhin die Fenstergeometrie des Projekts. Den Flächenunterschied und die Lichtsimulation gesondert beurteilen.

### Tageslicht in der Zeichenhilfe 2026

**Pläne → DXF-Hilfe** erstellt `Tageslicht.csv` für die ausgewählten Wohnräume. Die Zuordnung bezieht sich auf die Nettofläche des jeweiligen Hauptwohnraums. Bei Nutzung I6 = 2 und einer einzelnen Wohneinheit genügt eine bestätigte Raumwahl. Bei mehreren Wohnungen unter **Anforderungen → Raumluft** die Einheiten und ihre Räume zuordnen und unter **Messwerte** die Wohnungszahl prüfen. Mehrere Hauptwohnräume in derselben Wohnung, fehlende Glasflächen oder nicht zugeordnete beheizte Räume mit Tageslichtprüfung bleiben sichtbar. Arbeitsplätze und Gästezimmer haben eigene Nachweiswege.

Die Flächenprüfung verwendet ein Fünftel der Nettofläche im Hauptwohnraum und ein Siebtel in der offenen Wohnküche. Der Vergleich folgt [Nature 2026, Abschnitt 6.1](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva_tecnica_casaclima_nature_2026_it.pdf#page=19). Eine Unterschreitung lässt die anderen zulässigen Nachweise offen. Die Glasflächen bestätigter Gauben bleiben auch bei vereinfachter energetischer Abbildung enthalten. Für die Beispiele sind die Flächen laut DoP Annahmen.

Die Anleitung in `Hinweise.md` zeigt die drei verbundenen Felder A, B und C je Raum. Diese einzeln in die leere Arbeitskopie übertragen. Für jede der maximal 60 Raumgruppen stehen sechs Fensterzeilen zur Verfügung. Die beiden Dateien `Tageslicht-D2.tsv` und `Tageslicht-J2.tsv` enthalten jeweils alle 360 Zeilen, auch die leeren. Als Werte ab D2 bzw. J2 einsetzen. Die Formeln in L–N erhalten und die Pivot-Tabelle P–R aktualisieren. Die Summen jeder Wohnung gegen die ausgewiesenen Glasflächen prüfen.

Die Rahmenbreite in H ist in ganzen Zentimetern auswählbar. Falls eine genaue Breite dort nicht vorgesehen ist, die Glasfläche mit zugehöriger DoP in J verwenden. Die Auswahl der deutschen Raumkategorie endet mit Zeile 307. Für Zeilen ab 308 nennt die Anleitung den exakten Text, der in den geprüften Formeln weiterhin funktioniert. In der [italienischen Liste](https://www.agenziacasaclima.it/it/disegno-casaclima-con-i-nuovi-tool-di-calcolo-dwg-xls--10-1225.html) fehlt die Fensternummer 250. Eine freie Ersatznummer wird nur für die Arbeitsmappe vergeben. In der Zeichnung bleibt die Fenster-ID unverändert. Die CSV führt beide Kennungen.

`planning_aid_daylight` prüft pro Zeichenhilfe 2.340 beschreibbare Felder und alle 780 Formelzellen mit den Daten des Haus-am-Hof-Beispiels und den beiden Raumkategorien. Für das Beispielprojekt die Umgebungsvariable `KIONOV_KH_AID_LIGHT` auf die lokale Projektdatei mit dem ausgewählten Atelier und den Gauben setzen.

## Nature in den Plänen

Unter **KlimaHaus → Pläne → Nature** erscheinen die Blätter, sobald Nature gewählt ist oder die zugehörigen Angaben vorliegen. Die Geschossnummer folgt jeweils auf die Blattnummer.

- **KH-15** markiert die ausgewählten Räume und nummeriert alle Fenster. Die Tabelle enthält die Öffnungsmaße, die Zahl der Flügel, die Rahmenbreite und den Glasanteil je ausgewähltem Raum.
- **KH-16** ordnet die Räume den Einheiten zu. Bei `U1-R3` gehört Raum 3 zu Einheit 1. Luftmenge und Volumen beziehen sich jeweils auf die ganze Einheit. Bei mehrgeschossigen Wohnungen erscheinen die Werte auf mehreren Blättern und zählen nur einmal.
- **KH-17** zeigt erdberührte Räume und Bauteile aus dem Hüllflächenverzeichnis. Die Schutzmaßnahmen beruhen auf den Projektangaben. Durchdringungen und Abdichtungsdetails im Fachprojekt ergänzen.
- **KH-18** verknüpft die Messungen mit den Empfangsräumen, sobald Messungen erfasst sind. Die Kennung `M1` bezeichnet die erste Messung. Die Position des Mikrofons und den Prüfaufbau im Messbericht dokumentieren.

Die Blätter sind Teil der `KlimaHaus.pdf`. Im Unterordner `Nature` liegen DXF-Dateien, Tabellen, der Verweis auf die Bauteile und bearbeitbare Ansichten für KIONOV.plan. Die Kennungen in KIONOV.plan bestehen aus einzelnen Linien. In den DXF-Dateien sind sie als Text editierbar. Der Export mit `--kh-plans` benötigt kein Excel.

## Fenster und Türen in der Hülle

Unter **KlimaHaus → Statik → Anforderungen → Details → U-Werte** lassen sich alle zugeordneten Öffnungen nach Raum, Bauteil oder Kennung filtern. Die Auswahl **Pufferraum** zeigt Öffnungen zwischen beheizten und unbeheizten Räumen. **Abweichungen** zeigt beispielsweise einen gegenüber dem Modell geänderten Uw oder eine falsche Restfläche der Wand.

Für [Anlage 8, A.10](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=52) sind die fertigen Außenmaße der Öffnung und die sichtbare Rahmenbreite bis zur Glaskante anzusetzen. Die Maße aus dem Plan vor der Übergabe prüfen. Bei einem Rohbaumaß zuerst den Plan berichtigen. Fenster und Fenstertüren nach außen im Modell als Fenster führen. Bei einem ausdrücklich deklarierten Uw übergibt die App diesen Wert in Spalte A der Fensterliste. Bei Einzelwerten gehen Glas, Rahmen und Randverbund ein. Die Leistungserklärungen für Fenster und Glas gesondert belegen. Eine für Nature erfasste Glasfläche ändert den Uw der Konstruktion nicht.

Zum unbeheizten Raum bleibt ein Fenster im Plan ein Fenster. Für die Rechnung erhält es seine eigene Position in der Liste der Pufferraumtüren mit Ud gleich Uw. Die Kennung bleibt erhalten. Bei gleichen Fensteraufbauten können verschiedene Abmessungen unterschiedliche Uw und dadurch mehrere Typen erfordern. In 1.3.7 stehen hier sechs Typen und 31 Positionen zur Verfügung. Für die Umweltbilanz ist die Deklaration des gesamten Pufferraumfensters je m² anzugeben. Die Trennwand geht brutto in die Rechnung ein. Die App kontrolliert den einmaligen Abzug der Öffnungen gegen die resultierende Wandfläche und vergleicht A × U × fi mit dem Wärmeverlust. Öffnungen zur Erde oder zu einer anderen beheizten Einheit sind separat zu prüfen.

**KlimaHaus → Pläne → Öffnungen** zeigt KH-24 je Geschoss. Die Tabelle nennt die Kennung, den beheizten Raum, den Bauteilschlüssel der Wand, Breite, Höhe, Ansatz und U-Wert. Der Innenwandaufbau I-7 gehört zum Planobjekt W-7. Das Kürzel P bezeichnet die Rechnung als Pufferraumtür. Die Projektmappe enthält die Pläne als PDF, DXF und bearbeitbare Ansichten unter `Oeffnungen` sowie die Einzelwerte unter `Berechnung/Vxx/Oeffnungsbilanz.csv`. Die Wandwerte wiederholen sich bei jeder zugehörigen Öffnung. Je Wand nur einmal zählen.

Das separate Beispiel `examples/klimahaus_puffer.rs` liest das synthetische Haus am Hof und erzeugt eine neue Projektdatei mit R1 als unbeheiztem Raum. In I-7 verbleiben nach einer Tür und zwei Fenstern 12,165 m² von 16,800 m². A berechnet zwei Uw aus den Abmessungen. B verwendet einen fiktiven deklarierten Uw von 0,82 W/(m²K), auch bei F-20 nach außen. Der Vergleich mit Excel-Arbeitskopien prüft die Rechnung. Die zusätzlichen XLSX-Felder für Pufferraumöffnungen und deklarierte Uw sind im regulären Export des ursprünglichen Beispiels unbelegt. Ein ausgefüllter Export dieser Sonderfälle steht als eigener Prüfschritt aus.

## Wärmebrücken, Rollladenkästen und Eingangstüren

Unter **Anforderungen → Details** sind die Fenster und Türen der beheizten Hülle mit Raum und Wand verknüpft. Für KlimaHaus R den Bestand je Öffnung angeben. Der Fenstertausch entscheidet nicht darüber, ob der Kasten bestehen bleibt. Bei einem vorhandenen Kasten die Fugen und gegebenenfalls die innere Revisionsöffnung beurteilen. Eine geringe Dämmung löst eine Empfehlung aus. Bei der Eingangstür prüft die App die Dichtungen an den Seiten und oben, die Bodenschwelle und die angegebene Luftdichtheit. Die Kennzeichnung als Schiebe- oder Fenstertür, die niedrige Schwelle und das Gütesiegel gelten für die Temperaturprüfung.

**Anschlüsse** zeigt die Positionen J und die zugehörigen Details KH-09 bis KH-12 aus den Zeichnungen. Eine Zuordnung gilt zunächst für den angezeigten Detailtyp. **Eigene Angaben nur für diese Position** hat Vorrang. Die Zuordnung bezieht sich auf den Aufbau mit Einbausituation und bei Einzelpositionen zusätzlich auf Geometrie und Lage. Bei Änderungen nicht mehr zuordenbare Angaben prüfen. Die Detailbezeichnung allein reicht als Schlüssel nicht aus.

**Temperaturen** vergleicht den belegten Wert mit der für die Position geltenden Grenze gemäß [Anlage 8, Abschnitte 4.1 und 4.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=12) und [Abschnitt 5.6](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=22). Die App bestimmt Te aus den zwölf Monatsmitteln des Standorts. Für die reduzierte Temperaturgrenze über Lüftung müssen die Bestätigung, die Gerätemengen und die Maximalleistung zum versorgten beheizten Volumen passen. Bei nicht eindeutiger Zuordnung bleibt der allgemeine Grenzwert. Der elektrische Schutz im Bestand erfordert eine Regelung per Oberflächensensor und höchstens 15 W/m. Der Katalog, die Geltung eines Gütesiegels, aktive Schutzsysteme und Ausnahmen erfordern die fachliche Prüfung. Bei FEM die Randbedingungen und die minimale Temperatur aus dem validierten zweidimensionalen Nachweis übernehmen. Der Temperaturfaktor folgt aus (θsi − Te) / (Ti − Te). Den Bericht unter **Prüfergebnis** beilegen. Die geometrischen Schnitte und das interne Wärmemodell liefern allein keinen validierten FEM-Nachweis.

Für nicht berechnete lineare Verluste setzt die App gemäß [A.11](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=53) ψ = 1 W/(mK) an. Zugewiesene Werte im Modell haben Vorrang. Die reine Temperaturprüfung verändert die Bilanz nicht. Die Zuordnung der Sockel zum Erdreich gesondert prüfen. Das ursprüngliche Beispiel behält die dokumentierten Annahmen für den A/B-Vergleich. **A.11 statt der Beispielwerte anwenden** schaltet auf den Ersatzwert um und ändert die Bilanz.

Die Projektmappe enthält `Bestandsoeffnungen.csv` für die Öffnungen und `Anschlusspruefung.csv` für die Kanten mit Position, Typ, Bauteilen, Länge, ψ, Bezug zur Eingabezeile, Temperatur und Prüfgrund. `Beispiel/KlimaHaus-Details.json` enthält erfundene Nachweise und absichtlich kritische Positionen. Mit `tests/check_klimahaus_details.py <Berechnung> [Plaene]` lassen sich beide Varianten und der Bezug zu den Zeichnungen prüfen.

### Wärmebrückenbilanz bis zur Eingabezeile

Die Zeile **Wärmebrücken** in der Jahresbilanz öffnet **Anforderungen → Details → Bilanz**. In der Jahresübersicht steht der wirksame Wert aus `HWB-Qh!J15`. Er ergibt sich in der Vorlage aus der Differenz der Transmission mit und ohne Wärmebrücken. Hält man den Zeiger über die Zeile, sieht man zusätzlich die Summe ψ × L vor Korrektur. Die Detailansicht und `Berechnung.pdf` stellen den Jahreswert, die Eingabesumme und die jeweiligen Beiträge der Außenanschlüsse und des Erdreichs getrennt dar. Die Liste darunter führt die Zellen für Länge und ψ sowie die Anzahl der Positionen. Eine Zeile öffnet die zugehörigen Anschlüsse unter **Temperaturen**. Über **Alle Zeilen** lässt sich diese Auswahl wieder aufheben. Im Beispiel kann der konservative A.11-Ansatz direkt in der Bilanz gewählt und anschließend übernommen werden.

Die Eingabesummen berücksichtigen ausschließlich abgeglichene Zeilen. Der Jahreswert bleibt an die Ergebniszelle der aktuellen Variante gebunden. Bei einem fehlenden Ergebnis steht dort ein Strich. Für einen eindeutig zugeordneten Erdanschluss zeigt die App zusätzlich den korrigierten Wert aus `WB-PT` mit Zelladresse. Die Länge, der Koeffizient und das Produkt müssen zur Erdreichzeile passen. Beispiel B der Studie F2 mit A.11 hat 305,506 W/K vor Korrektur und 277,679 W/K im Jahresergebnis. Die 38,900 W/K der Eingabezeile 14 entsprechen dort einem wirksamen Zuschlag von 11,072 W/K in `WB-PT!G47`.

Die Prüfung gilt für jede Gruppe einzeln. Der Vergleich prüft Länge, längengewichtetes ψ und Produkt getrennt. Zusätzliche Handeingaben bleiben sichtbar. Fehlende Werte, widersprüchliche Zeilen oder weitere Eingaben ohne Bezug zu einer Modellposition führen zur Kennzeichnung als Teilsumme. Ein bestätigter Abzug bleibt separat ausgewiesen. Fehlende ψ-Werte werden von eingetragenen Nullen unterschieden.

- In `WB-PT` werden die Längen in D und die Koeffizienten in E verglichen. Beim Erdreich sind es L und K in `calc boden-terr(det)`. Die Eingaben der Bodenanschlüsse stehen nur in diesem Blatt. Die korrigierten Werte sind berechnete Ergebnisse.
- `Berechnung.pdf` dokumentiert die Summen und Zeilen. `Waermebrueckenbilanz.csv` enthält die Zelladressen, die vollständigen Positionslisten und die verglichenen Rohwerte. `Statik.json` enthält dieselbe Zuordnung unter `review.joints.balance`. Die Herleitung je Position steht in `Anschlusspruefung.csv`.
- `python tests/check_klimahaus_joint_balance.py ./A11/Berechnung --pdf` rekonstruiert die Zuordnung unabhängig aus Positionen und Eingabeplan. Für den Arch-Linux-Test kann `KIONOV_KH_DETAIL_TEST` zusätzlich zu `KIONOV_KH_RESIDENTIAL_TEST` auf die A11-Studie verweisen.

### Balkonhilfe der lokalen Vorlage

Unter **Eingabefelder → Balkonhilfe** lassen sich für B1 bis B4 das Bauteil, der Wandtyp und die Länge bearbeiten. **Alle Felder** zeigt auf dem Blatt `Konstruktionen` auch die sechs Türbezeichnungen E193 bis E198, die vier Balkonbezeichnungen E204 bis E207 und die vier zweiten Auswahllisten in Spalte H. Die zweite Auswahl wird in AN nicht verwendet. Einträge in G beziehen sich auf die ersten vier Bauteile der Vorlage. Ihre Eignung als Wand muss unabhängig von der Auswahlliste geprüft werden. Der Typ in AM kann leer bzw. 0, Stahlbeton oder Ziegelmauerwerk sein.

Die Vorlage 1.3.7 liest in AN den auf zwei Nachkommastellen gerundeten Wert aus Spalte I (c innen) der Bauteilübersicht. Der dort ausgewiesene U-Wert steht dagegen in Spalte G. Die Ansicht zeigt die beiden Quellzellen, den Lesewert sowie die Ergebnisse in J, K und K208. Bei aktiven Zeilen enthalten `Statik.json` und `Balkone.csv` die Werte, Formelfehler und den Stand der Eingaben je Zeile. Die Summe folgt auch bei fehlenden Angaben der Vorlage. Sie ist kein Nachweis des Wärmebrückenverlusts.

Die App übernimmt keine dieser Hilfsgrößen nach `WB-PT` oder ins Erdreich. Die Nachweisführung über [A.11](#gelöste-wärmebrücken-in-der-bilanz) bleibt separat. Das gleichnamige Blatt **Konstruktionen im XLSX-Export** dient den Bauteilaufbauten. Für die 26 zusätzlichen Eingaben der XLSM ist dort keine Zuordnung belegt. Im Vergleich zwischen Original und Rückimport bleiben ausschließlich die vier unveränderten werkseitigen numerischen Nullen AM204 bis AM207 außerhalb der früheren Feldzählung. Eine leere, fehlende oder veränderte Auswahl gegenüber einem Zahlenwert bleibt sichtbar.

Mit der [Vier-Personen-Studie](#wohnhaus-mit-bestätigter-höhenlage) lassen sich alle 26 Eingaben in A sowie eine unvollständige vierte Zeile in B nachstellen. Die Prüfung kontrolliert die Quellwerte und die unveränderte Jahres-, Monats- und Wärmebrückenbilanz. Sie läuft auch im Arch-Gast mit `--planning-residential`.

```text
python tests/check_klimahaus_balcony.py --preset Balkone.json
KIONOV-buildingphysics Wohnen.kionovbp --kh-settings Balkone.json --kh-static Balkonprobe
python tests/check_klimahaus_balcony.py --compare Wohnhaus Balkonprobe
```

### Gelöste Wärmebrücken in der Bilanz

In **Anforderungen → Details → Anschlüsse** nach fachlicher Feststellung die Option **Als gelöst bestätigt · Abzug nach A.11 prüfen** wählen. Das kann für einen ganzen Typ oder für eine einzelne Position erfolgen. Dann unter **Prüfergebnis** der entsprechenden Anforderung genau einen aktuellen PDF-Bericht beilegen und neu rechnen. Die App prüft die Zuordnung, den Geltungsbereich und die Prüfsumme. Sie kann weder den Inhalt des Berichts noch die baugleiche Ausführung bestätigen. Bei Änderungen an Modell und Nachweisdaten die Gültigkeit erneut prüfen.

Nach [Anlage 8, A.11](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=53) und [Allegato 8, A.11](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva-tecnica_nuovo-risanamento-esistente_allegato-8_it.pdf#page=52) prüft die App für den Abzug eine minimale innere Oberflächentemperatur von 17 °C. Bei nachgewiesener ausreichender mechanischer Lüftung kann die Grenze auf 12,6 °C sinken. Für Gold bleiben 17 °C maßgebend. Auch nach dem Abzug prüft die App die erreichte Klasse. Eine niedrigere zulässige Temperatur am Fensterbankanschluss, eine Ausnahme im Bestand oder ein aktives Heizsystem reichen jeweils allein für den Abzug nicht aus.

Die App verlangt einen bestätigten FEM-Nachweis mit passenden Randbedingungen. Außerhalb von Gold lässt sie auch den fachlich bestätigten Vergleich mit einer Katalogstelle oder einer vorhandenen Berechnung mit konkreter Temperatur zu. Die Vorgabe eines einzelnen PDFs und die Einschränkung auf FEM bei Gold sind vorsichtige Festlegungen dieser Anwendung. Katalogvergleich und inhaltliche Beurteilung bleiben zur Prüfung offen. Fehlen Beleg, Bezugszeile oder eindeutige Gebäudeklasse, bleibt der Verlust in der Ausgangsbilanz. Manuell belegte Tabellenbereiche werden nicht automatisch gekürzt.

**Temperaturen** und `A11.csv` zeigen je angefragter Position die Entscheidung, die Ausgangswerte und den Bezug zum Bericht. Die Rechnung summiert die verbleibenden Längen neu. Die Positionspläne zeigen weiterhin alle Anschlüsse. Im Detailblatt beziehen sich ψ und Länge auf den Zustand vor dem Abzug. Für die automatisierte Ablage dient `--kh-attachment B a11-<Kennung> Bericht.pdf`. Die Kennung ist der vollständige Typ- oder Positionsschlüssel aus der Prüfung.

In `Beispiel/KlimaHaus-Details.json` und `Beispiel/KlimaHaus-Waermebruecken.json` beziehen sich die regulären fiktiven FEM-Fälle auf −0,50 °C Außentemperatur. Ein absichtlich abweichender Fall prüft den Warnhinweis. Bei geänderten Klimadaten müssen die Randbedingungen eines vorhandenen Nachweises erneut geprüft werden.

`Beispiel/KlimaHaus-Waermebruecken.json` und `tests/check_klimahaus_a11.py` prüfen beide Varianten mit eigens erzeugten PDF-Testdateien. Diese sind keine fachlichen Belege. Mit `--negative` prüft der Test auch den Rückfall auf die Ausgangswerte bei fehlender Datei und veralteter Zuordnung. Mit `--verify <Projektmappe>/Berechnung` kontrolliert er zusätzlich die Lage- und Detailpläne sowie die abgelegten Berichte.

### Offene Eingaben bei Übergabe und Export

Eine offene Eingabe besitzt eine Projektkennung, eine Variantenposition und einen Namen. Vor der Übergabe prüft die App die ausgewählte Variante. In **ProCasaClima und XLSX** und **Excel-Abgleich** führt **Entwurf öffnen** zur noch ausstehenden Eingabe. Gespeicherte Daten können mit dem zuletzt übernommenen Stand verglichen werden. Eine neue Excel-Arbeitskopie, Einträge in ein leeres Launcher-Projekt, offizieller Export sowie das Zuordnen und Lösen von Referenzen sind für diese Variante erst nach Übernahme oder Verwerfen der offenen Änderungen verfügbar. Ein Entwurf in B lässt die Übergabe von A verfügbar.

Die vollständige Projektmappe und der Export der Berechnungen umfassen alle Varianten. Auch offene Änderungen der Lufträume, Nebenräume, Treppenräume, Gauben oder Bauteilkennwerte sind vor diesem Export abzuschließen. Bei der Rückkehr zur Raumzuordnung oder zum Treppenraum wird die betreffende Ansicht geöffnet.

Der ältere lokale Kostenrastertest prüft separat die frühere doppelte Höhenangabe und die aktuelle Modellübergabe. Der zur Testreihe gehörende Export enthält 262 m unter `Daten!C53`. Bei einem Gebäude auf der Bezugshöhe erwartet die aktuelle Rechnung in `G18` null. Nur die zeitlich passende Kontrollbelegung im Test verwendet den gespeicherten alten Unterschied. Der Vergleich der 1.964 zugeordneten Kostenfelder und die absichtlich fehlende Zuordnung für D22 bleiben erhalten. Die PV-Bezugsfläche J40 fehlt auch bei der historischen Belegung.

### Alle Anschlüsse einer Variante vorprüfen

Über **Jahresbilanz → Wärmebrücken** oder **Anforderungen → Details → Temperaturen** lässt sich **Alle 2D-Schnitte vorprüfen** starten. Die Vorprüfung verwendet den übernommenen Stand der gewählten Variante. Offene Eingaben im Bereich Anforderungen zuerst übernehmen oder verwerfen. Ein Abbruch lässt die Eingaben bestehen.

- **Unter Grenze** zeigt die größten Unterschreitungen zuerst. Die beiden Zahlen sind die tiefste innere Oberflächentemperatur und die jeweils geltende Mindesttemperatur in °C. Entscheidend für die Reihenfolge und die Prüfung sind die ungerundeten Werte.
- **Offen** führt fehlende Modelle, nicht konvergierte Netzvergleiche und Positionen ohne anwendbare Temperaturgrenze auf. **Alle** umfasst auch die Anschlüsse oberhalb der jeweiligen Grenze.
- **Offen** enthält auch Positionen, an denen die Temperatur im einen Netz den Grenzwert erreicht und im anderen unterschreitet. Die App zeigt beide Werte an. Der FEM-Bericht nennt den betroffenen Grenzwert und die Netztemperaturen. In `FEM.json` bleibt das betreffende Urteil `null`, in `FEM.csv` steht der Grund im Status. Der Zahlenwert und sein Abstand zur Grenze beziehen sich weiter auf das feine Netz. Die Konvergenz und die Bewertung eines Grenzwerts sind getrennte Aussagen.
- **Oberfläche** verwendet die Anforderung für die jeweilige Position. **Abzug A.11** prüft ausschließlich das Temperaturkriterium für einen möglichen Abzug. Dafür kann eine andere Grenze gelten. Die Vorprüfung ändert weder den ψ-Wert noch den Nachweisstatus.
- Eine Zeile öffnet die Temperaturkarte mit den Randbedingungen. **Zur 2D-Übersicht** führt zur gefilterten Liste zurück.
- **Sockel bearbeiten** springt von der Temperaturkarte direkt zu Gelände, Dämmung und Auflagern der zugeordneten Platte. An einer Türschwelle erscheint die Aktion nur, wenn beide Türenden auf derselben Bodenfläche derselben Zone liegen. **Einbau bearbeiten** öffnet die Profildaten der gewählten Tür oder des Fensters. Die Position zeigt dieselben Bauteilkürzel wie das Detailblatt. Die Suche findet auch die ursprünglichen Modellkennungen. Bei fehlenden Einbau- oder Sockelangaben führen die betroffenen Zeilen ebenfalls zu den Eingabefeldern.
- Ohne Änderung führt **Zurück zum 2D-Schnitt** direkt zur geöffneten Temperaturkarte. Der Listenfilter bleibt erhalten. Bei einem geänderten Entwurf führt der Rückweg zu den Angaben der Position. Für eine neue Temperaturprüfung die Änderungen zuerst übernehmen und prüfen oder verwerfen.

Projektmappe und Bildschirm verwenden [dieselbe Auswertung](src/klimahaus/static137/review/joint/numerical/series.rs). Gleiche Modelle einschließlich der Wärmeübergänge und Bezugslängen teilen eine Lösung. Die Lage, Nachweise und Grenzen bleiben je Position getrennt. Bis zu 64 MiB für die Temperaturfelder stehen während der Sitzung zur direkten Anzeige bereit. Bei größeren Modellen berechnet die App einzelne Karten bei Bedarf neu. Sie vergleicht vor jeder Wiederverwendung den Fingerabdruck des Schnitts. Ein Wechsel des Berechnungsstands verwirft die Übersicht.

### Einen Anschluss zweidimensional prüfen

Unter **Statik → Anforderungen → Details → Temperaturen** eine Position auswählen und **2D-Schnitt berechnen** drücken. Die Farben zeigen die Temperatur im Schnitt. Der Kreis markiert den kältesten Punkt der Innenoberfläche. Den Mauszeiger über ein Bauteil bewegen, um Temperatur und Ort abzulesen. Bei einem neuen Stand die Statik erneut rechnen.

Die Vorprüfung verwendet die Schichten im Modell, die Oberfläche aus der Anschlussprüfung und den kältesten Monat des Standorts. Sie unterstützt rechtwinklige Ecken, rechtwinklige Innenwandanschlüsse, durchlaufende Geschossdecken mit bündigen Außenwänden, Anschlüsse an flache und geneigte Dächer, Decken über Außenluft und Materialwechsel. Die App beschreibt die angenommene Fortführung der Schichten je Schnitt. Bei parallelen Baustoffen ist λ flächengewichtet. Tragende Stege, Dübel, Luftschichten und die konkrete Dämmlage am Knoten gesondert beurteilen.

Rechtwinklige Ecken dürfen zwei unterschiedliche Schichtfolgen und Wanddicken haben. Der Schnitt nimmt eine Gehrung zwischen Innen- und Außenecke an. Bei einer Verzahnung oder einem anderen Anschluss die Schichtführung im Ausführungsdetail prüfen. In der bearbeitbaren Ansicht von KIONOV.plan kann sich eine Schicht unter einem Millimeter die Abschlusslinie mit der benachbarten Schicht teilen. Dabei bleiben beide Schichtgrenzen und die Zuordnung in der ID-Datei erhalten.

Bei einer einspringenden Ecke kann die Innenwand in Verlängerung einer Außenwand liegen. Stimmen Achsen, Normalen, Geschoss, Lage und Höhe überein, zeichnet die App einen gemeinsamen Schnitt mit drei Schenkeln. Beispiel im Einbauprojekt sind J-0011 und J-0014 sowie im Obergeschoss J-0012 und J-0020. Beide Kennungen bleiben in der Liste. Bei gleichen Randbedingungen verweisen sie auf dasselbe Blatt in `FEM.pdf`. Der gemeinsame ψ-Wert darf je Schnitt nur einmal angesetzt werden. Nachweise für den früheren Schnitt mit zwei Schenkeln sind erneut zu prüfen.

Endet die Innenwand früher als die Ecke und stimmt das andere Ende überein, zeigt die App zwei Höhenbereiche. Im Beispiel **KlimaHaus R · F2 · A.11** reicht die Innenwand J-0020 von 3,330 bis 6,080 m. Die freie Ecke J-0012 setzt sich darüber bis 7,606 m in A bzw. 9,007 m in B fort. Für jeden Bereich gilt ein eigener Schnitt mit Verweis auf die andere Position. Die Linie in der Zeichnung behält ihre volle Länge. Den ψ-Wert des oberen Abschnitts nur auf die angegebene Teilhöhe beziehen und den Übergang am Ende der Innenwand dreidimensional prüfen.

Unter **KlimaHaus → Pläne → Details** zeigt die App an beiden Blättern Höhenbereich, Abschnittslänge und Modelllänge. **Mit Innenwand** und **Ohne Innenwand** öffnen den jeweils anderen Querschnitt. Zurück führt zum zuvor gewählten Blatt mit seinem Ausschnitt. Die zwei Zeilen am unteren Rand stehen auch im PDF, in der DXF-Datei und in KIONOV.plan. **Z** nennt die beiden Höhen, **L** die Länge des gezeigten Abschnitts. **MODELL** bezeichnet die gesamte Linie im Inventar. Die Geometrie der Teilhöhen ändert den Bezug für Nachweise und Fotos. Frühere Zuordnungen für die schematische Innenwand und die volle freie Ecke vor einer weiteren Verwendung prüfen.

Bei einem geneigten Dach zeigt die Karte drei Winkel. **Dach** ist die Dachneigung, **Linie** die Neigung der Anschlusslinie im Raum und **Schnitt** der Dachwinkel in der Ebene senkrecht zu dieser Linie. Bei 35° Dachneigung ergibt sich an der waagerechten Traufe ein Schnitt mit 35°. Am Ortgang steigt die Linie mit 35° und das Dach verläuft im Rechenschnitt waagerecht. Die Vorprüfung nimmt einen außen bündigen Abschluss an. Überstände, Befestigungen, Sparren und die Lage der Dämmung am Dachrand am Ausführungsdetail prüfen.

Für Öffnungen ohne Einbaudaten, Schwellen und Sockel ohne zugeordnete Gründungsplatte, weitere Erdreichfälle, unbeheizte Bereiche, Schnitte über den First, schräge Wandecken und Bekleidungen mit Hinterlüftung nennt die App die fehlenden Angaben. Eine unbeurteilte Position bleibt offen. Die Vorprüfung verändert weder den hinterlegten ψ-Wert noch die eingetragene Temperatur oder die Belege.

In der Projektmappe liegen unter `Berechnung/V01/FEM` bzw. `Berechnung/V02/FEM` die folgenden Dateien.

- `FEM.pdf` zeigt den Querschnitt, das Minimum, die Wärmeverluste, den Netzvergleich und die zugehörigen Positionen. Gleiche Rechenmodelle teilen ein Blatt.
- `FEM.csv` ordnet die Werte jeder Position zu. Die Grenze für die konkrete Baumaßnahme nach Abschnitt 4.1 oder 5.6 und die Voraussetzung für einen möglichen Bilanzabzug nach A.11 sind getrennt. Nur konvergierte Ergebnisse mit festgelegtem Vergleichswert zählen zum jeweiligen Vergleich.
- `FEM.json` enthält auch Geometrie, Materialien, Randbedingungen, Bezugslängen, Prüfsummen, beide Netzergebnisse und Gründe für offene Positionen.
- `FEM-Schnitte.csv` führt die geneigten Dächer und geteilten Höhenbereiche mit Positionskennung, Blatt, Winkeln, Höhen und zugehöriger Position auf. Die Tabelle entsteht nur bei solchen Schnitten.
- `FEM-Erdreich.csv` ergänzt bei F2 die Bodenkennwerte, die Klimarandbedingungen, den Wärmestrom am tiefen Rand und die Koordinaten der Randdämmung.

Die beiden numerischen Referenzfälle lassen sich auch ohne Projekt und ohne Excel ausführen. Für `--kh-fem-test` eine neue Ausgabedatei angeben. `tests/check_klimahaus_fem.py` prüft wahlweise diese Datei oder eine vollständige Projektmappe. Bei `--pdf` kontrolliert es zusätzlich die Blattzuordnung mit PyMuPDF. Die Einzelheiten stehen in [Verfahren.md](Verfahren.md#zweidimensionale-klimahaus-anschlüsse).

### Einbaulage für Fenster und Türen

Unter **Anforderungen → Details → Anschlüsse** nach der Öffnung suchen. Die Position und **Einbauschnitt für die 2D-Prüfung** auswählen. Für Sturz, Laibung, Brüstung und Türschwelle gibt es jeweils gemeinsame Angaben und Abweichungen für einzelne Öffnungen. Eine eigene Angabe für die Laibung gilt an beiden Seiten derselben Öffnung. Abweichende Seiten erfordern eine Einzelprüfung. Die Schaltfläche **Übernehmen und prüfen** aktualisiert die Positionen. Nach Änderungen frühere Nachweise und Fotos kontrollieren.

1. Quelle oder Annahme dokumentieren. Neue Einträge beginnen als Beispiel. Die Maße in Millimetern beziehen sich auf die Außenkante der Modellwand. In KIONOV.plan vorhandene Einbaumaße haben Vorrang. Die Laibungsdämmung schließt auch bei einer Rahmenüberdeckung von null die Montagefuge nach außen ab.
2. Wärmeleitfähigkeiten der Fuge und der Laibungsdämmung eintragen. Fenster liefern über das zugewiesene Produkt die sichtbare Breite und Uf. Für eine Tür die Rahmenbreite und den **Einzelwert Uf** des Rahmens angeben. Ud gilt für die gesamte Tür.
3. Unter **Temperaturen** den Schnitt berechnen. Ein Klick auf das Temperaturfeld wechselt zwischen Fuge und Gesamtschnitt. Angezeigt werden die kälteste Innenoberfläche, beide Seiten der Montagefuge und die rechnerische Temperatur des ungestörten Rahmens. Der [KlimaHaus-Katalog, Seite 9](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/klimahaus_bauteilkatalog_2023_web.pdf#page=9) unterscheidet Anschluss und freien Rahmen. Die Vorprüfung bestimmt keine Kataloggleichwertigkeit.

Die Planblätter, DXF-Zeichnungen und bearbeitbaren KIONOV.plan-Linien verwenden dieselbe Einbaugeometrie. Bei einem fehlenden Rahmenwert bleibt der betroffene Schnitt offen. Ein neues Detail oder ein geänderter Einbau erhält eine neue Zuordnung. Ein vorhandener Beleg für den früheren Stand darf erst nach Prüfung wieder zugeordnet werden.

`Beispiel/KlimaHaus-Einbau.json` enthält synthetische Angaben für A und B, mit einer eigenen Laibung an F-20. `tests/check_klimahaus_fem.py <Projektmappe> --openings --pdf` kontrolliert auch die Planmaße. Die Beispiele enthalten keine Produktfreigaben.

### Sockel und Türschwelle auf einer Gründungsplatte

1. Unter **Erdreich im Detail** die Gründungsplatte F2 mit dem passenden Bodenaufbau verknüpfen. Fläche, Außenumfang, Wandstärke und Bodenleitfähigkeit prüfen. Für eine vertikale Randdämmung die Dicke, die Tiefe ab Gelände und den Wärmedurchlasswiderstand gemeinsam angeben.
2. Unter **Anforderungen → Details → Anschlüsse** einen Sockel auswählen und **Sockelhöhe und Randdämmung** öffnen. Den Abstand vom fertigen Fußboden innen bis zum Gelände außen in Millimetern angeben. Die Angabe gilt für alle Anschlüsse desselben Aufbaus. Bei abweichenden Geländeabschnitten je einen eigenen Aufbau zuordnen. Quelle angeben und Annahmen als solche kennzeichnen.
3. In der bisherigen Darstellung liegt die Dämmung außen vor der Platte und endet am Gelände. Bei vollständig angegebenen Rn, dn und D lässt sich alternativ **Bündig bis zum Fertigfußboden dämmen** wählen. Nur für diese Schnittvariante ersetzt die Dämmung die äußersten dn Meter des Bodenaufbaus bis auf die Oberkante des fertigen Bodens. Die Tiefe D zählt in beiden Fällen ab Gelände. Die bündige Dämmung muss für dieses Modell mindestens bis zur Plattenunterkante reichen und Platz für die Wand und das Rahmenauflager lassen.
4. Für eine Schwelle müssen die Bodenanschlüsse an beiden Enden der Tür dieselbe Bodenfläche ergeben. An der Tür zusätzlich die Einbaulage, Uf, die sichtbare Rahmenhöhe und die Auflagerfuge ergänzen. Zuerst **Übernehmen und prüfen** wählen. Unter **Temperaturen** den Schnitt berechnen. Ein Klick auf das Temperaturfeld wechselt zwischen Detail und Gesamtschnitt.
5. Die Temperatur am Plattenrand und am Rahmen getrennt prüfen. Auflager, Verankerung, Abdichtung und Feuchteschutz müssen konstruktiv gelöst werden. Ein geänderter 2D-Schnitt aktualisiert die Positionen und das Detailblatt. Bestehende Nachweise zu anderen Geometrien gelten dafür nicht. Die 2D-Vorprüfung setzt keinen ψ-Wert in der Jahresrechnung ein.

Für den Vergleich dient `Beispiel/KlimaHaus-Sockel.json` mit 150 mm Abstand zwischen Gelände und Innenboden. In B reicht die 80 mm dicke Dämmung 800 mm ins Erdreich. Die Rahmenlage und die Fugen unterscheiden sich zwischen A und B. Die Temperaturdifferenz der Schwellen lässt sich daher nicht allein der Dämmung zuschreiben.

Für die folgenden zwei Prüfungen gilt Bozen auf 262 m, G18 = 0 m, Januar −0,50 °C und angenommene Bodentemperatur 6,25 °C. Die ältere Gegenprobe `only_the_buried_strip_changes` von 9,50 auf 10,06 °C beruht auf dem historischen Höhenfehler von 524 m. Sie bleibt für die Wiederholbarkeit erhalten.

Der Test `buried_strip_at_municipal_elevation` tauscht beim bisherigen Profil im identischen Netz nur das Material des unterirdischen Streifens gegen Erdreich aus. Mit dem Streifen steigt die Temperatur an der Türschwelle von 10,24 auf 10,80 °C. Dazu kommt in der zweiten Prüfung die Wirkung der geänderten Lage einschließlich der Strecke über Gelände.

Die Studie `--sockelrand` vergleicht den bisherigen A.11-Aufbau mit der bündigen Lage. A bleibt geometrisch unverändert. Bei B ersetzt ein durchgehender Streifen von 80 mm Breite und 950 mm Höhe den äußeren Plattenrand. Die ersten 150 mm liegen über Gelände. Der [Bauteilkatalog der Agentur](https://www.klimahaus.it/de/klimahaus-bauteil-katalog-nodi--10-1043.html) zeigt in A.9a und E.9a Anschlüsse mit anderen Aufbauten. Eine Gleichwertigkeit wird nicht vorausgesetzt.

| Schnitt in B | Außen ab Gelände | Bündig bis Fertigfußboden |
| --- | ---: | ---: |
| KH-10-025 · 2 Sockelstellen | 14,16 °C | 17,35 °C |
| KH-10-026 · 7 Sockelstellen | 14,83 °C | 17,81 °C |
| KH-10-027 · 3 Sockelstellen | 15,55 °C | 18,11 °C |
| KH-12-049 · Türschwelle | 10,80 °C | 15,69 °C |

Bei B liegen acht statt zwanzig Stellen unter 17 °C. Eine Ausnahmeregelung ist im Beispiel nicht belegt. Im Schnitt reichen Fliesen, Estrich und Trittschalldämmung weiterhin unter die Wand und die Schwelle. Ihre konstruktiven Auflager sind separat zu planen. Alle 120 Stellen von A und die übrigen 107 Stellen von B bleiben unverändert. Im Jahresergebnis gelten weiter die konservativen 293,850 W/K bei B. Die ergänzten Spalten in `FEM-Erdreich.csv` geben die beiden Eckpunkte von P in Metern an. Der Ursprung liegt an der Außenkante der Wand auf Höhe des Innenbodens. Die positive x-Achse zeigt ins Gebäude, die y-Achse nach oben.

Für die Gegenprobe eine eigene Studie mit `cargo run --release --example klimahaus_dach -- Wohnen.kionovbp Rand.kionovbp --sockelrand` erzeugen. Aus der Studie und aus der bisherigen `--a11`-Studie jeweils eine eigene Mappe erstellen. Mit `python tests/check_klimahaus_design_details.py Rand.kionovbp Rand --a11 --flush-against A11` die Stellen, Jahreswerte und Eingaben der beiden Mappen vergleichen. Unter Arch Linux nimmt `Linux/Offline-Test.py` mit `--planning --planning-edge` die synthetische Studie aus `KIONOV_KH_LOCAL_EDGE` zusätzlich in den Vergleich auf.

### Auflager unter Wand und Schwelle im F2-Schnitt

In **Anschlüsse → Sockelhöhe und Randdämmung → Auflager im Schnitt** für die Außenwand und die Türschwelle getrennt die Oberkante einer Bodenschicht wählen. Die Schichten zählen vom Erdreich nach innen. **Schichten durchlaufen lassen** erhält das bisherige Modell. Die Einstellung gilt für die Anschlüsse auf derselben Plattenrevision.

Für ein Auflager Material, Wärmeleitfähigkeit und Quelle angeben. Eine Entwurfsannahme ausdrücklich kennzeichnen. Mit **Übernehmen und prüfen** anwenden. Wenn sich der Aufbau oder seine Materialdaten ändern, die Bezugsschicht erneut wählen. Änderungen am Wandauflager lassen den Nachweis der Schwelle unberührt und umgekehrt. Bei der Schwelle bleiben das Rahmenprofil und die Fuge darüber gesonderte Eingaben.

Ab der gewählten Oberkante reichen die höheren Schichten bis an das Auflager T. Dessen Oberkante liegt auf Höhe des fertigen Bodens. Es erstreckt sich vom inneren Rand der bündigen Dämmung oder andernfalls von der Außenkante der Platte bis zur Innenseite von Wand oder Schwellenprofil. Die Unterseite folgt der Schichtgrenze. Temperatur- und Wärmeverlustrechnung, das PDF, DXF und KIONOV.plan verwenden denselben Querschnitt. `FEM-Erdreich.csv` ergänzt bei vorhandenen Auflagern die Schichtnummer, die zwei gegenüberliegenden Ecken und λ. `FEM.pdf` führt Abmessungen, Material und Herkunft je Schnitt auf.

Die Eingabe beschreibt nur den örtlichen Wärmefluss. Tragfähigkeit, Lastverteilung, Verankerung, Abdichtung und Feuchteschutz sind gesondert nachzuweisen. Das Auflager ändert weder den pauschalen A.11-Ansatz noch die in der Jahresrechnung angesetzte Bodenfläche oder die Materialmengen des gesamten Bodens. Die Schnitte sind Entwurfsvarianten.

Die Studie `--auflager` geht von `--sockelrand` aus. Bei B liegen über dem Stahlbeton B3 noch 25 mm Trittschalldämmung, 65 mm Estrich und 12 mm Fliesen. An ihrer Stelle stehen unter der Wand 280 × 102 mm mit λ = 0,15 W/(mK) und unter der Türschwelle 98 × 102 mm mit λ = 0,08 W/(mK). Beide Leitfähigkeiten sind frei gewählte Beispielwerte. Sie beschreiben kein bestimmtes Bauprodukt.

Bei gleicher bündiger Randdämmung steigen die niedrigsten Temperaturen in den drei Sockelschnitten von 17,35 auf 18,20 °C, von 17,81 auf 18,31 °C und von 18,11 auf 18,28 °C. Die Türschwelle steigt von 15,69 auf 16,35 °C. Sie liegt weiterhin unter der angesetzten Grenze von 17 °C. Vier Fensterbrüstungen, zwei seitliche Türanschlüsse und der Türsturz liegen ebenfalls darunter. Damit bleiben in B acht Stellen zu prüfen. Alle 120 Stellen von A und 107 Stellen von B sind unverändert. Der Heizbedarf von B bleibt bei 21.986,28 kWh im Jahr.

In getrennten Verzeichnissen je eine Projektmappe für `--sockelrand` und `--auflager` erzeugen. `python tests/check_klimahaus_design_details.py Auflager.kionovbp Auflager --a11 --support-against Rand` vergleicht alle 240 Positionen. Mit `python tests/check_klimahaus_fem.py Auflager --pdf` die Grenzen der Materialien und die Ausgabe prüfen. Unter Arch Linux `KIONOV_KH_LOCAL_SUPPORT` auf die neue Studie setzen und `Linux/Offline-Test.py` mit `--planning --planning-edge --planning-support` verwenden.

Das Beispiel `klimahaus_dach` erzeugt mit `--nur-decken` aus dem synthetischen Haus am Hof eine separate Arbeitskopie mit 330 mm starken Zwischendecken. Es passt den Estrich an die Geschosshöhen an und entfernt frühere Rechenergebnisse und Schallbelege für die geänderten Bauteile. Das Flachdach und die Bodenplatte bleiben unverändert.

`tests/check_klimahaus_fem.py <Projektmappe> --raft --pdf` prüft im Sockelbeispiel die Arbeitsblätter, die zwölf Bodenanschlüsse, die Türschwelle und die Schichtgrenzen in DXF und KIONOV.plan. Alle berechneten Temperaturen dienen der Vorprüfung. Ein vollständiger Rechenlauf kann zahlreiche Unterschreitungen enthalten. Der Nachweisfilter bezieht sich auf die dokumentierten Angaben.

## Feuchteschutz und WDVS

Unter **Anforderungen → Feuchte** die opaken Aufbauten der thermischen Hülle einordnen. Das Programm gruppiert gleiche Produkte je Randbedingung. Bei unterschiedlichen Aufbauten oder stark verschiedenen Randwerten getrennte Produkte anlegen. Unter **Aufbauten** die tatsächlich sanierte Innen- oder Kerndämmung sowie nicht belüftete Holzflachdächer im Neubau und bei betroffenen Sanierungen kennzeichnen. Von der Agentur zusätzlich verlangte Nachweise lassen sich einzeln vormerken. Für ein Wärmedämmverbundsystem (WDVS) Ausführungsbeleg und gegebenenfalls ETA vermerken. Die ETA ist eine Empfehlung. Der Verweis zur Verarbeitung ist klärungsbedürftig. [Anlage 8, 4.3 und 4.4](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=14) nennt UNI 15715, der [Bauteilkatalog, Seite 12](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/os21-37_klimahaus_bauteilkatalog_2023_web.pdf#page=12) verweist auf [UNI/TR 11715](https://store.uni.com/uni-tr-11715-2018). Die Anwendung erteilt keine automatische Freigabe.

Unter **Monatsklima** die Quelle für UNI 10349 und die Nutzung dokumentieren. Außentemperatur und relative Feuchte kommen aus den zwölf Standortmonaten von ProCasaClima. Beide Größen lassen sich für den Feuchteschutz unabhängig ersetzen. Für Erde oder Nebenräume die bauteilseitigen Randwerte gesondert angeben. Die Belegung in Büro oder Wohnung bestimmt das Innenklima aus der Standorttemperatur gemäß den [vereinfachten Profilen](https://www.physibel.be/uploads/knowledge_bases/document/84/F2-Climate_classes_EN_ISO_13788.pdf?t=1758548140). Für andere Nutzungen sind eigene Innenwerte je Monat erforderlich. Beim Anlegen einer eigenen Reihe die angezeigten Ausgangswerte für jeden Monat prüfen und anpassen.

Unter **Monatsbilanz** den Aufbau, gegebenenfalls den Materialpfad und einen Monat wählen. Der Balken zeigt den Tauwasservorrat am Monatsende in g/m². Das Profil darunter zeigt Dampfdruck und Sättigungsdruck in Pa über die Dicke von außen nach innen. Der Startmonat liegt am Beginn der Kondensationsperiode. Bereits feuchte Ebenen können höchstens ihre gespeicherte Menge abgeben. Bei parallelen Materialien wird jeder Pfad separat beurteilt. Die günstigere Schichtfolge kann eine unvollständige Rücktrocknung in einer anderen nicht ausgleichen.

Die lokale Diffusionsrechnung orientiert sich an [D.2 der Richtlinie](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=64) und [UNI EN ISO 13788](https://store.uni.com/p/UNI21012447/uni-en-iso-137882013-228392/UNI21012447_EIT). Für die Vorprüfung gilt ein Maximum unter dem zulässigen Wert und vollständige Rücktrocknung innerhalb eines Jahres. Den Wert des nationalen Anhangs prüfen und gegebenenfalls im Aufbau reduzieren. Der voreingestellte obere Wert beträgt [500 g/m²](https://www.anit.it/aggiornamenti-legislativi/condensazione-la-legge-la-faq-3-11.html). Feuchteabhängige Materialdaten, Flüssigtransport, Konvektion und hygroskopische Speicherung müssen vernachlässigbar sein. Bei relevantem Einfluss, belüfteten Schichten, seitlichem Feuchtetransport oder negativem Ergebnis ist eine ergänzende Fachprüfung erforderlich. Eine externe instationäre Berechnung kann gemäß D.3 und D.4 dokumentiert werden. Die App führt diese Simulation nicht aus.

Der Arbeitsbericht enthält je berechnetem Pfad zwölf Monate und das Druckprofil im Monat mit dem größten Vorrat. `Feuchteschutz.csv`, `Tauwasser.csv`, `Dampfdruck.csv` und `Statik.json` enthalten Zuordnung, Monatsbilanzen und Rechenknoten. Beim Abgleich mit Excel werden 24 klimatische Eingangswerte geprüft. Die Tauwasserbilanz ist eine eigenständige Zusatzrechnung.

[Der separate Prüffall](Beispiel/KlimaHaus-Feuchte.json) variiert Sanierung und Belegung am synthetischen Haus. Auf 262 m erreicht das Dach in A 2,58 g/m² Tauwasser. Die beiden Schichtpfade des Holzflachdachs in B erreichen 30,26 und 51,62 g/m². Alle drei Pfade trocknen im Rechenjahr aus. B bleibt wegen der zwei Pfade und der zusätzlichen Einflüsse fachlich zu prüfen. Bei der früher verwendeten Höhe von 524 m lagen die Spitzenwerte in A bei 3,69 g/m² und im zweiten Pfad von B bei 60,91 g/m². In diesem zweiten Pfad verblieben Ende September 4,85 g/m². Diese Werte betreffen ausschließlich die genannten Testannahmen. `python tests/check_klimahaus_moisture.py <Ordner-der-Berechnung>` prüft das Druckprofil über alle möglichen Verbindungsgeraden und bilanziert die Feuchtemengen unabhängig nach.

## Sommerlicher Wärmeschutz für Wände und Dach

Unter **KlimaHaus → Statik → Anforderungen → Sonnenschutz → Wände und Dach** eine Fläche wählen. **Besonnung** erfasst die direkte Einstrahlung und bei KlimaHaus R den Sanierungsumfang. Die fünf optionalen Größen für Absorption, Emission und Verschattung ändern die Bilanz dieser Fläche. Sie ersetzen die Angaben zur direkten Besonnung nicht. Bei einer geneigten Dachfläche werden beide Dachseiten getrennt über ihren Winkel im Plan zugeordnet.

**Kennwerte** zeigt die Werte aus dem zugeordneten Aufbaublatt. Die Software berechnet diese aus den Schichten des jeweiligen Aufbaus. Grundlage für die Beurteilung ist [Anlage 8, Tabelle 6 und Abschnitt 5.4.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=15).

| Klimazone | Phasenverschiebung | Abschwächung über 24 h | Innere Admittanz Y11 |
|---|---|---|---|
| A bis D | mindestens 12 h | höchstens 0,30 | mindestens 2,0 W/(m²K) |
| E und F bis 4.000 Kd | mindestens 9 h | keine Grenze in Tabelle 6 | keine Grenze in Tabelle 6 |
| F über 4.000 Kd | Ausnahme prüfen | – | – |

Unterschreitet Y11 die Grenze, sind ein Kühlsystem und die vollständige Deckung des Kühlbedarfs zu belegen. Die anderen Anforderungen bleiben bestehen. Die rechnerische Deckung ist eine Projektangabe. Bei unbekannter Exposition zeigt die Vorprüfung, ob der Aufbau auch unter direkter Sonneneinstrahlung ausreicht. Ein unzureichender Aufbau wird bei ungeklärtem Eingriff oder ungeklärter Besonnung zur Prüfung vorgemerkt.

`Aufbauten.csv` enthält je Aufbau U, innere und äußere Wärmekapazität, periodischen Wärmedurchgang Y12, Phasenverschiebung, innere Admittanz Y11 und Abschwächung. `Sommerbauteile.csv` ergänzt je Wand oder Dachfläche die Lage, Fläche, Eingabefaktoren und den Prüfumfang. Beim Vergleich mit ProCasaClima werden die Zellen Z19 bis Z25 des jeweiligen Aufbaublatts und die vier Glas- und Sonnenschutzwerte jedes Modellfensters einzeln geprüft.

`Beispiel/KlimaHaus-Sommer.json` rechnet dieselbe Geometrie probeweise in Agrigento. Der Standort in der lokalen Stundenrechnung bleibt unverändert. Der Vergleich mit Tabelle 6 ist hier eine technische Orientierung. Für diesen Rechenort wird keine Südtiroler Einreichprüfung ausgegeben.

## Sonnenschutz je Fenster

Unter **KlimaHaus → Statik → Anforderungen → Sonnenschutz** ein Außenfenster anhand seiner F-Nummer und des zugehörigen Raums wählen. Bei kleiner Fensterbreite heißt der Reiter **Sonne**. Die Prüfung folgt [Anlage 8, Abschnitte 4.5, 5.3 und 5.5](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=15) und [Anhang A.12](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=54).

- **System** unterscheidet den außenliegenden, den innenliegenden und den integrierten beweglichen Sonnenschutz, feste bzw. filternde Systeme sowie die Verschattung durch das Gebäude. Die Produktliste stammt aus der lokal verwendeten Vorlage. Der angegebene gtot ist der gemeinsame Wert aus Verglasung und geschlossenem Schutz. Bei einem festen System ersetzt er den g-Wert im Fensterblatt für die betreffenden Fenster. Der Glasaufbau im Projekt bleibt erhalten. Sind mehrere g-Werte nötig, werden dafür getrennte Glastypen angelegt. Rahmen, Abstandhalter und EPD behalten ihre Zuordnung. In 1.3.7 sind höchstens sechs Glastypen möglich.
- **Überstände** enthält die vereinfachte oder detaillierte Berechnung für das Gebäude. Tiefe und lichten Abstand vom Rand der Öffnung in Metern eintragen. Links und rechts beziehen sich im Plan auf den Blick nach draußen. Für die Winterprüfung zählt der Abstand zur Fenstermitte. Bei Verhältnissen über 2 wird die Verglasung als verschattet erfasst. Nordwest, Nord und Nordost sind vom Verhältnis ausgenommen. Fest montierte Systeme werden nach A.12 als verschattet erfasst. Für die Anrechnung einer Auskragung ist ein detaillierter Nachweis ohne fremde Hindernisse vorgesehen.
- **Fensterwerte** trennt den g-Wert des Glases, den geschlossenen Sonnenschutz und die beiden saisonalen Ergebnisse. Für den außenliegenden beweglichen Schutz gilt 0,10, für integrierte Systeme 0,20 und für feste Systeme und Auskragungen 0,22. Für unzugängliche Lamellen sind zusätzlich Scheiben, Beschichtungen, Abstandhalter, Reflexion, Prüfung und Überwachung anzugeben. Die Quellen und Bescheinigungen sind fachlich zu prüfen.

Der sensible Kühlbedarf am Standort wird für Wohngebäude und Schulen mit 15 kWh/(m²a), für andere eindeutige Nichtwohnnutzungen mit 20 kWh/(m²a) verglichen. Mischnutzungen bleiben offen. Die Heizgradtage werden aus der ausgewählten Zeile für Südtirol bzw. Friaul bei passendem Ortsnamen gelesen, sonst über die Messwerte eingetragen. Widersprüche bei Klimaangaben verhindern die automatische Zuordnung der Ausnahme oberhalb 4.000 Kd.

### Sommerergebnis der Vorlage und Grenzwert der Richtlinie

Das Feld **Sommer · Vorlage G16** gibt das berechnete Ergebnis des Blatts `Zusamm-riepilogo` wieder. Die Gleichheit mit Excel bestätigt diesen Feldwert. Die fachliche Prüfung wertet den standortbezogenen Kühlbedarf `KB+Entf-Qc+deum!J45` nach [Anlage 8, Abschnitt 4.5.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=15) und für KlimaHaus R nach [Abschnitt 5.3](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=20) gesondert aus.

| Wohnbeispiel | G16 im Original | J45 in kWh/(m²a) | Grenzwert der Richtlinie | Projektprüfung |
| --- | --- | ---: | ---: | --- |
| A | Non soddisfatto | 30 | 15 | überschritten |
| B | Soddisfatto | 16 | 15 | überschritten |

Bei B stimmen Excel und die lokale Auswertung in **beiden** Zellen überein. Das Programm meldet in G16 „erfüllt“, obwohl der Grenzwert nach Anlage 8 überschritten ist. Die im Beispiel angesetzten Außenjalousien belegen die Ausnahme noch nicht. In **Statik → Jahresbilanz → Sommer** öffnet sich die Einzelprüfung mit Quelle, Belegen und dem direkten Weg zum Sonnenschutz. Dort den wirksamen Schutz an allen betroffenen Glasflächen außer Nord belegen. Eine Ausnahme wegen Schutzmaßnahmen oder mehr als 4.000 Heizgradtagen wird als eigener Prüfstatus angezeigt. Die Rechenklasse bleibt davon getrennt.

Die erste Seite von `Berechnung.pdf` nennt die beiden Bewertungen. `Regelpruefung.csv` vergleicht den Rechenwert mit dem Grenzwert und enthält die Fundstelle. Für den verknüpften Wohnfall prüft `python tests/check_klimahaus_cooling.py Wohnjahr/Berechnung --home --with-cache --pdf` die Zahlen und Texte gegen die zwei gespeicherten Excel-Vergleiche. Für den lokalen Paketfall ohne Referenzen entfällt `--with-cache`.

Für KlimaHaus R wird der Fenstertausch einzeln angegeben. Eine Bauauflage oder ein unverändertes Fenster hebt die Kühlprüfung für das gesamte Gebäude nicht auf. Bei zu hohem Kühlbedarf ist ein alternativer Nachweis über alle nicht nach Norden gerichteten Glasflächen möglich. Dafür muss die vollständige Erfassung einschließlich allfälliger Sonderverglasungen bestätigt sein. Das allgemeine Merkmal zum Sonnenschutz genügt dafür nicht. Die Ausnahme bleibt prüfpflichtig. Dachfenster und Glasfassaden ohne Modellöffnungen sind gesondert zu behandeln.

`Beispiel/KlimaHaus-Sonnenschutz.json` enthält zwei synthetische Varianten. Bei 262 m Seehöhe und G18 = 0 m bestätigen die lokale Rechnung und die schreibgeschützte Neuberechnung in Excel einen spezifischen Kühlbedarf von 21 und 23 kWh/(m²a). Mit dem früheren Zuschlag von 262 m waren es 17 und 18 kWh/(m²a). Bei der Einzelprüfung erfüllen in A vier und in B eines von jeweils neun betroffenen Fenstern die Anforderungen. Das Dossier enthält `Sonnenschutz.csv` mit System, Prüfgrund und saisonalen Werten und das Blatt **KH-20** je Geschoss als PDF, DXF und KIONOV.plan. Der Plan zeigt den überdeckten Abschnitt der Öffnung. Die Gesamtbreite eines Balkons ist aus der Tiefe allein nicht ableitbar. Der Abgleich mit der berechneten XLSM umfasst je erfasstem Fenster vier zusätzliche Ergebniszellen. Der XLSX-Datenaustausch weist alle nicht zugeordneten Detailfelder separat aus.

## Luftdichtheit, Neubau und KlimaHaus R

Unter **KlimaHaus → Statik → Anforderungen → BDT** werden die Messungen je Wohneinheit erfasst. Maßgeblich sind [Anlage 8, Abschnitte 4.6 und 5.7](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=17) und die [KlimaHaus-Kriterien für Luftdichtheitsmessungen, Version 2.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/08042025_direttiva-bdt-_bdt-richtlinie21_signed_signed.pdf#page=5).

1. In **Umfang und Mittelwert** die Angaben zum Dachgeschoss, zur Messfachkraft und zur Kalibrierung ergänzen. Bei bis zu 5, 10, 15, 22 und über 22 Wohnungen sind mindestens 1, 2, 3, 4 bzw. 5 verschiedene Einheiten zu messen. Gibt es Dachgeschosswohnungen, gehört mindestens eine davon zur Stichprobe. Eine gemeinsame Messung setzt Leckagen zwischen Wohnungen und die vorherige Zustimmung der Agentur voraus.
2. Unter **Blower-Door-Messungen** für jede Einheit die Räume wählen. Das Prüfvolumen kommt vom Messtechniker und schließt innere Trennwände und Installationsebenen ein. Beheiztes Volumen und Lüftungsvolumen bleiben davon unabhängig.
3. Den Unterdruckwert n50 aus dem Bericht oder den Leckagestrom bei 50 Pa eingeben. Aus dem Strom in m³/h und dem Prüfvolumen in m³ berechnet sich n50 in 1/h. Bei beiden Angaben prüft die Software eine Rundungsdifferenz bis 0,005 1/h. Das ist eine Plausibilitätskontrolle. Grenzfälle, deren Einstufung von der Rundung abhängt, müssen geprüft werden. Der Überdruckwert bleibt separat.
4. Verfahren 1 beschreibt den Nutzungszustand. Für Verfahren 2 die Überschreitung beim ersten Versuch oder die technische Begründung und die Dokumentation ergänzen. Eine Messung nach Verfahren 3 kann dokumentiert werden. Solange sie Teil der Reihe ist, steht kein übertragbarer Mittelwert zur Verfügung.
5. **Messreihe als Eingabe für n50 nutzen** überträgt den arithmetischen Mittelwert nach F28. Ein manuell gesetzter Wert hat Vorrang. Nach dem Berechnen F28 und den wirksamen Wert I28 vergleichen. Ein berechenbarer Mittelwert allein belegt weder die Gültigkeit des Verfahrens noch die Vollständigkeit der Stichprobe.

Für neue Wohngebäude gilt 1,5 1/h, für Gold 0,6 1/h. Die Toleranz bis +0,1 1/h wird als Ausnahme ausgewiesen. Für KlimaHaus R gilt 3,0 1/h. Eine neue Wohnung im sanierten Haus muss zusätzlich 1,5 1/h einhalten. Bei genau einer bestehenden und einer neuen Wohnung werden beide gemessen. Bei einem freiwilligen Test außerhalb dieses Anwendungsbereichs bleibt der Grenzwert offen.

`Beispiel/KlimaHaus-Luftdichtheit.json` enthält erfundene Messungen. In Variante A erfüllen 2,8 und 1,6 1/h im Mittel mit 2,2 1/h die Vorgabe für R. Die neue Wohnung überschreitet ihre Einzelgrenze. In B ist Verfahren 3 ausgewählt. Die Auswertung liegt in `Luftdichtheit.csv`. Blatt **KH-19** ordnet die Räume mit Kennungen wie `B1-R3` der Messung zu. PDF, DXF und KIONOV.plan verwenden dieselben Kennungen. Unterschrift, Fotos, Leckagendokumentation, Qualifikation und Anhänge A und B sind anhand der Originalunterlagen zu prüfen.

### Innenmaß der Messeinheit im Plan

**Innenmaß im Plan** zeigt zu jeder Messung die Grundfläche und lichte Höhe je Geschoss. Die orange Linie auf KH-19 folgt den Innenseiten der Wände, die den gewählten Raumbereich begrenzen. Zwischenwände im Bereich zählen mit, Deckenstärken bleiben außen vor. Die ausgewählten Räume müssen je Geschoss eine eindeutige geschlossene Kontur auf einer Ebene bilden. Bei veralteten Wandachsen, Lücken, Schrägen oder unterschiedlichen Höhen nennt die App den Prüfbedarf und lässt das Volumen offen. Messgrenze, Treppenöffnungen und Installationsebenen vor Ort prüfen.

Die Spalte **Messbericht − Plan** zeigt die Differenz in m³ ohne Gut- oder Schlechtbewertung. Der Planwert bleibt von der Eingabe für n₅₀ getrennt. Das Beispiel mit zwei Geschossen hat je 80,9296 m² und lichte Höhen von 3,00 und 2,75 m. Zusammen sind das 465,3452 m³, einschließlich Zwischenwänden. Das energetische Raumvolumen beträgt 439,6031 m³. Die frei erfundenen Prüfvolumina von 200 und 100 m³ für A und 200 m³ für B weichen absichtlich ab.

In `Luftdichtheit-Plan.csv` stehen die Geschosse einzeln. In `Statik.json` enthält `review.pressure.measurements[].plan` die Konturen. DXF und KIONOV.plan führen die Linien auf der Ebene `KH-BDT-IN`. So lässt sich das zweigeschossige Wohnbeispiel mit dem Testdatensatz prüfen.

```powershell
& $bp $projekt --kh-settings Beispiel/KlimaHaus-Luftdichtheit.json --kh-dossier ./Drucktest
python tests/check_klimahaus_pressure_plan.py ./Drucktest/Berechnung ./Drucktest/Plaene
```

Der Linux-Test prüft auch die Volumina und die Zeichnungen. Mit `KIONOV_KH_RESIDENTIAL_TEST` als Pfad zum Ordner mit `Aussen.kionovbp` und `Entwurf.kionovbp` prüft er zusätzlich die beiden Wohnstudien.

## Schallschutz für Nature

Unter **KlimaHaus → Statik → Anforderungen → Schall** gelten die Nutzung des Projekts und die Tabellen 11 und 12 der [Nature-Richtlinie 2026](https://www.klimahaus.it/de/technische-richtlinie-klimahaus-nature-2026--10-1367.html), Seiten 20–22. Die Raumakustik im eigenen Modul dient einem anderen Zweck. Für die Zertifizierung braucht es Messungen am Gebäude.

1. In **Umfang und Bericht** die Fassadenaufbauten und die gemeinsamen oder außenliegenden Anlagen einzeln erfassen. Bei Einfamilienhäusern angeben, ob das Haus freistehend ist. Reihenhäuser werden als angebaut behandelt.
2. Unter **Messungen** den Empfangsraum, die Quelle und den Messwert eintragen. Zuordnungen aus **Raumluft** haben Vorrang. Die Messbedingungen je Prüfung angeben. Bei Wohneinheiten sind der Schlafbereich, die Stellung von Verdunkelung und Lüftungsöffnungen und die Trennung von anderen Wohneinheiten relevant.
3. **Übernehmen und prüfen** wählen. Unter **Prüfergebnis** die Messwerte und die räumliche Abdeckung kontrollieren. Bei freistehenden Einfamilienhäusern genügt die Fassadenmessung im Schlafbereich. In den übrigen Fällen prüft die App die Aufbauten, die gemeinsamen Quellen und die Messreihen je Geschoss. Bei baulich fehlenden Trennelementen oder Quellen die Anwendbarkeit fachlich klären. Ein Einzelwert unter **Messwerte** wird ohne zugehörigen Messort nur orientierend bewertet.
4. Die unterzeichnete Messtabelle unter **Bauakustische Messungen vor Ort und Ergebnistabelle** zuordnen. In `Schallmessungen.csv` stehen die Werte, die Messorte und offene Angaben. Grenzwertprüfung und räumliche Zuordnung sind getrennte Ergebnisse.

Bei Hotels und Einrichtungen der Krankenpflege steht in Tabelle 12 auch in der [italienischen Fassung](https://www.agenziacasaclima.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/direttiva_tecnica_casaclima_nature_2026_it.pdf#page=21) für den Trittschall ≥ 53 dB. Das Vergleichszeichen bleibt bis zur Klärung durch die Agentur offen. Bei gemischter Wohn- und Büronutzung die Gebäudeteile getrennt beurteilen. Die [Testmessungen](Beispiel/KlimaHaus-Schall.json) sind fiktiv.

## Gespeicherte XLSM nachrechnen

Unter **KlimaHaus → Statik → Prüfung und Übergabe → XLSM nachrechnen** lässt sich eine gespeicherte ProCasaClima-Projektmappe unabhängig vom geöffneten Gebäudemodell prüfen. Unter Windows steht zusätzlich **Projektmappe wählen** zur Verfügung. Unter Linux den Dateipfad einfügen. Dann **Jetzt nachrechnen** wählen. Die lokale leere Vorlage und das gespeicherte Projekt müssen zur Version 1.3.7 gehören.

Die Nachrechnung liest die Eingaben an den zulässigen Adressen der leeren Vorlage. Sie wertet die Formeln der Vorlage selbst aus. In der Projektmappe gespeicherte Formelergebnisse dienen ausschließlich dem Vergleich. Eine Formel anstelle eines Eingabewerts führt zum Abbruch. Auch leere Eingaben und Fehlerwerte können abhängige Ergebnisse verändern. Unter **Quelle** sind die gegenüber der Vorlage geleerten Vorgaben und die Fehlerwerte mit Zelladressen aufgeführt. Eine geleerte Vorgabe kann beabsichtigt sein.

- **Kennwerte** und **Monate** zeigen die lokale Rechnung und den gespeicherten Stand nebeneinander. Ein Klick öffnet den Einzelwert mit Einheit und Zelladresse. **Nur Auffälligkeiten** schließt übereinstimmende Fehler ein. Gerundete Anzeigen können gleich aussehen. Für den Vergleich gelten die ungerundeten Werte.
- **Zellen** zeigt für jedes geprüfte Blatt die Zahl der berechneten Formeln, übereinstimmende Fehler und Abweichungen. Bei der Vergleichsvorlage sind es insgesamt 811.598 Formelzellen. Der Umfang entspricht der Zellprüfung beim Rückimport. Die Auswertung erfasst keine dynamische Simulation und prüft keine Makros.
- **Bericht sichern** schreibt `Nachrechnung.pdf`, `Kennwerte.csv`, `Zellvergleich.csv`, `Zellabweichungen.csv` und `Nachrechnung.json` in einen neuen lokalen Ordner. **Bericht öffnen** zeigt den Ordner. Die Prüfsummen von Vorlage und Projekt werden vor dem Speichern erneut kontrolliert.
- **Zurück zum Modell** führt zur Jahresbilanz. Eine eigene XLSM lässt sich damit prüfen, auch wenn sie zu keiner aktuellen Variante gehört. Weder A noch B erhält dadurch Eingaben oder eine Excel-Referenz. Die Zuordnung zum Gebäudemodell erfordert den gesonderten **Excel-Abgleich**. Planableitung und Nachweise nach Anlage 8 setzen passende Modelldaten voraus.

Unter beiden Betriebssystemen geht das auch ohne Oberfläche.

```text
kionov-buildingphysics --kh-recalculate-xlsm Projekt.xlsm NeuerOrdner --kh-template Vorlage.xlsm --de
```

`--it` wählt Italienisch. Bei eingerichteter leerer Vorlage kann `--kh-template` entfallen. Die Kommandozeile akzeptiert in diesem Modus weder ein Gebäudemodell noch `--save`. Sie schreibt nur in einen neuen Zielordner. Erfolgreicher Programmabschluss bedeutet, dass der Bericht erstellt wurde. Abweichungen und unvollständige Angaben stehen im Bericht.

### Was ein übereinstimmendes Ergebnis bedeutet

Der Vergleich zeigt, ob die vorliegenden Eingaben mit der lokalen Vorlage die gespeicherten Ergebnisse ergeben. Die App startet dafür weder Excel noch Makros. Es findet keine neue Berechnung in ProCasaClima statt. Ein identischer Excel-Fehler liefert keinen verwendbaren Kennwert. Die Prüfung umfasst weder die Echtheit der Mappe noch die Richtigkeit der Eingaben oder eine Freigabe zur Einreichung.

Auch ein verlustbehafteter Rückimport kann in sich stimmig sein. In den geprüften Rückimporten wurden unter anderem vier Fenstervorgaben geleert. Für die Vollständigkeit des Datenaustauschs sind das Original, die exportierte XLSX und das importierte Projekt gemeinsam zu prüfen.

[Der unabhängige Test](tests/check_klimahaus_workbook.py) liest die gespeicherten XML-Werte der 82 Kennwerte und 72 Monatswerte aus der Projektmappe und prüft CSV, JSON, die Blattsummen und optional das PDF. Zusätzlich zählt er die Formelmarkierungen im Arbeitsblatt-XML und vergleicht Namen, Blattfolge, Tabellen und Datumssystem beider Dateien. Mit `--roundtrip` lassen sich beide Seiten zusätzlich dem vorhandenen Importvergleich zuordnen. In [Linux/Offline-Test.py](Linux/Offline-Test.py) ergänzt `--planning-workbook home` den isolierten Test `--planning` um beide Originale und beide Rückimporte. Für die anderen synthetischen Fälle denselben Schalter mit `height`, `nature` oder `r` wiederholen.

## Rückprüfung eines offiziellen XLSX-Imports

**Für eine neue Übergabe mit Kosten** im Originalprojekt unter Windows mit **Abgleichen und in Excel exportieren** die Funktion **ESPORTA** aufrufen. In **KlimaHaus → Statik → Rückimport prüfen → Importweg prüfen** diese XLSX auswählen. Bei wenig Platz heißen die Reiter **Importweg**, **Vergleichen**, **Sichern** und **Nachrechnen**. Die Dateiprüfung läuft unter Windows und Linux lokal mit der Vorlage 1.3.7. Sie zeigt den Projektnamen, das Format, die belegten Kostenfelder, den Marktzins, die bebaute Fläche für PV, die öffentliche Nutzung und bekannte Fehlerwerte an. „Fehlt“ beschreibt die XLSX. Der ursprüngliche Wert kann im Projekt vorhanden sein.

1. Bei **Excel · 17 Blätter** mit dem offiziellen Launcher ein neues leeres Projekt anlegen und in Excel aktivieren. Das Original und den Export aufbewahren. AutoSpeichern muss für die Zielmappe aus sein.
2. Unter Windows **Offenes leeres Projekt · XLSM** wählen. **IMPORTA in Excel starten** ruft die Projektfunktion über die hinterlegte Schaltfläche auf. Excel muss für die Zielmappe eine VBA-Signatur melden. Die Gültigkeit beurteilt der Benutzer in Excel. Im sichtbaren Excel-Dialog genau die zuvor geprüfte XLSX auswählen. Der Dialog gehört ProCasaClima. Die App kann die dort angeklickte Datei nur anhand des resultierenden Projektstands überprüfen.
3. Die App liest die direkt zugeordneten Werte aus der offenen Zielmappe zurück, einschließlich Null und Nein. Bei einer Abweichung die Mappe ohne Speichern verwerfen und ein leeres Projekt verwenden. Der offizielle Import kann das Ziel bereits verändert haben. Die App speichert es nicht. Ein erfolgreicher Feldvergleich ersetzt die Prüfung der Ergebnisse nicht.
4. Das Ergebnis in Excel kontrollieren, berechnen und speichern. Unter **Original und Import** die Ausgangs-XLSM, die XLSX und die neu gespeicherte XLSM vergleichen. Für die lokale Nachrechnung mit der XLSX zuvor unter **Begleitdatei sichern** die passende Datei aus dem Original und dem Export erzeugen.

Bei **Launcher · 16 Blätter** wird IMPORTA nicht angeboten. Für die Übergabe mit Kosten das ursprüngliche Projekt mit ESPORTA neu exportieren. Eine 16-Blatt-Datei lässt sich weiter prüfen und zusammen mit der passenden Begleitdatei nachrechnen. Bereits ausgeführte Launcher-Importe lassen sich mit dem Original vergleichen. Die Zahlen zu beiden Verfahren stehen im [Vergleich der vier Importwege](#vier-importwege-mit-ausgefüllter-wirtschaftlichkeit).

Die Befehle `--kh-check-import-source Export.xlsx NeuerOrdner` und `--kh-open-import-source Export.xlsx` prüfen lokal bzw. öffnen die Auswahl mit einem vorgeprüften Export. Beide unterstützen `--kh-template Vorlage.xlsm` sowie `--de` oder `--it`. Der erste Befehl erzeugt ausschließlich `Importquelle.json`. Die Angabe `excel_import` kennzeichnet das passende Dateiformat. Sie bestätigt weder die Herkunft der XLSX noch die Vollständigkeit des Projekts. Keiner der beiden Befehle startet selbstständig Excel.

### Bodenplatte F2 und Mobilität prüfen

Bei einer detailliert erfassten Bodenplatte kann ein mit **ESPORTA** erzeugter Excel-Export alle Kosten enthalten und dennoch nach **IMPORTA** zu einem anderen Jahresbedarf führen. Im Beispiel Haus am Hof fehlen im Export die beiden Bodenkennwerte und die Bezeichnung der Platte. Den ψ-Wert und die Länge überträgt ESPORTA. Erst beim Einlesen mit IMPORTA gehen die beiden Werte verloren.

1. Im berechneten ProCasaClima-Projekt speichern und **ESPORTA** in Excel ausführen. Für jede Variante die eigene XLSM und die XLSX mit 17 Blättern aufbewahren. Das Ziel ist ein neues, leeres Projekt aus dem Launcher derselben Version.
2. Unter **Statik → Rückimport prüfen → Importweg prüfen** die XLSX wählen. Für die erkannte Bodenplatte unter Windows **Bodenplatte, Klima und Texte abgleichen** wählen und die ursprüngliche XLSM angeben. Die Vorschau nennt die betroffenen Felder, Werte und Quellen.
3. Das leere Projekt in Excel öffnen und als Ziel auswählen. Mit **IMPORTA mit Originalabgleich** den Dialog von ProCasaClima starten und darin genau diese XLSX auswählen. Den Abschluss abwarten. Die App speichert die Arbeitsmappe nicht.
4. Nach erfolgreicher Prüfung in Excel speichern. Unter **Original und Import** die gespeicherte Datei kontrollieren. Unter **Zwei Importe vergleichen** beide Dateigruppen gegenüberstellen. Die Prüfung gespeicherter Dateien läuft auch unter Linux.

| Eingabe | Excel-Export 1.3.7 | Kontrolle am gespeicherten Projekt |
| --- | --- | --- |
| Stellplätze in `Mobilität - Mobilità!C5` | `Dati gen_DLH6!C13` | Beschriftung der Zeile und Zahl prüfen. A enthält 4, B enthält 5 Stellplätze. |
| Erste Platte in `calc boden-terr(det)` | Spalten B, C, D, K und L aus Zeile 14 stehen in Zeile 3. In B sind auch E, F und G belegt. | Die Kennung und die Abmessungen müssen passen. Für weitere Zeilen gibt es aus dieser Probe keine Zuordnung. |
| Wärmebrücke an der Bodenplatte | K3 und L3 | K14 und L14 nur mit den im Export und im Original übereinstimmenden Werten ergänzen. |
| Leitfähigkeit G6, Wärmekapazität G7 und Text M14 | Kein direktes Ziel | Nur aus dem geprüften Original übernehmen. Für G6 und G7 muss vorher der Vorlagenwert 2 vorliegen, für M14 ein leeres Feld. |

Die App lädt bei Bedarf die Station über ProCasaClima neu und prüft das Stundenklima. Vor dem Ergänzen vergleicht sie 154 Zwischenwerte mit dem lokal nachgerechneten Importzustand. Sie akzeptiert vollständig passende Bodenplattenwerte oder den erwarteten Ausgangszustand. Teilweise belegte, gesperrte oder abweichende Felder stoppen die Ergänzung. Nach der Neuberechnung müssen die Eingaben, die 154 Ergebnisfelder und die Stationsdaten übereinstimmen. Andere offene Eingaben bleiben gesperrt. Für die Bezeichnungen P6 und die leeren Texte C12 und F12 gelten die folgenden Regeln.

**Prüffall mit zwei neuen Zielprojekten** · Der unveränderte Import und der anschließende Lauf mit Originalabgleich wurden getrennt aus jeweils leeren Arbeitsmappen gestartet. Die Tabelle bezieht sich auf die F2-Feldprobe mit Klima Bozen, 0 m Höhenversatz und 30 Jahren Betrachtungszeit. Die [Nature- und R-Studien](#rechenbeispiele-und-prüfgrenzen) sind eigene Fälle.

| Prüfung | A ohne Ergänzung | A mit Abgleich | B ohne Ergänzung | B mit Abgleich |
| --- | ---: | ---: | ---: | ---: |
| Abweichende Eingaben | 12 | 0 | 13 | 0 |
| Abweichende Klimastunden von 8.760 | 8.760 | 0 | 8.760 | 0 |
| Abweichende Kennwerte von 154 | 73 | 0 | 71 | 0 |
| Heizwärme in kWh/a | 22.118 | 22.824 | 21.394 | 22.171 |

Beide gespeicherten Zielprojekte stimmen nach der Ergänzung bei allen 154 Kennwerten mit ihren Originalen überein. Alle 107 beziehungsweise 111 Kosteneingaben bleiben erhalten. Der reine Import ergab trotz gleicher Kosteneingaben zunächst 147.456,20 € bzw. 168.815,22 €. Nach dem Abgleich betragen die Gesamtkosten wieder 148.057,06 € in A und 169.375,81 € in B. Auch die Differenz von 21.318,75 € stimmt auf den Cent. Der Vergleich weist den Fehler `Daten!B402` im Excel-Export weiterhin aus. Gleichartige Excel-Fehler werden separat gezählt und sind keine nutzbaren Zahlen.

Die Dateinamenabfrage lässt sich unabhängig in einer leeren Excel-Instanz prüfen. [Microsoft beschreibt die Sprachabhängigkeit von CELL](https://support.microsoft.com/en-us/excel/functions/cell-function). In der englischen Testumgebung (Excel-Oberfläche 1033) lieferte `CELL("nomefile")` den Fehler `#VALUE!`, `CELL("filename")` den Dateinamen der gespeicherten Testmappe. Bei einer neuen, noch ungespeicherten Mappe erkennt das Skript die gültige Abfrage am leeren Ergebnis.

```powershell
./tests/check_klimahaus_cell_language.ps1
```

Die beiden registrierten Projekte und ihre Rückimporte enthalten dieselbe fehlerhafte Abfrage in `DB!A1`. Zusätzlich steht in `DB!B1` schon in der Originalvorlage ein fester Fehlerwert. Die drei Einträge aus `Daten!B402:B404` finden sich nach IMPORTA in `DB!B1:B3`. Der Export nennt nur das Blatt, daher ist die genaue Quellzelle von B402 nicht belegt. Weder Fehlerwert noch Formel werden ersetzt.

Der [unabhängige Test](tests/check_klimahaus_f2.py) liest die Daten aus den Originaldateien und prüft die Einzelberichte. Für das unveränderte Ergebnis entfällt `--corrected`. Bei einem bestätigten Import werden in der Zweidateiprüfung acht beziehungsweise neun Einträge ohne direkt übertragbaren Wert ausgewiesen. Erst der Abgleich mit dem Original bestätigt die drei Bodenangaben und die fünf beziehungsweise sechs Bezeichnungen. Die 16-Blatt-Dateien des Launchers verwenden eine andere Belegung.

```powershell
& $bp --kh-template $vorlage --kh-check-roundtrip-pair $originalA $exportA $importA $originalB $exportB $importB ./Paar --de
python tests/check_klimahaus_f2.py A ./Paar/A $originalA $exportA $importA --corrected
python tests/check_klimahaus_f2.py B ./Paar/B $originalB $exportB $importB --corrected
python tests/check_klimahaus_return_pair.py ./Paar --template $vorlage --sources $originalA $exportA $importA $originalB $exportB $importB --pdf
```

**Klimastation und Texte mit dem Original abgleichen**

Unter **Statik → Rückimport prüfen → Importweg prüfen** zuerst die aus Excel exportierte XLSX auswählen. Unter Windows steht zusätzlich **Klimastation und Texte mit dem Original abgleichen** zur Verfügung. Unter **Original zur XLSX** die ursprünglich exportierte XLSM angeben. KIONOV rechnet den Export mit der örtlichen Vorlage nach und prüft das gespeicherte Original. Fehlen weitere Eingaben außerhalb der beschriebenen Bodenplatte oder weicht die Rechnung ab, bleibt der Originalabgleich gesperrt. **Zurück zu IMPORTA ohne Ergänzungen** verwirft diese Auswahl.

Die Vorschau führt die Textfelder einzeln auf. **Offenes leeres Projekt · XLSM** dient zur Wahl des getrennten Empfangsprojekts. Erst **IMPORTA mit Originalabgleich** startet den offiziellen Dialog. Die aktive Excel-Sitzung muss XVERWEIS unterstützen und automatisch rechnen. Während der Prüfung die Mappe geöffnet lassen, ohne sie zu bearbeiten oder zu speichern. Die App ändert keine Sicherheitseinstellungen.

- Ein richtiger Ortsname garantiert noch keine passenden Stundenwerte. Nutzt das Original eine geprüfte Stationsdatei, vergleicht KIONOV nach IMPORTA Temperatur und Feuchte aller 8.760 Stunden. Stimmen sie mit dem geprüften Original überein, bleibt die Station unverändert. Sind stattdessen noch genau die Startwerte der leeren Vorlage vorhanden, kann das Makro die Station durch erneute Auswahl des unveränderten Höhenversatzes G18 laden. Anschließend müssen alle Werte passen. Bei einer anderen oder nur teilweise übernommenen Reihe stoppt die Ergänzung. Die App schreibt im Empfangsprojekt keine Klimareihe in die Zellen.
- Vor der Textergänzung vergleicht KIONOV die Eingaben und prüft den Zustand von 154 Kennwerten. Bei den Wohnbeispielen ohne Grundstücks- und Lebenszyklusbilanz sind 145 Ergebnisse verfügbar. Drei leere Formeltexte und sechs genau zugeordnete Excel-Fehler gelten weiterhin als offen. Die Prüfung kontrolliert bei den Fehlern auch Formel, Zelladresse und Fehlerart. Ein Zahlenwert mit demselben internen Fehlercode reicht nicht aus.
- Auf den Bauteilblättern 1 bis 30 darf nur eine fehlende Bezeichnung in P6 ergänzt werden. Der Typcode in AG6, die Bezeichnung in der Tabelle der Vorlage und der Originaltext müssen übereinstimmen.
- Bei C12 und F12 in `Allg. Daten - dati generali` kann die App einen wörtlich leeren Text wiederherstellen, sofern er im Original sowie in der Vorlage gespeichert ist und der Export keinen Wert enthält. Excel speichert das dazu verwendete Apostroph getrennt vom Zellinhalt.
- Bereits passende Texte bleiben stehen. Abweichende Inhalte, gesperrte Zellen und Formeln werden nie überschrieben. Nach dem Ergänzen vergleicht KIONOV die Eingaben, die Kennwerte und gegebenenfalls alle 8.760 Klimastunden erneut. Bei einem Fehler versucht es, nur die eigenen Ergänzungen zurückzunehmen. Der Makroimport kann die Mappe bereits verändert haben. Bei Abbruch ohne Speichern schließen und mit einem leeren Projekt neu beginnen.
- Das Speichern und der anschließende Vergleich unter **Original und Import** bleiben eigene Schritte. Erst dieser Vergleich prüft auch den gespeicherten Stand der Formeln. Die App erteilt keine Freigabe zur Einreichung.

### Ergebnis von IMPORTA lesen

Nach **IMPORTA mit Originalabgleich** zeigt die App das Zielprojekt, die Anzahl der ergänzten Texte und den Vergleich mit dem ursprünglichen Projekt. Bei hinterlegten Stundenwerten weist **Stundenklima** aus, was Excel übernommen hat.

| Anzeige | Bedeutung |
| --- | --- |
| Bereits passend · 8.760 h | Temperatur und Feuchte haben schon unmittelbar nach dem Makroimport übereingestimmt. |
| Neu geladen · 8.760 h | Die Vorlage enthielt noch die Startwerte. ProCasaClima hat die Station neu geladen. Die Prüfung aller Stunden war erfolgreich. |
| Das Original verwendet die Klimawerte der Vorlage | Die 8.760 Stunden im Original stimmen mit den Startwerten der leeren Vorlage überein. Bei diesem Import wird keine Station neu geladen. Die Prüfung der gespeicherten Dateien folgt erst nach dem Speichern in Excel. |
| 154 Ergebnisfelder geprüft | Werte, leere Ergebnisse und Excel-Fehler entsprechen dem geprüften Original. Unter **Betroffene Zellen** stehen die Adressen und die Fehlerarten. |

Das Zielprojekt in Excel prüfen und am selben Ort speichern. Mit **Gespeicherten Import prüfen** liest die App die drei bereits ausgewählten Dateien erneut. Ist auf der Festplatte noch die leere Vorlage vorhanden, bleibt der Importstatus sichtbar. Nach dem Speichern die Prüfung wiederholen. Die Kontrolle bindet das Original und den Export an ihre bisherigen Prüfsummen. Eine geänderte Datei erfordert eine neue Auswahl. Die App speichert das Projekt in Excel zu keinem Zeitpunkt selbst.

**Was bedeutet „Keine Stationsdatei geprüft“?** Im Original und im gespeicherten Import stimmt jedes der 8.760 Temperatur- und Feuchtepaare mit der Vorlage überein. Die App zeigt das in der Einzelprüfung, im A/B-Vergleich und in den PDF-Berichten. Daraus lässt sich keine Bestätigung der Ortsdaten ableiten. Für einen Standortnachweis die [Station in ProCasaClima prüfen](#stundenklima-aus-procasaclima-verwenden), die Jahresrechnung aktualisieren und die zugehörigen Dateien neu vergleichen. Die Stunden eines eigenen Wetterjahrs im lokalen Modell sind dafür ungeeignet.

**Beispiel mit den beiden Entwurfsvarianten.** Für Bozen stimmen unmittelbar nach dem Makroimport 17 Ergebnisfelder in A und neun in B noch nicht mit dem Original überein. Nach dem erneuten Laden der Station weicht kein Ergebnisfeld mehr ab. Über den Originalabgleich kommen in A sieben und in B acht Texte hinzu. Die Prüfung meldet für beide Varianten 145 verfügbare Werte, drei leere Ergebnisse und sechs Fehler. `Nature!B22` enthält `#DIV/0!`. In `Wkw-idrico` steht `#N/A` in I71, I79, J79, B83 und G83. Diese Werte fehlen schon im Entwurf. Die fehlenden Fachdaten sind im Projekt nachzutragen.

Für die Überprüfung wurde der reale Import in Schritten gespeichert. Die Wiederholung des Ablaufs mit diesen Zellständen prüft pro Variante 29.752 Eingabestellen direkt nach dem Makro, nach der Stationswahl und nach der Textergänzung. Die 154 Ergebnisfelder werden vor und nach den Textergänzungen verglichen. Eine freigegebene Einreichung lässt sich daraus nicht ableiten.

**Struktur der 1.3.7-Dateien**

Die Prüfung liest die beiden beobachteten XLSX-Pakete vor der Zuordnung der Zellwerte. Jede Blattverknüpfung muss genau ein gültiges Ziel haben. Wiederholte Zelladressen, mehrere Werte in einer Zelle, ungültige Wahrheitswerte, externe Verknüpfungen und Formeln führen zum Abbruch. Das gilt auch für das Erzeugen einer Begleitdatei. Im Kostenblock sind zusätzliche Werte außerhalb der belegbaren Positionen unzulässig. Andere Paketvarianten können abgewiesen werden. In diesem Fall die unveränderte XLSX direkt aus ESPORTA verwenden.

`tests/check_klimahaus_import_source.py` erwartet den Pfad zur App, die lokale Vorlage, die Excel-Exporte R Solar A und B und den Launcher-Export A. Mit `--original-a Original-A.xlsm` prüft es zusätzlich die Zuordnung zum Projekt und das Erzeugen der Begleitdatei. Fehlerhafte XLSX-Dateien entstehen ausschließlich im temporären Testordner und werden nie an Office übergeben. `tests/check_klimahaus_import_texts.ps1` prüft mit simulierten Zellen ohne Office den Ablauf ab der Schaltfläche IMPORTA einschließlich Stationswechsel, Textergänzung und Rücknahme. Dazu gehört eine Änderung des letzten Feuchtewerts während der Textergänzung. Den Test mit Windows PowerShell 5.1 und PowerShell 7 ausführen. `tests/check_klimahaus_station_hours.ps1` prüft unveränderte, zurückgesetzte und abweichende Stundenreihen.

Der getrennte Oberflächentest `klimahaus_137_design_import_receipt` liest die beiden Entwurfsvarianten aus lokalen Dateien. Für A und B stehen jeweils `KIONOV_KH_SOURCE_A` für die Original-XLSM, `KIONOV_KH_EXPORT_A` für die exportierte XLSX, `KIONOV_KH_RETURNED_A` für die gespeicherte Empfangs-XLSM und `KIONOV_KH_RECEIPT_A` für das Importprotokoll. Für B das Suffix `_B` verwenden. Der Test erwartet die Entwurfsbeispiele mit Bozner Stationsdaten, neu geladener Station und sieben bzw. acht ergänzten Texten. Das Protokoll ist die `Excel.log` des jeweiligen Laufs in `KlimaHaus/IMPORTA-…` unterhalb des lokalen App-Ordners. Der Test spielt die Antwort der Windows-Anbindung ein und löst den Vergleich der gespeicherten Dateien über die App aus. Excel wird dabei nicht gestartet.

Unter Windows `KIONOV_KH_TEMPLATE` auf die lokale Vorlage setzen. Für `KIONOV_KH_TEST_DIR` einen neuen Ordner für Bildschirmabbilder und für `KIONOV_BP_HOME` ein getrenntes Testverzeichnis verwenden. Dann im App-Verzeichnis ausführen.

```powershell
cargo test --release --locked --lib klimahaus_137_design_import_receipt -- --ignored --test-threads=1
```

**Ältere Vergleiche mit dem Launcher**

Eine XLSX aus dem Launcher lässt sich unter **Zertifizierungsfunktionen → Import** in ein separates, leeres Projekt der gleichen Programmversion einlesen. Der Launcher überschreibt dabei die Zieldaten. Die ursprüngliche Projektmappe und deren Export unverändert aufbewahren. Unter **KlimaHaus → Statik → ProCasaClima und XLSX** die gespeicherte XLSM des Imports prüfen. Bei einem abweichenden Export steht **Rückimport aus Dateien prüfen** zur Verfügung. Für den zusätzlichen Vergleich mit dem Modell lässt sie sich unter **Excel-Abgleich** prüfen.

Die App kontrolliert auch leere Typbezeichnungen auf den Bauteilblättern. Nur wenn das Typfeld AG6 exakt übereinstimmt und sich der erwartete Text aus der verwendeten Vorlage bestätigt, lässt sich eine fehlende Bezeichnung in P6 gesondert ausweisen. Ein abweichender Typ, ein unerwarteter Text oder eine abweichende Projekteingabe stoppt den Vergleich. In `ProCasaClima/Eingabeabweichungen.csv` stehen die fehlenden Texte, geänderten Kontrollkästchen, Fehler- und Zusatzwerte. Solche Mappen lassen sich nicht als identischer Stand hinterlegen.

Beim ersten Vergleich der eingelesenen Mappen mit der damaligen Ergebnisauswahl stimmten je Variante alle 144 beidseitig ausgefüllten Werte überein. Den erweiterten Vergleich beschreibt [Rechenwerte vor und nach dem Import](#rechenwerte-vor-und-nach-dem-import). A hat 641 direkt übereinstimmende Eingaben und fünf fehlende Typtexte. B hat 783 und sechs. Zusätzlich weichen je Variante 22 Felder von der Vorlage ab. Das betrifft ein Programmfeld, sechs Wechsel zwischen leer und falsch, eine 3 in `Elektr Ener - Ausil elettrici!E85` und 14 Fehlerwerte in `calc boden-terr(det)!G19:M20`. Der Fehler `Daten!B402` der beiden XLSX hat diese Importe nicht verhindert. Die Ursache bleibt offen. Daraus folgt keine Freigabe zur Einreichung.

## ProCasaClima unter Windows

Für die erste Übernahme pro Variante im offiziellen Launcher ein neues Projekt mit der Bezeichnung aus E13 anlegen. Die aktive Excel-Mappe muss schreibbar sein. AutoSpeichern ausschalten. In **ProCasaClima und XLSX** das **offene Launcher-Projekt** wählen.

1. **Leeres Projekt prüfen** liest das registrierte Projekt und die in Excel geöffneten Arbeitsblätter. Die Prüfung kontrolliert Projektordner, Kennung, Dateiname, Version, Eingaben und Stand. Ein neues Projekt kann dieselben Bytes wie die Vorlage haben. Die App akzeptiert dafür nur eine eigene Datei im Projektordner. Die Originalvorlage und Dateiverknüpfungen bleiben gesperrt. Eine leere Kopie gilt auch danach nicht als Ergebnisreferenz.
2. **In leeres Projekt eintragen** wiederholt die Prüfung automatisch. In dieser Excel-Instanz darf für die Übergabe nur die gewählte Mappe geöffnet sein. Excel muss automatisch rechnen. Excel kann eine gerade geöffnete Datei wegen einer Neuberechnung als geändert markieren. Wenn die Projektdatei auf dem Datenträger noch exakt der leeren Vorlage entspricht, prüft die App alle für die Übernahme zugelassenen Eingaben im Arbeitsspeicher. Bei einer Abweichung bricht sie vor dem Schreiben ab. Bereits gespeicherte Änderungen sind nur im vorgesehenen Rahmen zulässig, etwa die Projektbezeichnung E13. Die Anzeige nennt den aktuellen Arbeitsschritt und die Zahl der geprüften oder übertragenen Felder. Excel kann zwischen den Eingaben länger rechnen. Am Ende der Übertragung lässt die App Excel alle Abhängigkeiten neu aufbauen, wartet auf den Abschluss der Berechnung und liest die Eingaben erneut. Währenddessen die Mappe geöffnet lassen und nicht bearbeiten. Nach der Rückmeldung die Werte in Excel prüfen und die Projektmappe selbst speichern.
3. **Mit geöffneter Mappe vergleichen** kontrolliert die gespeicherte Projektmappe, die geöffneten Eingaben und die in Excel berechneten Vergleichswerte. Dieser Schritt löst keinen Export aus. Für den dauerhaft gespeicherten Abgleich unter **Excel-Abgleich** die geprüfte XLSM als lokale Kopie zuordnen und die Studie speichern. Beim Öffnen prüft die App die Kopie erneut. Der Bericht weist zusätzliche Eingaben, Jahres- und Monatswerte sowie fehlende Kennzahlen gesondert aus. Eine Arbeitskopie aus **KlimaHaus-Statik.ps1** kann als kontrollierter Rechentest dienen. Die Registrierung geschieht im Launcher.
4. **Abgleichen und in Excel exportieren** prüft die Mappe erneut. In Excel den Reiter **ProCasaClima 2022** mit dem sichtbaren Befehl **Esporta** geöffnet lassen. KIONOV wählt diesen Befehl ausschließlich im Fenster des geprüften Projekts. Fehlt der sichtbare Befehl, ist die geprüfte Schaltfläche auf dem Arbeitsblatt der zweite mögliche Weg. Pro Aufruf wird nur ein Weg ausgelöst. Etwaige Sicherheitsabfragen für die konkrete Mappe beurteilen. KIONOV ändert keine allgemeinen Vertrauenseinstellungen.
5. Im Excel-Dialog einen **neuen Ordnernamen ohne Dateiendung** angeben. Auch bei der Beschriftung „Speichern unter“ legt ProCasaClima darin die Datei `<Projekt>_EXPORT.xlsx` an. Die Meldung in KIONOV bestätigt den angeforderten Export. Erst die Abschlussmeldung von ProCasaClima abwarten und dann die erzeugte Datei prüfen. Ein abgebrochener Dialog liefert keinen Export.
6. Die erzeugte XLSX unter **Antrag zuordnen** oder **Endstand zuordnen** einlesen. Geprüft werden Version, Name, übertragene Eingaben und erkennbare Fehlerzellen. Der Datenexport enthält die Eingaben. Für die Ergebnisprüfung die gespeicherte XLSM verwenden.

### Gespeicherten Import erneut in Excel exportieren

Beim Import einer XLSX übernimmt **IMPORTA** den Projektnamen nach E13. Der Launcher führt die empfangende Datei weiter unter ihrem eigenen Namen. So kann in `Abgleich A.xlsm` der Projektname „Solar A“ stehen. Die erste Übergabe an ein leeres Projekt verlangt weiterhin denselben Namen wie E13. Eine bereits befüllte oder gespeicherte Projektmappe dient ausschließlich dem Vergleich und dem Export.

1. Das gespeicherte Projekt im Launcher öffnen. In **ProCasaClima und XLSX** unter **Offenes Launcher-Projekt wählen** genau diese XLSM angeben.
2. **Projekt in Excel** und **Name im Launcher** prüfen. Bei abweichendem Namen entfallen die beiden Aktionen für leere Projekte. **Mit geöffneter Mappe vergleichen** startet die Kontrolle ohne Export.
3. **Prüfen und erneut exportieren** kontrolliert denselben Stand und ruft anschließend die Schaltfläche **ESPORTA** in ProCasaClima auf. In Excel einen neuen, leeren Zielordner wählen. Die Erfolgsmeldung abwarten und die erzeugte XLSX prüfen. Die erste XLSX und die bisherige Begleitdatei getrennt aufbewahren.

Bei abweichendem Namen verlangt KIONOV eine registrierte, von der Vorlage getrennte Projektdatei, die geprüfte Makrostruktur sowie Übereinstimmung von E13, Variante, Eingaben, Ergebnissen und Formelvergleich. Die App bindet den Vergleich an den Inhalt der ausgewählten XLSM. Sie liest alle 29.752 freigegebenen Eingabewerte der geöffneten Mappe vor und nach dem Vergleich mit der Studie. Die temporäre Werteliste wird nach Rückkehr des Excel-Aufrufs entfernt. Ein ungespeicherter Zustand in Excel kann auch nach einem Export auftreten. Die Prüfung umfasst die betreffenden Werte und sagt nichts über andere Änderungen an der Mappe aus.

Der [Test für die Namensprüfung](tests/check_klimahaus_registered.ps1) kontrolliert mit simulierten Fenstern unter anderem die Trennung von Befüllen und Exportieren, die Dateizuordnung und die Unterscheidung zwischen leer, leerem Text, Null und Nein.

### Zwei Excel-Exporte derselben Variante vergleichen

Unter **Rückimport prüfen → Importweg prüfen** den ersten Export öffnen. Bei **Excel · 17 Blätter** mit **Zwei Excel-Exporte vergleichen** die zweite XLSX wählen und **Alle Zellen vergleichen** ausführen. Die App braucht dafür unter Windows und Linux nur die beiden Dateien und die örtliche Vorlage 1.3.7. Sie überträgt keine der verglichenen Angaben ins Projekt.

Die beiden Dateien müssen aus dem Excel-Format 1.3.7 stammen, zu derselben Projektbezeichnung passen und verschiedene Prüfsummen haben. Die Prüfung umfasst auch Zellen ohne zugeordnete Eingabe in der XLSM. Zahl, Wahrheitswert, Text und Fehler werden getrennt verglichen. Auch kleine Zahlenunterschiede erscheinen im Ergebnis. Die Dateiprüfung weist Formeln, Grundfehler im Aufbau und unerwartete Excel-Fehler zurück. Die Ergebnisliste zeigt die ersten acht Änderungen, zuerst diejenigen außerhalb der Zeitfelder. Im Ergebnisordner stehen alle Unterschiede in `Unterschiede.csv` und die Prüfsummen, Zählungen je Blatt und beide Fehlerlisten in `Exportvergleich.json`.

Wenn beide Excel-Dateien geprüft sind, zeigt der Bereich **Eigenschaften** je Datei den Namen, die Zahl der zugeordneten Eingaben und Kostenfelder sowie die Prüfsumme. Die Nummern XLSX 1 und XLSX 2 bezeichnen die Auswahlreihenfolge. Mit **Prüfbericht als PDF öffnen** lässt sich `Exportvergleich.pdf` direkt öffnen. Die App prüft die PDF vor dem Aufruf gegen die beim Erstellen berechnete SHA-256-Prüfsumme. Sie steht auch in `Exportvergleich.json` unter `pdf_sha256`.

Die PDF zeigt beide Stände von Marktzins, PV-Fläche und öffentlicher Nutzung, die Fehlerwerte, geänderte Zeitfelder und die Bilanz für jedes der 17 Blätter. Bei weiteren Unterschieden folgt ein Anhang mit bis zu 100 dieser Zellen einschließlich des zugeordneten XLSM-Felds, soweit bekannt. Lange Texte werden nach 160 Zeichen gekürzt. In der JSON-Datei stehen die vollständigen Inhalte. Die Prüfsummen belegen den jeweiligen Dateistand. Der Projektname allein bestätigt keine gemeinsame Herkunft.

Der [unabhängige Test](tests/check_klimahaus_reexport.py) vergleicht die beiden Paare von R Solar direkt mit den Excel-XML-Daten. Mit `--pdf` prüft er mit PyMuPDF auch die Ausgaben auf Deutsch und Italienisch. Änderungen an Zins, Zeitfeldern, Datentypen sowie der Test mit 103 zusätzlichen Texten betreffen ausschließlich vorübergehende Kopien.

```powershell
& $bp --kh-compare-exports $ersteXlsx $zweiteXlsx ./Exportvergleich --kh-template $vorlage --de
& $bp --kh-open-exports $ersteXlsx $zweiteXlsx --kh-template $vorlage --de
```

Der Vergleich kann keine Angaben prüfen, die schon beim ersten Export entfallen. Dafür unter **Original und Import** die Ausgangsmappe, die erste XLSX und den gespeicherten Import vergleichen. Für die spätere Nachrechnung der zweiten XLSX **Begleitdatei sichern** mit der zugehörigen gespeicherten Importmappe wiederholen. Die frühere Begleitdatei passt nur zur ersten XLSX.

**Zweiter ESPORTA-Lauf für Haus am Hof R**

Die beiden neu registrierten Projekte wurden nach IMPORTA, Textergänzung und Speichern mit der jeweiligen Variante der Studie verglichen. Anschließend hat die offizielle Excel-Funktion ESPORTA aus jeder dieser Mappen erneut eine XLSX erzeugt. Die Prüfsummen der beiden gespeicherten XLSM blieben unverändert.

| Geprüfter Bereich | A | B |
|---|---:|---:|
| Eingabefelder der Studie | 1.051 | 1.300 |
| Verglichene Ergebnisse der Studie | 2.342 | 2.349 |
| Direkt nutzbare Eingaben der XLSX | 2.189 | 2.431 |
| Kostenfelder im ersten und zweiten Export | 109 | 109 |
| Belegte XLSX-Positionen | 30.491 | 30.724 |
| Gleiche Werte und Datentypen | 30.489 | 30.722 |
| Geänderte Zeitfelder | 2 | 2 |
| Weitere Unterschiede | 0 | 0 |

Nur `Daten!B403` und `Daten!B404` im Block DB änderten sich. Die Excel-Serienzahlen stimmen bis auf die Sekundenbruchteile mit dem jeweiligen Exportzeitpunkt überein. Die Zuordnung als Zeitfeld setzt in beiden Dateien die DB-Beschriftung, zwei Zahlen im Datumsbereich, eine ganze Sekunde im ersten Feld und höchstens eine Sekunde Abstand voraus. Die App zeigt die Uhrzeiten mit Millisekunden im Datumssystem der beiden Arbeitsmappen und rechnet keine Zeitzone um. Die Originalzahlen erscheinen beim Zeigen auf die Uhrzeit und stehen in CSV und JSON. Ein Zeitwert kann die Herkunft einer Datei nicht belegen. Der Fehlerwert `#VALUE!` in `Daten!B402` steht schon in den beiden ersten Exporten und bleibt erhalten.

Beim erneuten Erzeugen der Begleitdateien war kein zusätzlicher Feldwert erforderlich. Die lokale Nachrechnung des zweiten Exports stimmte in allen 154 Kennwerten mit der jeweiligen gespeicherten Mappe überein. Der Vergleich mit der ursprünglichen Studie zeigt je 152 exakte Werte und zwei innerhalb der numerischen Toleranz. Die alte Begleitdatei wurde zu beiden neuen Exporten abgewiesen.

Der Vergleich der gespeicherten Excel-Werte mit den aus der zweiten XLSX nachgerechneten 811.598 Formelergebnissen pro Variante enthält bei A 842 und bei B 1.341 Rundungsabweichungen innerhalb der Toleranz. Bei den 154 Kennwerten gibt es im Vergleich mit dem gespeicherten Original jeweils 154 exakte Treffer. Gegenüber der ursprünglichen KIONOV-Studie betreffen die zwei Rundungsabweichungen bei A die Kühlung im Februar und bei B die Heizung im April, jeweils einschließlich Referenzwert. Der größte Betrag bleibt unter 3 × 10⁻¹³ kWh. Die Prüfung umfasst auch gespeicherte Excel-Fehler, die auf beiden Seiten gleich sind. Der Vergleich bescheinigt keine Fehlerfreiheit der Vorlagen.

**R Solar mit vier Personen im Stundenmodell**

Das aktuelle Beispiel `--kh-r-example` setzt den Gebäudestand auf Sanierung und verteilt vier Personen werktags wie am Wochenende von 8 bis 18 Uhr gleichmäßig auf neun Zonen. Der ältere Test für den Dateiaustausch verwendete dieselben Eingaben in ProCasaClima, setzte im separaten Stundenmodell jedoch eine Person je Zone an. Die beiden Belegungen sind deshalb getrennt ausgewiesen. Für den Stundenvergleich wird die durchgehende Zeitreihe Bozen 2022 mit 8.760 Stunden verwendet. Die Vorlage rechnet mit ihren Standortdaten auf 262 m und den statischen Nutzungsprofilen.

| Jahresbedarf in kWh | ProCasaClima und lokale Statik | Stundenmodell mit vier Personen | Früherer Stand mit neun Personen |
|---|---:|---:|---:|
| A · Heizung | 6.560,98 | 5.182,17 | 4.686,68 |
| A · sensible Kühlung | 3.858,35 | 4.445,88 | 5.038,71 |
| B · Heizung | 7.295,53 | 7.861,10 | 7.449,83 |
| B · sensible Kühlung | 1.948,78 | 1.530,54 | 1.885,40 |

Die Statik beider Varianten wurde mit dem ersten und zweiten Excel-Export sowie den gespeicherten Projekten einzeln geprüft. Die 1.051 und 1.300 Eingaben stimmen innerhalb der numerischen Toleranz mit den jeweiligen Exporten überein. Die jeweils 154 Kennwerte entsprechen den oben angegebenen Vergleichen. Die vier Personen verändern die unabhängige Stundenrechnung. Die Excel-Ergebnisse bleiben gleich.

Für die Überprüfung eine Projektmappe aus der Jahresstudie mit den beiden gespeicherten Importen als Referenzen und den zweiten Exporten als Belegen erstellen. `python tests/check_klimahaus_methods.py MAPPE --study STUDIE --r-solar` prüft die Zuordnung, Monatswerte, Stundenprofile, Kosten und Nature-Werte. Die Option `--nature` steht für den anderen Prüffall mit gemischten Anforderungen aus R und Nature.

Der [unabhängige XML-Test](tests/check_klimahaus_reexport.py) liest die Zelltypen und Werte aus den vier Originalexporten. Er benötigt Programm, Vorlage, ersten und zweiten Export A, ersten und zweiten Export B sowie den Launcher-Export A. Die Gegenproben verändern ausschließlich temporäre Kopien.

### KlimaHaus R mit Bodenplatte F2 und Wärmebrücken nach A.11

Unter **Öffnen → KlimaHaus-Beispiele → KlimaHaus R · Sockel und Wärmebrücken** bzw. **CasaClima R · Basamento e ponti termici** entsteht eine eigene Studie. Beide Varianten übernehmen Nutzung, zwei Solaranlagen je Variante, Kostenansätze und Sanierungsfall aus R Solar. Die bestehenden Vergleiche von R Solar gehören zu anderen Eingaben. Deshalb startet die neue Studie ohne Excel-Referenzen und Belege.

Für den Sockel gelten die Annahmen aus [KlimaHaus-Sockel.json](Beispiel/KlimaHaus-Sockel.json). Die Bodenplatte `BP01@1` erhält den Typ 11 und die Zeile 14 im Blatt `calc boden-terr(det)`. Das Gelände liegt 150 mm tiefer. Für das Erdreich sind 2 W/(m·K) und 2 MJ/(m³·K), für den Grundwasserstand 40 m angesetzt. Nur B hat eine vertikale Randdämmung von 80 mm über 800 mm. Die sieben Einbausituationen sind Beispielannahmen.

Die [Technische Richtlinie KlimaHaus, Anlage 8, Abschnitt A.11, Seite 53](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=53) enthält einen Ersatzwert für Wärmebrücken ohne genaue Berechnung. Die Studie verwendet dafür durchgängig ψ = 1 W/(m·K) und zieht keine Position ab. Die 12 Sockelabschnitte J-0047 bis J-0058 ergeben zusammen 38,90 m. Sie stehen mit ψ in K14 und der Länge in L14. Die Türschwelle von 1,10 m gehört zu den übrigen 110 Positionen auf `WB-PT`. So ergeben sich 40,00 m entlang der Anschlusslinien. Das Außenmaß der Platte in C14 beträgt 41,44 m und hat eine andere Bezugsgeometrie.

Die 38,90 W/K in der Zuordnung sind die Summe aus Länge mal ψ vor der Erdreichrechnung. Der wirksame Zuschlag beträgt in A 13,6212 W/K und in B 11,0723 W/K. Mit den übrigen Anschlüssen von 261,6394 bzw. 266,6065 W/K ergeben sich in `HWB-Qh!J15` insgesamt 275,2606 und 277,6788 W/K. Die Summe aus K14 mal L14 darf nicht ein zweites Mal hinzugerechnet werden.

| Rechenfall | Heizung A in kWh | Heizung B in kWh | In der Bilanz je Variante |
| --- | ---: | ---: | --- |
| R Solar | 6.560,98 | 7.295,53 | 110 von 122 |
| Nur F2 mit beispielhaften ψ-Werten | 6.513,85 | 7.201,67 | 110 von 122 |
| Nur Ersatzwert ohne zugeordnete F2-Zeile | 23.972,75 | 25.127,71 | 110 von 122 |
| F2 und Ersatzwert nach A.11 | 24.821,79 | 25.666,44 | 122 von 122 |

Die zwei mittleren Zeilen sind lokale Kontrollrechnungen. Damit lässt sich der starke Anstieg des Heizbedarfs auf den konservativen Ansatz für alle Anschlüsse zurückführen. Das Ergebnis ist kein Nachweis der tatsächlichen Anschlussqualität. Die bisherige Vorprüfung erreichte 109 Positionen je Variante. Mit den zwölf Dachanschlüssen und der Aufteilung der einspringenden Ecke konvergieren jetzt alle 122 Positionen. Bei A liegen 60 und bei B 52 Positionen unter den angesetzten 17 °C für den Vergleich nach A.11. An den zwölf Dachanschlüssen ergeben sich für A 12,41 bis 13,64 °C und für B 17,85 bis 18,53 °C. Kein Wert aus der Vorschau reduziert die Bilanz.

Die sensible Kühlung beträgt beim kombinierten Beispiel 1.088,02 kWh für A und 358,66 kWh für B. Die Anlagenauswertung weist für B im Mai 17,216 kWh ungedeckte Kühlung aus. Die Jahressumme im Blatt `monatliche Berechnung` verwendet QH162 bis QH166 und im Vergleich QH180 bis QH184. Der Rest im April liegt außerhalb dieser Summen. Die Gesamtkosten über 30 Jahre liegen bei 181.255,63 € und 178.305,18 €. Nature ist bei beiden nicht erfüllt. Beide errechnen Klasse G und verfehlen die in diesem R-Fall geprüfte Klasse B. Beide bestehen die Sommerprüfung. Bei A liegt der angenommene Verbrennungswirkungsgrad des Kessels weiterhin unter der Schwelle.

```powershell
.\KIONOV-buildingphysics.exe Beispiel\Bauteile.kionovbp --kh-r-a11-example --save Sockel.kionovbp --de
.\KIONOV-buildingphysics.exe Sockel.kionovbp --kh-static ./Sockel-Statik --de
.\KIONOV-buildingphysics.exe Sockel.kionovbp --kh-dossier ./Sockel-Mappe --de
```

```sh
sh Linux/Start.sh Beispiel/Bauteile.kionovbp --kh-r-a11-example --save Sockel.kionovbp --it
sh Linux/Start.sh Sockel.kionovbp --kh-static ./Sockel-Statik --it
sh Linux/Start.sh Sockel.kionovbp --kh-dossier ./Sockel-Mappe --it
```

Der [Fachtest](tests/check_klimahaus_r_a11.py) vergleicht Eingaben, Anschlusskennungen, Längen, Summen, Monatswerte und die Zuordnung zur Studie. Für das mitgelieferte Tageswetter gilt `python tests/check_klimahaus_r_a11.py Sockel-Mappe --study Sockel.kionovbp --hours 24 --fem`. Für das geprüfte Wetterjahr mit 8.760 Stunden entfällt `--hours 24`.

`python tests/check_klimahaus_fem_sections.py Sockel-Mappe --study Sockel.kionovbp --house --pdf` prüft je Variante fünf Traufen, sieben Ortgänge und zwei Teilhöhen gegen Projekt, Anschlusslinien, gezeichnete Schichten, FEM-Daten und PDF. Für `--pdf` ist PyMuPDF erforderlich. Der Linux-Test führt die Geometrieprüfung ohne PDF im italienischen Beispiel aus. `python tests/check_klimahaus_fem.py Sockel-Mappe --pdf` kontrolliert auch die Flächen der Einzelschichten in beiden Eckdetails. Zum Prüfen eines neuen bearbeitbaren Plansatzes mit ausgegebenen Teilhöhen beim [Planvergleich](tests/check_klimahaus_plan_set.py) zusätzlich `--heights` angeben.

Für die zusätzliche Prüfung zwei neue, getrennt berechnete Excel-Entwürfe erzeugen, die jeweilige Variante mit `--kh-reference A DATEI_A --kh-reference B DATEI_B` zuordnen und neu ausgeben. Der Fachtest übernimmt die Dateien in derselben Reihenfolge mit `--excel DATEI_A DATEI_B`. Die Entwürfe wurden in Excel mit deaktivierten Makros berechnet und sind keine im Launcher registrierten Projekte. In drei Wiederholungen stimmten je Variante 1.049 bzw. 1.301 Eingaben und 2.334 bzw. 2.341 Ergebniswerte. Bei 811.598 ausgewerteten statischen Formelzellen je Variante gab es keine Abweichungen. Darin enthalten sind 64.318 bzw. 64.240 auf beiden Seiten gleiche Excel-Fehlerwerte. Übereinstimmung allein ist keine fachliche Freigabe.

Der optionale Linux-Test `--planning-copy direct` liest die beiden Entwürfe über `KIONOV_KH_R_A11_A` und `KIONOV_KH_R_A11_B` zusammen mit den SHA-256-Werten in `KIONOV_KH_R_A11_SHA256_A` und `KIONOV_KH_R_A11_SHA256_B`. Nur ein vollständiges, geprüftes Paar wird verwendet. Diese Dateien bleiben lokal.

## Projektmappe, Pläne und Belege

**Berechnungen exportieren** erzeugt Berichte und Eingabepläne. **Projektmappe mit Belegen** ergänzt die Zeichnungen und die dem jeweiligen Stand zugeordneten Dateien. Je Variante gilt die Reihenfolge V01, V02 und so weiter.

Im schmalen Fenster zuerst **Eigenschaften** aufrufen. Nach dem Erstellen oben im Seitenbereich **Prüfstand öffnen** wählen. KIONOV prüft die Mappe gegen die beim Export gespeicherten Prüfsummen. Eine fehlende oder geänderte Datei stoppt den Aufruf aus der App. Für ein bestehendes Verzeichnis mit `--kh-verify-dossier` die innere Konsistenz prüfen und anschließend `Pruefstand.html` lokal im Browser öffnen. Die HTML-Datei selbst prüft keine Dateien. Sie kommt ohne Netzwerkverbindung und Skripte aus.

In der Tabelle die Variante wählen. Sie führt zum Jahresvergleich, den Planblättern und den offenen Anforderungen. **Verfehlt** zählt die negativ bewerteten Prüfungen. **Offen** zählt fehlende Werte und Belege sowie noch zu prüfende Punkte und Ausnahmen. Bei der Temperatur stehen die Unterschreitungen jeweils zur Zahl der tatsächlich verglichenen Anschlüsse im Verhältnis. Ein fehlender Grenzwert bedeutet keine positive Prüfung. Für die Flächen und Details die verknüpften Pläne im angegebenen Maßstab drucken.

Der [Abgleich des Prüfstands](tests/check_klimahaus_overview.py) vergleicht den HTML-Bericht mit Statik, Jahreswerten und der Dateiliste. Für eine italienische Mappe `--it` hinzufügen. Den [Browser-Test](tests/check_klimahaus_overview.cjs) mit Playwright und Chromium sowie einem neuen Zielordner außerhalb der Projektmappe ausführen.

```powershell
python -B tests/check_klimahaus_overview.py ./Neubau
node tests/check_klimahaus_overview.cjs ./Neubau ./Ansichten-Neubau
```

Für den [Vergleich von Windows und Linux](tests/check_klimahaus_platforms.py) auf beiden Systemen dieselbe gespeicherte Studie mit derselben Programmversion, Sprache, Vorlage und denselben Referenzen öffnen. Die beiden Projektmappen jeweils mit `--kh-verify-dossier` prüfen und in getrennten Verzeichnissen bereithalten. Beim erneuten Verknüpfen von Excel-Dateien kann sich die Modellkennung ändern.

```sh
python -B tests/check_klimahaus_platforms.py ./Windows/Neubau ./Linux/Neubau --pdf
```

Der Test prüft die Dateilisten und die Prüfsummen jeder Mappe. In JSON müssen alle Felder, Kennungen und Zustände übereinstimmen. Für Gleitkommazahlen gelten eine absolute Toleranz von 10⁻⁸ und eine relative Toleranz von 10⁻¹⁰. Schrittzahlen und andere Ganzzahlen müssen exakt gleich sein. Doppelte JSON-Schlüssel und nicht endliche Zahlen führen zum Abbruch. Bei CSV, DXF und HTML dürfen sich die Zeilenenden unterscheiden. Die PDF-Dateien werden je Mappe gegen die eigenen Prüfsummen kontrolliert. Mit `--pdf` und installiertem PyMuPDF vergleicht der Test zusätzlich die Anzahl der Seiten, Seitenformat, Beschnitt, Drehung, durchsuchbaren Text und die gerenderten RGB-Bilder bei 96 dpi. Abweichende PDF-Metadaten allein ändern das Ergebnis dieses Vergleichs nicht. Ohne die Option stützt sich der Vergleich der Zeichnungen auf DXF und die zugehörigen JSON-Daten. Beide Projektmappen mit allen Belegen bleiben lokal.

Bei der Kontrolle der vier deutschsprachigen Beispielmappen für Neubau, Sanierung, die F2-Feldprobe und Umbau wurden 3.217 Dateien je System geprüft. Die 740 DXF-Dateien waren bytegleich. Die 45 PDFs umfassten 1.499 Seiten einschließlich der Rechenberichte. Die Seiten stimmten in Text, Geometrie und gerasterter Darstellung überein. Die größte absolute Differenz einer JSON-Zahl lag unter 10⁻¹². Diese Kontrolle betrifft die Reproduzierbarkeit der Ausgaben. Maßstab, Bemaßung und die Eignung der Details für die Baustelle sind am konkreten Projekt zu prüfen.

Die Wärmebrückenprüfung am geneigten Dach verwendet für die Länge einer Netzkante in beiden Programmen dieselbe Folge aus Quadrieren, Addieren und Wurzelziehen. Die Systemfunktionen zur Längenberechnung rundeten im Sanierungsbeispiel einige Kanten um die letzte Binärstelle anders. Bei den Schnitten FEM-019 und FEM-022 von A änderte sich dadurch die Anzahl der Iterationen um eins. Die Abbruchbedingungen und die Kontrolle des Restfehlers sind unverändert. Der [Regressionstest](src/engine/fem/plane_tests.rs) verwendet zwei Kanten aus diesem Beispiel.

| Ort | Inhalt |
| --- | --- |
| `Berechnung/V01` | `Berechnung.pdf`, `Statik.json`, `Eingabeplan.json` und bei gewählter XLSM der Unterordner `ProCasaClima` mit dem Vergleich |
| `Berechnung/V01/Methodenvergleich.csv` | Statische und stündliche Heiz- und Kühlwerte mit den überprüfbaren Excel-Werten und Differenzen |
| `Berechnung/V01/Methodenmonate.csv` | Monatlicher Heiz- und Kühlbedarf, saisonale Anteile und Temperaturmittel aus Statik und Wetterjahr |
| `Berechnung/V01/Tageslicht.csv` und `Tageslichtpunkte.csv` | Bei gewählten Räumen die Flächenanteile, FLDm, Modellparameter und Rasterpunkte mit x, y, z in Metern |
| `Plaene/V01` | `KlimaHaus.pdf`, Geometrie, Flächen, Öffnungen und Bauteile sowie DXF und bearbeitbare Ansichten |
| `Plaene/V01/Einreichplan.pdf` und `Einreichplan/` | Übersicht in A2, geometrisches Blattmodell, DXF und bearbeitbare Zeichnung `KH-00-01` mit Elementzuordnung |
| `Plaene/V01/Anschluesse.pdf` und `Anschluesse/` | Lage der Anschlusslinien, örtliche Schnitte, Schichtstärken, Anschlussliste, DXF und Ansichten für KIONOV.plan |
| `Belege/V01` | Dateizuordnung nach Phase, belegte Unterlagen und Prüfbericht des XLSX-Exports |
| `Pruefstand.html`, `Verzeichnis/` | Übersicht mit lokalen Verweisen, Schriften und Lizenztexten |
| `Pruefstand.json`, `Pruefsummen.json` | Zuordnung von Modell, Vorlage und Eingaben sowie Dateiprüfsummen |

### Einreichplan und Einzelblätter

**KlimaHaus → Pläne → Einreichplan** zeigt die Übersicht der aktiven Variante. Ein Klick auf Grundriss, Bruttogeschossfläche, Bruttovolumen, horizontale Flächen, abgewickelte Außenwände, Schnitt oder Fassadenansicht öffnet das zugehörige Einzelblatt. **Zum Einreichplan** oder Esc führt zur vorherigen Seite mit ihrem Ausschnitt und Zoom zurück. Die Angaben zum Gesamtgebäude bleiben auch auf Folgeseiten dieselben. Die Werte im Geschossstreifen gelten nur für das dort genannte Geschoss.

Der [Beispielplan der Agentur](https://www.klimahaus.it/de/beispiel-plan-fuer-klimahaus-zertifizierung--10-1145.html) und [Anlage 8, Seite 8](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=8) geben die benötigten Informationen vor. KIONOV verwendet für die Übersicht A2 quer mit 594 × 420 mm. Das Format ist eine Darstellungsentscheidung. Den Ausdruck in Originalgröße ohne Seitenanpassung anfertigen und den Maßstabsbalken nachmessen. Das Papierformat und der Maßstab stehen auf jeder Seite.

- Zwei Geschosse passen übereinander. Versetzte Fassadenteile bleiben getrennt. Zusätzliche Ansichten passen auf dasselbe Blatt, wenn ihre Geometrie beim gewählten Maßstab Platz hat. Für weitere Geschosse und Ansichten kommen Seiten hinzu.
- Die farbigen Teilflächen und die räumliche Volumendarstellung veranschaulichen den Rechenweg. Die Geschossfläche berücksichtigt die im Flächenblatt ausgewiesenen Abzüge. Die horizontalen Konturen zeigen die Projektion, die Flächenangabe berücksichtigt die Dachneigung. Fehlt für eine Teilfläche eine eindeutige Kontur, kennzeichnet die Übersicht den ungeklärten Lagebezug.
- Jeder Deckeneintrag in `Plan.json` nennt die Bezugsart. `exterior` verwendet die Außenkontur, `axis` die Achsen und `interior` das nachgerechnete Innenmaß. Bei alten Plänen mit doppelter Achskontur lässt sich die Innenkante aus den halben Wandstärken nur rekonstruieren, wenn die Wände alle Abschnitte eindeutig abdecken, der Innenumriss gültig ist und seine Fläche mit Raum- und Deckenmaß übereinstimmt. Eine Treppenaussparung in der Nettofläche begründet für sich keine Öffnung im Dach.
- Bei `partial` ist der Flächenanteil bekannt, die Teilgrenze fehlt. Bei `unlocated` lässt sich keine passende Kontur belegen. Die Ansicht zeigt in beiden Fällen die betroffenen Kennungen. Das Flächenblatt enthält die angesetzten Mengen. Ein Umriss zur Raumzuordnung ist keine gemessene Deckengrenze.
- Die langen Maßketten, die Einzelnachweise, die Zuordnung der Öffnungen zur Berechnung sowie die Anschlussdetails stehen in `KlimaHaus.pdf`, `Flaechenplaene/` und `Anschluesse.pdf`. Bei einem Umbau den erforderlichen Phasenplan ergänzen. Vor der Abgabe Außenmaße, Nordrichtung, Kennungen, Höhen, Bezug der Schnitte und alle Hinweise mit dem freigegebenen Projekt prüfen.
- Die Zeichenfläche in `Einreichplan/Plan.json` ist in Millimetern mit Ursprung links oben beschrieben. Die DXF und die bearbeitbare Zeichnung verwenden Meter. Die DXF enthält Textobjekte. KIONOV.plan 0.9 verwendet für Beschriftungen editierbare Linien. `KH-00-01-IDs.json` verbindet die Zeichnungselemente mit den Modellobjekten. Änderungen an dieser Arbeitskopie ändern die Energiebilanz nicht. Für neue Mengen die Modellgeometrie aktualisieren und die Zeichnungen neu erzeugen.

```powershell
& $bp $projekt --kh-plans ./Zeichnungen --de
python tests/check_klimahaus_submission.py ./Zeichnungen --pdf
& $bp $projekt --kh-work-plan A KH-00-01 ./Einreichplan-Arbeit --de
```

Der Test prüft Geschosszuordnung, Summen, Beschriftungen, DXF-Koordinaten und die Geometrie der KIONOV.plan-Dateien. Mit `--pdf` kontrolliert er zusätzlich Blattgröße, Platzierung aller Vektorpfade und die im PDF lesbaren Texte. Die Übersicht und ihre Einzelblätter sind Arbeitsunterlagen für die fachliche Freigabe.

Ein Plansatz enthält alle Varianten. Bei offenen Eingaben zeigen die Vorschau und der Export den jeweils letzten übernommenen Stand. **Offene Eingaben bearbeiten** führt in der aktiven Variante zum Entwurf zurück. Der Vergleich mit einer XLSX beruht ebenfalls auf dem übernommenen Projektstand.

### Zeichenhilfe für die Vorlagen 2026

Unter **Pläne → DXF-Hilfe** erscheint je Geschoss das Blatt `KH-31-G` für Brutto- und Nettoflächen und die Projektionen der Decken. Die Blätter `KH-31-V` zeigen bis zu zwölf Wandabschnitte mit Fenstern und Türen in der Ansicht. Ein Klick auf **Nachrechnen** öffnet die zugehörige Flächen-, Volumen- oder Hüllflächenberechnung. Mit Esc kommt man zurück. **In KIONOV.plan öffnen** erstellt eine bearbeitbare Kopie. Änderungen daran bleiben in der Zeichnung.

**DXF und Tabellen für alle Varianten** legt je Variante einen Ordner an. Im vollständigen Plansatz liegen dieselben Dateien unter `Plaene/Vxx/Zeichenhilfe`. Die eigenständige Ausgabe funktioniert auch ohne Excel.

```text
KIONOV-buildingphysics Projekt.kionovbp --kh-planning-aid Neuer-Ordner --de
KIONOV-buildingphysics Projekt.kionovbp --kh-work-plan B KH-31-G-0 Neue-Arbeitskopie --it
```

Die Agentur bietet die [deutsche Planungshilfe](https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html) und die [italienische Fassung](https://www.agenziacasaclima.it/it/disegno-casaclima-con-i-nuovi-tool-di-calcolo-dwg-xls--10-1225.html) an. Die Sprache der Ausgabe bestimmt die Layernamen und Listenwerte. Der Ordner enthält eigene Zeichnungen mit Modellkoordinaten in Metern. Die Ansichten sind zueinander verschoben. Die Kantenlängen bleiben erhalten. Die Sammeldatei `Zeichenhilfe.dxf` und die Einzelblätter sind Arbeitsunterlagen. Für die Einreichung bleibt der geprüfte Plansatz maßgeblich.

1. `Hinweise.md` zeigt den Stand der Quelle, Kontrollsummen und offene Punkte. Bezüge zu Wandabschnitten, Fensterkennungen und Bauteilen stehen in `Oeffnungen.csv`, `Zuordnung.csv` und `Layer.csv`. Eine Wand kann in mehreren Abschnitten vorkommen. Für die eindeutige Zuordnung die Abschnittskennung verwenden. Layer 01 bis 15 gehören zu Wänden, 16 bis 30 zu Decken und Dächern. Die Nummer des ProCasaClima-Typs wird separat geführt.
2. Die vollständigen TSV-Bereiche mit Dezimalkomma und leeren Zeilen als Werte in eine **neue Arbeitskopie** der passenden Excel-Zeichenhilfe übertragen. Die Leerzeilen löschen die Musterdaten in diesem Bereich. Die Dateien dienen zur Übernahme in die Hilfsblätter. Der Launcher erwartet sein eigenes XLSX-Format.
3. Das Blatt für die beheizte Bruttogeschossfläche erhält `BGF-A2.tsv` ab A2 bis E18. Die vorbereiteten Formeln für Fläche mal Höhe reichen nur bis Zeile 6. Für mehr als fünf Geschosse enthält `BGF-Festwerte-A2.tsv` zusätzliche Festwerte in Spalte F bis Zeile 18 und ersetzt dort die Formeln der Kopie. Bei wechselnden Höhen ist die eingetragene Höhe der Quotient aus Bruttovolumen und Bruttogeschossfläche. Den zugehörigen Schnitt und die Teilvolumen auf KH-03-V prüfen.
4. `Horizontal-A2.tsv` und `Vertikal-A2.tsv` belegen je A2 bis D300 des passenden Blattes. Bei Schrägdächern sind Projektion und Neigung angegeben. Die Ansichten verwenden die Bruttowandfläche einschließlich der darin verzeichneten Öffnungen. Pivot-Tabellen aktualisieren und die Summen mit dem Flächennachweis prüfen.

Bei übernommenen Raumflächen kann eine Treppenöffnung bereits abgezogen sein. Die Zeichenhilfe rekonstruiert die Innenkontur aus den Wandstärken nur, wenn die zugehörige Öffnung vollständig enthalten ist und der Saldo mit der Raumfläche übereinstimmt. Die Nettoansicht weist dann den Abzug auf `KH-CUT-NET` aus. Die BGF bleibt unverändert. Im älteren Muster mit Wandachsen misst die Galerie innen 34,5848 m², die Treppenöffnung 3,4944 m². Die verbleibenden 31,0904 m² sind auch im Rechenansatz für die Decke enthalten. Die Zeichenhilfe legt die geschlossene Innenkontur auf `KH-CHECK` und hält den Unterschied in `Zuordnung.csv` fest. Vor einer Übernahme die Außenmaße prüfen. Eine Öffnung im Dach ergibt sich daraus nicht.

Wenn ein Feld für eine Zuordnung fehlt oder die Kapazität überschritten wird, entfällt die betroffene TSV-Datei vollständig. Die übrigen Unterlagen nennen den Prüfbedarf. Fehlende oder nicht eindeutig ableitbare Konturen werden nicht auf eine Sollfläche skaliert. Vor einer Einreichung unter anderem die Nordrichtung, Außenmaße, Geschossbezeichnungen, Abzüge und Zuordnung der Aufbauten prüfen.

### Holzbau und Bruttogeschossfläche

Im Verfahren **N3H** oder mit dem Bonus **Neubau in Holzbauweise** gilt zusätzlich [Anlage 11, Abschnitte 2 und 3](https://bollettino.regione.taa.it/pdf/I-II/2026/47/S6/S6472601200313.pdf#page=49) in Verbindung mit der [Berichtigung](https://bollettino.regione.taa.it/pdf/I-II/2026/48/BO/BO482601200347.pdf). Der Maßstab 1:100 bezieht sich auf diese Zusatzunterlagen. Die allgemeine Übersicht darf je nach Gebäude einen anderen Maßstab haben.

1. Unter **Anforderungen → Annahmen → Bonus** die Lage jedes Geschosses festlegen. Als **UG oder Keller** markierte Geschosse bleiben im Plan sichtbar. Für den Holzbonus zählen nur die oberirdischen Geschosse. Eine fehlende oder veraltete Zuordnung lässt die Summe offen. Die Zuordnung bezieht sich auf das Projekt, die Variante und die Geometrie des jeweiligen Geschosses einschließlich der unteren und oberen Außenhöhe, soweit im Modell vorhanden. Änderungen am Projekttitel oder an der Anzeigesprache behalten sie bei.
2. **Oberirdisch im Modell** mit den Bruttogeschossflächen im Einreichprojekt abgleichen. Auch bei bestätigtem Außenmaß können unbeheizte Flächen oder Abzüge zu Unterschieden führen. Die Anwendung bietet eine Übernahme nur für vollständige Zuordnungen mit bestätigten Außenmaßen und ohne erkannten Klärungsbedarf bei den oberirdischen Konturen an. Die Übernahme erfordert eine ausdrückliche Auswahl. Die Prüfung vergleicht Eingabe und Modellsumme mit 0,005 m² Rechentoleranz für die Anzeige auf zwei Nachkommastellen. Bei abweichender Fläche bleibt die Eingabe für den Holzmassebezug maßgeblich und die Differenz zur Prüfung sichtbar.
3. Unter **Messwerte → Bonus** Bezugsfläche, anrechenbare Masse aus dem CO₂-Tool Wood und Anteil des Vollholzes aus der Region prüfen. Die getrennten Nachweise für Ausführung, Mengen, Herkunft, Produktkette, Lieferungen und Erklärungen bleiben erforderlich.
4. **Pläne → Einreichplan** öffnen. Nach den Übersichten folgen zusätzliche A2-Blätter mit Grundrissen, Flächen je Geschoss, Schnitten und Fassaden im Maßstab 1:100. Bei 100 % Druckgröße entsprechen 3 m auf dem Maßstab 30 mm auf Papier. Für das Flachdach ergänzt die App einen zweiten, quer verlaufenden Schnitt. Parallele Fassadenabschnitte mit direkt benachbarten Projektionsbereichen erscheinen zusammen, behalten aber jeweils ihr verknüpftes Einzelblatt. Überdeckte oder getrennte Projektionsbereiche bleiben in eigenen Ansichten. Größere Ansichten werden mit 1 m Überlappung geteilt. Angeschnittene Konturen erhalten keine zusätzliche Wandlinie. Geteilte Maßlinien bleiben Hilfslinien. Für die vollständigen Maße das verknüpfte Einzelblatt heranziehen. Bei fehlender Ansicht oder mehr als 512 Ausschnitten je Ansicht erscheint ein Hinweis. Gelände, örtliche Höhen und fehlende Bauangaben im Einreichprojekt ergänzen.

`Einreichplan/Plan.json` enthält für jedes Zusatzblatt die Modellfenster in Metern, die Papierfelder in Millimetern und die Verweise auf Einzelblätter. `Statik.json` hält im Abschnitt `review.timber` den Stand der Zuordnungen, beide Flächen und die Differenz fest. Die Zuordnung ändert weder die thermische Hülle noch die eingegebene Holzmenge. Ein bestandener Flächenvergleich bestätigt keine Förderung.

Die synthetische Studie entsteht mit `cargo run --release --example klimahaus_dach -- Wohnen.kionovbp Holzbau.kionovbp --holzbau` aus demselben Wohnmodell wie die A.11-Studie. In A ist die Lage des unteren Geschosses offen. In B sind beide Geschosse mit je 95,3296 m² als oberirdisch angenommen. Die Bezugsfläche nach Einreichprojekt, Holzmasse und Herkunft sind in beiden Varianten offen. `tests/check_klimahaus_submission.py Plaene --timber --pdf` führt die Papierkoordinaten der Grundrisse, Flächen, Schnitte und Fassaden auf das Modell zurück und prüft die PDF-Vektoren sowie beide CAD-Ausgaben. Die Ansichtsprüfungen `klimahaus_137_timber_sheets` und `klimahaus_137_timber_levels` verwenden den Pfad in `KIONOV_KH_LOCAL_TIMBER`.

### Schichtaufbauten im Holzbauplan

Nach den 1:100-Blättern folgen im Verfahren N3H oder mit gewähltem Holzbaubonus die **Schichtaufbauten**. Die Auswahl im Einreichplan zeigt die Kennung und Revision der Aufbauten in der aktiven Variante. Bleibt auf dem letzten Blatt eine Hälfte frei, erscheint dort ein Verzeichnis mit dem ersten Blatt je Aufbau und den zugehörigen Mengen. Bei mehr als zwölf Aufbauten verweist der Auszug auf die vollständige Positionsliste. Jedes Blatt zeigt bis zu zwei Konstruktionen mit Schichtnummern, Materialschlüsseln, Dicken und Parallelanteilen. Ein Klick in die Zeichnung oder die Tabelle vergrößert den gewählten Bereich. Mit einem Doppelklick passt das ganze Blatt wieder ins Fenster. Der Maßstab der Bauteilschnitte steht im Kopf und am Maßstabsbalken. Er wird je Blatt nach der größten darzustellenden Dicke gewählt. Die Dicke wird senkrecht zur Schicht gemessen. Quer dazu stehen die Farbflächen für die Anteile im Aufbau. Abstände und Breiten von Sparren, Ständern oder Latten sind aus den Ausführungsdetails zu entnehmen.

Die Modellgrundlage sind die tatsächlich zugewiesenen Bauteile mitsamt ihrer Revision. Außen- und Innenwände verwenden die opake Fläche des jeweiligen Modellabschnitts. Bei waagerechten Bauteilen gilt die einem Raum oder Raumpaar zugewiesene Modellfläche. Ein gemeinsamer Wandabschnitt und eine gemeinsame Decke zählen nur einmal. Die Zuordnungsflächen können von den Außenmaßen für die Energie- und Kostenrechnung abweichen. Öffnungen haben keine eigene Schichtposition in dieser Aufstellung.

- `Einreichplan/Bauteilpositionen.csv` verbindet Produkt, Geschoss, Bauteilschlüssel, Lage und Modellfläche. Bei fehlender Zuordnung bleibt der Produktschlüssel leer.
- `Einreichplan/Bauteilschichten.csv` enthält Blatt, Produkt, Schicht, Material, Anteil, Volumen, Dichte, Modellmasse und Herkunft der Materialdaten. Für eine Schicht mit zwei Materialien stehen zwei Zeilen mit derselben Dicke und Anteilen, die zusammen eins ergeben. Die Dicke bleibt einmal im Bauteil enthalten.
- `Einreichplan/Plan.json` enthält im Abschnitt `constructions` die Zuordnungen und Schichten. Die Blätter verweisen über `components` darauf. Längere Listen führen die Schichttabelle auf einem weiteren Blatt fort. Die Zeichnung bleibt dort vollständig.

Die Menge je Materialpfad ist Modellfläche × Anteil × Schichtdicke in Metern. Mit der Rohdichte ergibt sich die rechnerische Masse dieses Materials. Die Liste enthält auch Putz, Beton, Beläge und andere Stoffe, die für den Holzbonus nicht anrechenbar sind. Weder die Materialbezeichnung noch die Gesamtmasse belegt eine anrechenbare Holzmenge. Ausführung, ergänzende Bekleidungen, nicht modellierte Positionen, Herkunft und Zertifikate gesondert prüfen. Das CO₂-Tool Wood und die Nachweise gemäß Anlage 11 bleiben erforderlich.

`tests/check_klimahaus_layers.py Holzbau.kionovbp Plaene --timber` ermittelt die Positionen unabhängig aus Raumgrenzen und Decken, prüft die Materialdaten aus dem Projekt und misst die Lage und Dicke sämtlicher Schichten im Papiermodell. Die ergänzende Prüfung mit `tests/check_klimahaus_submission.py Plaene --timber --pdf` kontrolliert die Vektoren im PDF, in der DXF und in der Arbeitskopie für KIONOV.plan.

### Holzmengen mit CO₂-Tool Wood 2.0 prüfen

Die Bauweise allein genügt für den Bonus nicht. [Anlage 11, Abschnitte 2 und 3](https://bollettino.regione.taa.it/pdf/I-II/2026/47/S6/S6472601200313.pdf#page=49) unterscheidet die Funktion der Bauteile und fordert gesonderte Belege. Für die zusätzliche Mengenrechnung nutzt die App unter Windows und Linux die unveränderte [Arbeitsmappe der KlimaHaus-Agentur](https://www.klimahaus.it/de/berechnungstool-strumento-di-calcolo-co2-tool-wood--10-1357.html). Excel ist für diese lokale Rechnung nicht erforderlich.

1. In **Anforderungen → Annahmen → Bonus → Holzmengen prüfen → Quelle** das originale ZIP der Agentur hinterlegen. Die lokale Kopie liegt unter `~/.local/share/kionov/klimahaus/20230911_co2-tool.zip`. Alternativ auf beiden Systemen `KIONOV_KH_WOOD` auf das ZIP oder die daraus entpackte unveränderte XLSM-Datei setzen. Die App akzeptiert die geprüfte Ausgabe 2.0 vom August 2023 anhand von SHA-256. Sie führt keine Makros aus und schreibt weder die Originaldatei noch eine ausgefüllte XLSM-Datei.
2. Unter **Schichten** je Aufbau, Geschoss, Schicht und Anteil entscheiden. **Ausnehmen** lässt die Menge ausdrücklich unberücksichtigt. Unter **Zuordnen** die Felder B, E und F aus den Auswahllisten der Agentur wählen und die Verwendung prüfen. Die App setzt nur geprüfte, zum Bauteil passende Zuordnungen an. Bei einer Änderung der Auswahl erlischt die Bestätigung. Nach einem Wechsel der Geometrie, Variante, verwendeten Materialdaten oder Produktrevision auf geänderte und entfallene Zuordnungen achten. Die App erkennt keine Eignung am Materialnamen.
3. **Vorschau berechnen** wertet die aktuellen Eingaben im Arbeitsspeicher aus. **Übernehmen und prüfen** aktualisiert die Variante und die Ausgaben. Der Flächenbezug ist vorrangig der eingegebene Wert aus den Messwerten, ersatzweise die ermittelte oberirdische Fläche. Ohne Bezugsfläche, bei mehr als 200 angesetzten Positionen, fehlender Originaldatei oder unvollständiger Auswertung bleibt die Übergabedatei aus. Eine Teilmenge mit offenen Zuordnungen oder unbestätigter Fläche ist entsprechend bezeichnet.
4. Die eingebaute Masse in Spalte G stammt aus der lokalen Berechnung mit den Materialdaten der Agentur. Den Wert je m² in I48 mit der Summe aus G geteilt durch E11 vergleichen. Die Trockenmasse in H sowie die gespeicherte CO₂-Menge und die Masse bei eigenen Modelldichten sind getrennte Größen. Die App setzt keinen dieser Werte automatisch als belegte Holzmasse ein.
5. Die Originalmappe in einer leeren Arbeitskopie in der passenden Sprache öffnen. Auf **CO2-Tool Wood** E11 anhand der genehmigten Bezugsfläche prüfen. Aus `CO2-Tool-Input-B4.tsv` alle sieben Spalten als Werte in **Input** ab B4 einfügen. Die Datei enthält keine Kopfzeile und verwendet ein Dezimalkomma. Zahlenformat und Zeilenzahl kontrollieren. Die Berechnung in Spalte I bleibt in der Arbeitskopie erhalten. C nennt die Bauteilkennung einschließlich Revision, D den Geschossindex des Modells. Bezeichnungen, tatsächliche Mengen, nicht modellierte Positionen, Zulässigkeit, Herkunft, Lieferbelege und Zertifikate am konkreten Projekt vervollständigen. Das ausgefüllte Werkzeug und die geforderten Nachweise separat beifügen.

Im Rechenordner der Variante stehen `CO2-Tool-Positionen.csv` mit der Zuordnung zu jeder Zeile und `CO2-Tool-Wood.csv` mit der Zusammenfassung. Bei einer erfolgreichen Auswertung kommen die Übergabedatei und `CO2-Tool-Materialien.csv` hinzu. Im Berechnungsbericht stehen die Summen sowie bis zu acht offene Schichten. `Statik.json` enthält die vollständige Auswertung in `review.wood`. Maßgeblich für die Projektdatei bleibt der übernommene Stand. Die App verteilt keine Werkzeugdatei und keinen eigenen Katalog der Agentur.

Die separate synthetische Studie entsteht mit `cargo run --release --example klimahaus_dach -- Wohnen.kionovbp Holzmenge.kionovbp --holzmenge`. Sie übernimmt die konservativen A.11-Ansätze. Für diese Probe gelten beide Geschosse als oberirdisch. Die 190,6592 m² sind ungeprüft. Angenommen sind Konstruktionsvollholz für Ständer und Dachbalken, Holzfaserplatten für die entsprechenden Außenschichten und in B Brettsperrholz in der Zwischendecke. Nicht spezifizierte Platten und die Installationsebene bleiben offen. Die Eingaben für Masse und regionale Herkunft bleiben leer.

| Variante | Materialpositionen | Angesetzt | Ausgenommen | Offen | Modellmasse der Auswahl | Eingebaute Masse G | I48 |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 71 | 6 | 61 | 4 | 1.404,33 kg | 1.463,68 kg | 7,677 kg/m² |
| B | 75 | 9 | 60 | 6 | 8.491,54 kg | 8.727,82 kg | 45,777 kg/m² |

Die Teilmengen belegen den Schwellenwert von 100 kg/m² in keiner Variante. `tests/check_klimahaus_wood.py Holzmenge.kionovbp Berechnung Original.zip --lang de --pdf` rekonstruiert die Mengen aus den Raumgrenzen und den sichtbaren Dichten der lokalen Originalmappe. Für die Ausgabe ohne Werkzeug zusätzlich `--missing` und für Italienisch `--lang it` verwenden. Der Test `klimahaus_137_wood_amounts` benötigt die lokalen Pfade `KIONOV_KH_LOCAL_WOOD`, `KIONOV_KH_WOOD`, `KIONOV_KH_TEMPLATE` und `KIONOV_KH_TEST_DIR`.

Für die isolierte Arch-Linux-Prüfung ergänzt `Linux/Offline-Test.py` im Modus `--planning` die Mengenstudie mit `--planning-wood`. Der Test vergleicht die lokalen Prüfsummen von Vorlage, Werkzeug und Projekt und erwartet die Ausgabe beider Varianten in italienischer Sprache. Das Werkzeug bleibt auf dem Rechner und wird im Gast nur für die Prüfung bereitgestellt.

### Maße zwischen Plan und Modell prüfen

Unter **KlimaHaus → Pläne** einen Grundriss, einen Schnitt oder eine Fassade wählen. **Maßketten prüfen** öffnet die Liste rechts. Direkt im Plan lassen sich auch die Maßlinie und die Maßzahl anklicken. Die Liste zeigt die Länge der ganzen Kette, Anfang und Ende des ausgewählten Teilstücks und die Teilmaße in Metern. Bei einem zugeordneten Fenster oder einer Tür markiert die App die Öffnung und das zugehörige Maß. Die Statuszeile zeigt die Länge zusätzlich in Millimetern. **Zurück zum Plan** oder Escape beendet die Prüfung. Das ändert keine Maße des Gebäudes.

- **KH-02** liefert je Geschoss die äußeren Teilmaße einschließlich Rücksprüngen und direkt projizierbaren Öffnungen. Eine Raumtrennung in einer ebenen Wand erzeugt kein zusätzliches Fassadenmaß. Das Grundmaß richtet sich nach der gewählten Bezugskontur. Eine Zonenbegrenzung allein belegt kein bauliches Außenmaß.
- **KH-04** und **KH-05** zeigen Breite, Höhe, Höhenabschnitte und die waagrechten Maßketten der einzelnen Geschosse. G bzw. P steht für das Geschoss. Bei mehr als vier Geschossketten wiederholt das PDF die Ansicht mit den weiteren Ketten. Bei Platzmangel steht die Folge der Maße in der Legende. Waagrechte Ketten laufen von links nach rechts, senkrechte von unten nach oben.
- **Massketten.csv** enthält die geordneten Teilmaße je Blatt mit den beiden Endpunkten und der ungerundeten Länge im Blattkoordinatensystem in Metern. Die Spalte `printed` gibt an, ob an dieser Stelle eine eigene Maßzahl vorgesehen ist. Im DXF liegen Maßlinien auf `KH-CHAIN`, Maßtexte auf `KH-ID` und Maßhilfsstriche auf `KH-MARK`. In KIONOV.plan sind es bearbeitbare Bemaßungen. Eine Änderung am Maßtext ersetzt keine Änderung der Öffnungsgeometrie.
- Wenn im Grundriss schräge Kanten, überlagerte Außenflächen oder getrennte Abschnitte keine eindeutige Projektion erlauben, entfällt die betroffene Kette und der Bericht meldet `plan-chain`. Dann die Einzelmaße in der zugehörigen Ansicht und im Ursprungsplan abgleichen. Auch bei eindeutigem Modell sind der [Beispielplan der Agentur](https://www.klimahaus.it/de/beispiel-plan-fuer-klimahaus-zertifizierung--10-1145.html), die geltende Richtlinie und die tatsächlichen Ausführungsdetails maßgebend.

`python tests/check_klimahaus_chains.py <Pläne> --sample` vergleicht für das synthetische Haus die Modellkoordinaten, die CSV-Reihenfolge und die Endpunkte in KIONOV.plan. Je Variante werden 16 Öffnungen im Grundriss und dieselben 16 in den Fassaden geprüft. Bei anderen Projekten den Test ohne `--sample` ausführen. Die älteren Gesamtmaße der Grundrisse sind von der neuen Teilmaßliste getrennt.

### Flächen und Volumen prüfen

**KlimaHaus → Pläne → Flächen** zeigt pro Geschoss ein Blatt `KH-03-<Geschoss>`. Die Planansicht und die Seitenleiste nennen für dieselbe Teilfläche die Kennung und den Flächeninhalt. Die Seitenleiste zeigt die Rechnung mit Breite und den Höhen links und rechts in der Grundrissebene. Die Lage der Außenmaße und deren Bestätigung im Projekt getrennt prüfen. Fehlt der Außenbezug, dient die Modellkontur als vorläufiger Ansatz. Das betrifft auch das synthetische Wohnbeispiel.

Die App zerlegt die Umrisse in Rechtecke, Dreiecke und Trapeze. Sie zieht die im Modell ermittelten Flächen für geringe lichte Höhe, Lufträume und ausgeschlossene innenliegende Nebenräume gesondert ab. Eine Treppenöffnung mit einem Bruttoabzug von null bleibt in der Summe enthalten. Die Differenz bezieht sich auf die Rechensumme abzüglich der Modellfläche. Als technische Toleranz gelten 0,001 m² zuzüglich eines Millionstels der Geschossfläche. Wenn keine eindeutige Zerlegung möglich ist, den Umriss von Hand prüfen. Kurze Abschnitte können ein Nachmessen im Ursprungsplan erforderlich machen. Die Volumen stammen aus den jeweiligen Raumhöhen, Dachformen und Öffnungen des Modells. Die Zerlegung in der Grundrissebene bestätigt die Höhen nicht.

- **In KIONOV.plan öffnen** erstellt eine bearbeitbare Ansicht. Bei einem geänderten Außenmaß die Ursprungsgeometrie korrigieren und die Blätter erneut ableiten. Aus einer Änderung am Flächenblatt übernimmt die Bauphysik keine neue Gebäudegeometrie.
- **Alle Pläne exportieren** ergänzt das PDF und legt die Ansicht als DXF und als Datei für KIONOV.plan im Ordner `Flaechenplaene` der Variante ab. `Teilflaechen.csv` enthält positive Teilflächen und negative Abzüge in m². In `Flaechen.json` stehen die Modellreferenz, die ungerundeten Maße, die Rechensumme und die Prüfmerkmale je Geschoss.
- **Projektmappe** ergänzt `Plaene/V01/Flaechenplaene/Eingabevergleich.csv` und die entsprechende Datei für jede weitere Variante. Die Zeilen vergleichen F9 und F10 (Brutto- und Nettofläche) sowie F11 und F12 (Brutto- und Nettovolumen) mit dem Eingabeplan für ProCasaClima. Die Differenz ist hier Eingabe minus Modell. Bei fehlender Zahl bleibt die Differenz leer. Die Herkunft `contour` weist auf den vorläufigen Umriss hin, `model` auf die modellierte Größe und `user` auf eine Handeingabe. Eine Änderung am Eingabeplan verändert keine Maße im Plan.
- **Prüfstand** enthält je Variante in `areas` die vier Vergleiche, die Prüfsummen von Zeichnungsmodell und Eingabedaten sowie getrennte Angaben zu Mengen, vollständiger Bemaßung, Außenbezug und Bestätigung. Nur bei gleicher Projekt-, Varianten-, Modell- und Vorlagenzuordnung werden die Daten zusammengeführt. Bei einer Zahlenabweichung über 0,0000001 in der jeweiligen Einheit wird der Vergleich als abweichend ausgegeben. Ein positives Ergebnis ersetzt weder den Abgleich mit der im offiziellen Programm geöffneten Datei noch die fachliche Freigabe.

Mit `python tests/check_klimahaus_takeoff.py <Ordner>/Plaene --inputs <Ordner>/Berechnung --dxf --pdf` die vollständige Projektmappe prüfen. Der Test berechnet die Teilflächen unabhängig aus den Polygonen und vergleicht Modelle, Flächensummen, Übergabe, PDF, DXF und die Ansichten für KIONOV.plan. `--difference` erwartet einen absichtlich abweichenden Eingabewert in jeder Variante.

### Volumen und geneigte Dachflächen nachrechnen

Unter **KlimaHaus → Pläne → Flächen** das Blatt **Volumen und Decken** wählen. Die Blätter `KH-03-V0`, `KH-03-V1` usw. ordnen jedem Teilkörper eine Kennung zu. Bei einem gemeinsamen Höhenprofil liegen Profil und Projektion im selben Maßstab übereinander. Die Darstellung orientiert sich am Dachgefälle. Bei verschiedenen Raumhöhen gelten die Profile der einzelnen Räume. **In KIONOV.plan öffnen** oder `--kh-work-plan A KH-03-V1 <Zielordner>` erzeugt eine bearbeitbare Kopie. Die Geometrie im Ausgangsmodell bleibt maßgeblich.

Die [Zeichnungshilfe der Agentur](https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html) führt Bruttofläche, Bruttovolumen und horizontale Bauteile getrennt. Das Programm schneidet die Außenkontur an den Eckpunkten und am First. Für einen Streifen der Breite b mit den Tiefen d₀ und d₁ und den Höhen h₀ und h₁ gilt bei linearer Änderung

```text
V = b / 6 × [d₀ h₀ + (d₀ + d₁)(h₀ + h₁) + d₁ h₁]
```

Der mittlere Querschnitt geht mit vierfachem Gewicht ein. So bleibt die Rechnung auch dann richtig, wenn sich unter einem geneigten Dach gleichzeitig Tiefe und Höhe ändern. Eine Flächenkürzung wegen geringer lichter Höhe oder einer Deckenöffnung kürzt das umschlossene Volumen nicht automatisch. Bei eingeschlossenen Nebenräumen zählt die jeweils gewählte thermische Grenze. Bei versetzten Decken die anteiligen Dicken, bei einer Modellkontur ohne bestätigten Außenbezug die Maße prüfen. Lässt sich die Kontur nicht zerlegen, bleibt der Nachweis offen.

Im Ordner `Flaechenplaene` gehören vier Dateien zusammen.

- `Volumen.csv` enthält Maße, Projektionen und Bruttovolumen je Teilkörper.
- `Luftvolumen.csv` weist die Luftvolumen der Räume und die Zuschläge für Öffnungen aus.
- `Decken.csv` führt Positionen, Projektion, Neigung und tatsächliche Fläche je Bauteil. Bei einer Dachneigung α gilt A = Projektion / cos(α). Beispielsweise ergeben 95,3296 m² bei 35° insgesamt 116,376 m² Dachfläche.
- `Volumen.json` ordnet die Teilkörper, Höhen und Summen dem konkreten Modell zu. `Pruefstand.json` trennt unter `areas.volume` die geometrische Übereinstimmung von der Kontrolle der Eingaben F11 und F12. Ein von Hand gesetzter Wert bleibt erhalten. Die Differenz ist Eingabe minus Modell in m³.

`python tests/check_klimahaus_volume.py <Ordner>/Plaene --inputs <Ordner>/Berechnung --dxf --pdf` rechnet die Teilkörper über Flächen und Schwerpunkte nach. Der Schalter `--difference` prüft das Beispiel mit abweichenden Handeingaben.

### Hüllflächen bis zur Eingabezeile verfolgen

Unter **KlimaHaus → Pläne → Flächen** das Blatt **Hüllflächen** des Geschosses wählen. Die Blätter `KH-06-<Geschoss>` zeigen die einzelnen Wandabschnitte mit Fenster- und Türkennungen, Maßketten und den dazugehörigen Flächen. Bei mehr als sechs Ansichten entstehen Folgeblätter. Die Wandansicht liegt jeweils in der Ebene des jeweiligen Abschnitts. Das Blatt lässt sich als PDF und DXF ausgeben und in KIONOV.plan weiterzeichnen. Eine Arbeitskopie für Variante A und Geschoss 0 erzeugt auch `--kh-work-plan A KH-06-0 <Zielordner>`.

Die Bruttowandfläche umfasst alle Öffnungen. Für die opake Fläche zieht die App die Öffnungen ab. In der Hüllfläche stecken die Bruttowandflächen sowie die angesetzten Dach-, Decken-, Boden- und Schachtflächen. Öffnungen werden daher in dieser Summe nur einmal erfasst. Der geometrische Vergleich mit den Wandansichten erfasst die vertikalen Bauteile. Die übrigen Flächen stammen aus dem Modell.

1. Im Ordner `Plaene/V01/Flaechenplaene` die Liste `Huellflaechen.csv` oder `Huellflaechen.json` und die zugrunde liegenden Konturen in `Wandansichten.json` prüfen.
2. Unter `Berechnung/V01` ordnet `Flaechenzuordnung.json` die Modellteile den Eingabezeilen zu. Eine Zeile kann mehrere Wandabschnitte oder zusammengefasste Bodenflächen betreffen.
3. In der Projektmappe stellt `Flaechenplaene/Huellenvergleich.csv` die Werte aus den Plänen und dem Eingabeplan nebeneinander. Die Differenz ist Eingabe minus Modell in m². Bei Fenstern und Türen prüft die App zusätzlich die Kennung, die Zuordnung zur Wand, die Anzahl und beide Einzelmaße. So fallen auch vertauschte Breiten und Höhen auf.
4. In `Huellenvergleich.json` und in `Pruefstand.json` unter `areas.envelope` stehen die Anzahl der zugeordneten Positionen, fehlende Modellteile (`missing`) und unbelegte Zuordnungen zu Eingaben (`unassigned`). Bei einer manuell erfassten Hülle bleibt der automatische Abgleich offen. Die Eingaben in der geöffneten ProCasaClima-Datei müssen zusätzlich geprüft werden.

Mit `python tests/check_klimahaus_envelope.py <Ordner>/Plaene --inputs <Ordner>/Berechnung --dxf --pdf` die Wandkonturen, Einzelmaße, Mengen und Zuordnungen einer Projektmappe nachrechnen. Die Prüfung umfasst auch die Beschriftung der Öffnungen auf den ausgegebenen Plänen.

### Anschlussblätter drucken und im Grundriss zuordnen

`Plaene/V02/Anschluesse.pdf` enthält die Positionspläne KH-08 und die Listen auf A4. Die gezeichneten Schnitte KH-09 bis KH-12 stehen auf A3 quer. Beim Drucken das Papierformat aus dem PDF übernehmen, 100 % auswählen und den Kontrollbalken nachmessen. Bei 1:5 muss er 20 mm, bei 1:10 genau 10 mm lang sein. Die Maßzahlen nennen die realen Abmessungen in Millimetern. Das Programm wählt für jeden Schnitt einen passenden Maßstab. Die kleinere Lageübersicht ist ausdrücklich ohne Maßstab.

Die Schichtkennungen im Schnitt verweisen auf die Tabelle links. Für dünne Lagen zeigt eine Hinweislinie auf den tatsächlichen Querschnitt. Die Kennungen F, J und U stehen für Rahmen, Fuge und Überdämmung. Die farbige Linie im Lageplan zeigt die ausgewählte Kante, der Punkt ihre Projektion. Die Nummer daneben verweist auf die Positionskennung, die Bauteile und die Länge. Für Details mit mehr als zwei Positionsplänen oder mehr als zwölf Vorkommen nennt das Blatt die ausführlichen Positionspläne und die Liste KH-13. DXF und KIONOV.plan behalten die vollständige Modellgeometrie.

Die [Technische Richtlinie, Tabelle 2 mit Fußnote 2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=8) gestattet alternativ die Beilage von Ausführungsdetails. A3 ist hier eine Entscheidung für die Lesbarkeit. Vor der Einreichung sind die Einbausituation, Abdichtung, Wärmebrücken, Produktangaben und die erforderlichen Nachweise fachlich zu bestätigen. Bei fehlender thermischer Vergleichbarkeit gilt für den Neubau [Abschnitt 4.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=12).

```powershell
python tests/check_klimahaus_detail_print.py ./A11/Plaene --pdf --compact-example
```

Der [Drucktest](tests/check_klimahaus_detail_print.py) vergleicht die Blattgrößen, die Lage und Ausdehnung der Vektoren im Schnitt, die Maßstabsbalken und die Beschriftung mit `Anschluesse.json`. Für die kleinen Haus-am-Hof-Schnitte kontrolliert `--compact-example` zusätzlich die markierten Kanten, Punkte und Positionsnummern im Lageplan, die Endpunkte der Hinweislinien in den zugehörigen Schichten und den Mindestmaßstab 1:10. Ohne diese Option sind auch größere Schnitte mit anderen Maßstäben zulässig.

### Eigene Anschlussbilder für die optionale Agenturvorlage

Die Agentur beschreibt in der [Excel-Vorlage zu den Katalogdetails](https://www.klimahaus.it/de/vorlage-excel-zu-den-details-des-klimahaus-katalogs-beispiele-gaengiger-bauteilanschluesse--10-1193.html) den Befehl **Eigene Details**. Die Dateinamen stehen auf Seite 4 der Anleitung im [Download 1193](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/excel-bauteilanschluesse-nodi-costruttivi_1.zip). Die Vorlage ist freiwillig.

1. Unter **KlimaHaus → Pläne → Details** den Schnitt wählen. Bei schmalem Fenster **Eigenschaften** öffnen und **JPG für WB.xlsm** wählen.
2. Die vorgeschlagene Nummer anhand des Katalogs prüfen, eine andere Nummer wählen oder **Ohne Zuordnung** belassen. Änderungen am Projekt vor dem Export übernehmen oder verwerfen.
3. **Detailbild speichern** legt das JPG und die Liste `WB-Liste.csv` in einem neuen Ordner ab. Über **JPG gespeichert · Ordner öffnen** die Datei kontrollieren. Die Vorschau im Programm, das A3-Blatt und das Bild verwenden dieselbe Schichtgeometrie. Das JPG ist ohne Druckmaßstab. Die vollständige Legende, Nachweise und Anmerkungen stehen im PDF.
4. Zum Anzeigen in der optionalen Vorlage eine Arbeitskopie von `WB.xlsm` verwenden. Nur das fachlich passende JPG mit dem vorgegebenen Namen in denselben Ordner legen und in Excel **Eigene Details** wählen. Je Nummer ist nur ein Bild möglich. Verschiedene Schnitte für dieselbe Nummer getrennt halten.

Der Vorschlag 2 betrifft die Laibung oder Fensterbank eines Fensters mit gezeichnetem Rahmen. 5 ist für einen geneigten Dachanschluss vorgesehen, 9 für einen Sockel mit dargestelltem Erdreich. Bei offenen Geometrieangaben, Flachdach, Sturz, Türschwelle oder unklarer Kellerlage bleibt die Zuordnung offen. Die Auswahl ändert nur den Namen der Datei. Sie bestätigt keine Gleichwertigkeit mit dem Katalog und gibt keinen Wärmebrückenwert frei.

Für die gewählte Variante **Alle Details dieser Variante** aktivieren und **Alle Bilder speichern** wählen. Dabei erhält jeder Schnitt den automatischen Dateinamen. Eine manuelle Nummer gilt nur für die Einzeldatei.

Alle Varianten lassen sich in Windows und Linux in einen neuen Ordner ausgeben.

```powershell
.\KIONOV-buildingphysics.exe Haus-am-Hof-Sockelrand.kionovbp --kh-wb EigeneDetails --de
python tests/check_klimahaus_wb.py Sockelrand/Plaene EigeneDetails --pdf --example
```

Jeder Schnitt erhält einen eigenen Unterordner, zum Beispiel `V02/KH-10-025/Det._H_009.jpg`. Ohne Zuordnung trägt das Bild zunächst die Schnittkennung. Die Liste je Variante nennt Positionen, Bauteile, Länge, Modellstand und Prüfsumme des JPG. Fehlt die Geometrie, steht der Schnitt nur in der Liste. Für Italienisch `--it` verwenden. Der [Bildtest](tests/check_klimahaus_wb.py) vergleicht Positionen und Dateinamen mit `Anschluesse.json`. Mit `--pdf` prüft er über PyMuPDF, NumPy und Pillow auch die Bildausschnitte. Die Bilder entstehen aus dem Projekt. Das Programm öffnet keine Excel-Sitzung und liefert weder Katalogbilder noch Makros mit.

### Pläne prüfen und weiterzeichnen

**KlimaHaus → Pläne** zeigt Grundrisse, Schnitte, Fassaden, Positionen und Details der aktiven Variante. Mit dem Mausrad zoomen, zum Verschieben ziehen und mit Doppelklick den Ausschnitt zurücksetzen. Im Positionsplan führt die Nummer zur Schichtfolge des Anschlusses. **Zur Position** zeigt die zugehörige Lage. Die rechte Spalte enthält die Angaben zum aktiven Blatt.

**In KIONOV.plan öffnen** erzeugt eine getrennte Arbeitskopie. Liegt das Planprogramm an einem anderen Ort, lässt sich sein absoluter Pfad über `KIONOV_PLAN_EXE` angeben. Ohne gefundenes Programm öffnet **Arbeitskopie erstellen** den neuen Ordner. **Alle Pläne exportieren** schreibt für alle Varianten den vollständigen Plansatz. Die geprüfte Projektmappe bleibt beim Weiterzeichnen unverändert.

Mit installiertem KIONOV-PlanReader kann eine unter Windows oder Linux direkt geöffnete `.kplan` die Geschosse, Treppen und Fenstereinbaudaten mitbringen. Unter Linux mit `sh Plan-Suedtirol.sh Haus.kplan` beginnen und die verknüpfte Studie unter einem eigenen Namen speichern. Wer mit der verknüpften Analyse `.bp-plan.json` arbeitet, kann auf beiden Systemen unter **Pläne → Geschosse und Treppe → Geschossplan prüfen** die passende `.kplan` ergänzen. Unter Windows die Datei auswählen, unter Linux den lokalen Pfad eingeben. Die Vorschau zeigt Datei, Variante, Geschosse, Treppen, Revision und Beginn der Datei-Prüfsumme. Erst **Geschosse übernehmen** ordnet die Daten der gewählten Variante zu. Ein Wechsel der Variante oder des Planstands verwirft die Vorschau. **Planzuordnung entfernen** entfernt die manuelle Zuordnung.

Die Prüfung liest den gespeicherten Stand schreibgeschützt. Für eine `.kplan` müssen Projektkennung, Revisionsnummer und Prüfsumme der Planrevision mit der Analyse übereinstimmen. Änderungen an gespeicherten Objekten, eine unvollständige Revision oder ein laufender Schreibvorgang verhindern die Übernahme. Bei einer älteren Projektion ohne Revisionsprüfsumme eine aktuelle Analyse aus demselben Plan erzeugen. Das Linux-Paket setzt für einen neuen Grundriss weiterhin die Analyse voraus. Die Geschosszuordnung ersetzt die Ermittlung der Wände und Räume durch den Planleser nicht.

Ein vollständiger JSON-Export aus KIONOV.plan lässt sich ebenfalls zuordnen. In diesem Fall werden Projekt, Geschosse, Höhen, Deckenkonturen und Treppenöffnungen geprüft. Ein solcher Export belegt keine gespeicherte Planrevision. Die Befehlszeile prüft alle Varianten, bevor sie die Zuordnung gemeinsam übernimmt.

```text
KIONOV-buildingphysics Haus.bp-plan.json --kh-cad Haus.kplan --save Haus-mit-Geschossen.kionovbp
KIONOV-buildingphysics Haus-mit-Geschossen.kionovbp --kh-plans Planpruefung
```

Der lokale Test `tests/check_klimahaus_storeys.py` verwendet das synthetische Haus und zwei in KIONOV.plan gespeicherte Varianten. Er prüft für jede Variante zwei Geschosse, neun Raumeinträge, den zugehörigen Stand, PDF und DXF. Elf Gegenproben betreffen vertauschte oder veränderte Dateien, Revisionsangaben und offene Schreibvorgänge. Die unveränderten Prüfsummen aller Quellen werden abschließend verglichen.

Wenn die Geschosse übereinstimmen, enthält jede Grundrissdatei das Haus mit dem gewählten aktiven Geschoss. Wände, Türen, Fenster und zugeordnete Raumeinträge stammen aus der jeweiligen Variante. Türen und Fenster bleiben mit der zugehörigen Wand verbunden. Ohne passende Geschossdaten entstehen einzelne Zeichnungen. Strichzeichnungen für Schnitt, Fassade und Details bleiben als Zeichnung bearbeitbar. Die abgeleitete Kopie ersetzt das ursprüngliche Planprojekt nicht. Öffnungsrichtung, Konstruktionsdetails und Maßbezüge vor einer Verwendung prüfen.

Die Grundrisse enthalten Nordpfeil, Schnittlage und Maße. Je nach Datenstand zeigen die Ansichten Außenmaße, Grundflächen, Volumen, Dachflächen und Höhen. Bei einer geneigten thermischen Hülle kennzeichnet der Grundriss den Verlauf der 1,50-m-Grenze, sofern diese das Geschoss schneidet. Die darunterliegenden Flächen werden bei der Bruttogeschossfläche abgezogen. Die beheizte Treppe bleibt je Geschoss enthalten. Das Gebäudemodell und die gewählte Bezugsebene bestimmen, welche Abmessungen errechnet werden können. Offene Angaben und abweichende Planstärken vor der Einreichung klären.

Die Lagepläne KH-08 verbinden jedes Vorkommen mit der entsprechenden Detailnummer. Den Objektbezug über die `-IDs.json` prüfen. Zum Weiterzeichnen in KIONOV.plan die zugehörige Ansichtsdatei im Verzeichnis `KIONOV.plan` öffnen und die Bearbeitung getrennt speichern. Eine spätere Ableitung überschreibt diese externe Bearbeitung nicht. Es gibt keinen automatischen Rückfluss.

Gezeichnete Schichten allein belegen weder eine Übereinstimmung mit einem Katalogdetail noch einen berechneten ψ-Wert. Bei fehlenden Angaben sind beispielsweise Fensteranschluss, luftdichte Ebene, Sockel, Gelände, Dachrand und Feuchteschutz zu vervollständigen. Quellen für angesetzte Werte dokumentieren und gegebenenfalls die zweidimensionale Berechnung beilegen. Baustellenfotos zum entsprechenden Detail mit `#1`, `#2` usw. kennzeichnen. Zuordnung, Stand und Vollständigkeit jeder Phase prüfen.

### Arbeitskopien für alle Varianten

Unter **KlimaHaus → Pläne** erzeugt **Alle Pläne als .kplan speichern** einen eigenen Satz bearbeitbarer Dateien. Ohne den optionalen KIONOV-PlanWriter steht an dieser Stelle **Alle für KIONOV.plan speichern**. Diese Ausgabe verwendet das Projektformat JSON. Nach der Ausgabe führt **Planverzeichnis öffnen** zur Übersicht im Browser. **Ordner mit … Kopien öffnen** zeigt alle Dateien. Bei offenen Eingaben wird der bereits übernommene Stand verwendet.

- **Planverzeichnis.html** öffnet im Browser eine lokale Liste je Variante. Die Kennung führt zur Arbeitskopie, die Seitenzahl direkt zum PDF und die Spalte DXF zur CAD-Datei. Je nach PDF-Anzeige die angegebene Seite von Hand aufschlagen. Bei einer mehrseitigen Ansicht hat jede Seite einen eigenen Link. Der Unterordner **Verzeichnis** enthält die Schriftdateien und ihre Lizenzen sowie das Logo.
- **Planverzeichnis.csv** nennt für jedes Blatt die Variante, die Zahl der Zeichenobjekte, die mögliche Rückgabe, die Arbeitskopie, die DXF, die PDF-Seiten, die Einstellung der Druckvorschau und die Prüfsumme der Kopie. **Planverzeichnis.json** enthält zusätzlich die Kennungen und die Prüfsummen der zugehörigen Ausgangsdateien. Spätere Änderungen in KIONOV.plan verändern die Prüfsumme der bearbeiteten Kopie.
- **Plaene** enthält die neu abgeleiteten PDF- und DXF-Unterlagen mit den unveränderten Bezugszeichnungen. Zur Sammelausgabe gehören auch die Zeichenhilfen KH-31 als A3-Blätter mit Kontrollstrecke unter **Zeichenhilfe/Zeichenhilfe.pdf**. Bereits erstellte Projektmappen werden nicht geöffnet oder ersetzt.
- **V01**, **V02** und weitere Variantenordner enthalten bei nativer Ausgabe die neuen `.kplan`-Dateien. In **KIONOV.plan** liegen die Arbeitskopien im JSON-Format mit denselben Objektkennungen. Die Papierformate und Maßstäbe zum Weiterzeichnen sind Vorgaben für die Bearbeitung. Für den Ausdruck die Angaben auf dem jeweiligen PDF-Blatt beachten.

Die Arbeitskopien behalten die Maße in Metern. Die Blattwahl berücksichtigt die Druckfläche von KIONOV.plan und den Platz für Maßketten. Der Writer prüft jede aktive Ansicht mit der Druckvorschau von KIONOV.plan. Passt eine große Übersicht selbst bei A1 und 1:200 nicht ins Fenster, bleibt sie maßhaltig bearbeitbar. Der Eintrag **PDF zum Drucken verwenden** führt dann zum Originalblatt aus .buildingphysics. Die Vorschauprüfung bewertet die Blattgrenzen. Ob die Beschriftung lesbar ist und alle Angaben vorliegen, muss am konkreten Plan geprüft werden.

Im Beispiel R Solar beträgt der seitliche Rand der Übersicht KH-00-01 auf A2 jetzt 18 mm. Bei 1:250 entspricht das einer Zeichenbreite von 139,50 m. In KIONOV.plan beansprucht sie auf A1 bei 1:200 genau 697,5 mm von 703 mm nutzbarer Breite. Die Richtungen und Längen der gezeichneten Bauteile bleiben gleich. Damit passen auch die beiden Übersichten in die Druckvorschau. Der [Test des Plansatzes](tests/check_klimahaus_plan_set.py) prüft für R Solar die 185 Blätter beider Varianten. Nach eigener Bearbeitung die Vorschau erneut prüfen.

**R mit Sockel F2 und A.11** hat in Variante A 93 und in Variante B 96 bearbeitbare Ansichten. Der [Plansatztest](tests/check_klimahaus_plan_set.py) prüft mit `--raft` die Blattliste und die Bearbeitungsstände beider Varianten. Je Variante kommen gegenüber R Solar ein Erdreichplan KH-21-0 und ein separates Fensterbankdetail hinzu. Dadurch können sich nachfolgende Detailnummern ändern. Die Zuordnung läuft über die Anschlusskennung im jeweiligen Planstand.

| Gegenstand | A | B |
| --- | --- | --- |
| Erdreich, 95,3296 m² und 41,44 m Umfang | KH-21-0 | KH-21-0 |
| Sockel J-0047 bis J-0058, zusammen 38,90 m | KH-10-026 bis KH-10-028 | KH-10-027 bis KH-10-029 |
| Fensterbank J-0113 | KH-11-044 | KH-11-048 |
| Türschwelle J-0122, 1,10 m | KH-12-047 | KH-12-051 |

```powershell
& $bp ./Sockel.kionovbp --kh-native-plans ./Sockel-Plaene --de
python tests/check_klimahaus_plan_set.py ./Sockel-Plaene --raft --native --pdf --app $bp --study ./Sockel.kionovbp
```

Die Übersicht KH-00-01 nennt je Geschoss das zugehörige Blatt der Wandabwicklung und die Zahl der Detailblätter. Fehlt eine Wandabwicklung, entfällt der Verweis auf KH-06. Der Sprachvergleich prüft für dieselbe Studie alle DXF-Elemente, die Koordinaten, die Schriftpositionen und die Zuordnung der Layer. Der italienische Anschlussbericht der Sockelstudie braucht eine zusätzliche Seite für die Legende. Deshalb wird der Link zu einer Zeichnung in jeder Sprache anhand der tatsächlich gedruckten Kennung geprüft.

In KIONOV.plan bestehen kurze Beschriftungen aus bearbeitbaren Linien. Die Zahl der Zeichenobjekte ändert sich dadurch mit der Sprache. Beim Grundriss zählt jeweils das auf dem Blatt sichtbare Geschoss. Weitere Geschosse in derselben Arbeitskopie werden separat geprüft.

| Studie | Ansichten A / B | Objekte Deutsch | Objekte Italienisch |
|---|---:|---:|---:|
| R Solar | 91 / 94 | 50.019 | 49.428 |
| Sockel F2 und A.11 | 93 / 96 | 51.025 | 50.434 |

Für den [Sprachvergleich](tests/check_klimahaus_plan_languages.py) beide Ausgaben aus derselben Studie erzeugen. Das Beispiel prüft zusätzlich die gespeicherten Arbeitskopien und jedes verlinkte PDF-Blatt. Für R Solar entfällt `--raft`.

```powershell
& $bp ./Sockel.kionovbp --kh-native-plans ./Sockel-DE --de | Out-Host
& $bp ./Sockel.kionovbp --kh-native-plans ./Sockel-IT --it | Out-Host
python -B tests/check_klimahaus_plan_languages.py ./Sockel-DE ./Sockel-IT --native --raft --pdf
```

Der [Abgleich der Wärmebrücken](tests/check_klimahaus_joint_balance.py) prüft mit `--pdf` auf der Berichtsseite die wirksame Summe in `HWB-Qh!J15`, die Summe der geprüften Eingaben und die einzelnen Korrekturen aus `WB-PT` gegen die Daten aus `Statik.json`.

Ein Grundriss KH-02 ist an die Variante und den Stand des Modells gebunden. Bei einem vorhandenen Grundstück KH-30 können geschlossene Umrisse geprüft werden. Die App prüft bei der Ausgabe, dass die unveränderte Arbeitskopie keine Änderung des Modells vorschlägt. Alle übrigen Ansichten sind eigenständige Zeichnungen, darunter Schnitte, Fassaden und Anschlussdetails. Sie lassen sich bearbeiten. Änderungen an Linien und Maßketten werden nicht in die Bauphysik übertragen.

```powershell
& $bp $studie --kh-work-plans ./Bearbeitung-JSON --de
& $bp $studie --kh-native-plans ./Bearbeitung-Plan --de
```

Beide Befehle benötigen einen neuen Zielordner und laufen unter Windows und Linux. Der zweite Befehl setzt `KIONOV-PlanWriter.exe` bzw. `KIONOV-PlanWriter` und die gleichnamige Datei mit der zusätzlichen Endung `.sha256` neben der App voraus. Die Prüfsumme schützt vor Verwechslungen im Paket. Sie bestätigt keinen Herausgeber. Bei einem Fehler wird kein Ergebnisordner bereitgestellt. Mit der ersten Option kann unabhängig davon eine JSON-Ausgabe erstellt werden.

### PLAN-Komponenten bauen

PDF, DXF und die bearbeitbaren JSON-Dokumente funktionieren mit den öffentlichen Downloads. Für native `.kplan`-Dateien benötigt die App zusätzlich die passenden lokalen PLAN-Komponenten. Der Writer speichert die erste Revision mit dem Modellkern von PLAN und liest sie zur Kontrolle erneut ein. Die App prüft Kennungen und Zeichenobjekte. Der Reader liefert für eine bearbeitete Kopie den Stand aus PLAN zurück. Die Originalprojekte bleiben unverändert.

Dazu die [öffentliche PLAN-Quelle](https://github.com/KION-OV/KIONOV.plan/tree/e57f6784f4a96dde90118afcbc47cf2ae6347a08) neben diesem Repository als `KIONOV-plan` auschecken oder `KIONOV_PLAN_ROOT` auf den absoluten Pfad zum PLAN-Checkout setzen. Darin liegt der Ordner `Plan-Rust`. Der geprüfte Stand ist `e57f6784`. Der Bau benötigt Python und die [Werkzeuge für die App](Entwicklung.md). Die Helfer werden in temporären Ordnern gebaut. Für die spätere Nutzung ist kein Python nötig.

```powershell
# Im Verzeichnis Buildingphysics-Rust. Bei abweichendem Pfad zuerst KIONOV_PLAN_ROOT setzen.
# Abhängigkeiten der Helfer einmal vor dem Offline-Bau laden.
python -B Linux/PlanReader/build_writer.py --target-dir target/plan --fetch-only
./Bauen.ps1 -MitPlanReader -MitPlanWriter
./Linux/Bauen-portabel.ps1 -MitPlanReader -MitPlanWriter
```

Der Windows-Bau legt `KIONOV-PlanReader.exe` und `KIONOV-PlanWriter.exe` neben die App. Für Linux liegen die Dateien ohne `.exe` im Ordner `Linux`. Mit `-NurPlanReader` und `-NurPlanWriter` lassen sich die Linux-Komponenten einzeln bauen. Für ein eigenes Zielverzeichnis steht `python -B Linux/PlanReader/build_writer.py --target-dir target/plan --jobs 2` zur Verfügung. Mit `--reader` entsteht der Reader und mit `--linux` die Linux-Ausgabe. Die Cargo-Dateien `kionov-plan` und `kionov-planwriter` aus dem jeweiligen Release-Ordner auf die oben genannten Namen umbenennen und die SHA-256-Dateien zum gewählten Dateinamen neu erzeugen.

Für die grafische Bearbeitung den Pfad zur PLAN-Anwendung mit `KIONOV_PLAN_EXE` angeben oder die Anwendung als `KIONOV-plan.exe` unter Windows bzw. `KIONOV-plan` unter Linux neben KIONOV.buildingphysics bereitstellen. Die [Paketprüfung](tests/check_plan_writer_package.py) prüft fehlende, beschädigte und plattformfremde Dateipaare. Öffentliche Pakete enthalten keine PLAN-Programme.

Der [unabhängige Test](tests/check_klimahaus_plan_set.py) liest die Zuordnungen und bei nativer Ausgabe alle Objekte und Geschosse aus den SQLite-Dateien. `--solar` prüft die 91 und 94 Zeichnungen des Beispiels Haus am Hof R. Mit `--native --reader` und dem Pfad zur installierten Plan-Anwendung lässt er alle Dateien auch von KIONOV.plan öffnen. `--app` und `--study` testen die Vorschau, die falsche Variante und eine unabhängige Zeichnung. `--pdf` öffnet mit PyMuPDF die verlinkten Seiten und prüft die Kennungen. `--guards` prüft bei nativer Ausgabe den Umgang mit fehlenden oder widersprüchlichen Prüfsummen, bestehendem Ziel und konkurrierenden Ausgabeoptionen. Der [Grundstückstest](tests/check_klimahaus_parcel_edit.py) kann mit `--series` den Ordner der italienischen Sammelausgabe und mit `--writer` den Pfad zum Writer verwenden. Er bearbeitet dann für beide Varianten die aus der Sammelausgabe stammenden Konturen und liest den geänderten Stand in beiden Formaten zurück. Im Arch-Test kann beim Jahresbeispiel die lokale Prüfsumme des Linux-Writers mit `KIONOV_KH_PLAN_WRITER_SHA256` angegeben werden. Ohne diese Angabe prüft der Test die JSON-Ausgabe.

Der [Geometrietest](tests/check_klimahaus_plan_core.py) baut einen eigenen Prüfaufruf in einer temporären Kopie der PLAN-Quellen. Er liest die Projekte mit dem PLAN-Dateiformat und vergleicht die Raumstempel und Flächen aller enthaltenen Geschosse. Für ein modelliertes Dach prüft er zusätzlich Kontur, Dreiecke und First. `--phase-check` vergleicht bei einem Umbau die Mengen für Bestand, Abbruch und Neubau mit der Bilanz von buildingphysics. Dafür muss mindestens ein Grundriss einen gespeicherten Bestand haben. Die Toleranzen liegen bei 0,00001 m² für die Raumfläche und 0,000001 m³ bzw. m² für die Phasenmengen. Der [zweite Test](tests/check_klimahaus_plan_return.py) schreibt eine neue native Datei, öffnet sie erneut in PLAN und prüft das zurückgeschriebene JSON. Beide Tests verwenden dieselben festgelegten Abhängigkeiten wie der Writer.

```powershell
& $bp ./Beispiel/Bauteile.kionovbp --kh-renovation-example --save ./Umbau.kionovbp --de
& $bp ./Umbau.kionovbp --kh-plans ./Umbauplaene --de
python -B tests/check_klimahaus_plan_core.py ./Umbauplaene --strict-areas --phase-check ./Umbauplaene/V02/Bauphasen/Bilanz.json
python -B tests/check_klimahaus_plan_return.py ./Umbauplaene/V02/KIONOV.plan/KH-02-0.json --dest ./Rueckgabe
```

### Änderungen aus einem Grundriss zurückholen

1. **KlimaHaus → Pläne → Grundriss** öffnen. Variante und Geschoss prüfen. **In KIONOV.plan öffnen** oder **Arbeitskopie erstellen** erzeugt ein eigenes Projekt mit einer Kennung für diese Variante und diesen Stand. Bei verknüpften Geschossen enthält die Kopie das ganze Haus.
2. In KIONOV.plan die Öffnungen bearbeiten oder im Raumbuch Name und Nutzung anpassen. Eine neue `.kplan` speichern oder das vollständige Projekt als JSON exportieren. Beide Formate können unter Windows und Linux zurückgelesen werden. Maßlinien, Zeichnungstexte und Türanschlag verbleiben in der Kopie.
3. **Änderungen aus Plan prüfen** zeigt bei jedem Fenster und jeder Tür die geänderten Maße in Millimetern. Der Abstand bezieht sich auf den Anfang des Wandabschnitts im jeweiligen Raum. Ein Wechsel zu einem anderen Raum entlang derselben durchgehenden Außenwand erscheint als eigene Zeile. Im Raumraster mit verschobenen Wandachsen und bei Innenwänden muss die Öffnung innerhalb ihres Abschnitts bleiben.
4. Über **Zurück zum Grundriss** oder die Esc-Taste die Vorschau verlassen. Erst **In Variante … übernehmen** ändert das Modell. Die andere Variante bleibt erhalten. Die Bezeichnung der Raumnutzung im Plan ersetzt kein bauphysikalisches Nutzungsprofil.
5. Als neuen Stand speichern. Hüllflächen, Sonnenschutz, zugeordnete Produkte und Anschlussdetails prüfen. Bei manueller Eingabe der Hülle die entsprechenden Felder separat aktualisieren. In der Statik neu rechnen, die Stundenrechnung für den neuen Stand ausführen und die Pläne erneut erzeugen. Umfang und Zuordnung der Belege prüfen. Für den Excel-Abgleich eine neu gerechnete Mappe verwenden.

Die Vorschau übernimmt alle Öffnungsmaße gemeinsam. Vertauschte Fenster sind zulässig, überlappende Öffnungen oder falsche Wandbezüge verhindern die gesamte Übernahme. Gelöschte und neu gezeichnete Objekte mit wiederverwendeter Nummer, eine andere Variante und ein geänderter Stand werden abgewiesen. Neu angelegte oder entfernte Öffnungen, geänderte Wandachsen, Geschosshöhen, Treppen und Außenkonturen erfordern eine Änderung am Quellmodell und eine erneute Abstimmung der Gebäudestudie. Ein vorhandener Excel-Vergleich wird nur bei der geänderten Variante gelöst. Die Quelldateien und früheren Berichte bleiben erhalten.

Unter Windows prüft der installierte Planleser die gespeicherte Arbeitskopie. Unter Linux prüft die App lokal das Dateiformat KIONOV.plan 2, die Revisionsfolge, den Inhalt und die Zuordnung der Öffnungen zu ihren Wänden. Beide Wege prüfen den Projekt- und Variantenbezug und lesen die Datei nur. Vor der Übernahme den Speichervorgang in KIONOV.plan abschließen. Für die Zuweisung eines fremden Geschossplans oder eine vollständige Modellverknüpfung gelten weiterhin die oben beschriebenen eigenen Importwege.

Die Befehle verwenden für jede Ausgabe einen neuen Namen. Die Vorschau enthält Projekt, Variante, Prüfsumme der Arbeitskopie und die betroffenen Maße und Räume. Die gespeicherte Studie kann anschließend wieder über `--kh-dossier` ausgegeben werden.

```powershell
& $bp $projekt --kh-work-plan A KH-02-0 ./Bearbeitung
# Die Kopie aus Bearbeitung/KIONOV.plan in Plan als Bearbeitung/Neu.kplan speichern.
& $bp $projekt --kh-plan-preview A ./Bearbeitung/Neu.kplan ./Aenderungen.json
& $bp $projekt --kh-plan-return A ./Bearbeitung/Neu.kplan --calculate --save ./Entwurf-A.kionovbp
```

Der synthetische Test `tests/check_klimahaus_plan_edit.py` ändert in jeder Variante vier Fenster, eine Tür und einen Raumnamen, wechselt das aktive Geschoss und prüft die Flächenbilanz. Im geänderten Gebäude liefert die Statik 4.846,74 und 5.049,36 kWh Heizwärme sowie 3.915,61 und 1.944,96 kWh sensible Kühlung pro Jahr. Im Vergleich mit neu berechneten Excel-Mappen stimmen die 646 und 789 Eingaben sowie 2.052 und 2.059 verglichenen Ergebnisse überein. Die Stundenrechnung weicht bei der Heizwärme um −34,16 % bzw. +1,41 % ab. Das Beispiel enthält angenommene Anlagendaten und einen offenen Hinweis zum Flächenbezug.

### Baustellenfotos und Ausführungsorte

Unter **Nachweise → Baustellenfotos** die Dateien für die aktive Variante auswählen. Unter Linux lokale Pfade zeilenweise eintragen. Im Bereich **Anschlussliste** lässt sich auch zuerst ein Detail aus dem Modell wählen. Vier Arten von Zuordnungen sind möglich.

- **Anschlusstyp** dokumentiert die Bauweise. Weitere Vorkommen dieses Typs erhalten dadurch kein eigenes Foto.
- **Position** bezieht sich auf eine einzelne Anschlusslinie. Nach Positionsnummer, Raum oder Bauteil suchen und die Lage im Blatt KH-08 prüfen.
- **Bauphase** und **Anlage** verwenden eine eindeutige Bezeichnung aus der Projektplanung.

Die Richtlinie zeigt als Dateinamen etwa `A.N1a#1` in [Anlage 8, Tabelle 2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=9). Den Anschlusscode aus dem passenden Nachweis übernehmen und die erste Fotonummer festlegen. Fehlt bei Anschlüssen der Code, verwendet die App die Kennung des Ausführungsdetails. Ein eingetragener Katalogcode belegt keine thermische Vergleichbarkeit. Bei einer Serie die Reihenfolge der ausgewählten Dateien prüfen. **Zuordnung übernehmen** und das Projekt speichern.

Je Variante liegen die unveränderten Dateien gemeinsam unter `Belege/V01/Fotodokumentation` bzw. `Belege/V02/Fotodokumentation`. PDF, TIF, TIFF, PNG, JPG und JPEG sind zulässig. `Fotoverzeichnis.pdf` und `Fotoverzeichnis.csv` zeigen die Zuordnungen und zurückgestellten Aufnahmen. Das Verzeichnis führt auch die Angabe zum Maßband. In der CSV stehen zusätzlich Originalname und Prüfsumme. Das Programm prüft Dateizuordnung und Modellstand. Ob die Materialdicken und die Ausführung erkennbar sind, prüft die zuständige Fachperson.

Die Eingabe über die Kommandozeile verwendet dieselben Modellkennungen und Prüfungen. Im Beispiel wird der Position `J-0001` ein fachlich vorab zugeordneter Code mit Fotonummer gegeben. Für einen Typ die Detailnummer anstelle der Position einsetzen. Für Bauphase oder Anlage dienen `phase` bzw. `plant` als Bezug.

```powershell
& $bp $projekt --kh-photo A J-0001 'A.N1a#1' './Foto.pdf' --save ./Mit-Foto.kionovbp
& $bp ./Mit-Foto.kionovbp --kh-dossier ./Pruefung-Fotos
```

### Rot-Gelb-Plan für einen Umbau

1. In der geplanten Variante unter **KlimaHaus → Statik → Modell und Hinweise → Rot-Gelb-Plan** den Bestand wählen. Als Quelle dient eine andere Variante desselben Projekts oder ein gespeicherter Bestand aus KIONOV.plan. Ohne Auswahl bleibt der Vergleich aus. Bei einer geänderten Quelle den Bestand neu einlesen und die Zuordnungen prüfen.
2. Änderungen der Konstruktion je Position als erhalten oder ersetzt kennzeichnen. Auch eine Öffnung mit unveränderten Maßen kann ersetzt werden. Die Auswahl übernehmen und neu rechnen.
3. Unter **Pläne → Bauphasen** die Grundrisse KH-22 je Geschoss und die Wandabwicklungen KH-23 prüfen. Die Wandabwicklung zeigt den Ausgangszustand oben und den geplanten Zustand unten. Eine Markierung im Grundriss zeigt die Lage der betroffenen Öffnung. Abbruch und Neubau können dabei nebeneinander liegen. Die tatsächliche Lage und Höhe sind der Abwicklung zu entnehmen.
4. Unter **Pläne → Einreichplan** das A2-Blatt mit dem gewünschten Geschoss oder der Wandnummer wählen. Ein Klick in die Zeichnung öffnet KH-22 oder KH-23. **Zum Einreichplan** führt zum selben Blatt zurück. Bei wenig Platz kann man dafür Esc verwenden. Die Tabelle verknüpft die Kürzel der Bauphasen mit den Bauteilkennungen der Berechnung. Die Ausführung und die Fotos vor Ort sind gesondert nachzuweisen.

Für den gegebenenfalls geforderten [Rot-Gelb-Plan nach Anlage 8](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=8) sind Bestand, Abbruch und Neubau in PDF und DXF schwarz, gelb und rot gekennzeichnet. Die DXF-Farbindizes sind 7, 2 und 1. Beim Druck auf hellem Papier die Ausgabe von Index 7 prüfen. Die Kürzel B, A und N ergänzen die Farben. AF21 und NF21 bezeichnen beispielsweise Ausbau und Ersatz von F-21. In der italienischen Ansicht lauten die Kürzel E, D und N.

In KIONOV.plan sind KH-22 und KH-23 als Linien bearbeitbar. Die Grundrisse KH-02 enthalten zusätzlich die gespeicherten Wände und Öffnungen in `cad_ng.phases`. KIONOV.plan verwendet für seine eigene Phasenansicht je nach Version andere Farben und kann bei einer Dickenänderung die ganze Wand als Austausch behandeln. Für den Mengenabgleich in buildingphysics steht `Bauphasen/Bilanz.json` mit Quelle, Einzelpositionen und Summen zur Verfügung. Beim Vergleich gerader Wände mit rechteckigen Öffnungen bleibt das gemeinsame Volumen erhalten, soweit kein Ersatz vorgegeben ist. Freiformen, Dachverschnitte, Eingriffe nur in einzelne Schichten und der tatsächliche Bauablauf sind gesondert zu prüfen.

`Beispiel/KlimaHaus-Bauphasen.json` behandelt ausschließlich für einen fiktiven Umbau A als Bestand von B. W-1 bleibt erhalten, F-21 wird ersetzt. Bei W-5 ändern sich 0,40 m² und 0,10 m² Wandfläche. Mit 36 cm Wandstärke ergibt sich eine Abnahme von 81,5454 m³ um 0,1440 m³ und eine Zunahme um 0,0360 m³ auf 81,4374 m³. Für einen gespeicherten Planbestand statt einer Variante genügt unter `--kh-settings` die Angabe `"phase": {}`. Die Auswahl wirkt auf die Vergleichspläne und lässt die Energieeingaben der jeweiligen Variante unverändert.

Bei hinterlegtem Bestand enthält `Einreichplan.pdf` nach der Übersicht die Bauphasenblätter. Die Zuordnung zu den einzelnen Plänen, der Maßstab, der Ausschnitt in Metern und die Platzierung in Millimetern stehen in `Einreichplan/Plan.json` unter `pages[].phase`. Die Linien kommen aus denselben Grundrissen und Abwicklungen wie `Bauphasen/Bauphasen.json`. Ein Blatt enthält bis zu 22 Positionen. Bei Bedarf folgen weitere Blätter mit derselben Geometrie. `Einreichplan/KH-00-*.dxf` und `Einreichplan/KIONOV.plan/KH-00-*.json` enthalten die maßstäbliche Zeichnung in Modellmetern. Den PDF-Ausdruck bei 100 % am Maßstabsbalken prüfen.

**Beispiel mit Bestand und Sanierung**

`KIONOV-buildingphysics.exe Beispiel/Bauteile.kionovbp --kh-renovation-example --save Umbau.kionovbp --de` legt eine eigenständige Studie an. Unter Linux entsprechend `./KIONOV-buildingphysics` aufrufen. Das mitgelieferte Ausgangsmodell enthält 24 Wetterstunden. Mit der lokalen unveränderten Jahresdatei des Beispiels werden auch die Stundenwerte über das ganze Jahr berechnet. Der Aufruf wendet ausschließlich auf das unkonfigurierte Beispiel `DEMO-HUELLE-6` die Angaben aus `Beispiel/KlimaHaus-Wohnen-Umbau.json` an. Das Ergebnis mit `--kh-dossier Ausgabeordner` in einen neuen Ordner schreiben.

Angenommen sind eine Wohnung in Bozen auf 262 m, vier Personen, Baujahr 2003 und ein Umbau ohne Erweiterung. A ist der Bestand (J8 = 5). B zeigt den Fensterumbau (J8 = 4) mit Prüfziel KlimaHaus R und Verfahrensvorschlag S2R. Der Anteil unter 25 % ist eine Eingabe für den Prüffall. Die Einstufung des Eingriffs, die Erfüllung der Anforderungen und die Freigabe bleiben offen. `tests/check_klimahaus_phases.py Ausgabeordner/Plaene --renovation Umbau.kionovbp Ausgabeordner/Berechnung` prüft die Kennungen und Öffnungsflächen aller 15 Fenster gegen die Eingaben beider Varianten. Die DXF-Farben, KIONOV.plan-Geometrie und die bedruckten A2-Flächen kontrolliert zusätzlich `tests/check_klimahaus_submission.py Ausgabeordner/Plaene --pdf`.

## Reproduzieren und vergleichen

### Neue Beispiele prüfen

Der Test `cargo test --lib climate_examples` prüft die Trennung von Eingabe und neuer Studie. Für die Oberflächenprüfung `klimahaus_137_climate_examples_entry` zusätzlich eine lokale Vorlage, `KIONOV_KH_VMC`, `KIONOV_KH_RESIDENTIAL_BASE` und einen freien `KIONOV_KH_TEST_DIR` bereitstellen. Die Prüfung deckt beide Sprachen, schmale Fenster und das Abbrechen oder Bestätigen eines Projektwechsels bei ungespeicherten Änderungen ab.

`tests/check_klimahaus_nature_example.py` liest die gespeicherte Projektdatei unabhängig von der App. Die Argumente sind die erzeugte Studie, der Modus `nature`, `r` oder `vmc` und die unveränderte Basis. Optional prüft `--result` die statischen Ergebnisse und `--original` für Nature oder R die Übereinstimmung mit einer bestehenden Vergleichsstudie. Die Notizen und die separat zugewiesene Excel-Referenz bleiben beim letzteren Vergleich ausgenommen.

Unter Linux prüfen `--planning --planning-residential --planning-nature` gemeinsam auch die drei neuen Beispiele mit dem Wettertag und dem Wetterjahr. Die Prüfung der Gerätezuteilung bei fehlender Liste erfolgt vor dem ersten Import einer Liste in den Gast. Die Option `--ram-work` des Offline-Tests legt die Ein- und Ausgaben der Planungsprüfung im Arbeitsspeicher des Testsystems ab. Das schreibgeschützte ISO enthält die lokal geprüften Testdaten in einem komprimierten Archiv. Der Gast bekommt 2.816 MiB RAM. Die Archivgröße und ihre Prüfsumme stehen nach einem erfolgreichen Lauf in `environment.json`. Umfangreiche Prüfungen mit `--planning-workbook` können in getrennten Testordnern erfolgen. Für den umfassenden Rückimport mit `--planning-import` das normale separate Testlaufwerk verwenden.

Immer neue Ausgabeziele verwenden. Der erste Aufruf erzeugt das synthetische Haus. Den zweiten Aufruf für abweichende Fachprüfungen in einer eigenen Kopie verwenden. Der dritte Aufruf exportiert die ursprünglichen Varianten mit den zugehörigen XLSM-Dateien. Die beiden Pfade in `$a` und `$b` vorher aus den jeweiligen Launcher-Projekten übernehmen.

Das folgende Beispiel nutzt eine eigene stündliche [Wetterdatei für Bozen](#wetterjahr-für-das-stundenmodell-wählen). Ersetze den Pfad und das Jahr gemeinsam. Für die historische Gegenprobe mit 2022 kann der Zusatz `--kh-weather-year 2024 ./Bozen.csv` entfallen, wenn die lokale Bozner Zeitreihe in `Beispiel/Details12/Bozen.kionovbp` vorhanden ist. Diese Zeitreihe gehört nicht zum öffentlichen Download.

```powershell
cargo run --release --example klimahaus_jahr -- ./Jahr --kh-weather-year 2024 ./Bozen.csv
$bp = "./KIONOV-buildingphysics.exe"
$projekt = "./Jahr/Haus-am-Hof.kionovbp"
& $bp $projekt --kh-settings Beispiel/KlimaHaus-Prueffaelle.json --save ./Fachtest.kionovbp
& $bp $projekt --kh-dossier ./Vergleich --kh-reference A $a --kh-reference B $b --de
& $bp --kh-verify-dossier ./Vergleich
```

Für den Eingabennachweis die aus den beiden Projekten exportierten XLSX als `$xa` und `$xb` einsetzen. `--kh-xlsx-final` steht für die Abschlussphase. Jede Zuordnung gilt für den jeweils geprüften Stand. Belegdateien in der lokalen Ablage beim Umzug des Projekts mitnehmen.

```powershell
& $bp $projekt --kh-xlsx A $xa --kh-xlsx B $xb --kh-reference A $a --kh-reference B $b --save ./Mit-Belegen.kionovbp
& $bp ./Mit-Belegen.kionovbp --kh-dossier ./Mit-Belegen --de
python tests/check_klimahaus_dossier.py ./Mit-Belegen --require-xlsx
python tests/check_klimahaus_plans.py ./Mit-Belegen/Plaene
```

### Ansuchen für Südtirol

Unter **KlimaHaus → Statik → Ansuchen** oder über den ersten Eintrag der **Nachweise** das Verfahren für die ausgewählte Variante festlegen. Das [Formular der Agentur, Version 2026.11.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/anszert_riccert_standard_bz_v2026112.pdf) enthält im Auslieferungszustand bereits B2. Die App verlangt eine ausdrückliche Auswahl. Die Zuordnung vergleicht den Kodex mit dem Standort, der Art des Eingriffs in J8, dem Zertifizierungsziel, der Rechenklasse und dem Energiebonus. Sie trifft keine behördliche Entscheidung. Die Stichtagswahl zum SUAP-Antrag erfordert eine Bestätigung. Für den 21.03.2025 selbst bleibt der Zeitpunkt offen, da das Formular nur die Zeit davor und danach nennt.

Die Netto-Schätzung wendet [BLR 167/2024, Anhang A](https://api.integrations.services.siag.it/delibere/v1/delibere/VoRQaccDGAuFjaeWZh+yww==/document#page=4), [BLR 798/2025, Punkt 1](https://api.integrations.services.siag.it/delibere/v1/delibere/0JS8UJFcscIaeiZRMJ6uEg==/document#page=3) und die [Agenturtarife für Nature](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/tarife-zertifizierung-bz-tariffe-certificazione-bz-10042024_signed.pdf#page=4) an. Die beheizte Nettofläche aus F10 dient als Vorschlag. Bei abweichender Tariffläche beide Angaben prüfen. Nature hat einen gesonderten Zuschlag. Bei öffentlichen Gebäuden die Voraussetzungen für eine Befreiung klären. Die Schätzung lässt Mehrwertsteuer, Zusatzleistungen und Messungen offen. Die Agentur bestätigt den Betrag.

- Ein früherer Ausweis in Gold, A oder B und die neue Rechenklasse sind unabhängige Angaben. Bei kleinen Eingriffen ohne Erweiterung ist die Vorzertifizierung relevant. Bei genau 25 % erneuerter Hüllfläche die Zuordnung mit der Agentur klären. Das [Dekret 6/2025, Art. 2](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=4) und der Tarifbeschluss verwenden strikte Grenzen.
- Für [B3](https://www.klimahaus.it/de/b3-richiesta-classe-g-ansuchen-zertifizierung-klasse-g--10-1039.html) gelten ein eigener Antrag, Baujahr vor 1991 und die Prüfung auf energetische Sanierung wesentlicher Bauteile. Bei B4 zusätzlich die Altberechnung und den [Fragebogen Anlagentechnik](https://www.klimahaus.it/de/b4-anlage-zum-ansuchen-vervollstaendigung-aelterer-energieausweise-fragebogen-anlagentechnik--10-1053.html) prüfen. Das Vervollständigen eines Altbestands ist ein anderer Vorgang als die nach BLR 798/2025, Punkt 2 kostenlose Erneuerung nach Art. 7, die Neuausstellung oder ein Duplikat eines gültigen Ausweises.
- Unter **Bauvorhaben** und **Kontakte** lassen sich Bezeichnung, Gemeinde, Bauparzelle und Name des Technikers aus E13, E15, E18 und E19 übernehmen. Änderungen betreffen das Ansuchen. Datumseingaben verwenden `JJJJ-MM-TT`. Beim Übernehmen werden ausgeblendete Kontaktdaten entfernt. Die Daten bleiben in der Projektdatei und gegebenenfalls in den PDF- und ZIP-Kopien. Diese Dateien vertraulich behandeln.
- Unter **Formular** das leere PDF lokal auswählen. Nur das unveränderte Original mit der Prüfsumme aus `KlimaHaus-Quellen.json` wird registriert. Die App legt es unter `KlimaHaus/Formulare` im lokalen Datenverzeichnis ab. Unter Linux den Dateipfad angeben. Auf einem anderen Rechner die Originaldatei erneut hinterlegen. Die Auswahl der PDF-Kopie und des ZIP ist freiwillig. B3 verwendet ein separates Formular. Die Originalvorlage bleibt unangetastet.
- Das Feld für **Split Payment** bleibt frei. Auf Seite 3 widersprechen sich die sichtbaren Beschriftungen und die gespeicherten Werte. Bei einem öffentlichen Rechnungsempfänger die Zuordnung vor dem Einreichen mit der Agentur klären. Datum der Erklärung und Unterschrift bleiben ebenfalls frei. Für längere Texte, die nicht lesbar in das Formular passen, nennt die Prüfliste die Felder zum Nachtragen.
- **Unterlagen** zeigt die zum Kodex gehörigen Dokumente nach Phasen. Über die Zeile den Beleg zuordnen. Das XLSX wird über **ProCasaClima und XLSX** geprüft. Die Arbeitskopien ersetzen kein freigegebenes Ergebnis-PDF. Bei einer geänderten Antragsangabe müssen das zugeordnete Ansuchen und die antragsspezifischen Belege überprüft werden. Die technischen Belege und der Excel-Abgleich bleiben beim gleichen Rechenstand gültig.
- **Projektmappe erstellen** erzeugt je aktiver Variante unter `Belege/V01/Ansuchen` bzw. `V02/Ansuchen` die Prüfliste, das Register und bei Auswahl `Ansuchen-Entwurf.pdf`. Die optionale ZIP-Arbeitskopie enthält zugeordnete Belege der Antragsphase. Verfügbare Entwürfe der fehlenden Formular-, Plan- und Detail-PDFs stehen separat unter `Entwurf/`. Das Register und die Antragsmappe verweisen auf dieselben Arbeitsstände. Zu den Plänen gehört die Gesamtübersicht `Einreichplan.pdf` (doc-05). Die Einzelblätter mit Fensterkennungen und Flächen liegen in `KlimaHaus.pdf` (doc-06), die Anschlüsse in `Anschluesse.pdf` (doc-07). Wenn die Übersicht fehlt, dient die Einzelblattfolge als Plan. Eine zugeordnete Datei hat beim Packen für die betreffende Position Vorrang. Ein beigelegter Entwurf lässt die Nachweisposition offen. Die App prüft jeden ZIP-Eintrag gegen die Quelldatei und unterdrückt Archive über 15 000 000 Bytes. Vollständigkeit und Dateigröße nach dem Signieren erneut prüfen. Das Standardansuchen fordert in der Fassung 2026.11.2 eine einzige PEC mit qualifiziert signiertem Archiv und höchstens 15 MB. Auf Seite 5 enthält das Betreffbeispiel zusätzlich den Kodex. Signatur und Versand erfolgen außerhalb der App.

Das Beispiel enthält ausdrücklich fiktive Kontakte und Daten. Beim folgenden Aufruf bezeichnet `$formular` eine eigene, lokal heruntergeladene leere PDF-Vorlage. `--kh-application` ersetzt die Antragsdaten der genannten Varianten. Die technischen Einstellungen bleiben erhalten.

```powershell
& $bp $projekt --kh-application ./Beispiel/KlimaHaus-Ansuchen.json --kh-form A $formular --kh-form B $formular --save ./Mit-Ansuchen.kionovbp
& $bp ./Mit-Ansuchen.kionovbp --kh-dossier ./Ansuchen --de
& $bp --kh-verify-dossier ./Ansuchen
```

Über `--kh-attachment A app-result DATEI.pdf` kann zum Beispiel für das Verfahren S4 das qualifizierte Ergebnis-PDF in einer Kopie zugeordnet werden. Kennungen wie `app-b3`, `app-b4` oder `app-photo-sides` stehen in `Unterlagen.csv` des jeweiligen Verfahrens. Der Programmaufruf akzeptiert nur zum Verfahren passende Antragskennungen und `doc-01`. Bereits vorhandene, ausgefüllte Formulare gehören zu den Belegen. `--kh-form` erwartet ausschließlich die leere Agenturvorlage.

### Bestand, Erneuerung und Lieferbestätigung

Unter **KlimaHaus → Statik → Ansuchen → Zusatzblätter** lässt sich pro Variante ein Fragebogen bearbeiten. In kleinen Fenstern heißt die Auswahl **Zusatz**. Über **Angaben** den Abschnitt wechseln. **Prüfung** zeigt Widersprüche, fehlende Angaben und noch zu prüfende Unterlagen. Unter **Formular und PDF** das unveränderte leere PDF auswählen. Die Projektmappe enthält `Zusatzpruefung.pdf`, `Zusatzpruefung.csv` und `Zusatzformulare.json` mit Quellen und Prüfsummen. Eine angeforderte Arbeitskopie bleibt bearbeitbar. Die App unterschreibt und versendet nichts.

- [B3 für Klasse G](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/anszert_klasseg_riccert_classeg.pdf#page=6) gilt in Südtirol für Gebäude vor 1991, deren wesentliche Teile energetisch unsaniert sind. Erst das Verfahren wählen und das Baujahr bestätigen. Gebäudedaten und Rechnungsanschrift werden aus dem Ansuchen übernommen. Die aktuellen Projektangaben zu Fläche und Anlagen dienen zum Vergleich. Verbrauch und Kosten des Vorjahres kommen aus Belegen. Fotos jeder Gebäudeseite sowie der Fensterarten, Wärmeabgabe, Erzeuger und weiteren Anlagen beilegen. Die zusätzliche Dämmungsaufnahme aus Tabelle h des Standardformulars bei Bedarf klären. Bei handschriftlicher Unterschrift auch die Ausweise zuordnen. Die Vertretungsbefugnis und alle Unterschriften gesondert klären. Für diese Antragsart gilt laut Seite 6 eine komprimierte ZIP-Datei mit höchstens 10 MB in einer einzigen E-Mail oder alternativ einer PEC. Die Arbeitskopie enthält die verfügbaren Anlagen. Ein Entwurf gilt weiterhin als offener Beleg.
- [B4 als Anlage zum regulären Ansuchen](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/b4_quest-impianti_frageb-anlagen.pdf) berücksichtigt einen Ausweis ohne Gesamtenergieeffizienz oder einen hinterlegten Altstand. Die 14 Werte auf Seite 1 stammen ausschließlich aus der bei der Gemeinde hinterlegten Excel-Berechnung 2.0 bis 2.3. Gemeinde und Referenzort Bozen getrennt eintragen. Sind nur Angaben zum früheren Ausweis vorhanden, bleibt Seite 1 leer. Auf den weiteren Seiten die heutige Anlagentechnik dokumentieren. Bei mechanischer Lüftung das Gerätefoto ergänzen. Das Verfahren prüft den aktuellen Stand auf Widersprüche, ohne das frühere Ergebnis zu ändern.
- Für die [Erneuerung](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/autodich_rinnovo_casaclima_eigenerk_erneuerung_klimahaus22.pdf) ist kein B4-Antrag erforderlich. Ausstellungsdatum und geplanten Versand angeben. Das Formular nennt einen Monat vor Ablauf als frühesten Versand. [Art. 7 des DLH 6/2025](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf#page=16) sieht die Erneuerung nach Ablauf der zehn Jahre vor. Den wirksamen Zeitpunkt bei früher Einreichung klären. Eine Änderung um mindestens eine Klasse sperrt diesen Entwurf. Bei über 70 kW für Heizung oder Kühlung den Bericht oder Vertrag und die 60-Tage-Frist prüfen. Fristbeginn und Unterschrift bleiben gesondert zu klären.
- Die [Lieferbestätigung für Ortbeton](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/bestaetigung_betonlieferant_klimahaus-nature_v202611.pdf) rechnet bis zu zwölf Lieferpositionen nach Masse. Die Liefermasse ergibt sich aus dem Volumen mal Dichte. Die Summe der recycelten Massen geteilt durch die gesamte Liefermasse muss mindestens 10 % ergeben. Den Referenzwert von 2.300 kg/m³ nur bei fehlender Dichte bewusst auswählen. Alle Ortbetone des Gebäudes zusammen prüfen, auch bei mehreren Lieferanten. Fertigteile separat mit mindestens 5 % sowie die zugehörigen CAM-Belege prüfen. Der Lieferant bleibt für seine Bestätigung, die digitale Unterschrift und die Übergabe an die Bauleitung verantwortlich. Die Vorlage vom November 2026 verweist im Text auf die Nature-Richtlinie 2025. Den maßgeblichen Richtlinienstand für das Projekt abgleichen.

Für die vier Arbeitskopien verwendet die App die geprüften Quellen 1039, 1053, 1153 und 1349 aus dem Quellenverzeichnis. Die ergänzenden Dateien bleiben lokal. Bei B3 und der Betonbestätigung meldet MuPDF für den Strukturbaum der Originaldateien eine Warnung. Der Test vergleicht das Original mit der Arbeitskopie, prüft zusätzlich die Formularwerte und die unveränderten Unterschriftsfelder. Bei einer geänderten Agenturvorlage sind Inhalt, Feldzuordnung und Prüfsumme neu zu prüfen.

Für das fiktive Jahresprojekt `Haus-am-Hof.kionovbp` erzeugt das Rust-Beispiel `klimahaus_bestand` eine eigene Datei. Es übernimmt die Geometrie, ändert die Bauteile in A auf einen angenommenen Stand von 1974 und passt den Deckenaufbau in B an die Geschosshöhe an. `Beispiel/KlimaHaus-Bestand-Verfahren.json` enthält die Anlagenannahmen. Das Beispiel A hat eine Ziegelwand ohne Dämmung, Einfachglas und einen Ölkessel mit angenommenen 42 kW. Das Beispiel B verwendet die Hülle aus dem Modell, eine Gas-Brennwertheizung, eine eigene Wärmepumpe für Warmwasser, Solarthermie und PV. Die früheren Werte von 2009 sind erfunden. Die ältere Probe mit Excel 1.3.7 umfasste 1.800 Werte für A und 2.120 für B bei der irrtümlich doppelten Höhenangabe. Mit G18 = 0 m liefert die lokale statische Berechnung für A 65.906,32 kWh/a Heizwärme und Klasse G, für B 6.195,69 kWh/a und Klasse B. Die separate Stundenrechnung verwendet eigene Randbedingungen. Bauteile und Ausweisverfahren dieses Beispiels wurden von keiner Behörde geprüft.

```powershell
cargo run --release --example klimahaus_bestand -- $jahr ./Bestand.kionovbp
& $bp ./Bestand.kionovbp --calculate --save ./Bestand-Jahr.kionovbp
& $bp ./Bestand-Jahr.kionovbp --kh-application ./Beispiel/KlimaHaus-Bestand-Ansuchen.json --kh-form A $b3 --kh-form B $formular --kh-form B $b4 --save ./Bestand-Ansuchen.kionovbp
& $bp ./Bestand-Ansuchen.kionovbp --kh-dossier ./Bestandsmappe --de
& $bp $jahr --kh-application ./Beispiel/KlimaHaus-Erneuerung.json --kh-form A $erneuerung --kh-form B $beton --kh-dossier ./Weitere-Formulare --it
```

Die Variablen für die Formulare stehen für lokale Pfade zum jeweils leeren Original. Wiederholte Angaben von `--kh-form` sind für unterschiedliche Vorlagen derselben Variante möglich. Der Stand des Antrags umfasst die Zusatzangaben. Eine spätere Änderung verlangt eine neue Prüfung der diesem Antrag zugeordneten Belege. Ein reiner Wechsel der PDF-Auswahl lässt die Antragsdaten unverändert.

### Ausweisdaten und Bauauflagen als DOCX vorbereiten

Unter **Ansuchen → Zusatzblätter** die gewünschte Erklärung auswählen. In **Angaben** die Daten ergänzen und unter **Prüfung** offene Punkte durchgehen. Unter **Formular und DOCX** das leere Original der Agentur einmal lokal auswählen. Die Software erkennt es an der Prüfsumme. Die Vorlagen bleiben auf dem eigenen Rechner und müssen nach einem Gerätewechsel separat bereitgestellt werden. Nach **Übernehmen** die Projektmappe erstellen. Die Entwürfe liegen je Variante im Ordner `Belege/V01/Ansuchen` oder `Belege/V02/Ansuchen`.

- Das [zweisprachige Datenblatt für den Energieausweis](https://www.klimahaus.it/de/erklaerung-mit-daten-fuer-die-ausstellung-des-energieausweises--10-1089.html) ist für den Abschluss der Arbeiten vorgesehen. Die App füllt die elf vorhandenen Textfelder aus. Die Bauparzelle kann aus dem Ansuchen übernommen werden. Name, Anschrift und Katastralgemeinde in beiden Sprachen kontrollieren. Die Projektnummer der Agentur und die zertifizierten Katastereinheiten selbst eintragen. Das Formular behält seinen Bearbeitungsschutz. Ein gewünschtes Foto separat beilegen.
- Für eine Sanierung mit Bindungen die Erklärung M2 [auf Deutsch](https://www.klimahaus.it/de/erklaerung-fuer-bauauflagen-sanierungen-klimahaus-r--10-1219.html) oder [auf Italienisch](https://www.agenziacasaclima.it/it/dichiarazione-vincoli-risanamento-casaclima-r--10-1221.html) wählen. Die Fassungen haben unterschiedliche Seitenaufbauten. Den Ort aus dem Ansuchen in der jeweiligen Sprache prüfen. Die sieben Antworten bleiben bis zur eigenen Auswahl leer. Bis zu zehn betroffene Teile mit Beschreibung sind möglich. Lange Texte in den festen Zellen der italienischen Vorlage bei Bedarf kürzen. Abweichende Antworten in den zwei Sprachfassungen derselben Variante verhindern die Ausgabe. Bei Bindungen das Gutachten beilegen, bei weiteren technischen Einschränkungen die Zustimmung des Fachausschusses prüfen. Ort, Datum und Unterschrift ergänzt die verantwortliche Person.

Jede Arbeitskopie bleibt ein Entwurf. Die Prüfliste weist auf fehlende Angaben hin. Die Erstellung eines Entwurfs erfüllt keinen Nachweis und löst keinen Versand aus. Vor der Weitergabe alle Felder und die Druckansicht kontrollieren. `Zusatzformulare.json` enthält für DOCX logische Feldnummern, den Verweis auf die betreffende Vorlage sowie die Prüfsummen von Original und Entwurf. Persönliche Daten können im Projekt und in den Ausgaben enthalten sein.

Am synthetischen Beispiel lassen sich beide Sprachfassungen getrennt prüfen. Die lokalen Originale im folgenden Aufruf heißen `1089.docx`, `1219.docx` und `1221.docx`. Ihre Namen können bei der Auswahl in der App abweichen.

```powershell
$kopien = @('--kh-application', './Beispiel/KlimaHaus-Erklaerungen.json',
    '--kh-form', 'A', "$ordner/1089.docx", '--kh-form', 'A', "$ordner/1219.docx",
    '--kh-form', 'B', "$ordner/1089.docx", '--kh-form', 'B', "$ordner/1221.docx")
& $bp $projekt @kopien --save ./Haus-M2.kionovbp
& $bp ./Haus-M2.kionovbp --kh-dossier ./Mappe-M2 --de
& $bp --kh-verify-dossier ./Mappe-M2
python tests/check_klimahaus_word.py ./Mappe-M2 $ordner
```

Der unabhängige Test prüft die Belegung der Felder und alle unveränderten DOCX-Bestandteile mit der Python-Standardbibliothek. Für die zusätzliche Sichtprüfung die vier DOCX in einem Textprogramm als PDF unter `Druck/V01` und `Druck/V02` speichern und mit PyMuPDF `--render ./Druck` ergänzen. Für den Arch-Linux-Test `KIONOV_KH_WORD_FORMS` auf das Verzeichnis mit den drei unveränderten Vorlagen setzen.

### Feldzuordnung vor dem Export

Unter **KlimaHaus → Statik → ProCasaClima und XLSX → Feldzuordnung anzeigen** siehst du vor dem ersten Export, welche Eingaben der gewählten Variante in den beiden Formaten von ProCasaClima 1.3.7 ein Ziel haben. Die statische Berechnung braucht die lokale Vorlage. Excel muss für die Vorschau weder installiert noch geöffnet sein.

| Anzeige | Was du prüfen kannst |
| --- | --- |
| Direkt | Für die Eingabe ist eine Zieladresse in der XLSX bekannt. Ob ein Wert dort steht, zeigt erst der Dateivergleich. |
| Über Kennung | Für einen Typnamen in P6 gibt es eine Kennung in AG6. Erst beim Dateivergleich wird der Name für die tatsächlich exportierte Kennung aus der Vorlage gelesen. Freitext kann abweichen. |
| Offen | Für die Eingabe ist keine eindeutige Adresse nachgewiesen. Die Liste nennt Blatt und Zelle für beide Formate oder für das jeweils betroffene Format. Vergleiche diese Eingaben nach dem Import mit der ursprünglichen XLSM. |

Bei **Nature · Sockel und Einbau A.11** sind in A 1.025 und in B 1.257 Felder belegt. Im Excel-Format haben 1.017 bzw. 1.248 ein direktes Ziel. Fünf bzw. sechs lassen sich über die Kennung prüfen. Offen bleiben G6, G7 und M14 im Detailblatt der Bodenplatte. Im Launcher-Format bleiben zehn bzw. dreizehn Angaben offen, darunter Mobilität in C5 und Marktzins D22. Das sind die Zuordnungen vor dem Import. In der [F2-Probe](#bodenplatte-f2-und-mobilität-prüfen) übernahm IMPORTA auch zwei Werte mit direktem Ziel nicht.

Für eine neue Übergabe aus dem berechneten Projekt in Excel **ESPORTA** wählen. Die ursprüngliche XLSM aufbewahren. Im Launcher ein leeres Projekt anlegen und es in Excel öffnen. Die XLSX mit 17 Blättern dort über **IMPORTA** lesen. Die Dateien des Launchers mit 16 Blättern haben eine andere Belegung. Beim Beispiel R Solar fehlten nach dem Import über den Launcher alle 109 Kostenangaben, auch bei einer XLSX aus Excel. Die PV-Bezugsfläche J40 fehlte bereits in den beiden Launcher-Exporten, obwohl das Ziel C19 bekannt ist. In der Excel-Datei kann auch bei übereinstimmenden Eingaben ein Fehler in `Daten!B402` stehen. Seine Ursache ist offen.

`--kh-static` legt je Variante in `V01`, `V02` usw. eine `XLSX-Zuordnung.csv` neben `Eingabeplan.json` ab. In einer mit `--kh-dossier` erstellten Projektmappe liegen diese Verzeichnisse unter `Berechnung`. Die UTF-8-Datei enthält Adressen, Art der Zuordnung, Datentyp und zwei Kennzeichen. `Belegt` ist auch bei 0 und bei „Nein“ gesetzt. Leere Texte und leere Zellen sind getrennt gekennzeichnet und zählen beide als unbelegt. `Kosten` bezeichnet die Zugehörigkeit zu einem der vier Wirtschaftsblätter. Eingabewerte werden in dieser Tabelle weggelassen.

```powershell
& $bp $projekt --kh-static ./Vorab --de
python tests/check_klimahaus_outgoing.py ./Vorab/V01
& $bp $projekt --kh-check-export A $exportA ./Pruefung-A
python tests/check_klimahaus_outgoing.py ./Vorab/V01 --report ./Pruefung-A --xlsx $exportA
```

Die letzten beiden Schritte setzen die echte XLSX derselben Variante voraus. Das Skript vergleicht den Prüfbericht mit Modell, Vorlage, Eingaben, Zieladressen und den XML-Daten der XLSX. Für die unveränderte Beispielstudie **Nature · Sockel und Einbau A.11** prüft `--nature-details` außerdem die Kennzahlen und offenen Zellen. Die Prüfung des [gespeicherten Rückimports](#ergebnis-von-importa-lesen) erfolgt separat.

### XLSX vor der Zuordnung prüfen

Unter **KlimaHaus → Statik → ProCasaClima und XLSX → XLSX mit Projektstand vergleichen** die exportierte Datei wählen oder ihren lokalen Pfad eintragen. **Export prüfen** liest die gewählte Variante, den Eingabeplan und die XLSX. Das funktioniert unter Windows und Linux ohne geöffnete Excel-Mappe. Für die Ergebnisprüfung braucht es weiterhin die berechnete XLSM.

Die Liste zeigt zuerst fehlende oder abweichende Werte, Excel-Fehler und Eingaben ohne eindeutiges Exportfeld. **Alle verglichenen Felder** zeigt zusätzlich die Übereinstimmungen. Die Suche findet auch Zelladressen, Kennwerte und Hinweise. Bei einem geänderten Entwurf muss der Vergleich neu erfolgen. **Prüfbericht lokal speichern** legt einen neuen Ordner mit `Exportvergleich.csv` und `Exportvergleich.json` an. Projekt, Excel-Dateien und bisherige Belege bleiben unverändert.

```powershell
& $bp $projekt --kh-check-export A $exportA ./Exportpruefung-A
python tests/check_klimahaus_export.py ./Exportpruefung-A $exportA
```

Der Aufruf braucht eine lokale Vorlage in Version 1.3.7. Bei Bedarf ihren Pfad mit `--kh-template` angeben. Ein erfolgreicher Programmlauf bedeutet, dass ein Bericht erstellt wurde. Vor einer Zuordnung die offenen Felder im Bericht prüfen. Bei unpassender Projektbezeichnung, unbekanntem Format, Formeln in der XLSX oder vorhandenem Zielordner bricht der Aufruf ab. Für Antrag und Endstand gilt weiterhin die reguläre Belegprüfung.

- Die direkte Prüfung deckt die Eingaben des Entwurfs und bekannte Zusatzzeilen ab. Sie kann eine beliebige zusätzliche Angabe an einer unbekannten Adresse nicht ausschließen.
- Die App löst Bauteiltypen aus ihren numerischen Kennungen mit der lokalen Vorlage auf. Sie kennzeichnet diese Zeilen separat. Bei Nature prüft sie auch Produktdaten von Glas, Rahmen, Abstandhaltern und Außentüren sowie Bonusfelder aus Schichten, Glas und Rahmen.
- In den 36 Monatsfeldern der Nutzung unterscheidet die Prüfung zwischen einer leeren Zelle und einer ausdrücklich eingetragenen Null. Ein zusätzlicher Wert wird auch dann gemeldet, wenn der Entwurf für den betreffenden Monat keine Eingabe vorsieht.
- Die JSON-Datei dokumentiert das Format, die Prüfsummen von XLSX, Vorlage, Modell und Eingaben, die Variante und die verglichenen Zellpaare. Die CSV-Datei enthält deutsche und italienische Hinweise. Formelförmiger Text bleibt in der Tabelle Text.

### Stundenklima beim Export vergleichen

**Export prüfen** vergleicht die XLSX mit dem Projektstand. Auch wenn alle Eingabefelder übereinstimmen, ist damit offen, welches Stundenklima ProCasaClima verwendet. Die XLSX enthält die 8.760 Paare aus Temperatur und Feuchte nicht. Um die tatsächlichen Stunden zu prüfen, die ursprüngliche XLSM aufbewahren und [nach IMPORTA die gespeicherte XLSM vergleichen](#stundenquelle-beim-rückimport-prüfen).

Wenn im Projekt die [ProCasaClima-Station](#stundenklima-aus-procasaclima-verwenden) gewählt ist, rechnet **Stundenklima vergleichen** denselben Eingabeplan lokal mit zwei Stundenreihen. Links steht der Wert aus der leeren Vorlage, rechts der Wert mit der geprüften Stationsdatei und der Höhenkorrektur des Standorts. Die Differenz ist **Station minus Vorlage** aus den ungerundeten Ergebnissen. Das separate Stundenmodell der App bleibt unverändert.

Beim Beispiel R Solar B ergeben sich mit beiden Reihen dieselben 1.300 Eingabefelder. Im geprüften Excel-Export mit 17 Blättern stimmt jedes davon überein. In `Daten!B402` bleibt ein Fehlerwert außerhalb der zugeordneten Felder. Die gespeicherten Excel-Projekte des Versuchs verwenden vor und nach dem Import die Stunden der Vorlage. Die Spalte „Bozen“ zeigt, was die lokale Wahl der Station im selben Modell ändern würde.

| R Solar B | Vorlage | Bozen | Differenz |
| --- | ---: | ---: | ---: |
| Sensible Kühlung in kWh/a | 1.948,78 | 1.948,78 | 0,00 |
| Kühlung einschließlich Entfeuchtung in kWh/(m²a) | 13,00 | 12,00 | −1,00 |
| PV-Eigenverbrauch in kWh/a | 2.426,08 | 2.353,48 | −72,60 |
| Primärenergie in kWh/a | 17.762,95 | 17.759,23 | −3,72 |
| CO₂ in kg/a | 589,71 | 598,25 | +8,54 |
| Gesamtkosten in € | 130.599,75 | 130.775,61 | +175,86 |

**Prüfbericht lokal speichern** und `--kh-check-export` ergänzen `Exportvergleich.json` um `local_hourly`. Das Feld `verified_by_xlsx` bleibt immer `false`. Die drei Fälle lassen sich an `basis` unterscheiden.

- `template` bedeutet, dass im Projekt keine Station ausgewählt ist. Der Bericht enthält keine Gegenrechnung.
- `unavailable` bedeutet, dass die lokale Station nicht geprüft werden konnte. Datei, Prüfsumme und Standort kontrollieren. Die App wertet die XLSX weiter aus und setzt für das Klima keine Ersatzwerte ein.
- `station` enthält den Vergleich der Stundenpaare mit der Vorlage in `vs_template`. Eine Stunde zählt einmal, wenn mindestens einer der beiden Werte abweicht. `values` und `Stundenklima.csv` enthalten zwölf Kennwerte zu Energie, Kühlung, CO₂ und Photovoltaik. Bei belegten Kostenfeldern kommen sechs weitere Werte hinzu. Der Strich in der Ansicht, ein leeres Zahlenfeld in der CSV und `null` in JSON kennzeichnen fehlende Zahlen. Eine echte Null bleibt erhalten.

Für die unabhängige Prüfung die Variante zweimal mit identischen Eingaben berechnen. Das folgende Beispiel setzt eine Studie `$projekt` mit Vorlagenstunden, die leere Vorlage `$vorlage` mit benachbartem Ordner `clima` und die zugehörige XLSX für B voraus. Alle Ausgabepfade müssen neu sein.

```powershell
& $bp $projekt --kh-template $vorlage --kh-static ./Vorlagenstunden --de
& $bp $projekt --kh-template $vorlage --kh-station-hours --save ./Mit-Station.kionovbp --de
& $bp ./Mit-Station.kionovbp --kh-template $vorlage --kh-static ./Stationsstunden --de
& $bp ./Mit-Station.kionovbp --kh-template $vorlage --kh-check-export B $exportB ./Vergleich-B --de
python tests/check_klimahaus_export_weather.py ./Vergleich-B $exportB $vorlage ./Vorlagenstunden/V02 --station ./Stationsstunden/V02
```

Der [Test](tests/check_klimahaus_export_weather.py) liest die XML-Daten der XLSX und der Vorlage sowie die Stationsdatei. Er prüft die Werte des Berichts gegen beide vollständigen Jahresläufe. Bei einer Studie ohne Station entfällt `--station` für den Test des Vorlagenberichts.

### Drei Dateien direkt vergleichen

Unter **KlimaHaus → Statik → Rückimport prüfen** lässt sich ein vollständiger Vergleich öffnen, auch wenn zur aktuellen Studie keine Excel-Referenz hinterlegt ist. Die Ansicht steht im Menü unter **Prüfung und Übergabe**. Alle drei Dateien müssen zu derselben Projektvariante gehören.

1. Die vor dem Export gespeicherte Original-XLSM wählen.
2. Die im Launcher oder in Excel exportierte XLSX wählen.
3. Die nach dem Import im neuen Projekt gespeicherte XLSM wählen und **Drei Dateien vergleichen** starten.

Unter Windows steht die Dateiauswahl zur Verfügung. Unter Linux die lokalen Pfade eintragen. Fehlt die Vorlage, die leere Originalvorlage von ProCasaClima 1.3.7 angeben. KIONOV prüft Dateityp, Projektbezeichnung, Version und Formelstruktur. Zwei identische Projektdateien ergeben keinen Rückimportvergleich. Die Projektbezeichnung und die Kennwerte in dieser Ansicht stammen aus den gewählten Dateien. Eine Übereinstimmung mit der gerade geöffneten Studie ist damit nicht belegt.

Unter **Projektfelder** die Herkunft geänderter Eingaben prüfen, unter **Rechenwerte** die Auswirkungen auf die Ergebnisse. **Prüfkopie vorbereiten** öffnet die Liste der möglichen Ergänzungen. Esc führt von der Prüfkopie zum Bericht und weiter zur Dateiauswahl zurück. Die Auswahl bleibt in dieser Sitzung erhalten. Die drei Dateien werden weder der Studie zugeordnet noch als Einreichung übernommen. Für den Vergleich mit der aktuellen Variante weiterhin **Excel-Abgleich** verwenden.

Für den Direktstart steht derselbe Einstieg unter Windows und Linux zur Verfügung. Die Reihenfolge der drei Dateien entspricht der obigen Auswahl. Der Befehl startet ausschließlich die lokale Prüfung. Der Vergleich öffnet kein Excel und führt keine Makros aus.

```powershell
& $bp --kh-open-roundtrip $originalA $exportA $importA --de
& $bp --kh-open-roundtrip $originalA $exportA $importA --kh-template $vorlage --study $studie --it
```

`--kh-open-roundtrip` steht an erster Stelle. `--study` öffnet auf Wunsch eine vorhandene KIONOV-Studie für die anschließende Arbeit. Die Zuordnung ihrer Belege bleibt erhalten. Stapelverarbeitung, Excel-Aufträge und das Speichern von Projekten sind bei diesem Aufruf ausgeschlossen.

### Zwei Rückimporte vergleichen

Im Entwicklungsstand nach Alpha 12 prüft **KlimaHaus → Statik → Rückimport prüfen** auch zwei Importe zusammen. Das funktioniert auf Windows und Linux mit der eigenen Vorlage 1.3.7 und bereits gespeicherten Dateien. Die offizielle Berechnung, der Excel-Export und der Import in ein neues ProCasaClima-Projekt erfolgen unter Windows.

1. Für A das Original, die exportierte XLSX und das nach dem Import gespeicherte Projekt auswählen. **Zwei Importe vergleichen** öffnen.
2. Unter **Dateien B** die drei Dateien der zweiten Variante wählen. Bei zwei Importen derselben XLSX **Original und XLSX von A verwenden** aktivieren und nur das zweite importierte Projekt ergänzen. Auch zwei verschiedene Exporte desselben Originals lassen sich prüfen.
3. **Rückimporte vergleichen** starten. Unter **Eingaben** etwa nach `D20` suchen. Jede Zeile zeigt die Werte im Original, in der XLSX und im gespeicherten Import. Der erste erkennbare Unterschied gibt einen Hinweis, bei welchem Schritt etwas verloren ging. Eine eingetragene Null bleibt von einem leeren Feld unterscheidbar.
4. Unter **Kennwerte** die Auswirkungen auf die Ergebnisse nachsehen. Die lokale Neuberechnung und die zuletzt in Excel gespeicherten Werte werden getrennt geprüft. **Kostenansätze** zeigt die 20 Felder für Zeitraum, Zinssätze und Preise. **Quellen** zeigt die Prüfsummen. **Bericht speichern** erzeugt eine eigene Ausgabe für diesen Vergleich.
5. Wenn eine Ergänzung geprüft werden kann, zeigt **Probe** die lokale Rechnung für A und B. Die erste Zeile verwendet den unveränderten Import. Jede weitere Zeile ergänzt eine Gruppe fehlender Angaben. Die Spalte **Gleich** zählt auswertbare Kennwerte, die mit dem Original übereinstimmen. Identische Fehler und leere Zellen sind getrennt ausgewiesen. Unter jeder Tabelle steht, wie viele Eingaben nach der letzten Stufe noch abweichen und wie viele Abweichungen der vollständige Formelvergleich mit dem gespeicherten Original ergibt.

Von **Eingaben**, **Kennwerte**, **Quellen** oder **Probe** mit **A einzeln prüfen** oder **B einzeln prüfen** zum zugehörigen Einzelbericht wechseln. Bei **Probe** öffnet sich die Einzelprobe, sofern für diese Seite eine vorliegt. Unter **Zellen → Importdatei** stehen die Abweichungen zwischen der lokalen Rechnung und den in Excel gespeicherten Formelwerten. Bei bestätigten Formelwerten und übertragbaren Eingabeabweichungen öffnet **Prüfkopie vorbereiten** die Vorschau. Weichen gespeicherte Excel-Werte von der lokalen Nachrechnung ab, bleibt die Prüfkopie gesperrt. Esc führt zuerst zum Einzelbericht und dann zum vorherigen Vergleich zurück. Die Ansicht verwendet die bereits gelesenen Daten. Nach einer Änderung in Excel die Dateien neu vergleichen.

Bei zwei verschiedenen Originalen mit unterschiedlichen Projektbezeichnungen bestimmt die Auswahl, welche Variante A und welche B ist. Der Vergleich zieht für die Gesamtkosten jeweils A von B ab. Bei einem gemeinsamen Original zeigt er die Wirkung jedes Importwegs gegenüber dem Original und zählt zusätzlich die Unterschiede zwischen beiden Importen. Zweimal dieselbe Importdatei wird auch unter verschiedenen Dateinamen abgewiesen. Das Format der XLSX allein belegt den tatsächlich benutzten Importweg nicht.

**Beispiel mit Wirtschaftlichkeit** · Bei den synthetischen Projekten R Solar erhält der direkte Weg über ESPORTA und IMPORTA in Excel in beiden Fällen alle 109 Kostenfelder und alle 154 verglichenen Ergebnisse. Beim ersten direkten Import fehlen dennoch sieben bzw. acht Textfelder. Die Referenzgruppe `direct` enthält die bereits in Excel ergänzten Texte. Der [Vergleich der vier Übertragungswege](#kostenblock-im-export-prüfen) dokumentiert den ersten Import vor diesen Ergänzungen. Beim Einlesen derselben XLSX über den Launcher fehlen in beiden Projekten alle 109 Kostenfelder. Für die Laufzeit in `Daten-Dati!D20` steht dann `30 → 30 → leer`. Die Differenz B − A der gespeicherten Gesamtkosten in R45 wechselt von +6.689,89 € auf −491,19 €. Der Import verändert die Berechnungsgrundlage. Für die Entscheidung über die Varianten die Originale verwenden. In den Excel-Exporten bleibt außerdem ein Fehler in `Daten!B402` sichtbar.

Bei den gespeicherten R-Solar-Beispielen für die Bedienprüfung sind zwei Fälle zu unterscheiden. Die Beträge im Import zeigen die Wirkung der fehlenden Eingaben. Sie eignen sich nicht für eine Kostenprognose.

| Herkunft der XLSX und Import im Launcher | Kostenfelder, die im Import fehlen | Lokale Vorschau | Prüfkopie |
| --- | ---: | --- | --- |
| Launcher mit 16 Blättern | 109 je Variante | 108 Werte aus der XLSX und Marktzins D22 aus dem Original | Bei bestätigten Formelwerten vorbereitbar |
| Excel mit ESPORTA und 17 Blättern | 109 je Variante | 109 Werte aus der XLSX | In diesen beiden Importen weichen sechs gespeicherte Formelzellen je Variante von der Nachrechnung ab. Die Prüfkopie bleibt gesperrt. |

Die Vorschau ändert keine Datei. Eine Übereinstimmung der gespeicherten Formelwerte mit der Nachrechnung ist unabhängig davon zu beurteilen, ob die Eingaben beim Import erhalten blieben.

Für den Kostenvergleich in R45 muss das Original Kosteneingaben enthalten. Jeder Betrag im Überblick ist ein gespeicherter Zahlenwert, den die lokale Nachrechnung auch auf Cent bestätigt. Bei fehlender Bestätigung erscheint kein Betrag. Für die Differenz werden zuerst die ungerundeten Beträge subtrahiert und danach auf Cent gerundet. Abweichende oder unvollständige Kostenansätze sind im Bericht vermerkt. Eine Übereinstimmung der Kennwerte allein ist keine fachliche Freigabe.

**R45 lokal** in der Probe zeigt die in KIONOV.buildingphysics berechneten Beträge. Sie werden weder in die Excel-Dateien noch in die Kostenrangfolge des Vergleichs übernommen. Die zusätzlichen Schritte stehen auch in `Rueckimporte.pdf`. Die Einzelordner A und B enthalten je nach Befund `Ergaenzungen.csv` mit der Herkunft der Werte und `Proberechnung.csv` mit sämtlichen Rechenstufen.

Direktstart mit sechs Dateien für A und B oder mit vier Dateien bei einem gemeinsamen Export

```powershell
& $bp --kh-open-roundtrip-pair $originalA $exportA $importA $originalB $exportB $importB --kh-template $vorlage --de
& $bp --kh-open-roundtrip-pair $originalA $exportA $importA $zweiterImport --kh-template $vorlage --it
```

Der folgende Aufruf erzeugt ohne Oberfläche einen Bericht in einem neuen lokalen Ordner. Auch hier ist die kurze Form mit vier Dateien möglich. Der Ausgabeordner folgt direkt nach der letzten Importdatei.

```powershell
& $bp --kh-check-roundtrip-pair $originalA $exportA $importA $originalB $exportB $importB $ziel --kh-template $vorlage --de
python tests/check_klimahaus_return_pair.py $ziel --sources $originalA $exportA $importA $originalB $exportB $importB --template $vorlage --pdf
```

`Rueckimporte.pdf` erläutert die Auswirkungen. `Rueckimporte.csv` enthält die gespeicherten und die lokal berechneten Kennwerte, `Kostenvergleich.csv` die Beträge und `Rueckimporte.json` die Prüfdaten. Die Einzelberichte liegen in `A` und `B`. Nur die optionale PDF-Prüfung benötigt PyMuPDF. Der Vergleich führt keine Makros aus. Dateien und Studie bleiben unverändert.

Ohne `--sources` vergleicht das Prüfskript die Berichte und CSV-Dateien miteinander. Mit `--sources` liest es zusätzlich die XML-Daten der Excel-Dateien. Es prüft die SHA-256-Prüfsummen, die im Bericht genannten Eingaben von Original und Rückimport, die zugeordneten Zellen der XLSX und die gespeicherten Werte der 154 Ergebnisformeln je Projekt. Es unterscheidet leere Zellen, leere Texte, Null, Nein und Excel-Fehler. Bei einem abweichenden Zellwert nennt es die betroffene Seite und die Zelladresse. Für die Probe prüft es Quelle, Zelladresse, Datentyp und Schrittfolge. Es zählt die Ergebnisse anhand der Einzelwerte neu. Die Formelberechnung erfolgt in der App. Das Skript kontrolliert die gespeicherten Werte, ohne Excel aufzurufen.

### Stundenquelle beim Rückimport prüfen

Mit `--template` und `--sources` prüft das Skript die angegebene 1.3.7-Vorlage gegen die in beiden Einzelberichten gespeicherten Prüfsummen. Es liest das Feldpaar E und F der Zeilen 34 bis 8793 in `Clima Provinz (h)` und vergleicht die Reihen des Originals und des Imports. Dadurch fällt auch eine falsche Reihe auf, die in beiden Dateien gleich ist.

* Bei den Startwerten müssen alle Stunden im Original mit der leeren Vorlage übereinstimmen.
* Bei einem ausgewiesenen Stationsprofil liest das Skript die zum Bericht gehörende `clima/clima_<Station>.csv` neben der Vorlage. Es prüft Dateiname, Prüfsumme, Stundenfolge und Messwerte. Für den Temperaturvergleich verwendet es die im Bericht ausgewiesene Höhenkorrektur. Die Zuordnung von Ort, Station und Höhe prüft die App beim Einlesen des Originals.
* Zusammen mit `--pdf` kontrolliert es auch die Quellenhinweise im aktuellen A/B-Bericht und in beiden Einzelberichten. Historische Berichte enthalten den neuen Hinweis zur Vorlage noch nicht. Sie lassen sich mit `--template` ohne `--pdf` weiterhin anhand der Quelldateien prüfen.

Im JSON bleibt bei zwei übereinstimmenden Vorlagenreihen das optionale Feld `weather` wie bisher ausgelassen. Bei Stationswerten oder einer Abweichung enthält es den Prüfstand. Die Dateiprüfung bestätigt die Rechenbasis der beiden Dateien, keine Zertifizierung.

Bei zwei Importen derselben XLSX genügen für die Quellenprüfung vier Dateien. Bei verschiedenen Exporten sind beide Gruppen vollständig anzugeben, auch wenn sie dasselbe Original haben.

```powershell
python tests/check_klimahaus_return_pair.py $ziel --sources $originalA $exportA $importA $importB --template $vorlage --pdf
```

Der [Test für die Quellenprüfung](tests/test_klimahaus_return_pair.py) verwendet kleine XML-Beispiele im Arbeitsspeicher. Er läuft ohne ProCasaClima-Dateien mit `python tests/test_klimahaus_return_pair.py`.

### Kostenblock im Export prüfen

Unter **XLSX → Import** und im Importbericht nennt KIONOV bei bestätigtem Zellbild die Abgrenzung zwischen Marktzins, Investition und der Fehlerzelle. In den 13 untersuchten Launcher-Projekten mit Wirtschaftlichkeit war `Daten-Dati!D22` ursprünglich mit 3,9 % belegt. Im Import war es leer. Die Inflation aus D21 steht in der XLSX in `Costi-Benefici!B25`. Die Felder E158, F158 und G158 der letzten Investition stehen in B543, B544 und B545. Ihre Lebensdauer aus I158 steht in **B66**. Die App prüft dafür die Zuordnung und die Werte aller fünf belegten Zellen. Für `B546` ist weiterhin keine Eingabe nachgewiesen. Die App behandelt den Fehler weder als Marktzins noch als Nutzungsdauer.

Die zwei zuerst geprüften Exporte ohne Wirtschaftlichkeit mit 17 Blättern enthalten in Spalte A des Kostenblatts 26 Zeilen mit der Bezeichnung `Daten-Dati`. A27 bis A546 nennen `Investition-Investimenti`. Das Projektblatt heißt `Investition-Investimento`. A547 beginnt mit `Betrieb-Esercizio`. Die beiden Projekte enthalten keine ausgefüllten Investitionsdaten. Die Zuordnung der belegten Werte wurde anschließend separat geprüft. Im getrennt geprüften 16-Blatt-Format gehört B26 dagegen zur ersten Investition E7.

Der optionale Eintrag `cost_block` im JSON beschreibt die jeweilige Beobachtung. Er ändert weder die Feldzuordnung noch die Bedingungen für die Prüfkopie.

### Vier Importwege mit ausgefüllter Wirtschaftlichkeit

Bei **Haus am Hof R Solar A und B** wurden aus jedem Original zwei offizielle XLSX-Dateien erstellt. Jeder Import lief in einem eigenen, leeren Zielprojekt. Die erste Angabe einer Zahlengruppe bezieht sich auf A, die zweite auf B. Die Tabelle zeigt den gespeicherten Stand vor jeder Korrektur. Alle Angaben gelten für die geprüfte Fassung 1.3.7 und diese Varianten.

| Export | Import | Abweichende Eingaben | Abweichende Kennwerte von je 154 | Geänderte Formelwerte | Gesamtkosten A / B in € |
|---|---|---:|---:|---:|---:|
| ESPORTA, 17 Blätter | IMPORTA in Excel | 7 / 8 | 0 / 0 | 19 / 22 | 123.909,86 / 130.599,75 |
| ESPORTA, 17 Blätter | Launcher | 137 / 138 | 8 / 8 | 465 / 431 | 15.641,52 / 15.150,33 |
| Launcher, 16 Blätter | IMPORTA in Excel | 77 / 78 | 3 / 3 | 265 / 231 | `#VALUE!` / `#VALUE!` |
| Launcher, 16 Blätter | Launcher | 135 / 136 | 8 / 8 | 464 / 430 | 15.641,52 / 15.150,33 |

Im ersten Weg stimmen jeweils alle 109 Kostenfelder, 3,9 % Marktzins, 95,3296 m² PV-Bezugsfläche sowie die öffentliche Nutzung (A Ja, B Nein) mit dem Original überein. Das Feld `Gesamtkosten-Costi globali!R45` stimmt vor der Rundung für die Anzeige überein. In fünf bzw. sechs Bauteilblättern fehlt der Text in P6. Zusätzlich werden C12 und F12 im Blatt `Allg. Daten - dati generali` aus leeren Texten zu leeren Zellen. Dadurch ändern sich vier abhängige Werte einschließlich der Ortsangaben in SIAPE. Die beiden Eingabearten sind in Excel verschieden.

Beim Import im Launcher fehlen in beiden Fällen alle 109 Kostenwerte und die PV-Bezugsfläche. Beim Import eines 16-Blatt-Exports mit IMPORTA sind die Investitionswerte versetzt. Beispielsweise steht in `Investition-Investimento!E158` die Zahl 440 an der Stelle der Bezeichnung für den Anschluss. Die gespeicherten Formelergebnisse werden zusätzlich mit der lokalen Rechnung verglichen. Beim Launcher-Import des 17-Blatt-Exports bleibt die dynamische Formel in `1!AR29` in beiden Varianten unverändert. Im Original belegt ihr Ergebnis `AR29:AR34`, im gespeicherten Import nur `AR29`. Bei `AR30:AR34` fehlen damit fünf Ergebnisse derselben Matrixformel. Sechs weitere Zellen enthalten im Import den Excel-Fehler `#NAME?` anstelle des lokal berechneten Texts. Das betrifft `Dati gen_DLH6!G4:G7` sowie `Mobilität - Mobilità!D4` und `J4`. Alle sechs Zellen enthalten vor und nach dem Import dieselben XVERWEIS-Formeln. Aus den gespeicherten Dateien allein lässt sich der Auslöser des Fehlers nicht bestimmen.

**Excel-Export mit anschließendem Launcher-Import prüfen.** Unter **Rückimport prüfen → Original und Import → Zellen → Importdatei** erscheinen elf Abweichungen zur gespeicherten Mappe. Fünf davon betreffen die dynamische Matrix und sechs den gespeicherten Text. In **Import** vergleicht die App den lokal neu berechneten Import mit dem gespeicherten Original. Dort ändern sich 465 Werte bei A und 431 bei B. Vergleicht man stattdessen die in beiden Mappen gespeicherten Werte, erhöhen die sechs Fehler die Anzahl auf 471 bzw. 437. Der verkürzte Matrixbereich wird getrennt gezählt. Der zufällige Verwaltungscode bleibt bei diesen Angaben außen vor.

Die [unabhängige XML-Prüfung](tests/check_klimahaus_excel_launcher.py) erwartet ausdrücklich den fehlerhaften Mischweg der beiden synthetischen R-Solar-Varianten. Sie prüft auch den Formeltext am Ursprung, die vor und nach dem Import gespeicherten Bereiche und alle sechs Fehleradressen. Für die korrekte Übergabe mit ESPORTA und IMPORTA gelten weiterhin die vollständigen Gleichheitsprüfungen.

```powershell
& $bp --kh-check-roundtrip $original $excelExport $launcherImport ./Mischweg | Out-Host
python -B tests/check_klimahaus_excel_launcher.py ./Mischweg $original $excelExport $launcherImport
```

**Lokale Nachrechnung aus den beiden ESPORTA-Dateien**

Mit der korrigierten Zuordnung sind für diese beiden Varianten keine ergänzten Werte mehr erforderlich. Die Begleitdatei bindet Original-XLSM, XLSX, Vorlagenfassung und Eingabestand weiterhin aneinander. Ihre Liste `supplements` ist in beiden Fällen leer. Die vollständige Rekonstruktion benutzt auch die unveränderten Vorgabewerte der lokalen Originalvorlage. Aus dem Resultat für diese beiden Projekte folgt keine Aussage über andere Exporte.

| Variante | Aus der XLSX | Bezeichnungen aus Typcodes | Zusätzliche Eingaben | Kennwerte im Vergleich zur Studie |
|---|---:|---:|---:|---|
| A | 2.189 | 5 | 0 | 152 exakt, 2 innerhalb der Toleranz |
| B | 2.431 | 6 | 0 | 152 exakt, 2 innerhalb der Toleranz |

Die lokale Rechnung aus der jeweiligen XLSX und Begleitdatei liefert in beiden Fällen 154 identische Kennwerte gegenüber der gespeicherten XLSM des direkten Imports. Der separate Vergleich zur .buildingphysics-Studie verwendet eine absolute Toleranz von 10⁻⁸ und eine relative von 10⁻¹⁰. Bei den 1.051 bzw. 1.300 Eingaben liegen sieben bzw. fünf innerhalb der Toleranz, alle übrigen sind exakt gleich. Die 626 bzw. 491 numerischen Rundungsdifferenzen im vollständigen Formelvergleich zur Studie sind gesondert ausgewiesen.

**Prüfkopien und Excel-Sitzung**

Zur Kontrolle wurden zwei eigenständige Arbeitskopien in der sichtbaren Excel-Sitzung geöffnet, nur die zuvor ermittelten Textfelder ergänzt und die Kopien separat gespeichert. Die Vorlagen, Ausgangsprojekte und Importe blieben unverändert. Nach dem erneuten Öffnen stimmten 7 bzw. 8 Textfelder und jeweils 154 in Excel gelesene Kennwerte. Die App hat die beiden vorhandenen Arbeitskopien unabhängig mit ihrem jeweiligen Original, dem Export und dem Import verglichen. Sie behandelt eine gewählte Kopie als externen Datenstand. Die gesondert erfassten Excel-Messwerte begründen keine Herkunftsbestätigung in der App.

Je Haus waren die Abweichungen bei den Eingaben, Kennwerten und 811.598 geprüften Formelergebnissen danach null. Gleiche berechnete Excel-Fehler sind darin enthalten (A 64.469, B 64.255). Bei einer zusätzlichen XML-Prüfung aller gespeicherten Werte auf den verglichenen Blättern änderte sich außerhalb der statischen Auswertung jeweils die Zufallszahl in `Bestimmung des Codes!A1`. Die gespeicherten Makro- und Signaturdaten können sich beim Speichern ändern. Makros in den Prüfkopien deaktiviert lassen. Die Kopien sind keine im Launcher registrierten Projektstände.

Eine getrennte Excel-Instanz meldete auf dem Testrechner einen Aktivierungshinweis. Trotz derselben Buildnummer lieferte sie für die sechs XVERWEIS-Formeln in `Dati gen_DLH6` und `Mobilität - Mobilità` den Fehler `#NAME?`. Die Ursache der unterschiedlichen Funktionsausstattung ist nicht abschließend geklärt. In späteren getrennten Sitzungen funktionierte die Testrechnung wieder. Die drei Windows-Anbindungen prüfen vor der Übertragung, der Messung oder dem Erstellen der Kopie mit einer konstanten Testrechnung, ob [XVERWEIS](https://support.microsoft.com/de-de/excel/functions/xlookup-function) in der jeweiligen Sitzung verfügbar ist. Bei einem Fehler bleiben die Daten unverändert. Für eine vorhandene Prüfkopie kann der lokale Vergleich ohne Excel verwendet werden.

Bei einem Excel-Entwurf prüft `KlimaHaus-Statik.ps1` vor dem Öffnen der Vorlage, ob XVERWEIS für den Suchwert 17 das Ergebnis 137 liefert. Es verwendet eine eigene Excel-Instanz mit deaktivierten Makros und Ereignissen. Weist Excel während der Verarbeitung einen COM-Aufruf vorübergehend ab, wartet der [COM-Nachrichtenfilter](https://learn.microsoft.com/en-us/windows/win32/api/objidl/nf-objidl-imessagefilter-retryrejectedcall) 350 ms bis zur nächsten Zustellung. Nach acht Sekunden gibt er für den einzelnen Aufruf keinen weiteren Versuch frei. Der Filter gilt [für den aufrufenden Thread](https://learn.microsoft.com/en-us/windows/win32/api/objbase/nf-objbase-coregistermessagefilter). Das Skript stellt den vorherigen Filter auch bei einem Fehler wieder her. Bereits ausgeführte Schreibvorgänge werden nicht als Block wiederholt. Nach der Neuberechnung liest das Skript die gespeicherte Kopie erneut und kontrolliert Blatt, Adresse, Zellschutz, Datentyp und Wert aller übertragenen Eingaben.

Der [Sitzungstest](tests/check_klimahaus_excel_session.ps1) prüft die Vorabfrage, Adresskontrollen und den Lebenszyklus des Filters ohne Projektdateien. Er läuft unter Windows PowerShell 5.1 und PowerShell 7. Die Prüfung mit den echten Excel-Entwürfen für F2 ist davon getrennt.

**Im Launcher angelegte Projekte nach dem Speichern**

Für die zwei neuen Projekte „KIONOV Hof R Abgleich A“ und „KIONOV Hof R Abgleich B“ wurde je eine leere Mappe im Launcher angelegt. In der geöffneten Excel-Sitzung wurde das Makro nach der Prüfung der Herausgebersignatur nur für die Sitzung zugelassen. Die globalen Einstellungen blieben unverändert. Die Windows-Anbindung startete IMPORTA, prüfte die importierten Werte und ergänzte anschließend die zuvor nachgewiesenen Texte. Die gespeicherten Dateien wurden gegen Original und XLSX sowie unabhängig davon gegen XLSX und Begleitdatei geprüft.

| Variante | Fehlende Texte vor dem Abgleich | Geänderte Eingaben nach dem Speichern | Gleiche Kennwerte | Gleiche belegte Kostenfelder | Gesamtkosten in Euro |
|---|---:|---:|---:|---:|---:|
| A | 7 | 0 von 29.752 | 154 von 154 | 109 von 109 | 123.909,86 |
| B | 8 | 0 von 29.752 | 154 von 154 | 109 von 109 | 130.599,75 |

Bei beiden Beispielen bleibt die berechnete Klasse B bestehen. Die Sommerprüfung in `Zusamm-riepilogo!G16` zeigt bei A „Non soddisfatto“ und bei B „Soddisfatto“. In `Nature!J56` steht in beiden R-Beispielen „Non soddisfatto“. Diese Werte stehen bereits im Original. Der Textabgleich ändert sie nicht.

Bei A waren 2.857 Eingaben belegt, bei B 3.100. Die übrigen Eingabefelder waren auf beiden Seiten leer. Es blieben keine Abweichungen bei den 811.598 statischen Formelergebnissen außerhalb der Vergleichstoleranz. Darin enthalten sind dieselben Excel-Fehler wie im Original. Die unabhängige XML-Prüfung mit `tests/check_klimahaus_saved_cells.py --only-random-code` kontrolliert auch die übrigen Formelergebnisse auf den verglichenen Blättern. Nur für `Bestimmung des Codes!A1` darf die gespeicherte Zufallszahl verschieden sein. Hier müssen beide Dateien dieselbe Zufallsformel enthalten.

Beim schreibgeschützten Öffnen bytegleicher Kopien mit deaktivierten Makros bestätigte Excel die gültige Makrosignatur der Agentur. Die in Excel gelesenen 154 Kennwerte je Variante stimmten erneut. Die Signatur betrifft das VBA-Projekt. Sie bestätigt weder die Eingaben noch die fachliche Zulässigkeit des Gebäudes. Die Projektnamen im Launcher und die übernommene Objektbezeichnung im Blatt `Allg. Daten - dati generali` können sich unterscheiden.

**Zusätzliche Kontrolle der geöffneten Dateien**

Die beiden Originale und die beiden gespeicherten Importe wurden zusammen in der bereits laufenden Excel-Sitzung geprüft. Excel meldete für beide Originale und für den Import A einen ungespeicherten Zustand. Die zweimal gelesenen Eingabewerte entsprachen trotzdem in jeder Mappe den 29.752 freigegebenen Positionen der zugehörigen Datei. Alle 154 geprüften Kennwerte je Projekt stimmten mit den gespeicherten Ergebnissen und der lokalen Neuberechnung überein. Aus dem Speicherkennzeichen allein ist der Grund für eine Änderung nicht ersichtlich.

Bei derselben Excel-Buildnummer 16.0.20625 lieferte `XLOOKUP(17,{17},{137})` im geöffneten Excel (CalculationVersion 191029) die Zahl 137. In einem neu gestarteten Prozess (181029) erschien bereits in einer leeren Mappe `#NAME?`. Eine Kontrolladdition lieferte 137. Dieser Unterschied trat auch bei einem separaten Start mit [dem Excel-Schalter /x](https://support.microsoft.com/en-au/office/lifecycle/command-line-switches-for-microsoft-office-products) auf. Eine erneute Berechnung in einem weiteren Prozess bleibt auf diesem Rechner von der Verfügbarkeit der Excel-Funktion abhängig.

In allen vier offenen Mappen wurde außerdem die Dateinamenabfrage mit einem festen Bezug auf DB!B2 getestet. Die Abfrage mit „nomefile“ lieferte `#VALUE!`, mit „filename“ den Namen der jeweiligen Mappe. Microsoft dokumentiert für [ZELLE](https://support.microsoft.com/de-de/excel/functions/cell-function) die Sprachabhängigkeit dieses Arguments. DB!A1 enthält in der Originalformel „nomefile“. DB!B1 enthält bereits in der unberührten Vorlage einen festen Fehlerwert. Die Messung erklärt den Fehler der Formel in A1. Welche dieser Zellen der Makroexport für `Daten!B402` verwendet, bleibt offen. Keine Formel wurde ersetzt.

Die beiden Tests [Fensterzugriff ohne Excel](tests/check_klimahaus_read_windows.ps1) und [Gegenprüfung der Messdatei](tests/check_klimahaus_open.py) decken unterschiedliche Fälle ab. Für die Beispiele nimmt der zweite Test in dieser Reihenfolge Programm, Vorlage, Variante, Original, XLSX, gespeicherten Import und Ordner der Messung entgegen. `--replay-only` lässt die absichtlich veränderten Protokolle aus.

**Belegung mit drei Testreihen**

Im separaten synthetischen Testprojekt erhielt jedes Kostenfeld eine eigene Kombination von drei Werten. Die 130 Nutzungsdauern sind durch drei Auswahlen zulässiger Werte unterscheidbar. Die unabhängig aus den XML-Daten abgeleitete Zuordnung umfasst 25 allgemeine Angaben, 520 Investitionswerte, 1.350 Betriebswerte und 70 Werte der Gesamtkosten. Der dritte Export wurde über die Windows-Anbindung mit IMPORTA eingelesen. In Excel stimmten 3.131 direkt gelesene Eingaben. In der gespeicherten Vergleichsdatei wurden alle 1.965 Kostenwerte einzeln bestätigt. Das sind Testeingaben für die Schnittstelle, keine Wirtschaftlichkeitsstudie.

| XLSM-Feld | ESPORTA mit 17 Blättern | Launcher mit 16 Blättern |
|---|---|---|
| Öffentliche Nutzung J6 | Daten!E42 | Keine bestätigte Zuordnung |
| PV-Bezugsfläche J40 | Solaranlage - Impianti solari!C19 | In den beiden Exporten leer |
| Daten-Dati!D22 | Costi-Benefici!B26 | Fehlt im Format |
| Investition E7 | B27 | B26 |
| Nutzungsdauer I158 | B67 | B66 |
| Investition E158, F158, G158 | B544 bis B546 | B543 bis B545 |
| Betrieb ab E7 | Ab B547 | Ab B547 |

Bei Excel bezeichnet Spalte A den Investitionsblock als `Investition-Investimenti`. Der Blattname in der XLSM endet auf `-Investimento`. Die App prüft die Bezeichnungen aller vier Blöcke. B13 und die zehn Positionen der verbundenen F-Zellen in den Gesamtkosten bleiben frei. Im ersten Test rundete ESPORTA 821 Geldbeträge auf Cent. Abweichungen werden weiterhin gezählt. Wenn die exportierte Zahl der erwarteten Cent-Rundung entspricht, erscheint dazu beim Erzeugen der Begleitdatei ein eigener Hinweis mit beiden Zelladressen und Werten. Der Export enthält dann nicht mehr die ursprüngliche Genauigkeit.

Die unabhängige Prüfung `tests/check_klimahaus_excel_layout.py` liest ausschließlich lokale Dateien. `marker` erwartet den Testplan, drei unveränderte XLSX-Exporte und die beiden gespeicherten XLSM-Stände der dritten Reihe. `routes` erwartet denselben Plan und dieselben Exporte, dann A oder B, Original, Excel-Export und Launcher-Export. Je ein Argumentpaar `--route Import.xlsm Importvergleich.json` folgt in der Reihenfolge der Tabelle. Die Prüfungen verwenden weder Office noch den eingebauten Auswerter. Die Dateien der Testprojekte bleiben lokal.

### 19 Vergleiche mit demselben Rechenstand

Die Serie besteht aus 17 bisherigen Übertragungen und den zwei in Excel importierten R-Solar-Projekten nach der Textergänzung. Die R-Solar-Originale A und B kommen jeweils zweimal vor. Zu den 19 Exporten gehören daher 36 verschiedene Projektmappen. Der Vergleich von **Original und Import** zeigt den Datenverlust. Der Vergleich einer gespeicherten **Mappe mit ihrer eigenen Nachrechnung** prüft die Rechenfunktion.

| Vergleich von Original und Import | Fälle | Fehlende Kostenfelder je Fall | Abweichende Kennwerte je Fall |
|---|---:|---:|---:|
| R Solar mit ESPORTA, IMPORTA und Textabgleich | 2 | 0 von 109 | 0 |
| Launcher mit ausgefüllter Wirtschaftlichkeit | 13 | 109 von 109 | 7 bis 10 |
| Grundstudie und Wohnen ohne eigene Kosteneingaben | 4 | keine belegt | 0 |

Insgesamt sind 1.869 geänderte Eingaben dokumentiert. Bei 13 war die Abweichung schon im Export sichtbar. In allen 13 Fällen betrifft dies die PV-Bezugsfläche in `Solaranlage - Impianti solari!J40` mit dem zugeordneten Exportfeld C19. Bei 1.586 Eingaben wird der Unterschied erst in der importierten Mappe sichtbar. Für 270 Eingaben gibt es keine zugeordnete Exportzelle. Das ist eine Beobachtung der drei Dateien und noch kein Beleg für die Ursache in einem bestimmten Makro.

Von den 2.926 geprüften Kennwertpositionen stimmten 2.762 überein, 110 wichen ab. 36 Positionen enthielten auf beiden Seiten denselben Excel-Fehler. 18 waren auf beiden Seiten leer. Die 5.929 geänderten Formelwerte zwischen Original und Import enthalten auch abhängige Werte außerhalb der 154 Kennwertpositionen pro Fall.

Unter Windows wurden pro Mappe 811.598 gespeicherte Formelwerte mit der lokalen Rechnung verglichen. Ohne Mehrfachzählung der Originale ergeben sich 29.217.528 Positionen. 29.181.411 waren exakt gleich, darunter auch gleichlautende Fehler und Leerwerte. 36.117 Zahlen lagen innerhalb der Toleranz. Kein Wert lag außerhalb der Toleranz. Die getrennte [Serienprüfung unter Arch Linux](#dieselben-drei-dateien-unter-windows-und-linux-nachrechnen) bestätigte alle 19 Vergleiche mit denselben Prüfsummen für Projektmappen, Exporte und Vorlage. Die beiden Systeme fanden dieselben Übertragungsverluste. Unter Linux gab es ebenfalls keine Abweichung außerhalb der Toleranz bei der lokalen Nachrechnung.

### Fehler bei der Dateinamenabfrage

Im Excel-Format mit 17 Blättern verweist `Daten!A402` auf das Verwaltungsblatt `DB`. In beiden synthetischen Beispielen steht in `Daten!B402` der Fehler `#VALUE!`. KIONOV prüft den Aufbau dieses Blocks und die gespeicherten Werte, ohne den Pfad oder den Namen der in Excel geöffneten Datei auszulesen.

- In beiden Originalen und beiden Importen liefert die Dateinamenabfrage in `DB!A1` mit dem italienischen Argument `nomefile` den Fehler `#VALUE!`. Die mitgelieferte Vorlage hat dort einen gespeicherten Text.
- Bereits in der Vorlage steht in `DB!B1` derselbe Fehler als fester Wert. Die Zeile im Export nennt keine genaue Quellzelle. Aus der Übereinstimmung lässt sich daher keine eindeutige Ursache für `Daten!B402` ableiten.
- Microsoft erklärt die [Sprachabhängigkeit von ZELLE](https://support.microsoft.com/de-de/excel/functions/cell-function). In einer neuen, ungespeicherten Arbeitsmappe auf dem englischsprachigen Excel 16.0.20625 lieferte `nomefile` mit und ohne Zellbezug den [Fehlertyp 3](https://support.microsoft.com/en-us/excel/functions/error-type-function). `filename` ergab in beiden Fällen keinen Fehler. Der Test lässt sich mit `Excel-Funktionen.ps1` wiederholen. Die Ausgabe `BP-EXCEL-CELL` nennt die Sprachkennung von Excel, das geprüfte Argument und die beiden Fehlercodes. Der Test verwendet 0 für eine fehlerfreie Abfrage.

Bei übereinstimmenden Beobachtungen erscheint der Hinweis in der Ansicht **XLSX → Import**, in der PDF und unter `file_name_check` in `Importvergleich.json`. Er ändert weder das Prüfergebnis noch die Vorgaben für die Prüfkopie. KIONOV ändert keine Office-Sprache und keine Formel. Der Fehler in `Costi-Benefici!B546` im Launcher-Format mit 16 Blättern ist davon unabhängig zu prüfen.

### Import im Launcher nachprüfen

Der **Excel-Abgleich** liest die gespeicherten Jahres- und Monatswerte aus der berechneten Original-XLSM. Für die Berechnung und diesen Vergleich ist kein Rückimport der XLSX nötig. Beim zusätzlichen Übertragungstest wird die XLSX in ein neues, leeres ProCasaClima-Projekt importiert. Das geprüfte Original und die KIONOV-Studie bleiben die Arbeitsgrundlagen. Eine Abweichung im importierten Projekt kann auch auftreten, wenn KIONOV beide Mappen jeweils korrekt nachrechnet.

**Projektfelder** zeigt für jede geänderte Eingabe, wo der erste Unterschied sichtbar ist. Die Suche findet auch die Bezeichnung der Gruppe. Die Summen stehen auf der ersten Seite der PDF und in `Importvergleich.json` unter `roundtrip.input_changes`. Die letzten beiden Spalten von `Projektfelder.csv` benennen die Gruppe auf Deutsch und Italienisch. Die Einteilung beschreibt die gespeicherten Stände. Sie beweist keine bestimmte Ursache in Excel.

| Erste Beobachtung | Vergleich | JSON |
|---|---|---|
| Bereits in der XLSX | Der Inhalt der zugeordneten Zelle weicht vom Original ab. Dazu zählt auch eine leere Exportzelle bei einer belegten Eingabe. | `in_export` |
| Erst im Import | Original und Export stimmen überein. Das neue Projekt enthält einen anderen Wert. Das gilt auch für zwei leere Ausgangsfelder und einen später eingesetzten Wert. Typencodes werden vor dem Vergleich übersetzt. | `after_export` |
| Ohne XLSX-Zuordnung | Für die Eingabe ist kein Feld im Austauschformat zugeordnet. | `unmapped` |
| Vorgabe der Vorlage | Die XLSX ist leer und die Originalangabe entspricht der Vorgabe der Vorlage. | `template` |
| Nicht feststellbar | Ein Fehler oder eine unvollständige Beobachtung verhindert die Zuordnung. | `unknown` |

Jede zwischen den beiden Projekten geänderte Eingabe zählt genau einmal. Eine Abweichung allein in der XLSX bei gleichem Projektwert wird getrennt ausgewiesen. Der Hinweis auf gleiche Heizwärme und sensible Kühlung erscheint nur, wenn beide Jahreswerte numerisch vorliegen, in beiden Projekten nachgerechnet wurden und mit den gespeicherten Werten übereinstimmen. Andere Kennwerte, Blattfehler und fehlende Werte bleiben separat sichtbar.

Bei **Haus am Hof · Nature B** stimmen 119 der 136 geänderten Eingaben noch zwischen Original und Export überein. Dazu gehören die 108 Kostenangaben, die nach dem Import fehlen. Die PV-Bezugsfläche fehlt bereits in der XLSX. Für 16 Eingaben gibt es keine Zuordnung. Das ist eine Beobachtung an diesem Beispiel. Die App übernimmt daraus keine Vorgaben für andere Projekte.

Unter **KlimaHaus → Statik → ProCasaClima und XLSX** gibt es zwei Wege zur Prüfung des Rückimports.

- Für einen bereits zugeordneten Export **Import prüfen** beim Antrag oder Endstand wählen und die nach dem Import gespeicherte XLSM angeben.
- Für eine unvollständige oder abweichende XLSX **Rückimport aus Dateien prüfen** öffnen, den Export und die nach dem Import gespeicherte XLSM wählen und **Dateien prüfen** starten. Unter Linux beide lokalen Pfade eintragen. Projektbezeichnung E13 und Version müssen übereinstimmen. Die Zuordnung der Belege bleibt unverändert. Esc führt zurück.

Die App liest die Dateien lokal ohne Ausführung von Excel oder Makros. Die Suche findet Blattnamen und Zelladressen beider Seiten. **Prüfbericht lokal speichern** legt einen neuen Ordner mit CSV und JSON an. Die Dateien können personenbezogene Angaben enthalten.

Auch ohne geöffnete Studie können Sie zwei Dateien mit übereinstimmender Projektbezeichnung prüfen. Der Ausgabeordner muss neu sein. Die lokale Vorlage 1.3.7 liefert die Eingabefelder und die Vorgaben zum Vergleich. Der Aufruf meldet, ob ein Bericht erstellt wurde. Das Ergebnis steht in `Importvergleich.json`.

```powershell
& $bp --kh-check-import $xa $eingeleseneMappeA ./Importvergleich-A
python tests/check_klimahaus_import.py ./Importvergleich-A $xa $eingeleseneMappeA
```

Der Python-Test ist auf die beiden lokalen Beispiele ausgelegt. Der Aufruf in der App funktioniert für andere Projekte mit demselben Austauschformat. Die Zuordnung deckt unter anderem Bauteile, Öffnungen, Verschattung, Klimaparameter, Lüftung, Heizung, Warmwasser, Kühlung, Solar, Hilfsenergie, Beleuchtung, BACS und Wasser ab. Nicht durchgängig belegte Felder, etwa einzelne Erdreichdetails und Kostenpositionen, benötigen eine zusätzliche Kontrolle. Die Zeilen enthalten die Werte beider Seiten, den Typ des Unterschieds und die Prüfsummen der beiden Dateien im JSON. Leer, null und nein werden getrennt ausgewertet. Änderungen außerhalb der bekannten Zuordnung bleiben sichtbar. Ein identischer Projektname belegt die Herkunft einer Datei nicht. Der Vergleich zweier Dateien prüft nur die Eingaben. Für die Neuberechnung vor und nach dem Import die ursprüngliche Projektmappe ergänzen.

Mit den beiden unveränderten 17-Blatt-Exporten stimmen 1.792 beziehungsweise 1.932 Werte einschließlich Vorbelegungen überein. Je 21 Abweichungen umfassen 14 Fehlerwerte bei den Erdreichdetails, einen Wert bei der Hilfsenergie, zwei Werte der Direktstromheizung und vier Fensteroptionen. Aus „Nein“ in AB19, AC19, AB34 und AC34 wird jeweils ein leeres Feld. Der zusätzliche synthetische Feldtest ergab 24 Unterschiede, darunter 3,2 in `Wasseranlagen-ACS!E23` der XLSX und 8 in `Wasseranlagen-ACS!J46` der eingelesenen XLSM. Dieser Test verändert Eingaben gezielt. Bei Abweichungen die Eingaben im offiziellen Programm prüfen und die Berechnung nach der Korrektur neu vergleichen.

### Die XLSX mit einer Begleitdatei sichern und lokal nachrechnen

Wer später mit denselben Eingaben weiterrechnen möchte, bewahrt zusätzlich zum unveränderten Export eine **Begleitdatei** auf. Dazu einmal die vor dem Export gespeicherte Originalmappe heranziehen. Die nach dem Import erzeugte Mappe kann bereits Eingaben verloren haben. Mit einer einzelnen XLSX lässt sich etwa die ursprüngliche Bezugsfläche der PV-Anlage nicht zuverlässig wiederherstellen. Eine gleich große Fläche im Wasserblatt hat eine andere Bedeutung.

1. Unter **KlimaHaus → Statik → Rückimport prüfen** zur Dateiauswahl gehen. **Begleitdatei sichern** wählen, die Original-XLSM und die zugehörige XLSX angeben und **Prüfen und Begleitdatei erstellen** starten. Bei sehr wenig Platz heißt der Reiter **Sichern**.
2. Unter **Ergebnisordner öffnen** die Datei `Begleitdatei.json` finden. Die XLSX und die JSON-Datei gemeinsam aufbewahren. Beide können vertrauliche Projektdaten enthalten. Das Original weiterhin separat aufbewahren.
3. Für die spätere Rechnung auf Windows oder Linux die lokale Originalvorlage 1.3.7 bereitstellen. Unter **XLSX nachrechnen** die unveränderte XLSX und die Begleitdatei wählen. **Mit Begleitdatei rechnen** wertet die Formeln lokal aus. Excel, die Projekt-XLSM und Makros werden hierbei nicht benötigt.
4. Über **Ergänzte Eingaben anzeigen** die hinzugefügten Werte prüfen. In beiden Ansichten lassen sich Zelladressen suchen. `Eingaben.csv` nennt die Herkunft jeder verwendeten Eingabe, `Kennwerte.csv` enthält die 154 Ergebnispositionen. `Nachrechnung.json` und `Nachrechnung.pdf` dokumentieren Prüfung und Quellen. Für jede Rechnung entsteht ein neuer Ordner.

KIONOV prüft vor dem Sichern Projekt, Version und Formelstruktur. Es übernimmt belegte Felder aus der XLSX und leitet eindeutig zuordenbare Bauteiltexte aus dem exportierten Typ ab. Ein Widerspruch mit der Originalmappe stoppt den Vorgang. In der Begleitdatei stehen neben der Zuordnung und den Prüfsummen nur die noch fehlenden, von der Vorlage abweichenden Eingaben. Sie enthält weder Formeln noch vorberechnete Ergebnisse. Vor dem Schreiben prüft KIONOV den vollständigen Eingabesatz nach erneutem Einlesen und vergleicht die Rechnung mit den gespeicherten Formelwerten der Originalmappe.

Bei der späteren Rechnung werden Export und Vorlage über SHA-256 gebunden. Die App prüft die Eingabeadressen, die Datentypen, die Prüfsumme über alle verwendeten Eingaben und die Anzahl der berechneten Formeln. Eine Ergänzung darf keine belegte Exportzelle überschreiben. Die Prüfsummen erkennen Verwechslungen und Änderungen. Sie sind keine digitale Signatur. Die Herkunft einer fremden Begleitdatei bleibt offen. Die ursprüngliche Projektmappe wird bei der späteren Nachrechnung nicht erneut geprüft.

Die bekannten Fehler der Austauschdatei bleiben sichtbar. Weder die XLSX noch ein Projekt im Launcher werden geändert. Die lokale Rechnung wird der Studie nicht als offizieller Nachweis zugeordnet. Für den amtlichen Ablauf das geprüfte Original in ProCasaClima verwenden. Für die Kontrolle der tatsächlich importierten Datei [alle drei Dateien direkt vergleichen](#drei-dateien-direkt-vergleichen).

```powershell
& $bp --kh-prepare-xlsx $originalA $exportA ./Sicherung-A --kh-template $vorlage --de
& $bp --kh-open-xlsx $exportA ./Sicherung-A/Begleitdatei.json --kh-template $vorlage --de
& $bp --kh-recalculate-xlsx $exportA ./Sicherung-A/Begleitdatei.json ./Nachrechnung-A --kh-template $vorlage --it
python tests/check_klimahaus_companion.py ./Sicherung-A $originalA $exportA $vorlage --pdf
python tests/check_klimahaus_companion.py ./Nachrechnung-A $originalA $exportA $vorlage --companion ./Sicherung-A/Begleitdatei.json --measurement ./Excelvergleich/Messwerte.json --pdf
```

`--kh-open-xlsx` öffnet die Nachrechnung direkt im App-Fenster und schreibt den Bericht in einen neuen lokalen Ordner. Der Schalter steht an erster Stelle. Optional lässt sich mit `--study` eine Studie zum Weiterarbeiten öffnen. Der Bericht bleibt getrennt. Es werden weder Projektmappen in Excel geöffnet noch Belege in die Studie übernommen.

Der [unabhängige Test](tests/check_klimahaus_companion.py) liest die Zellen aus den Office-Dateien. Er benötigt auch bei der Nachrechnung die ursprüngliche Projektmappe als Referenz. Mit `--measurement` prüft er zusätzlich alle Ergebnispositionen gegen die separate Excel-Messung am Original. Der Linux-Test kann die unter Windows erstellte Begleitdatei einlesen. Dazu für den ausgewählten synthetischen Testfall den Ordner der Sicherung angeben, etwa mit `KIONOV_KH_HEAT_R_COMPANION_A`. Der Test bindet die Begleitdatei vor dem Start an die Prüfsummen von Original, Export und Vorlage.

### Welche Zellen der XLSX gehen in die Rechnung ein?

Nach **Begleitdatei sichern** oder **XLSX nachrechnen** die Option **Ergänzte Eingaben anzeigen** einschalten. Die Zusammenfassung zählt alle belegten Zellen in allen Blättern, die direkt verwendeten Zellen und den Rest. Ein Typcode, der zusätzlich einen Typtext liefert, zählt nur einmal. Unter jeder Ergänzung steht, ob derselbe Einzelwert mit demselben Datentyp anderswo in der XLSX vorkommt. Die Suche vergleicht Zahlen ohne Rundung. Null, „Nein“, Text und eine leere Zelle sind verschieden. Eine übereinstimmende Zahl allein begründet keine fachliche Zuordnung.

Bei den synthetischen Beispielen steht die bebaute Fläche von 95,3296 m² in 13 Originalen in `Solaranlage - Impianti solari!J40`. Das zugehörige Exportfeld C19 ist leer. Elf dieser Exporte enthalten den Wert genau einmal an anderer Stelle. Dort gehört er zur Regenfläche in `Wkw-idrico!E3`, die nach `Wkw-idrico!I16` geht. Die App übernimmt die PV-Fläche separat aus der Begleitdatei. Bei einem zweiten Treffer oder einer anderen Zuordnung erscheint dieser konkrete Hinweis nicht.

In `XLSX-Zellen.csv` stehen die Adresse und der Typ jeder belegten Zelle zusammen mit dem direkt zugeordneten Eingabefeld. Inhalte ungenutzter Zellen werden nicht ausgegeben. In `Nachrechnung.json` nennt `inventory.by_sheet` die Zahl direkt genutzter Zellen und unter `numbers`, `flags`, `texts` und `errors` die übrigen Zellen je Typ. `inventory.supplements` enthält die Treffer je ergänztem Einzelwert. Leerungen haben keinen solchen Eintrag. Der Inhalt der Begleitdatei bleibt unverändert.

Der [unabhängige Test](tests/check_klimahaus_export_inventory.py) liest sämtliche Arbeitsblätter der XLSX einschließlich der ungenutzten Zellen. Er vergleicht jede Zeile der CSV und alle Summen mit dem gespeicherten Bericht. Für mehrere Beispiele jeweils ein Paar aus Berichtsordner und Export angeben. Der Aufruf trennt die beiden Formate und meldet veränderte oder fehlende Restzellen. Er kann auch ältere Berichte ohne Zellliste auswerten. Bei diesen gibt es keine gespeicherte Liste zum Gegenprüfen.

```powershell
python tests/check_klimahaus_export_inventory.py --case ./Sicherung-A $exportA --case ./Sicherung-B $exportB
```

In den 15 Launcher-Beispielen bleiben jeweils dieselben 97 Zellinhalte außerhalb der direkten Zuordnung. Dazu zählen 92 Schalter im Blatt Konstruktionen, drei Versionsangaben, `Daten!B1` und der Fehler in `Costi-Benefici!B546`. Die 13 Marktzinsen von 3,9 % fehlen auch bei der Suche nach dem Zahlenwert 0,039 im ganzen Export. Bei den zwei 17-blättrigen Excel-Dateien unterscheiden sich von 28.302 nicht direkt verwendeten Zellen nur `Daten!B403` und `Daten!B404`. Diese Feststellungen gelten für die geprüften Exporte. Sie beweisen weder die allgemeine Bedeutung unbekannter Felder noch die Ursache des Datenverlusts im Herstellerprogramm.

Für eine isolierte Wiederholung der Dateiprüfung im Arch-Gast ist `--planning --planning-copy r --planning-copy-only` verfügbar. Der reguläre Lauf mit `--planning-copy r` prüft weiterhin auch die beiden allgemeinen Planungsdossiers. Der separate Modus setzt mindestens eine Gruppe voraus und lässt sich mit `--planning-return-window A` sowie `--ram-work` kombinieren. Die eigentliche Prüfung von Original, Export, Import und Prüfkopie sowie optionalen Messungen, Begleitdateien und Studien ist in beiden Modi dieselbe.

### Den gespeicherten Import ohne Originalmappe prüfen

Auf einem anderen Arbeitsplatz reichen für die Importkontrolle die unveränderte XLSX, die beim Export erzeugte `Begleitdatei.json`, die nach dem Import gespeicherte XLSM und eine passende lokale Vorlage 1.3.7. Auf Windows und Linux unter **Rückimport prüfen → XLSX nachrechnen** zunächst die XLSX und die Begleitdatei laden. **Mit importierter XLSM vergleichen** öffnet die Dateiauswahl. Nach **Importwerte prüfen** werden die Projektfelder und die Rechenwerte verglichen. **Eingabeabweichungen anzeigen** zeigt bei jeder Änderung die Quelle des erwarteten Werts und die Adresse im Projekt. Bei einer XLSX-Adresse ohne Inhalt kann der erwartete Wert aus der Begleitdatei oder der Vorlage stammen.

```powershell
& $bp --kh-check-paired-import $exportA ./Sicherung-A/Begleitdatei.json $importA ./Importkontrolle-A --kh-template $vorlage --de
```

Der Befehl erzeugt einen neuen Ordner und führt weder Excel noch VBA aus. Er liest keine Originalmappe. Er verlangt dieselbe Programmversion, die passende Formelstruktur, denselben Projektnamen in E13 und einen anderen Dateiinhalt als das im JSON bezeichnete Original. Die App prüft die Bindung an die dargestellte Nachrechnung erneut, bevor sie die Kontrolle startet. Der SHA-256-Wert des Originals stammt allein aus der Begleitdatei. Wenn die Herkunft oder eine Freigabe geprüft werden soll, das Original aufbewahren. Gleiche Werte beweisen weder die Identität des Bearbeiters noch eine bestimmte Bedienfolge im Launcher.

Die beiden Vergleiche in `Importkontrolle.pdf` und `Importkontrolle.json` haben unterschiedliche Bezugsgrößen.

- `within_tolerance` vergleicht die aus XLSX und Begleitdatei ermittelten Eingaben und Ergebnisse mit der lokalen Neuberechnung der importierten Mappe. Auch Vorlagewerte, leere Eingabefelder und Fehler werden geprüft. Die 29.752 freigegebenen Eingabefelder der geprüften Vorlage umfassen auch beidseitig leere Felder. Bei den Kennwerten werden Leerpositionen und gleiche Fehler gesondert ausgewiesen.
- `stored_within_tolerance` vergleicht die lokale Neuberechnung der importierten Mappe mit den in dieser Datei gespeicherten Ergebnissen. Dieser Wert kann auch dann wahr sein, wenn der Import Eingaben verloren hat. Die Prüfung umfasst 154 Kennwertpositionen und den gesamten statischen Formelumfang.
- `Eingabeabweichungen.csv` enthält die geänderten Werte und Zahlenabweichungen innerhalb der Toleranz mit ihren Typen. `Kennwerte.csv` führt pro Ergebnis die lokale Rechnung aus der ergänzten XLSX, die lokale Rechnung des Imports und den in der XLSM gespeicherten Wert auf. Die Differenz ist der neu berechnete Importwert abzüglich des Werts aus der ergänzten XLSX. Zum Vergleich mit den gespeicherten Formelwerten gehören die Tabellen im Unterordner `Gespeichert`.

Ein erfolgreicher Aufruf bestätigt die Erstellung des Berichts. `approved` und `original_checked` bleiben falsch. Der Prüfweg stellt keine Excel-Prüfkopie her und ändert weder die Studie noch zugeordnete Belege. Für eine Prüfung am Original stehen **Original und Import** und die Excel-Nachrechnung zur Verfügung.

Der [unabhängige Test](tests/check_klimahaus_paired_import.py) prüft die Zelltypen und Inhalte aus den Office-Dateien. Mit `--measurement` vergleicht er alle abweichenden Eingaben und alle Kennwertpositionen zusätzlich mit einer bereits durchgeführten Excel-Messung. Mit `--copy` und dem zugehörigen Prüfbericht kann er auch die separat neu geöffnete Prüfkopie einordnen. Der Linux-Test mit `--planning-copy` und Begleitdatei prüft den Import sowie die vorhandene Prüfkopie getrennt.

### Die Nachrechnung mit der gespeicherten Studie vergleichen

Nach dem Sichern oder Nachrechnen **Mit gespeicherter Studie vergleichen** wählen. Die gewünschte `.kionovbp` auswählen und **Berechnungen vergleichen** starten. KIONOV liest den gespeicherten Stand, ohne verknüpfte Zeichnungen zu aktualisieren. Ungespeicherte Eingaben im App-Fenster fließen nicht ein. Der Vergleich bleibt getrennt von der geöffneten Studie, ihren Belegen und dem Projekt im Launcher.

Die Projektbezeichnung aus E13 muss genau einer Variante entsprechen. KIONOV verwendet dafür dieselbe Namensbildung wie beim Erstellen des Eingabeplans. Das gilt auch für den gekürzten Namen von Beispielen. Das Programm prüft E13 ein zweites Mal im neu abgeleiteten Plan. Bei einer fehlenden oder mehrdeutigen Zuordnung bricht der Vergleich ab. Auch der Austausch der angezeigten Exportdatei oder Begleitdatei vor dem Start stoppt den Vorgang.

KIONOV berechnet die gewählte Variante aus dem Modell und den gespeicherten Einstellungen. Separat rekonstruiert es die Eingaben aus XLSX und Begleitdatei. Wo eine Seite kein Feld setzt, zählt der Wert der unberührten Vorlage. Die Liste enthält jede vom Modell gesetzte Eingabe sowie alle zusätzlichen Abweichungen von der Vorlage im ergänzten Export. Die ursprüngliche Projekt-XLSM wird dafür nicht benötigt.

KIONOV weist auf unterschiedliche Höhenansätze hin. F18 ist die Bezugshöhe des Orts, G18 der vorzeichenbehaftete Höhenunterschied. Gleiche positive Werte können die Höhe versehentlich verdoppeln. Für Bozen bedeuten 262 m und nochmals 262 m eine Gebäudehöhe von 524 m. KIONOV warnt und belässt beide Eingabestände unverändert. Ein Gebäude kann tatsächlich doppelt so hoch liegen. Das prüfen die Planenden anhand der Vermessung.

Wenn die Bezugshöhe beider Rechnungen identisch ist und G18 abweicht, ändert die erste Kontrollrechnung ausschließlich G18 im Arbeitsspeicher der ergänzten XLSX. Die übrigen Eingaben bleiben erhalten. Sie zeigt, wie viele Abweichungen danach noch bestehen. Bei unterschiedlichen Bezugshöhen oder einem fehlenden Wert entfällt der Versuch.

Ein zweiter Versuch ist ausschließlich für nachgewiesene frühere Dezimalumwandlungen vorgesehen. Alle verbleibenden Unterschiede müssen Zahlentexte desselben Formats auf dem Hilfsblatt Radix sein. Jede von der früheren Übertragung betroffene Zahl muss um genau einen darstellbaren Schritt abweichen und die unabhängig aus der Studie abgeleitete Umwandlung muss den effektiven Eingabesatz exakt reproduzieren. Falls schon die Höhenprobe nötig war, schließt die Zahlenprobe an deren Stand an. Die getrennten Ergebnisse stehen unter `controls` in der JSON-Datei. Der ursprüngliche Vergleich und sein Status bleiben erhalten.

Der Bericht unterscheidet exakte Gleichheit, kleine Zahlenabweichungen, verschiedene Werte oder Typen, beidseitige Leerwerte und gleiche Fehler. Die absolute Toleranz beträgt 10⁻⁸ für Eingaben und 154 Kennwertpositionen sowie 10⁻⁷ beim vollständigen Zellvergleich. Bei großen Zahlen gilt jeweils der größere Grenzwert aus der absoluten Toleranz und 10⁻¹⁰ mal dem größeren Betrag. Eine Zahl innerhalb der Toleranz kann trotzdem ein anderes Ergebnis auslösen. Deshalb werden alle statischen Formelergebnisse erneut verglichen. Jahresvollständigkeit und Übereinstimmung sind getrennte Angaben. Auch eine vollständige Übereinstimmung erteilt keine fachliche Freigabe.

Bei Abweichungen stehen die Eingaben in der Ansicht vor den Kennwerten. Die Suche findet Adressen im Projekt und im XLSX-Export. Der Bericht nennt die ersten drei abweichenden Eingaben samt Quelle und führt alle abweichenden Kennwerte mit Einheit und Zelladresse auf. Bei einer Höhenkontrolle zeigt eine eigene Spalte den neu berechneten Wert nach Angleichung von G18. Der direkte Vergleich verwendet weiterhin die ursprünglichen Werte. Der SHA-256-Wert des Originals wird nur aus der Begleitdatei übernommen. Wer die Bindung an das Original prüfen möchte, braucht dieses bei der Erstellung oder bei einer erneuten Prüfung der Begleitdatei.

Im neuen Ergebnisordner stehen `Studienvergleich.pdf` und `Studienvergleich.json`, die beiden Wertelisten `Eingaben.csv` und `Kennwerte.csv` sowie die Blattübersicht `Zellvergleich.csv` und Beispiele in `Zellabweichungen.csv`. Die Differenz ist der ergänzte XLSX-Wert abzüglich des Studienwerts. Die CSV-Dateien können Projektdaten enthalten. Der Kommandozeilenaufruf meldet, ob der Vergleich ausgeführt wurde. Für eine maschinelle Prüfung im JSON zusätzlich `within_tolerance`, `study_annual_complete`, `metrics` und `export_errors` auswerten.

```powershell
& $bp --kh-match-xlsx $projekt $exportA ./Sicherung-A/Begleitdatei.json ./Studienvergleich-A --kh-template $vorlage --de
python tests/check_klimahaus_study_pair.py ./Studienvergleich-A $projekt $originalA $exportA $vorlage ./Sicherung-A/Begleitdatei.json --plan ./Berechnung/V01/Eingabeplan.json --measurement ./Excelvergleich/Messwerte.json --pdf
```

Der [unabhängige Test](tests/check_klimahaus_study_pair.py) verwendet zusätzlich das Original, optional den ursprünglichen Eingabeplan und die Excel-Messung. Er kontrolliert die Typen und Differenzen, die Berechnungssummen nach Arbeitsblatt sowie die Zuordnung zu den Ausgabedateien. Bei einem Plan mit `Zahlen64` prüft er zusätzlich das Bitmuster jeder Zahl. Bei älteren Plänen vergleicht er den gespeicherten Zahlenwert. `--expect-change` kennzeichnet einen bewussten Versuch mit einer abweichenden Studie.

Im Linux-Test lässt sich die reine Dateiprüfung mit dem Studienvergleich kombinieren. Für die Gruppe `--planning-copy r` dazu beide Begleitdateien wie oben angeben und `KIONOV_KH_HEAT_R_PAIR_STUDY` sowie `KIONOV_KH_HEAT_R_PAIR_STUDY_SHA256` auf die gespeicherte Beispielstudie und ihre Prüfsumme setzen. Der Test akzeptiert nur unverknüpfte Beispiele mit eindeutig passenden Varianten. Für die Gruppe `excel` lautet der Präfix `KIONOV_KH_EXCEL_`. Standardmäßig wird eine Übereinstimmung erwartet. Für eine bekannte Gegenprobe können die abweichenden Varianten vorher ausdrücklich benannt werden, etwa mit `KIONOV_KH_HEAT_NETWORK_PAIR_STUDY_DIFFERENT=A`. Die Prüfung der Begleitdatei ohne Studie bleibt separat erhalten.

### Original und Import in Excel vergleichen

Unter **KlimaHaus → Statik → Rückimport prüfen** die drei Dateien vergleichen. Die Kopfzeile weist den Dateivergleich gesondert aus. Der Variantenumschalter der Studie entfällt für diese Ansicht. **Studie speichern** bezieht sich weiterhin auf die geöffnete Studie. Die Ansicht **XLSX → Import** und die Ansicht **Rechenwerte** bieten einen unabhängigen Vergleich der beiden unveränderten Projektmappen an. Hierfür wird keine Ergänzung vorgeschlagen oder angewandt. Auch ein Projekt mit unveränderten Kennwerten kann Eingaben verloren haben.

1. Unter Windows **Original und Import in Excel vergleichen** wählen. Pfade, Projektname und Zahl der geänderten Eingaben prüfen. Anschließend eine der beiden Prüfungen starten.
2. **Geöffnete Mappen auslesen** prüft die bereits geladenen Fenster in derselben Excel-Sitzung. Beide Dateipfade müssen stimmen. Die Berechnung muss automatisch laufen und abgeschlossen sein. Während der Prüfung Excel ruhen lassen. KIONOV löst keinen Makroaufruf und keine Neuberechnung aus. Es öffnet, bearbeitet, speichert und schließt keine Mappe. Vor und nach der Messung werden die Dateiprüfsummen kontrolliert. Die App liest die Werte zweimal. Bei instabilen Messwerten oder einer zur Datei abweichenden Eingabe bricht die Prüfung ab.
3. Für **Geschlossene Dateien in Excel neu berechnen** beide Mappen schließen. Die App startet für jede XLSM eine eigene Excel-Sitzung. KIONOV prüft zuvor die Vorlage, die Formelstruktur, die Projektzuordnung und das Dateipaket. Beide Dateien bleiben an die geprüften SHA-256-Werte gebunden. Excel öffnet sie schreibgeschützt mit deaktivierten Makros, ausgeschalteten Ereignissen und ohne Aktualisierung externer Verknüpfungen. Nach dem Neuaufbau der Rechenabhängigkeiten liest KIONOV die zwischen den Dateien abweichenden Eingaben und 154 Jahres- und Monatspositionen aus. Die Liste an Excel enthält Zelladressen und keine Sollwerte. Beim Schließen wird nichts gespeichert.
4. **Excel-Vergleich im Ordner zeigen** öffnet den abgeschlossenen Vergleich. Unter Windows und Linux kann **Messwerte.json prüfen** die Messung mit den drei lokal ausgewählten Dateien abgleichen. Unter Linux zuerst **Excel-Messwerte prüfen** wählen. KIONOV prüft die Dateizuordnung und berechnet die Werte erneut. Ein eingelesenes Protokoll kann nachträglich verändert worden sein. KIONOV kennzeichnet seine Herkunft als offen.

Die Liste und das PDF zeigen zuerst Messwerte, die vom gespeicherten Stand oder der lokalen Rechnung abweichen. Bei Unterschieden zwischen Original und Import stehen die PV-Prüfung, die Gesamtkosten und die Primärenergie vor den Einzelwerten. Zur Suche nach Eingaben eignen sich auch Begriffe wie „Wirtschaftlichkeit“ oder „erst im Import“. Die zeitliche Einordnung bezieht sich auf den Dateivergleich. Die Excel-Messung umfasst die beiden XLSM-Dateien. Die CSV und das Messprotokoll enthalten die Werte vor der Rundung für die Anzeige.

Es gibt drei getrennte Vergleiche.

| Vergleich | Interpretation |
| --- | --- |
| Excel im Original gegen Excel nach dem Import | Eine Differenz zeigt den Unterschied der geöffneten oder der getrennt neu berechneten Mappen. |
| Excel gegen gespeicherten Wert derselben Mappe | Eine Differenz kann beispielsweise auf einen veralteten Speicherstand hindeuten. Dieser Vergleich enthält die ausgewählten Eingaben und die Ergebnisse. |
| Excel gegen die lokale Neuberechnung derselben Mappe | Dieser Vergleich betrifft die 154 Ergebnispositionen pro Projektstand. Abweichungen zur lokalen Berechnung sind getrennt von Übertragungsfehlern zu prüfen. |

Der Zähler der Eingaben berücksichtigt nur die bei der vorangegangenen Prüfung erkannten Änderungen. Die Messung belegt weder die Vollständigkeit des XLSX-Exports noch die Einreichfähigkeit eines Projekts. Fehlercodes und leere Ergebnisse sind gesondert ausgewiesen. Für Zahlen gilt der größere Wert aus einer absoluten Toleranz von 10⁻⁸ und einer relativen Toleranz von 10⁻¹⁰.

| Datei | Inhalt |
| --- | --- |
| `Messadressen.json` | Zuordnung zu den vier Quelldateien einschließlich Vorlage und die angefragten Zelladressen. |
| `Eingabebereiche.json` | Nur bei der Abfrage offener Mappen. Die Adressen der zusätzlich gegen die Datei geprüften Felder, ohne deren Werte. |
| `Messwerte.json` | Von Excel gelesene Eingaben und Ergebnisse beider Rollen. Diese Datei für die lokale Gegenprüfung unter Linux übernehmen. |
| `Excelvergleich.pdf` | Zusammenfassung, abweichende Kennwerte und Prüfsummen. |
| `Excelvergleich.csv` | Je Position die gespeicherten, lokal berechneten und in Excel gemessenen Werte beider Mappen. |
| `Excelvergleich.json` | Vergleich mit Datentypen, Fehlercodes und dem Merkmal `live`. Bei einem eingelesenen Protokoll ist `live` immer falsch. |

Die Befehle setzen jeweils ein neues Zielverzeichnis voraus.

```powershell
& $bp --kh-check-in-excel $originalA $exportA $importA ./Messung-A --de
& $bp --kh-review-excel $originalA $exportA $importA ./Messung-A/Messwerte.json ./Gegenprobe-A --it
```

Der zweite Befehl funktioniert auch unter Linux. Dort ist für die lokale Neuberechnung weiterhin die zugehörige ProCasaClima-Vorlage erforderlich. Die unabhängige Kontrolle `tests/check_klimahaus_measurements.py` liest die Zellwerte direkt aus den beiden XLSM-Dateien. Der Arch-Test kann zusätzlich zur Prüfkopie ein passendes Messprotokoll übernehmen. Dazu den Ordner des Windows-Laufs in `KIONOV_KH_HEAT_R_MEASUREMENT_A` oder der entsprechenden Variablen der gewählten Gruppe angeben. Für den direkten 17-Blatt-Export heißen die Variablen `KIONOV_KH_EXCEL_MEASUREMENT_A` und `KIONOV_KH_EXCEL_MEASUREMENT_B`.

Der Dateivergleich mit geöffneten Fenstern hat einen zusätzlichen Schritt. Für jede Mappe werden alle 29.752 freigegebenen Eingabewerte mit dem zugehörigen Stand auf der Festplatte verglichen. Dadurch bleiben Änderungen auch in solchen Eingaben erkennbar, die in den beiden gespeicherten Dateien gleich sind. Der Vergleich betrifft die Werte. Die Gleichheit des gesamten offenen Dokuments mit der Datei wird damit nicht nachgewiesen. Die Anzeige nennt ausdrücklich die Mappen, für die Excel ungespeicherte Änderungen meldet.

Beim Lesen der Fenster tragen die Protokolle die Kennungen `kionov.klimahaus.excel-open-readings/1` und `kionov.klimahaus.excel-open-comparison/1`. Das Feld `window` enthält den Stand der Excel-Rechenengine, die Zahl der geprüften Eingaben je Mappe und die beiden Speicherkennzeichen. `live` sagt nur aus, ob die App die Abfrage selbst ausgeführt hat. Beim Einlesen unter Windows oder Linux gilt `live = false`. Dann bleiben die Angaben zu den Fenstern Aussagen des Protokolls. Den damaligen Fensterstand kann eine spätere Prüfung nicht erneut beobachten.

```powershell
& $bp --kh-check-open-excel $originalA $exportA $importA ./Fenster-A --kh-template $vorlage --de
python tests/check_klimahaus_measurements.py ./Fenster-A $originalA $exportA $importA --opened --pdf
& $bp --kh-review-excel $originalA $exportA $importA ./Fenster-A/Messwerte.json ./Kontrolle-A --kh-template $vorlage --it
```

### Eingaben ergänzen und in Excel nachrechnen

Unter **KlimaHaus → Statik → ProCasaClima und XLSX → Rückimport aus Dateien prüfen** den offiziellen Export und die nach dem Import gespeicherte Projektmappe auswählen. Für diese Prüfung muss die ursprüngliche XLSM bei **Excel-Abgleich** der richtigen Variante zugeordnet sein. **Dateien prüfen** vergleicht die drei Dateien mit der lokalen Vorlage 1.3.7. Bei zugeordneten Exporten gelangt man auch über **Import prüfen** zum Vergleich.

1. Im Vergleich **Prüfkopie vorbereiten** wählen. Über die Suche lassen sich die vorgesehenen Änderungen nach Blatt, Zelle oder Herkunft prüfen. Die Liste zeigt je Zielzelle den bisherigen und den vorgesehenen Wert. **Ergänzungsplan speichern** schreibt CSV und JSON in einen eigenen lokalen Ordner. Ein bearbeiteter Plan kann keine Excel-Aktion auslösen. Die App leitet die Änderungen aus dem aktuellen Vergleich ab.
2. Unter Windows die importierte Mappe schließen und **Prüfkopie in Excel erstellen** wählen. Die App benötigt eine lokal installierte Desktopversion von Excel und den geprüften Vorlagenstand. In einer eigenen Excel-Instanz öffnet sie die importierte Datei schreibgeschützt, ohne VBA, Ereignisse oder Aktualisierung externer Verknüpfungen. Excel prüft die Eingabefelder, berechnet die Kopie neu und speichert sie mit [SaveCopyAs](https://learn.microsoft.com/en-us/office/vba/api/excel.workbook.savecopyas) in einem neuen Ordner. Die App startet dafür Windows PowerShell 5.1 ohne Änderung der Ausführungsrichtlinie. Bei einer Sperre durch Office oder Windows weiterhin den Plan und den Leseweg nutzen.
3. Excel öffnet die gespeicherte Kopie in einer zweiten, unabhängigen Sitzung schreibgeschützt. [CalculateFullRebuild](https://learn.microsoft.com/en-us/office/vba/api/excel.application.calculatefullrebuild) baut die Formelabhängigkeiten neu auf und berechnet die Mappe. Die App prüft die geänderten Eingaben erneut und liest 154 Jahres- und Monatspositionen direkt aus Excel. Excel erhält dafür nur die Zelladressen. Die erwarteten Ergebnisse ermittelt KIONOV separat. Beim Schließen der zweiten Sitzung wird nichts gespeichert.
4. KIONOV liest die gespeicherte Kopie erneut ein. Die Prüfung umfasst Eingaben, Rechenwerte, Formelstruktur und gespeicherte Zellergebnisse. Gleiche Fehler und leere Positionen sind separat ausgewiesen. Eine verbleibende Abweichung verhindert die Bestätigung. Bis zur Bestätigung schreibt KIONOV nur in den neuen Nachbarordner mit dem Zusatz `.unbestaetigt`. Dieser Ordner kann bei einem Abbruch bereits einen Plan, eine XLSM oder einen Detailbericht enthalten. Für die Wiederholung einen neuen Namen wählen. Ein vorhandener Ordner bleibt unverändert.
5. Über **Vorhandene Prüfkopie vergleichen** unter Windows oder **Pfad zur Prüfkopie → Prüfkopie vergleichen** unter Linux lässt sich eine weitere Datei ohne Excel prüfen. In diesem Fall ist die Herkunft der Kopie offen. Die drei Ausgangsdateien und die Vorlage müssen dieselben sein. Die App prüft die SHA-256-Werte und lehnt eine der Ausgangsdateien als Kopie ab.

**Wenn die Verbindung zu Excel abbricht**

Der Windows-Test prüft die Prozesskennung, die geöffnete Mappe, ihre Sichtbarkeit, den Schreibschutz, die Makroeinstellung und die Anzahl der Blätter. Die Excel-Ereignisse müssen ausgeschaltet bleiben. Beim Arbeiten mit dem Import muss Excel außerdem das Signaturmerkmal melden. Bei einer Abweichung bricht die App ab und nennt die betreffende Kontrolle. Bei einer vorübergehend fehlenden Antwort oder einer abgelehnten COM-Abfrage darf die App die Sitzung maximal fünfmal erneut auslesen. Sie wiederholt keine Eingabe und keinen Speichervorgang. Der Test `tests/check_klimahaus_session.ps1` simuliert diese Fälle ohne Excel.

**Verwendung**

Die Prüfkopie dient ausschließlich dem Vergleich der Daten. Makros in ihr deaktiviert lassen. Beim Speichern kann Excel den Binärinhalt des VBA-Projekts und einzelne Signaturdateien ändern. Der Bericht weist Byteunterschiede gesondert aus. Bei der erneuten Berechnung meldet Excel über [VBASigned](https://learn.microsoft.com/en-us/office/vba/api/excel.workbook.vbasigned), ob eine VBA-Signatur vorhanden ist. Die Gültigkeit und der Herausgeber der Signatur bleiben ungeprüft. Die App registriert die Kopie weder als Launcher-Projekt noch als Einreichbeleg. Mit dem ursprünglichen, geprüften Projekt im Launcher weiterarbeiten. Für eine neue offizielle Berechnung den [Weg über ein neues Projekt](#procasaclima-unter-windows) verwenden. Der offizielle Export und dessen Fehler bleiben sichtbar.

**Welche Änderungen möglich sind**

- Der Plan setzt einen vollständigen Abgleich mit dem erkannten Exportformat voraus. Unterstützt sind das Launcher-Format mit 16 Blättern und das Excel-Format mit 17 Blättern aus ProCasaClima 1.3.7. Beide Projektstände müssen zur Formelstruktur der Vorlage passen und die gespeicherten Werte müssen sich nachrechnen lassen. Die lokale Kontrollrechnung mit den ursprünglichen Eingaben muss alle geprüften Werte wiederherstellen. Ungeklärte Abweichungen sperren die Excel-Aktion.
- Belegte Kostenwerte und vier ausdrücklich mit Nein exportierte Fensteroptionen können aus der XLSX stammen. Die PV-Bezugsfläche, bestimmte Heizungsangaben, die Nutzung, der Zinssatz und fehlende Typtexte benötigen das Original und die jeweilige Einzelprüfung. Eine Bezeichnung setzt denselben Typcode voraus. Die XLSX allein reicht für eine vollständige Wiederherstellung nicht aus.
- Die App ergänzt nur bestätigte Leerfelder. Sie darf zudem in der Kopie eine 3 in `Elektr Ener - Ausil elettrici!E85` und einen vollständigen Block von 14 Fehlerwerten in `calc boden-terr(det)!G19:M20` leeren, wenn die zugehörigen Eingaben im Original leer waren. Für den Erdreichblock müssen auch G6, G7 und die beiden verbundenen Bereiche stimmen. Andere belegte Werte, gesperrte Zellen und Formeln bleiben unangetastet.
- Im Excel-Format können C12 und F12 als leere Texte wiederhergestellt werden. Das setzt in jeder Zelle einen leeren Text im Original, eine leere XLSX-Position und eine wirklich leere Eingabe im Import voraus. Die Prüfung kontrolliert die verbundenen Bereiche C12:D12 und F12:G12. Erst die unabhängige Nachrechnung und das erneute Öffnen bestätigen das Ergebnis einer frisch erstellten Prüfkopie.
- Die Direktstromheizung hat in den beiden Formaten unterschiedliche Zuordnungen. Nur bei 17 Blättern kann die App den Schalter `L197` mit „Nein“ belegen und das als „Nein“ gelesene Leistungsfeld `J198` leeren. Voraussetzung ist das vollständige Wertepaar aus Original und Export. Der Schalter in `Heizanlagen - Riscaldamento!C98` muss ausdrücklich „Nein“ sein, die Leistung in `C99` leer. In der importierten Mappe muss der Schalter leer sein und die Leistung als boolesches „Nein“ vorliegen. Eine numerische Null, ein Teiltreffer oder ein anderer Wert stoppt die Ergänzung.
- Die XLSX kann im Launcher-Format `#N/A` in `Costi-Benefici!B546` und im Excel-Format `#VALUE!` in `Daten!B402` enthalten. Der betreffende Fehler bleibt ausgewiesen. Die App übernimmt keinen dieser Fehler als Eingabe. Jeder weitere oder an anderer Stelle aufgetretene Excel-Fehler im Export sperrt den Plan.

**Lokale Dateien und Prüfung**

| Datei | Inhalt |
|---|---|
| `Ergaenzungsplan.csv` und `.json` | Änderungen und Herkunft vor der Ausführung. Das JSON bindet den Vorschlag an Projekt und Ausgangsdateien. Es enthält die 154 Ergebnisadressen und für Zahlen zusätzlich den exakten binären Wert. |
| `Pruefkopie.xlsm` | Nur bei der Excel-Aktion unter Windows. Keine automatisch zugeordnete Referenz. |
| `Pruefkopie.pdf`, `.txt` und `.json` | Ergebnis nach erneuter Prüfung. Bei Erstellung durch Excel dokumentiert `reopened` die tatsächlich gelesenen Werte. Beim Vergleich einer bestehenden Kopie entfällt dieser Eintrag. Die PDF enthält die sechs Prüfsummen von Vorlage, Original, XLSX, Import, Kopie und Plan. |
| `Abgleich` | Nachrechnung der Kopie mit ausführlichen Zell- und Ergebnisvergleichen. Die dritte Datei ist hier die Prüfkopie. |

Diese Dateien können Projektdaten enthalten. Unter Windows und Linux sind neue Ausgabeordner erforderlich. `--kh-check-roundtrip` erzeugt bei eindeutiger Zuordnung zusätzlich den Plan. Die beiden folgenden Aufrufe prüfen jeweils alle Ausgangsdateien erneut.

```powershell
# Nur unter Windows mit lokalem Excel
& $bp --kh-create-return-copy $originalA $exportA $importA ./Kopie-A --de

# Unter Windows oder Linux, auch ohne Excel
& $bp --kh-check-return-copy $originalA $exportA $importA ./Kopie-A/Pruefkopie.xlsm ./Kontrolle-A --it

# Unabhängige Kontrolle am synthetischen Beispiel, für die PDF-Prüfung mit PyMuPDF
python tests/check_klimahaus_return_copy.py ./Kopie-A $originalA $exportA $importA --pdf
python tests/check_klimahaus_return_copy.py ./Kontrolle-A $originalA $exportA $importA --copy ./Kopie-A/Pruefkopie.xlsm --existing --pdf
```

Der isolierte Linux-Test unterstützt `--planning --planning-copy r` und entsprechend `home`, `height` oder `nature`. Zusätzlich zu den vorhandenen Testvariablen für den Heizungsvergleich müssen `KIONOV_KH_HEAT_R_COPY_A` und `KIONOV_KH_HEAT_R_COPY_B` auf die unter Windows geprüften Ordner zeigen. Für die anderen Launcher-Gruppen `R` durch den Gruppennamen in Großbuchstaben ersetzen. Für die zwei 17-Blatt-Exporte `--planning-copy excel` mit `KIONOV_KH_SOURCE_A`, `KIONOV_KH_TRANSFER_A`, `KIONOV_KH_RETURNED_A`, `KIONOV_KH_EXCEL_COPY_A` und entsprechend B verwenden. Der Test nimmt die Kopie nur bei passenden Prüfsummen der synthetischen Quellen und vollständig bestätigtem Datenvergleich mit. Der Gast arbeitet ohne Netzwerk und ohne Excel. Er vergleicht beide Varianten und kontrolliert die gespeicherten XML-Werte unabhängig.

Für die weiteren synthetischen Beispiele stehen `--planning-copy cost`, `chp`, `network` und `electric` zur Verfügung. Die Variablennamen beginnen mit `KIONOV_KH_HEAT_COST_`, `KIONOV_KH_HEAT_CHP_`, `KIONOV_KH_HEAT_NETWORK_` oder `KIONOV_KH_HEAT_ELECTRIC_`. Es folgen jeweils `SOURCE_A`, `EXPORT_A`, `RETURNED_A`, `COPY_A` und entsprechend B. Für Direktstrom ist nur A vorhanden. Der Test prüft die synthetischen Namen, das Exportformat, die Projektversion und die Zuordnung der gespeicherten Prüfkopie über SHA-256.

Mit `--planning-return-window A` oder `B` öffnet der isolierte Gast zusätzlich den direkten Dateivergleich der ersten gewählten Gruppe. A läuft auf Deutsch, B auf Italienisch. Der Test prüft das Linux-Programm an einer lokalen X11-Testschnittstelle ohne Netzwerk. Er kontrolliert die Projektbezeichnung, die Prüfsumme des Exports, die Zahl der Eingabeänderungen und den Ergebnisvergleich gegen das Windows-Protokoll. Das Fensterbild liegt im Testordner unter `Linux.png`. Den Test mit dem Grat-Desktop führt der Gast in einer eigenen Sitzung aus.

**Rückimport unter Grat anzeigen**

```powershell
python -B -X utf8 Linux/Offline-Test.py Grat-Import-01 Win-Reader-20261216120754 --grat --compact-work --grat-return-window nature-B
```

Der zweite Ordnername steht für den lokalen Windows-Test mit der synthetischen Datei `Esempio.kionovbp`. Der erste Ordner muss neu sein. Die Umgebungsvariablen für Vorlage, Projekt, Export und Import sind dieselben wie bei `--planning-copy nature`. Für B wird zusätzlich `KIONOV_KH_HEAT_NATURE_COPY_B` geprüft. Es stehen die Gruppen von `--planning-copy` zur Auswahl, jeweils mit dem Zusatz `-A` oder `-B`. Direktstrom hat nur A.

Die virtuelle Maschine nutzt einen Arch-Kernel und die Programme des schreibgeschützt eingehängten Grat-Abbilds. Eine isolierte Wayland-Sitzung mit Niri und Xwayland startet die App auf Deutsch und Italienisch. Die persönliche Sitzung bleibt unberührt. Der Gast erhält nur die ausgewählten drei Arbeitsdateien und die Vorlage für diesen Vergleich. Die Prüfsummen der vier Dateien müssen vor und nach beiden Aufrufen unverändert sein. In beiden Fenstern muss der Projektname erscheinen. Der Kopf der App zeigt in der Grat-Sitzung den Produktnamen ohne eigene Wortbildmarke. Die Prüfung gilt auch bei direkt übergebener Vorlage. Der Test vergleicht die Exportprüfsumme sowie die Zahl der geänderten Eingaben, gleichen und abweichenden Ergebnisse, identischen Fehler und Leerstellen mit dem geprüften Windows-Stand. `Import-de.png` und `Import-it.png` zeigen die beiden App-Ansichten. `Grat.png` und `Italiano.png` zeigen den Desktop beim normalen Einstieg.

**Ergebnisse am synthetischen Haus am Hof**

Bei den beiden 17-Blatt-Exporten hatten sich nach dem Import 26 beziehungsweise 27 Eingaben und 18 beziehungsweise 21 gespeicherte Formelwerte geändert. Die 145 auswertbaren Jahres- und Monatspositionen je Variante stimmten bereits vor der Ergänzung überein. Excel 16.0.20625 stellte die Eingaben und Rechenwerte in den separaten Prüfkopien wieder her. Beim erneuten Öffnen und bei der lokalen Nachrechnung blieben sechs identische Fehler und drei Leerpositionen je Variante sichtbar. Die erneute Berechnung bestätigte alle 154 Positionen je Variante, einschließlich ihrer Datentypen und Fehlercodes. Der unabhängige XML-Test bestätigte den Vergleich für je 811.598 berechnete Zellen. Verwaltungsangaben zur Dateikennung liegen außerhalb dieses Vergleichs.

Bei den acht Varianten der 16-Blatt-Serie gab es nach dem Import 866 abweichende Eingaben, 52 abweichende Kennwerte und 2.779 geänderte Formelwerte. Nach der Ergänzung stimmten bei der lokalen Nachrechnung 1.214 auswertbare Kennwerte überein, dazu zwölf identische Fehler und sechs leere Positionen. Die ursprünglichen XLSX-Dateien enthalten in dieser Serie je einen Fehler in `Costi-Benefici!B546`, die beiden 17-Blatt-Exporte je einen Fehler in `Daten!B402`. Die Tests belegen die betroffenen Beispielstände. Sie erlauben keine Aussage über beliebige Projekte oder eine Freigabe zur Einreichung.

### Zellen nach dem Rückimport prüfen

Beim Vergleich von drei Dateien ist in **Import prüfen → Zellen** für jede Stufe ersichtlich, wie viele Zellen übereinstimmen, in beiden Dateien leer bleiben, denselben Excel-Fehler enthalten oder abweichen. Die 71 statischen und 15 Hilfsblätter werden vollständig neu berechnet. Bei weiteren Blättern zählen nur tatsächlich genutzte Bezüge. Der Umfang kann sich mit den Eingaben ändern, etwa wenn eine Bedingung ein weiteres Ergebnis benötigt. Die 154 gezielt ausgewählten Rechenwerte bleiben separat sichtbar.

| Ansicht | Lokal berechnet | Vergleich mit gespeicherten Werten |
|---|---|---|
| Import | Unveränderter Rückimport | Original |
| Ergänzt | Letzte vollständige Stufe der Probe mit belegten Ergänzungen für leere Felder, sofern verfügbar | Original |
| Kontrolle | Rückimport mit sämtlichen rekonstruierbaren ursprünglichen Eingaben, nur bei vollständiger Kontrollrechnung | Original |
| Original | Originalmappe | Dieselbe Originalmappe |
| Importdatei | Importierte Mappe | Dieselbe importierte Mappe |

Die letzten beiden Prüfungen helfen, veraltete gespeicherte Ergebnisse von einem Übertragungsverlust zu unterscheiden. Auch ein identischer Fehler in beiden Mappen liefert keinen verwendbaren Rechenwert. Alle Stufen laufen unabhängig im Arbeitsspeicher. Bei abweichenden Blattnamen, Werten oder Formeln die Dateien und ihre Berechnungsstände prüfen. **Prüfbericht lokal speichern** legt unter `Zellen` je Stufe die vollständigen Zähler in `Zellvergleich.csv` und bis zu acht Beispiele pro Blatt in `Zellabweichungen.csv` ab. Das Vorzeichen der Differenz folgt der Rechnung lokal minus gespeichert. Die JSON-Daten stehen unter `roundtrip.cells`. Die Prüfung von zwei Dateien ohne Original liefert nur den Feldvergleich.

```powershell
& $bp --kh-check-roundtrip $original $xa $eingeleseneMappeA ./Rueckimport-A
python tests/check_klimahaus_import_cells.py ./Rueckimport-A
```

Die folgenden Werte stammen aus den vier synthetischen Paaren mit korrigiertem Höhenbezug und dem Launcher-Export mit 16 Blättern. Sie zählen Zellunterschiede gegenüber der gespeicherten Originalmappe.

| Paar | Rückimport A / B | Ergänzt A / B | Kontrolle A / B |
|---|---:|---:|---:|
| Wohnen | 17 / 20 | keine Probe | 0 / 0 |
| Fernwärme mit Bezugshöhe | 510 / 433 | 17 / 20 | 0 / 0 |
| Nature | 472 / 433 | 17 / 20 | 0 / 0 |
| KlimaHaus R | 464 / 430 | 17 / 20 | 0 / 0 |

Jede Original- und jede Importdatei stimmt mit ihren eigenen gespeicherten Zellergebnissen überein. Im Paar Wohnen stimmen im Rückimport bereits die auswählbaren Jahres- und Monatskennwerte überein. Trotzdem bleiben in den Blättern `aussen-ext`, `T-diff`, `Konstruktionen` und `Elektr Ener - Ausil elettrici` Unterschiede. Ein identischer Jahreswert reicht für die Bestätigung einer vollständigen Übertragung nicht aus.

### Einfluss von Bauteiltypen und Hilfsenergie eingrenzen

Bei geeigneten Launcher-Importen zeigt **Zellen** zwei weitere Proben. Jede startet beim tatsächlichen Import und verwendet die bisherigen belegten Ergänzungen. Die App speichert weder Änderungen in der Mappe noch eine Freigabe. Bei unbekannten oder abweichenden Angaben die Projektfelder einzeln prüfen.

- **Typen** ergänzt nur leere Bauteilbezeichnungen in P6. Die Typnummer in AG6 muss in Original und Import mit demselben XLSX-Feld übereinstimmen. Die Vorlage muss aus der Nummer genau die ursprüngliche Bezeichnung ergeben.
- **E85** untersucht zusätzlich einen einzelnen beobachteten Eintrag für die elektrische Hilfsenergie. Diese Probe ist nur verfügbar, wenn `Elektr Ener - Ausil elettrici!E85` ursprünglich leer war, das zugehörige Feld C64 im Export leer ist und im Import die Zahl 3 steht. Sie setzt diesen Wert im Arbeitsspeicher auf leer. Eine explizite Null bleibt erhalten. Der Wert muss vor einer Änderung am Projekt fachlich geprüft werden.

Bei den acht korrigierten Vergleichsfällen stehen nach dem Ergänzen von fünf Bezeichnungen in A und sechs in B je zwei Abweichungen in V85 und W85 aus. Nach der E85-Probe stimmen alle geprüften Zellwerte mit den gespeicherten Originalwerten innerhalb der Toleranzen überein. Dabei bleiben jeweils vier Unterschiede bei den Fensterangaben und 14 im Blatt für die detaillierte Erdreichberechnung bestehen. Diese Werte können in anderen Projekten das Ergebnis beeinflussen. Die Proben ersetzen keine Neuberechnung im offiziellen Programm.

Im Prüfbericht führen `Einzelproben.csv` und `Einzelproben-Ergebnisse.csv` die zusätzlichen Eingaben und ausgewählten Ergebnisse je Stufe auf. `Zellen/Bauteiltypen` und `Zellen/E85` enthalten die jeweiligen Zellvergleiche. In `Importvergleich.json` steht die Folge unter `roundtrip.targeted`.

```powershell
python tests/check_klimahaus_import_cells.py ./Rueckimport-A --fixture home --variant A
python tests/check_klimahaus_saved_cells.py ./Rueckimport-A $original $eingeleseneMappeA
```

Der zweite Test prüft synthetische Dateien mit passenden SHA-256-Prüfsummen direkt anhand der in den XLSM-Dateien gespeicherten Ergebnisse. Er vergleicht auf den 71 statischen und 15 vollständigen Hilfsblättern alle Formeladressen einschließlich der Bereiche von Matrixformeln. Die letzte Zahl vor `OK` zählt zusätzliche Unterschiede auf nur teilweise benötigten Blättern. Excel und Makros werden dabei nicht gestartet.

Im Fernwärmefall A mit korrigiertem Höhenbezug enthält der direkte Vergleich 24 weitere Änderungen auf dem Hilfsblatt `Radix`. Diese sind in den 510 Unterschieden der Tabelle enthalten. Die frühere Auswertung mit ausschließlich abhängigen Hilfszellen erfasste davon 486. Interne Zeitstempel und zufällige Verwaltungskennungen außerhalb der Jahresrechnung gehen nicht in die Fachwerte ein.

### Formate und Datenverluste beim Import

**Direkte und abgeleitete Werte** werden getrennt gezählt. Der Name eines Bauteils in P6 hat keine eigene Exportposition. Stimmen Typcode in AG6, Code in der XLSX und Bezeichnung aus der Vorlagentabelle überein, zeigt die App „Namen aus Typcodes“ an. Bei einer Gegenprüfung mit dem Original muss auch dessen Text stimmen. In `Importvergleich.json` zählt `unmapped` weiterhin alle Felder ohne direkte XLSX-Position. Bei bestätigten Namen nennt `type_source` die gemeinsame Quelle. Die Oberfläche zieht nur diese geprüften Fälle von „ohne Zuordnung“ ab.

ProCasaClima 1.3.7 erzeugte in den Tests zwei unterschiedliche XLSX-Formate. Die App prüft die Blattnamen, Anzahl, Programm- und Versionsangaben, Kennzeichen und Formelfreiheit. Ein fehlendes Blatt allein genügt zur Erkennung des Launcher-Formats nicht. Für die Ergebnisprüfung bleibt die vollständige XLSM entscheidend.

| Getesteter Export | Feststellung im jeweiligen Beispiel |
|---|---|
| Excel, 17 Blätter, Haus am Hof ohne ausgefüllte Wirtschaftlichkeit | Im Export steht `#VALUE!` in `Daten!B402`. Nach dem Import bleiben je Variante alle 145 auswertbaren Kennwerte gleich. Dieser frühe Fall enthält keine belegten Kostenfelder. Der getrennte Doppeltest „R Solar“ bestätigt für den Excel-Weg alle 109 Kostenfelder je Variante. |
| Launcher, 16 Blätter, Haus am Hof mit Wirtschaftlichkeit | In `Costi-Benefici!B546` steht `#N/A`. Von 109 Kostenfeldern je Variante sind 108 korrekt in der XLSX vorhanden. Für den Marktzins `Daten-Dati!D22` wurde kein Exportfeld gefunden. In der gespeicherten XLSM des Imports fehlen alle 109 Kostenfelder. |

Für den zweiten Test wurden zwei neue Projekte mit getrennten Namen und eigenen Annahmen verwendet. Die Resultate zeigen die Unterschiede in den geprüften Dateien. Die beiden Formate wurden dabei an unterschiedlichen Ausgangsprojekten erprobt. Eine Ursache für die Fehlerzellen lässt sich daraus nicht ableiten.

In beiden Kostenvarianten fehlt die bebaute Fläche von 95,3296 m² schon in der exportierten Zelle C19 und danach in J40 auf dem Solarblatt. Die PV-Prüfung in G45 wechselt von „erfüllt“ zu „nicht erfüllt“. Auch die sieben Kennwerte zu Eigentümer-, Nutzer-, Gesamt-, Heiz-, Warmwasser-, Licht- und Hilfsenergiekosten ändern sich. 137 Kennwerte einschließlich der 72 Monatswerte bleiben gleich. Sechs Fehler und drei leere Ausgaben zählen separat. Die vollständige Neuberechnung in Excel bestätigt bei beiden Originalen und beiden Importen die Werte und Fehlerzustände aller 154 kontrollierten Ausgaben je Mappe. Die sechs Fehler betreffen den Lebenszyklus und die Wasserkennwerte des Beispiels.

| Variante | Gesamtkosten der Originalmappe | Nach dem Import | Geänderte Projektfelder |
|---|---:|---:|---:|
| A | 101.768,34 € | 4.750,39 € | 134 von 2.592 |
| B | 117.895,40 € | 6.285,02 € | 135 von 2.733 |

**Für die weitere Planung die KIONOV-Studie und die geprüften Originalmappen behalten.** Die niedrigen Beträge im Import ergeben sich bei fehlenden Eingaben. Sie sind keine Einsparungen. Eine XLSX mit abweichender Fläche wird als Beleg zurückgewiesen. Zur Wiederherstellung der vollständigen Eingaben aus der Studie ein neues leeres Launcher-Projekt anlegen, die Übernahme prüfen, speichern und den Excel-Abgleich wiederholen. Vorhandene Projekte bleiben unverändert.

Der zusätzliche Test mit allen 1.965 Kostenfeldern vergleicht 1.964 eindeutige Exportfelder aus dem Launcher. D22 bleibt offen. Die Fehlerzelle B546 ist keinem Eingabefeld zugeordnet. **Nur Wirtschaftlichkeit** filtert je Ansicht die Kostenfelder und Kostenkennwerte. Der Vergleich schreibt keine Werte zurück.

Für eigene Testläufe prüft `tests/check_klimahaus_exchange.py` die neun synthetischen Vergleiche unabhängig anhand der gespeicherten XML-Werte. Der Berichtsordner muss zur Variante passen. Die Option `--excel` liest zusätzlich die vollständige Neuberechnung aus `tests/check_klimahaus_return_excel.ps1`. Das Skript arbeitet in einer eigenen Excel-Instanz mit deaktivierten Makros, ohne Linkaktualisierung und mit schreibgeschützten Mappen. `tests/check_klimahaus_formats.py` prüft die Zurückweisung abweichender Formate und Projekte mit temporären Testdateien.

```powershell
& $bp --kh-check-roundtrip $originalA $exportA $importA ./Kostenvergleich/A
& ./tests/check_klimahaus_return_excel.ps1 -Report ./Kostenvergleich/A -Variant A -Original $originalA -Imported $importA -OutputDirectory ./Kostenvergleich/Excel
python tests/check_klimahaus_exchange.py launcher ./Kostenvergleich/A $originalA $exportA $importA --excel ./Kostenvergleich/Excel
```

Der isolierte Arch-Linux-Test kann für jede Kostenvariante zusätzlich die drei lokalen Pfade aus `KIONOV_KH_COST_SOURCE_A`, `KIONOV_KH_COST_TRANSFER_A` und `KIONOV_KH_COST_RETURNED_A` lesen. Für die zweite Variante endet der Variablenname jeweils auf `_B`. Benötigt werden die geprüften synthetischen Projekte, ihre Exporte und die im Launcher eingelesenen Dateien. Diese Dateien sind privat und gehören weder in das Repository noch ins Anwendungspaket.

### Rückimport von Büro und Hotel mit Kraft-Wärme-Kopplung

Im Beispiel `KlimaHaus-Kraft-Waerme.json` wurden zwei im Launcher registrierte Ausgangsprojekte mit zwei neuen, leeren Zielprojekten verglichen. Die Monatsangaben für das Hotel einschließlich 0 % im November blieben beim Rückimport erhalten. Bei den Kosten und der PV-Prüfung zeigen sich andere Ergebnisse.

| Beobachtung | Büro A | Hotel B |
|---|---:|---:|
| Eingaben des Entwurfs | 1.033 | 1.320 |
| Direkt verglichen | 1.026 | 1.312 |
| Über Bauteiltyp aufgelöst | 5 | 6 |
| Ohne eindeutige Exportadresse | 2 | 2 |
| Geänderte Felder beim Rückimport einschließlich Vorbelegungen | 135 von 2.850 | 136 von 3.128 |
| Abweichende Rechenwerte nach dem Import | 7 von 154 | 9 von 154 |
| Gesamtkosten im Ausgangsprojekt | 135.966,41 € | 150.558,50 € |
| Gesamtkosten nach dem Import | 24.424,67 € | 25.190,54 € |
| Gesamtkosten nach 108 probeweise ergänzten Angaben | 122.118,77 € | 136.944,43 € |
| Mit dem ursprünglichen Marktzins von 3,9 % | 135.966,41 € | 150.558,50 € |

Die fehlende bebaute Fläche von 95,3296 m² betrifft im Entwurf `Solaranlage - Impianti solari!J40` und im Export `Solaranlage - Impianti solari!C19`. Der gleich große Eintrag in `Wkw-idrico!E3` gehört zur Wasserberechnung. Nach dem Import meldet G45 für das Hotel eine nicht erfüllte PV-Prüfung. Mit der ursprünglichen Fläche erhält das Hotel in der Kontrollrechnung wieder das positive Ausgangsergebnis. Im Büro war die PV-Prüfung bereits im Ausgangsprojekt negativ. Eine Übereinstimmung der Rechenwerte belegt keine Erfüllung der Anforderungen.

Für den Marktzins in D22 und die öffentliche Nutzung in J6 fehlt je Variante eine eindeutig belegte Zuordnung in diesem Export. J6 enthielt zuvor ausdrücklich den Wert „Nein“ und ist im Ziel leer. `Costi-Benefici!B546` enthält den Fehler `#N/A`. Die App ersetzt diese Werte nicht automatisch.

Die Kontrolle mit separatem Excel verglich in beiden Varianten je 154 Werte im Original, im unveränderten Import, in den vier Ergänzungsstufen und nach Wiederherstellung aller ursprünglichen Eingaben im Arbeitsspeicher. Alle 2.156 Beobachtungen stimmten im jeweiligen Rechenstand mit der lokalen Auswertung überein. Die vierte Stufe prüft die ursprüngliche Angabe „Nein“ in J6. Für dieses Beispiel genügen die Messwerte ohne weitere Kopien der XLSM.

```powershell
& $bp --kh-check-roundtrip $originalB $exportB $importB ./Kontrolle/B
& ./tests/check_klimahaus_return_excel.ps1 -Report ./Kontrolle/B -Variant B -Original $originalB -Imported $importB -OutputDirectory ./Kontrolle/Excel -Trial -CheckInputs -NoCopies
python tests/check_klimahaus_exchange.py launcher ./Kontrolle/B $originalB $exportB $importB --excel ./Kontrolle/Excel --trial --control
```

Der Test für veränderte Werte und unzulässige Dateiinhalte lautet `python tests/check_klimahaus_export_cases.py $bp $projekt $exportA $exportB`. Er setzt das synthetische KWK-Beispiel und seine beiden offiziellen Launcher-Exporte voraus. Der Arch-Linux-Test kann über `KIONOV_KH_USAGE_STUDY`, `KIONOV_KH_USAGE_EXPORT_A` und `KIONOV_KH_USAGE_EXPORT_B` mit diesen Dateien laufen. Für die Wiederholung der Kontrollen zusätzlich `KIONOV_KH_USAGE_EXCEL` auf den Ordner der 14 Excel-Messreihen setzen und die Ausgangs- und Zielmappen mit `KIONOV_KH_USAGE_SOURCE_A`, `KIONOV_KH_USAGE_RETURNED_A` und den entsprechenden Namen mit `_B` angeben.

### Fernwärme und Direktstrom nach dem Import

Die beiden Exportwege von ProCasaClima 1.3.7 verwenden im Blatt **Heizanlagen** ab Zeile 97 unterschiedliche Zeilen für die Direktstromheizung. Die App prüft das Format, bevor sie ein Feld zuordnet. Bei einem Launcher-Export lässt sich aus einem „Nein“ in C97 keine Aussage zur Effizienz des Fernwärmenetzes ableiten.

| Eingabe in der XLSM | Launcher · 16 Blätter | Excel · 17 Blätter |
|---|---|---|
| Fernwärme aktiv L186 und Hauptenergieträger L187 | C92 und C93 | C92 und C93 |
| Nennleistung J188, nicht erneuerbarer Faktor J189, CO₂-Faktor J190 | C94 bis C96 | C94 bis C96 |
| Erneuerbarer Primärenergiefaktor K189 | Ohne bestätigte Zuordnung | Ohne bestätigte Zuordnung |
| Effiziente Fernwärme L191 | Ohne bestätigte Zuordnung | C97 |
| Direktstrom aktiv L197 | C97 | C98 |
| Elektrische Leistung J198 | C98 | C99 |

Die Adressen beschreiben die Zuordnung im Export. Der Rückimport kann davon abweichen. Bei der Launcher-Datei bleibt die Zuordnung von H197 offen. Der Abgleich meldet zusätzliche Heizungsangaben, die vom Vorgabewert der Vorlage abweichen, auch wenn sie im Entwurf fehlen.

Für die folgenden drei Versuche wurden in ProCasaClima jeweils die registrierte Ausgangsmappe, die exportierte XLSX und ein eigens für den Import angelegtes leeres Projekt verwendet. Die Tabelle zeigt den **unveränderten** Import.

| Prüfung | Fernwärme Büro A | Fernwärme Hotel B | Direktstrom Büro A |
|---|---:|---:|---:|
| Leistung | 12 kW | 20 kW | 7,875 kW |
| Hauptenergieträger laut L187 | Code 10 | Code 8 | Fernwärme aus |
| Erneuerbarer Faktor K189 | 0,161 → leer | 0 → leer | leer |
| Effiziente Fernwärme L191 | Ja → leer | Nein → leer | leer |
| Öffentliche Nutzung J6 | Nein → leer | Nein → leer | Ja → leer |
| Geänderte Projektfelder | 137 von 2.852 | 138 von 3.128 | 135 von 2.847 |
| Abweichende Ergebnisse | 10 von 154 | 9 von 154 | 7 von 154 |
| Abweichend nach der Probe | 0 von 154 | 0 von 154 | 0 von 154 |

Beim Fernwärmebüro bleiben nach Kosten, Zins und PV-Fläche drei Unterschiede. Die erneuerbare Primärenergie sinkt im Import von 9.219,51 auf 8.124,53 kWh/a, die gesamte Primärenergie von 20.067,24 auf 18.972,26 kWh/a und der flächenbezogene Wert von 131,36 auf 124,19 kWh/(m²a). Wird in der Probe der ursprüngliche Faktor 0,161 in K189 eingesetzt, stimmen alle drei Werte wieder überein.

Beim Hotel ändern das Wiedereinsetzen von 0 und „Nein“ und beim Direktstrombüro die Angabe „Ja“ zur öffentlichen Nutzung die 154 betrachteten Rechenwerte nicht. Im elektrischen Beispiel bleiben der Schalter und die 7,875 kW im Import erhalten. Fehlende Angaben müssen vor der Einreichung trotzdem geklärt werden.

Die getrennte Excel-Neuberechnung umfasste bei Fernwärme neun Stände je Variante und beim Direktstrombüro sieben Stände. Bei allen 3.850 Einzelvergleichen stimmen die Werte mit der lokalen Neuberechnung desselben Stands überein. Das ist eine Kontrolle der Rechenwege in diesen Beispielen. Die Datenverluste beim offiziellen Rückimport bleiben bestehen.

`tests/check_klimahaus_heat_exchange.py` prüft die Beispiele unter Windows und im isolierten Linux-Test. Je nach Beispiel beginnen die lokalen Umgebungsvariablen mit `KIONOV_KH_HEAT_NETWORK_` oder `KIONOV_KH_HEAT_ELECTRIC_`. `STUDY` verweist auf die Studie, `EXCEL` auf die JSON-Messreihen aus `-Trial -CheckInputs -NoCopies`. Die Namen für die drei Dateien enden auf `SOURCE_A`, `EXPORT_A` und `RETURNED_A`, bei der Fernwärme zusätzlich auf die entsprechenden Namen mit `_B`. Rohdateien und Messreihen bleiben lokal.

```powershell
python tests/check_klimahaus_heat_exchange.py $bp network
python tests/check_klimahaus_heat_exchange.py $bp electric
```

### Nature und KlimaHaus R nach dem Import

Für den [Dachfall mit zwei Gauben](#gauben-pv-wassermanagement-und-kosten-zusammen-prüfen) wurden in ProCasaClima 1.3.7 vier eigene Projekte und vier leere Importprojekte angelegt. Alle verwenden 262 m und G18 = 0 m. Die getrennte Prüfung der Originale umfasst je Ziel 2.342 Werte für A und 2.349 für B. In allen vier Fällen stimmte die lokale Jahresrechnung innerhalb der Prüftoleranz mit den in Excel berechneten Werten überein.

Die nachfolgende Prüfung betrifft den Weg vom jeweiligen Original über die 16-blättrige XLSX aus dem Launcher zum frisch importierten Projekt. Sie vergleicht 154 Kennzahlen je Projekt. Die Beträge gelten für die angenommene Laufzeit von 30 Jahren.

| Projekt | Eingaben direkt im Export vergleichbar | Abweichende Kennzahlen | Gesamtkosten im Original | Nach dem Import |
| --- | ---: | ---: | ---: | ---: |
| Nature A | 1.027 von 1.034 | 8 | 110.506,75 € | 9.637,00 € |
| Nature B | 1.275 von 1.283 | 9 | 122.132,18 € | 8.759,07 € |
| R A | 1.044 von 1.051 | 8 | 123.909,86 € | 15.641,52 € |
| R B | 1.292 von 1.300 | 8 | 130.599,75 € | 15.150,33 € |

In allen vier Beispielen stehen 108 Kostenangaben in der XLSX. Nach dem Import fehlen alle 108 und der Marktzins aus `Daten-Dati!D22`. Für den Marktzins und die öffentliche Nutzung aus J6 ist keine Zuordnung im Export bekannt. Bei `Solaranlage - Impianti solari!C19` fehlt die Fläche 95,3296 m² aus J40. Die Zahl der direkt vergleichbaren Eingaben enthält den Vergleich der fehlenden Fläche. Je fünf bzw. sechs Typangaben sind separat über ihre Zuordnung geprüft. Der Export enthält außerdem `#N/A` in `Costi-Benefici!B546`.

Bei Nature B wechselt die Anzeige für PV von „erfüllt“ zu „nicht erfüllt“. In beiden R-Projekten bleibt sie bei „keine Anforderung“. Für die eigenständige Prüfung der Mindestleistung gilt die oben erläuterte Flächenberechnung. Änderungen der wirtschaftlichen Ergebnisse kommen bei allen vier Projekten vor. Die gespeicherten Werte für Heizwärme und sensible Kühlung bleiben bei diesen Importen gleich.

Mit den 108 übertragenen Werten und dem Marktzins stimmen bei Nature A und bei beiden R-Varianten alle 154 Prüfergebnisse wieder mit der Originalrechnung überein. Bei Nature B ist zusätzlich die Fläche aus J40 erforderlich. Das gilt für die Kontrollrechnung im Speicher. Die gespeicherten Importe bleiben unverändert. Sieben getrennte Rechenstände pro Variante umfassen zusammen 4.312 Einzelvergleiche mit Excel, einschließlich der Kontrolle mit allen ursprünglichen Eingaben.

Für die eigene Prüfung `python tests/check_klimahaus_heat_exchange.py PROGRAMM nature` und entsprechend `r` aufrufen. Die lokalen Pfade für die Studie, die sieben Excel-Messreihen je Variante sowie Original, Export und Import verwenden dieselben Endungen wie bei Fernwärme. Die Präfixe lauten `KIONOV_KH_HEAT_NATURE_` und `KIONOV_KH_HEAT_R_`. Die Testdaten bleiben lokal. Vor einer Einreichung die Angaben und die Anforderungen am jeweiligen Standort separat prüfen.

### Fehlende Eingaben probeweise ergänzen

**Statik → ProCasaClima und XLSX → Rückimport aus Dateien prüfen → Probe** steht beim Dreifachvergleich zur Verfügung, wenn bei Kosten, PV-Fläche, Fernwärme oder öffentlicher Nutzung Angaben fehlen oder voneinander abweichen. Die ursprüngliche XLSM muss zur Variante gehören. Die App startet mit dem tatsächlichen Import und berechnet nach jeder Ergänzung die gleichen Ausgaben neu. **Ergänzte Eingaben anzeigen** führt zu den Quellen und Zellen. Die Probe ändert weder die drei geprüften Dateien noch die Studie oder die Zuordnung eines Belegs.

| Rechenstand im Beispiel | Gesamtkosten A | Gesamtkosten B | Wie im Original je Variante | Abweichend je Variante |
|---|---:|---:|---:|---:|
| Unveränderter Import | 4.750,39 € | 6.285,02 € | 137 | 8 |
| 108 übereinstimmende Kostenangaben aus der XLSX eingetragen | 95.524,94 € | 111.561,26 € | 141 | 4 |
| Zusätzlich 3,9 % Marktzins aus D22 der ursprünglichen XLSM | 101.768,34 € | 117.895,40 € | 144 | 1 |
| Zusätzlich 95,3296 m² PV-Bezugsfläche aus J40 der ursprünglichen XLSM | 101.768,34 € | 117.895,40 € | 145 | 0 |

Jede Zeile enthält außerdem sechs unveränderte Fehlerwerte und drei leere Ausgaben. Nach dem ersten Schritt weichen noch Eigentümer-, Nutzer- und Gesamtkosten sowie die PV-Prüfung ab. Nach dem zweiten Schritt fehlt nur die PV-Fläche. Im letzten Schritt zeigt G45 wieder „erfüllt“. Die Prüfung der tatsächlichen Leistung anhand der geltenden Flächenanforderung bleibt davon unabhängig. Die übrigen Abweichungen zwischen den Projektdateien bleiben in **Projektfelder** sichtbar.

Die Probe ergänzt ausschließlich leere, bearbeitbare Eingabezellen ohne Formel. Eine Null, ein Nein und bestehende abweichende Angaben bleiben erhalten. Bei einem Konflikt unter den Kosteneingaben entfällt die gesamte Kostenergänzung. Die XLSX muss für jeden übernommenen Kostenwert mit dem Original übereinstimmen. D22 ist für das geprüfte Launcher-Format die Ausnahme. Bei der XLSX mit 16 Blättern kommt J40 aus dem Original nur bei einer positiven Ausgangsfläche und leerem C19 in Frage. Für die beiden Fernwärmeangaben muss das Netz aktiv sein. Die App prüft in allen drei Dateien die Übereinstimmung von Energieträger, Leistung, nicht erneuerbarem Faktor und CO₂-Faktor. Ein Konflikt bei einem dieser Werte verhindert die gesamte Fernwärmeergänzung. J6 setzt übereinstimmende Angaben zur Nutzung und Fläche in I6 bis I8 und F10 voraus. In beiden Fällen muss das Original einen Wert des erwarteten Typs enthalten.

Beim **Excel-Export mit 17 Blättern** prüft die Probe zwei weitere Zuordnungen. Sie verwendet die Fläche aus `Solaranlage - Impianti solari!C19` für J40 desselben Blatts und die Angabe aus `Daten!E42` für J6 in den Objektdaten. Die Fläche muss positiv sein. Die Angabe zur öffentlichen Nutzung muss ein Wahrheitswert sein. Ein ausdrückliches „Nein“ bleibt erhalten. Die Werte der XLSX müssen genau mit den ursprünglichen Eingaben übereinstimmen. Diese beiden Schritte sind nur für die lokale Nachrechnung vorgesehen. Eine Excel-Prüfkopie mit diesen Ergänzungen lässt sich nicht erzeugen.

Der Kommandozeilenaufruf `--kh-check-roundtrip` erzeugt zu einem solchen Vergleich zusätzlich `Ergaenzungen.csv` mit Herkunft und Eingaben und `Proberechnung.csv` mit allen Stufen. In `Importvergleich.json` stehen die Schritte und zurückgestellten Felder unter `roundtrip.preview`. `written` und `approved` bleiben falsch. Diese Dateien sind Prüfunterlagen. Eine offizielle Übernahme erfordert weiter die Eingabe in ProCasaClima und die Kontrolle des gespeicherten Projekts.

Für die synthetischen Kostenprojekte berechnet der Excel-Test mit `-Trial` jede Stufe separat in einer schreibgeschützt geöffneten Arbeitsmappe. Er schließt sie ohne Speichern. Der Python-Test liest die zusätzlichen Rechenstände mit `--trial` und prüft pro Stufe die 154 Ausgaben.

```powershell
& ./tests/check_klimahaus_return_excel.ps1 -Trial -Report ./Kostenvergleich/A -Variant A -Original $originalA -Imported $importA -OutputDirectory ./Kostenvergleich/Excel-Probe
python tests/check_klimahaus_exchange.py launcher ./Kostenvergleich/A $originalA $exportA $importA --excel ./Kostenvergleich/Excel-Probe --trial
```

### Kontrollrechnung mit allen Originaleingaben

Bei einem Dreifachvergleich **Projektfelder → Kontrollrechnung mit Originaleingaben** wählen. Aus der **Probe** führt **Weitere Eingaben prüfen** direkt zu den Unterschieden, die nach den Ergänzungen der Probe übrig bleiben. Über **Eingaben der Probe ausblenden** lässt sich zwischen diesen übrigen und allen geänderten Eingaben wechseln. Im Beispiel A sind es 24 bzw. 134.

Die App berechnet eine zweite Vergleichsvariante im Arbeitsspeicher. Sie setzt alle abweichenden erfassten Eingaben der importierten Mappe auf die Werte der ursprünglichen XLSM und rechnet mit den Formeln der importierten Mappe. Sie trennt vier Vorgänge.

- Eine leere Zelle erhält einen Wert.
- Eine belegte Zelle erhält einen anderen Wert.
- Eine belegte Zelle war im Original leer.
- Eine Zelle mit Fehler war im Original leer.

Eine eingetragene Null und ein Nein zählen als Werte. Eine Formel oder ein Fehlerwert lässt sich nicht als Originaleingabe übernehmen. Lässt sich eine erforderliche Änderung oder Berechnung nicht ausführen, entfallen die Ergebnisse der gesamten Kontrollrechnung. Alle drei geprüften Dateien und die KIONOV-Studie bleiben unverändert.

Unter **Rechenwerte der Kontrolle anzeigen** steht links der importierte und rechts der neu berechnete Wert. Der Vergleich bezieht sich auf das Original. Die Liste lässt sich nach Bauteiltyp, Heizung, Fenster, Hilfsenergie, Erdreich, Solar, weiteren Eingaben und Wirtschaftlichkeit durchsuchen. Offene Eingaben und eventuell falsche Originaldaten sind fachlich zu klären. Der Test stellt keinen Änderungsauftrag für eine Excel-Datei dar.

`Kontrolleingaben.csv` enthält die geänderten Zellen mit dem Vorgang und der Zuordnung zur Probe. Bei vollständiger Kontrolle enthält `Kontrollrechnung.csv` alle 154 Rechenwerte. In `Importvergleich.json` hält `roundtrip.replay` auch zurückgestellte Felder und die Anzahl der Änderungen außerhalb der Probe fest. Für beide Formate prüft `tests/check_klimahaus_exchange.py` mit `--control --excel <Ordner>` die 154 Werte zusätzlich gegen die in Excel separat berechnete Belegung aus `-CheckInputs`.

### Eingaben nach dem Speichern in Excel kontrollieren

Neben dem regulären Import gibt es einen getrennten Versuch für das synthetische Haus am Hof. Er verwendet ausschließlich eigens angelegte Testmappen. Excel öffnet jede davon schreibgeschützt in einer eigenen Instanz mit deaktivierten Makros und Ereignissen. Die Originale und die importierten Launcher-Projekte bleiben erhalten. `SaveCopyAs` schreibt neue lokale Testdateien. Der Kontrolllauf vergleicht jede vorher erfasste Adresse auch dann, wenn beide Seiten nach der Änderung leer sind und die Zeile im neuen Bericht entfällt.

| Datenstand | Vorher erfasste Eingaben A / B | Abweichend nach Import A / B | Nach 110 Ergänzungen A / B | Nach vollständigem Testabgleich A / B |
|---|---:|---:|---:|---:|
| 16 Blätter, mit Kosten | 2.592 / 2.733 | 134 / 135 | 24 / 25 | 0 / 0 |
| 17 Blätter, ohne Kosten | 2.479 / 2.620 | 26 / 27 | entfällt | 0 / 0 |

Im ersten Fall werden nach der Kosten- und PV-Probe je fünf beziehungsweise sechs Bauteiltexte aus dem Original und vier Fensteroptionen mit Nein eingesetzt. Nur für diese Beispiele werden der zusätzliche Wert 3 im Hilfsenergieblatt und 14 Einträge `#N/A` in den ursprünglichen Leerfeldern G19 bis M20 des detaillierten Erdreichblatts im Arbeitsspeicher zurückgesetzt. Im zweiten Fall kommen die beiden Heizungsoptionen J198 und L197 hinzu. Das Prüfskript bricht bei anderer Belegung dieser Zellen ab. Der Leerzustand kann für andere Projekte falsch sein.

Die gespeicherten Testdaten stimmen in allen vier Fällen in den 145 auswertbaren Ergebnissen mit dem jeweiligen Original überein. Je sechs gleiche Fehler und drei leere Ausgaben bleiben getrennt. Der Test umfasst ausschließlich die betrachteten Eingabefelder und Rechenergebnisse. Die Fehlerzellen der XLSX bleiben bestehen. Der unveränderte Import im Launcher verliert weiterhin Daten.

**Die Prüfkopien sind ausschließlich für den Datenvergleich bestimmt.** Bei allen sechs in Excel gespeicherten Testmappen unterschied sich der Binärinhalt des VBA-Projekts vom jeweiligen Import. In vier Fällen unterschied sich zusätzlich eine der drei Signaturdateien. Die Byteprüfung gibt keine Auskunft über die Gültigkeit einer Signatur. Keine dieser Prüfkopien wird im Launcher registriert, als Original zugeordnet, mit aktiven Inhalten geöffnet oder zur Einreichung verwendet.

Für einen Test mit den oben beschriebenen Kostenprojekten benötigt `-CheckInputs` auch `-Trial`. Bei der 17-Blatt-Variante entfällt `-Trial`. Jeden Ausgabeordner neu anlegen lassen. Der Python-Test meldet Byteunterschiede standardmäßig als Fehler. Mit `--data-only` weist er sie getrennt aus und beurteilt ausschließlich die Eingabe- und Ergebniswerte.

```powershell
& ./tests/check_klimahaus_return_excel.ps1 -Trial -CheckInputs -Report ./Kostenvergleich/A -Variant A -Original $originalA -Imported $importA -OutputDirectory ./Kostenvergleich/Testkopien
$kopie = './Kostenvergleich/Testkopien/A-Inputs/KIONOV-Pruefung.xlsm'
& $bp --kh-check-roundtrip $originalA $exportA $kopie ./Kostenvergleich/A-Inputs
python tests/check_klimahaus_saved.py ./Kostenvergleich/A ./Kostenvergleich/A-Inputs ./Kostenvergleich/Testkopien $originalA $exportA $importA Inputs --data-only
```

### Rechenwerte vor und nach dem Import

Wenn bei **Excel-Abgleich** eine Kopie des ursprünglichen Projekts für die aktuellen Eingaben hinterlegt ist, bezieht **Import prüfen** diese Kopie ein. Die App kontrolliert die Prüfsummen der zugeordneten Dateien, Variante, Stand und Version. Die im Launcher neu erzeugte Projektmappe dient als dritter Stand. Sie bleibt getrennt vom Original. **Nur XLSX und Import prüfen** führt den reinen Feldvergleich aus. Ohne lokale Originalmappe ist dieser Feldvergleich weiterhin möglich.

| Ansicht | Inhalt |
| --- | --- |
| XLSX → Import | Werte des Exports und der eingelesenen Mappe, Vorgaben, Fehler und fehlende Zuordnungen |
| Projektfelder | Ursprünglicher Eintrag, exportierter Wert und Eintrag nach dem Import, einschließlich der Bauteilbezeichnungen zu den exportierten Typcodes |
| Rechenwerte | 82 Einzelkennwerte und sechs Monatsreihen mit je zwölf Werten. KIONOV berechnet beide Mappen neu und prüft zusätzlich die gespeicherten Werte jeder Mappe. |

In jeder Ansicht lässt sich zwischen offenen und allen Feldern wechseln. Die Suche findet auch die Namen der Kennwerte. **Prüfbericht lokal speichern** schreibt zusätzlich `Projektfelder.csv` und `Rechenvergleich.csv`. Die vollständigen Zahlen und die Prüfsummen stehen in `Importvergleich.json`. Projektangaben aus diesen Dateien gehören nur in den geschützten Arbeitsordner.

Bei einem Vergleich mit Original, XLSX und eingelesenem Projekt erzeugt die App auch `Importpruefung.pdf` und `Eingabekontrolle.csv`. Die Sprache folgt der aktuellen Oberfläche oder der Option `--it` bzw. `--de` beim Aufruf von `--kh-check-roundtrip`. Ohne Sprachoption gilt Deutsch. Beim reinen Zweiervergleich mit `--kh-check-import` fehlt das ursprüngliche Projekt. Dafür werden keine Angaben zum Ursprungswert abgeleitet.

Im PDF zeigt die erste Tabelle den unveränderten Import. Für die Ergebnisübersicht verwenden PDF und App bei Eurobeträgen und jährlichen Kosten zwei Nachkommastellen. Wenn dabei ein Unterschied verschwindet oder eine kleine Zahl zu null würde, bleiben die nötigen Dezimalstellen erhalten. Beim Umbruch bleibt die Zelladresse einschließlich Ausrufezeichen zusammen. Die Prüfliste behält die ursprüngliche Zahlengenauigkeit. Ein abweichender Kennwert wird mit beiden lokal berechneten Werten, seiner Einheit und der Zelladresse ausgewiesen. Die gespeicherten Excel-Ergebnisse werden je Projekt zusätzlich mit der lokalen Rechnung verglichen. Gemeinsame Fehlerwerte und leere Zellen sind keine Zahlenbestätigungen. Die getrennte Übersicht der lokalen Proben zeigt je Stufe die neu berücksichtigten Felder und die jeweils verbleibenden Abweichungen. Ein Strich steht für einen nicht durchgeführten vollständigen Zellvergleich. Auch nach einer erfolgreichen Probe bleiben die Dateien unverändert.

Die nummerierten Eingaben folgen der Reihenfolge der Ergänzungen und der Einzelproben. Danach stehen die verbleibenden Änderungen und gegebenenfalls Felder, bei denen nur der Export abweicht. Pro Gruppe sind die Zeilen nach Blatt, Zeilennummer und Spalte sortiert. Die Liste zeigt Projektadresse, Original, XLSX-Adresse, Export und Import. Bei einer Bauteilart bleibt der tatsächlich exportierte Zahlencode sichtbar. Die CSV enthält zusätzlich die entschlüsselte Typbezeichnung und die Datentypen. Ein nicht zugeordnetes Feld, eine leere Zelle, leerer Text, der boolesche Wert FALSCH, null und ein Fehlerwert bleiben unterscheidbar. Vier SHA-256-Prüfsummen ordnen das PDF der Vorlage, dem Original, dem Export und dem importierten Projekt zu. Das erlaubt keine Freigabe und schreibt keine Eingaben nach Excel zurück.

`tests/check_klimahaus_import_checklist.py <Ordner> --pdf` kontrolliert die Liste gegen den JSON-Befund, bei italienischer Ausgabe zusätzlich mit `--it`. Die Prüfung der PDF-Texte verwendet PyMuPDF. Die Kontrolle der CSV-Datei in `tests/check_klimahaus_heat_exchange.py` läuft auch im Linux-Gast ohne PyMuPDF.

Der kompakte Linux-Test kann den Planungsstudien auch einzelne Rückimporte hinzufügen. `--planning --compact-work --planning-import r --planning-import home` prüft die beiden Varianten der angegebenen Gruppen. Weitere Gruppen sind `height` und `nature`. Jede Gruppe verwendet dieselben auf das synthetische Haus beschränkten Quelldateien wie der vollständige Test. Der Gast prüft die Originale, die Exporte und die Rückimporte per SHA-256 sowie die Zellvergleiche und die nummerierten CSV-Dateien. Die erste Variante läuft auf Deutsch, die zweite auf Italienisch. Die temporären Datenträger enthalten keine Kundenprojekte.

Unter Windows und Linux lässt sich der Vergleich auch mit einem neuen Ausgabeordner starten.

```powershell
& $bp --kh-check-roundtrip $originalA $xa $eingeleseneMappeA ./Vorher-Nachher-A
```

Beim **Haus am Hof** mit dem 17-Blatt-Export in Variante A verändern sich 26 von 2.479 erfassten Eingabefeldern. In B sind es 27 von 2.620. Die 21 Abweichungen des Feldvergleichs einschließlich der vier Fensterfelder sind darin enthalten. Hinzu kommen fünf beziehungsweise sechs leere Bauteilbezeichnungen. Die zugehörigen Typcodes bleiben in der XLSX erhalten. Der Vergleich der beiden Projekte beschränkt sich auf freigegebene Projekteingaben. Das allgemeine Programmfeld der Vorlagenprüfung bleibt außen vor.

Für beide Varianten liefert eine separate vollständige Neuberechnung beider Mappen in Excel je 145 übereinstimmende Ergebnisse einschließlich aller 72 Monatswerte. Je drei leere Ausgaben und sechs Fehlerwerte bei Nature bleiben offen. Diese neun Ausgaben zählen nicht als Übereinstimmung. Der Test `tests/check_klimahaus_reimport.py` kontrolliert zusätzlich die gespeicherten Werte direkt im XML, die drei Dateien anhand ihrer Prüfsummen und den separaten Excel-Rechenlauf. Ein anderer Stand mit gleichem Projekttitel liefert im Gegenversuch neun Abweichungen bei zugeordneten Exportfeldern und 32 abweichende Rechenwerte.

Die Prüfung beschreibt die ausgewählten Zellen der vorliegenden Projekte. Sie klärt weder den Fehler in `Daten!B402` noch die Wirkung geänderter Eingaben in anderen Anlagenkonfigurationen. Für eine Einreichung sind die Abweichungen zu klären und die Ergebnisse im offiziellen Programm zu prüfen.

Bei `--kh-reference` zusammen mit `--save` legt die App eine geprüfte lokale Kopie je Variante unter `Lokal/KlimaHaus/Vergleich` ab. Beim Wechsel zwischen Geräten die benötigten privaten Verzeichnisse `KlimaHaus/Vergleich` und `KlimaHaus/Belege` in der Datenablage mitnehmen, soweit rechtlich zulässig. Die Projektmappe für die Ausgabe enthält keine XLSM. `--kh-no-reference` lässt bei der Ausgabe den gespeicherten Abgleich aus. Zusammen mit `--save` löst dieser Schalter die Zuordnung in der Zielstudie.

Unter Linux funktionieren die Rechen- und Leseschritte auch ohne laufendes Windows. Zum Beispiel für einen lokalen statischen Lauf mit italienischer Ausgabe und für das Prüfen einer vorhandenen Projektmappe gelten folgende Aufrufe.

```sh
sh Linux/Start.sh ./Studie.kionovbp --kh-static ./Calcolo --kh-template "$KIONOV_KH_TEMPLATE" --it
sh Linux/Start.sh --kh-verify-dossier ./Vergleich
```

Die Inventarprüfung meldet fehlende, geänderte und zusätzliche Dateien. Die Prüfsummen ermöglichen einen Vergleich mit einem bekannten Stand. Sie sind keine qualifizierte Signatur. Exportierte Projektunterlagen können personenbezogene Daten und lizenzgebundene Belege enthalten.

### Temporäre Dateien des Linux-Tests

Bei wenig freiem Platz auf dem Windows-Testrechner kann `Linux/Offline-Test.py` mit `--compact-work` den neuen Testordner auf NTFS komprimieren. Das Test-ISO und die temporären virtuellen Laufwerke erben die Komprimierung. Die Option gilt nur für einen neuen, leeren Unterordner von `Testlaeufe`. Der Test bricht vor dem Start der virtuellen Maschine ab, wenn das Dateisystem die Option nicht unterstützt. Die Quelldateien, das Basisabbild und der laufende Grat-Desktop bleiben unverändert.

### Prüfgebäude und Grenzen

*Haus am Hof* ist ein synthetischer Neubau in Bozen auf 262 m, eine Wohnung, vier Personen. Der ursprüngliche Vergleich verwendet zwei Geschosse mit 176 m² Konturfläche und 506 m³ Konturvolumen. Beheizt sind rund 152,77 m² und 439,60 m³ netto. Die Tabelle zeigt die lokale Rechnung mit G18 = 0 m. Für beide Varianten liegen [getrennt geprüfte Originalmappen](#wohnhaus-mit-bestätigter-höhenlage) vor. Bei neuen Projekten die Außenmaße und den Höhenbezug der thermischen Hülle bestimmen.

Das Beispiel verwendet eine mechanische Lüftung mit 140 m³/h, 80 % Wärmerückgewinnung und 0,36 Wh/m³. Die Luftwärmepumpe versorgt Heizung und Warmwasser. Kühlung erfolgt über Gebläsekonvektoren, PV mit 4 kWp ist südlich orientiert. Für die angesetzten Wärmebrücken gilt beispielhaft ψ = 0,035 W/(m·K) ohne eigenen Sockelzuschlag. A hat keinen zusätzlichen Sonnenschutz. B hat Außenjalousien. Die Stundenrechnung für 2022 berücksichtigt bei B außerdem eine nächtliche Fensterlüftung. Das Nutzerprofil der statischen Rechnung ist davon unabhängig.

| Jahreswert des Grundfalls | A | B |
| --- | ---: | ---: |
| Statische Heizwärme in kWh | 4.178,70 | 4.378,18 |
| Statische sensible Kühlung in kWh | 4.612,71 | 2.523,15 |
| Heizwärme der Stundenrechnung in kWh | 3.658,81 | 5.517,06 |
| Sensible Kühlung der Stundenrechnung in kWh | 4.729,81 | 1.711,94 |
| Sommerprüfung in der Vorlage | nicht erfüllt | erfüllt |

Im Stundenmodell sind von 8 bis 18 Uhr insgesamt vier Personen gleichmäßig auf neun Zonen verteilt. Das ist eine vereinfachte Annahme. Der frühere Projektstand hatte in diesem Zeitraum eine Person je Zone und damit neun Personen. Er ergab 3.214,03 bzw. 5.147,32 kWh Heizwärme und 5.389,85 bzw. 2.104,71 kWh sensible Kühlung. Die statischen Eingaben waren bereits auf vier Personen eingestellt. Auch mit gleicher Personenzahl bleiben unterschiedliche Nutzungsprofile, Lüftung, Sonnenschutz, Wetter und Bilanzverfahren. Für die Stundenrechnung gegenüber der statischen Rechnung ergeben sich bei A −519,89 kWh Heizwärme und +117,10 kWh Kühlung, bei B +1.138,88 und −811,21 kWh.

**Historische Austauschprobe mit G18 = 262 m und damit 524 m Seehöhe.** Bei diesem früheren Test stimmen die 646 Eingaben von A und 789 Eingaben von B mit den gespeicherten Projektmappen überein. Der erweiterte Vergleich umfasst hier 449 ausgefüllte Werte für A und 456 für B einschließlich Monatswerten, Hülle und Anlagen. Sie stimmen innerhalb der Vergleichstoleranz überein. Für beidseitig unbelegte Kennzahlen lässt sich daraus keine Aussage ableiten. Die beiden vom Herstellerprogramm erzeugten XLSX enthalten einen Fehlerwert in `Daten!B402`. Er bleibt sichtbar und ist vor einer Einreichung mit der Agentur zu klären. Der Eingabenabgleich ist erfolgreich, eine Freigabe steht aus.

[Die zusätzlichen Prüffälle](Beispiel/KlimaHaus-Prueffaelle.json) enthalten Annahmen zu Sanierung, Kosten, erneuerbaren Energien, Nature, Wasser und Baustoffangaben. Diese Zahlen sind ausschließlich für Funktionstests gedacht. In diesem separaten Prüffall erreicht B rund 212,82 Punkte für die Bauphase und 663 Punkte über den Lebenszyklus. Der Endwert der Übersicht wird gegen die Lebenszyklusspalte des Nature-Blatts geprüft. Er überschreitet die Grenze von 250 Punkten. Die Verbesserung des Wasserindex um 53 % und das Tageslicht des modellierten Wohnraums erfüllen jeweils ihre eigene Prüfung. Für geänderte Varianten immer neue Vergleichsmappen berechnen.

```powershell
& $bp $projekt --kh-settings Beispiel/KlimaHaus-Luft.json --kh-static ./Raumluft
python tests/check_klimahaus_air.py ./Raumluft
python tests/check_klimahaus_plans.py ./Vergleich/Plaene
python -B tests/check_klimahaus_plan_core.py ./Vergleich/Plaene
python -B tests/check_klimahaus_plan_windows.py --app $bp
cargo test --release --locked -p kionov-rechenblatt
cargo test --release --locked --lib
$env:KIONOV_KH_REFERENCE = (Resolve-Path $projekt).Path
cargo test --release --locked --lib klimahaus::static137::tests::static_137_ -- --ignored --test-threads=1
cargo run --release --example klimahaus_dach -- $projekt ./Dach.kionovbp 35
& $bp ./Dach.kionovbp --kh-settings ./Beispiel/KlimaHaus-Dachgauben.json --kh-dossier ./Gauben
python tests/check_klimahaus_dormers.py ./Gauben --pdf
& $bp $projekt --kh-settings ./Beispiel/KlimaHaus-Kennwerte.json --kh-static ./Kennwerte
python tests/check_klimahaus_stock.py ./Kennwerte --pdf
```

Die Teststudie `Dach.kionovbp` setzt für das geneigte Dach zwei Firstrichtungen und 360 mm Bezugstiefe an. Das Nettovolumen im Verhältnis zur Nettofläche ergibt bei 35° eine mittlere Höhe von mehr als vier Metern. Deshalb verwendet dieses Beispiel eine Flächenheizung im Boden. Die Deckenheizung aus dem Grundfall liefert dafür in 1.3.7 keinen Wirkungsgrad. Die noch aus dem Grundfall stammenden Dachaufbauten und Dicken sind Testdaten. Änderungen am Beispiel übertragen sich nicht auf die Eingaben der ursprünglichen A/B-Projekte.

### Wohnhaus mit Außenmaßen und geänderten Aufbauten

Die bisherigen Excel-Referenzen bleiben an das ursprüngliche Modell gebunden. Aus einer separaten Kopie der lokalen Wohnstudie lassen sich zwei neue Projekte ableiten. Die [synthetischen Grundannahmen](Beispiel/KlimaHaus-Wohnen-Aussen.json) gelten für die Studie `DEMO-HUELLE-6` in Bozen. Die Befehle verlangen neue Zieldateien und berechnen alle lokalen Verfahren neu.

```powershell
cargo run --release --locked --example klimahaus_dach -- $wohnstudie ./Aussen.kionovbp --wohnen
cargo run --release --locked --example klimahaus_dach -- $wohnstudie ./Entwurf.kionovbp --entwurf
& $bp ./Aussen.kionovbp --kh-dossier ./Aussen
& $bp ./Entwurf.kionovbp --kh-dossier ./Entwurf
python tests/check_klimahaus_residential.py ./Aussen.kionovbp ./Aussen
python tests/check_klimahaus_residential.py ./Entwurf.kionovbp ./Entwurf --design
```

Der [Generator](examples/support/wohnen.rs) legt eine Gründungsplatte, zwei Geschosse, ein Flachdach und eine 330 mm starke Zwischendecke zugrunde. Die L-Form misst außen 12,36 m × 8,36 m mit einem Rücksprung von 4 m × 2 m. Das ergibt je Geschoss 95,3296 m² und insgesamt 190,6592 m² brutto. Zur Nettobilanz zählen 152,7692 m² und 439,6031 m³. Die Treppenöffnung reduziert die Nettofläche der Galerie. Das Dach über ihr bleibt geschlossen. Die neun Teilflächen und 17 Planmaße werden mit den Eingaben für die Statik verglichen.

Bozen liegt im Beispiel auf 262 m, die Differenz zum Gemeindeamt ist 0 m und Modellnord liegt bei 0°. Vier Personen, eine Luftwärmepumpe, mechanische Lüftung und zehn PV-Module zu je 400 W sind Beispielannahmen. In beiden neuen Projekten verteilt das Stundenmodell die vier Personen von 8 bis 18 Uhr gleichmäßig auf neun Zonen. Der ursprüngliche Stundenvergleich im Abschnitt „Prüfgebäude und Grenzen“ verwendete eine Person je Zone. Die Werte der alten Referenz bleiben unverändert.

Der Entwurf setzt in beiden Varianten 160 m³/h, 24 Stunden Betrieb und 80 % Wärmerückgewinnung an. Für B gelten 240 mm Dämmung an der Bodenplatte, 340 mm am Dach und neue Fenster mit Ug 0,58 und Uf 0,95 W/(m²K) sowie 0,032 W/(mK) für den Randverbund. Dafür werden die Bauteile neu versioniert und alte Hersteller- und Schallnachweise der geänderten Produkte verworfen. 14 Module ergeben 5,6 kWp. Die [PV-Vorprüfung](#pv-und-solarthermie) ergibt bei 50 W/m² eine Anforderung von 4,76648 kWp ohne Ausnahme. Die Abstände und der Dachaufbau sind vor Ort zu bestätigen.

Die Statik verwendet bei B für 15 Fenster außenliegende bewegliche Jalousien. Modellannahme bei geschlossenem Behang ist gtot = 0,18 × g. Im Stundenmodell gilt ein konstanter Abschlag von 38 % und eine zusätzliche Nachtlüftung. Die statische Prüfung und das Wetterjahr 2022 verwenden unterschiedliche Klima-, Lüftungs- und Nutzungsansätze.

| Projekt und Variante | Bruttovolumen in m³ | Heizwärme statisch in kWh | Kühlung statisch in kWh | Heizwärme stündlich in kWh | Kühlung stündlich in kWh | Rechenklasse |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Außenmaße A | 673,22 | 5.085,13 | 4.412,26 | 3.658,81 | 4.729,79 | B |
| Außenmaße B | 658,37 | 5.194,96 | 2.393,51 | 5.517,06 | 1.711,94 | B |
| Entwurf A | 673,22 | 5.005,80 | 4.364,19 | 1.501,79 | 5.559,45 | B |
| Entwurf B | 679,34 | 4.237,67 | 748,99 | 1.931,79 | 2.839,12 | A0 |

Die Rechenklasse ist ein Ergebnis mit offenen Nachweisen. Für die neuen Varianten fehlen unter anderem die Bestätigung der Außenmaße, Produktunterlagen und die Messung der Luftdichtheit. Die [Excel-Gegenprobe](#excel-gegenprobe-der-drei-wohnstudien) prüft den Rechenweg. Eine Freigabe zur Einreichung liegt nicht vor.

### Fachplanung und Kosten aus demselben Wohnmodell

Die Variante **Fachplanung** ist eine eigene Studie. Der [Generator](examples/support/planung.rs) baut auf dem Entwurf auf und verwendet ausschließlich die im Projekt hinterlegten [Beispielannahmen](examples/support/planung.json). Antragsdatum ist der 10.12.2026 für einen privaten Neubau mit einer Wohnung und drei Stellplätzen. Eine Ladestelle, die Leitungsführung, die Raumregelung und der hydraulische Abgleich sind Planungsannahmen. Einbaunachweise, Produktfreigaben, Herkunftsnachweise, bestätigte Anlagenbilanzen oder Blower-Door-Messungen entstehen daraus nicht.

- Alle neun Zonen gehören zu einer zentralen Lüftungsanlage mit 160 m³/h, 24 h/d, qref 210 m³/h und qmax 300 m³/h. Tabellenansatz ohne Feuchterückgewinnung nach [Anlage 8, B.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=55) mit 70 % Wärmerückgewinnung und 0,40 Wh/m³. Die frühere manuelle 80-%-Eingabe entfällt in beiden Berechnungen.
- Für die Luft/Wasser-Wärmepumpe werden 8 kW und vier unbestätigte COP-Werte angenommen. Ohne akkreditierten Bericht setzt die Statik gemäß [Anlage 8, Seite 25](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=25) jeweils 70 % an. Bei −7 °C und 35/55 °C ergeben sich 1,89 und 1,33, bei +7 °C und 35/55 °C 3,15 und 2,10. Der Nachweis für die Warmwasserbereitung bleibt offen.
- Die Feuchteprüfung folgt den tatsächlich verwendeten fünf bzw. sechs Aufbauten. Für Holzrahmen und das unbelüftete Holzflachdach in B ist die Aussagekraft des vereinfachten Verfahrens beschränkt. WDVS-Einbau und Eignung der Details sind gesondert nachzuweisen.
- Sechs bzw. sieben [Investitionsmengen](#kosten-aus-dem-modell-übernehmen) folgen der Geometrie und Anlagenleistung. Preise sind frei gewählte Beispielbeträge einschließlich Abgaben. Für die Fassade gilt ein Mischpreis. Heizgerät, Warmwasser, Kühlung, Lüftung und Anschluss sind pauschal angesetzt. Identische Betriebspreise, 30 Jahre, 3,9 % Marktzins und 1,8 % Inflation dienen dem Vergleich. Ohne Steuerförderung und ohne thermische Sonnenkollektoren. Es handelt sich um die erfassten Maßnahmen, ein vollständiger Baukostenvoranschlag erfordert weitere Positionen.

| Variante | Heizwärme statisch / stündlich in kWh | Kühlung statisch / stündlich in kWh | Klasse | Erstinvestition in € | Barwert der Energiekosten in € | Gesamtkosten in € |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| A | 5.330,99 / 1.699,53 | 4.364,19 / 5.452,30 | B | 79.464,24 | 20.887,01 | 123.941,40 |
| B | 4.556,94 / 2.258,21 | 748,99 / 2.638,62 | A | 99.507,93 | 13.895,31 | 142.836,05 |

Beide Varianten haben 2.237,53 kWh statischen Warmwasserbedarf. B verfehlt in dieser Studie keinen der ausgewerteten Grenzwerte. Fünf Angaben, zehn Belege, acht fachliche Prüfungen und 16 mögliche Ausnahmen sind noch zu klären. Die Jahreswerte stammen aus der lokalen Berechnung. Die älteren Referenzmappen bleiben unverändert.

```powershell
cargo run --release --locked --example klimahaus_dach -- $wohnstudie ./Fachplanung.kionovbp --planung
& $bp ./Fachplanung.kionovbp --kh-dossier ./Fachplanung --de
& $bp --kh-verify-dossier ./Fachplanung
python tests/check_klimahaus_model_amounts.py ./Fachplanung.kionovbp ./Fachplanung
```

Der [unabhängige Test](tests/check_klimahaus_model_amounts.py) zieht Fenster und Türen von den Bruttoflächen der Materialliste ab, ermittelt die PV-Leistung aus dem Modulraster und prüft Einzelbeiträge, Investitionen, Kostenkontrollen sowie die wirksamen Eingaben der Anlagentechnik. Für den Arch-Linux-Test kann neben `KIONOV_KH_RESIDENTIAL_TEST` die Variable `KIONOV_KH_PLANNING_TEST` auf die neue synthetische KIONOV-Datei zeigen.

### Stundenklima aus ProCasaClima verwenden

In **KlimaHaus → Statik → Jahresbilanz** zeigt die Zeile unter den Kennwerten, ob Stationsdaten oder die Werte der Vorlage verwendet werden. Unter **Klimastandort und Nutzung** zuerst Ort und Gebäudehöhe einstellen. Dann **Klimadatei der Station laden** und **Übernehmen und berechnen** wählen. Bei einer geänderten Station die Zuordnung erneut prüfen. **Vorlagenwerte für Kontrollrechnung** stellt die frühere Rechenbasis wieder her. Bereits angelegte Studien bleiben beim Öffnen unverändert.

Unter Windows liegt der Ordner `clima` üblicherweise neben der Originalvorlage im Verzeichnis `Documents/CasaClima/ProCasaClima/template`. Unter Linux die eigene lokale Vorlage und den dazugehörigen Ordner `clima` gemeinsam ablegen, etwa unter `~/.local/share/kionov/klimahaus/`. Alternativ kann `KIONOV_KH_TEMPLATE` auf die lokale XLSM zeigen. Die statische Rechnung benötigt dafür kein Excel. Der offizielle Export erfolgt unter Windows in ProCasaClima. Die Agenturdateien gehören weder zum Quellcode noch zu den Downloads.

```powershell
& $bp ./Entwurf.kionovbp --kh-station-hours --save ./Entwurf-mit-Station.kionovbp --de
& $bp ./Entwurf-mit-Station.kionovbp --kh-static ./Entwurf-Statik --de
```

Der Schalter ermittelt die Station für **alle** Varianten, bevor die App die neue Zuordnung übernimmt. Wenn eine Datei fehlt, strukturell ungültig ist oder der Stationsname nicht zum Standort passt, gibt es keinen stillen Wechsel auf die Vorlage. Die Studie merkt sich Stationsname und SHA-256 der Datei. Das Eingabeprotokoll führt unter `Stundenklima` zusätzlich die wirksame Höhenkorrektur. Das Modell und der Excel-Abgleich berücksichtigen diese Daten. Der Abgleich prüft zusätzlich zu den Formeln 8.760 Paare aus Temperatur und Feuchte in `Clima Provinz (h)!E34:F8793`.

Die folgenden Regeln geben das beobachtete Verhalten der Version 1.3.7 wieder. Die Station stammt aus AA37 der Objektdaten. Im Südtiroler Verzeichnis ist das Bozen, in Friaul-Julisch Venetien je nach Teilgebiet Tolmezzo, Udine oder Triest. In beiden regionalen Verzeichnissen gilt als Höhenkorrektur G18. Im gesamtitalienischen Verzeichnis kommt die Differenz zwischen der Ortshöhe F18 und der Bezugshöhe der Provinz hinzu. Die Temperatur sinkt pro Meter um 0,0065 °C. Die Feuchtespalte bleibt unverändert. Geprüft wurden die Dateien der 110 Provinzeinträge und ausgewählte Orte in den drei Verzeichnissen. Individuelle Monatsdaten ohne zugeordnete Provinzstation sind ein eigener Eingabeweg.

**Stationsname und Prüfsumme gemeinsam prüfen** · In der geprüften Installation 1.3.7 hatten die CSV-Dateien für Bolzano, Bozen und Tolmezzo denselben Inhalt. Daraus lässt sich keine Aussage über die Gleichwertigkeit der Standorte ableiten. Die App prüft die über den Ort ausgewählte Station, die Datei und die Höhenkorrektur. In zwei Gegenproben mit identischer Prüfsumme hat sie die vertauschten Stationsnamen zurückgewiesen.

Der [Standorttest](tests/check_klimahaus_locality.py) prüft zwei Orte je Aufruf mit den Feldern der Bauteilstudie. Setze `KIONOV_KH_TEMPLATE` auf die lokale Vorlage. Die folgenden Befehle prüfen Bozen und Triest unter Windows. Im letzten Schritt setzt der Test in einer temporären Kopie den falschen Stationsnamen ein. Verwende neue Datei- und Ordnernamen.

```powershell
$klima = Join-Path (Split-Path $env:KIONOV_KH_TEMPLATE -Parent) 'clima'
python -B tests/check_klimahaus_locality.py regions --preset ./Orte.json
& $bp ./Beispiel/Bauteile.kionovbp --kh-settings ./Orte.json --kh-station-hours --kh-static ./Standorte --de
python -B tests/check_klimahaus_locality.py regions --result ./Standorte --station-dir $klima --app $bp --pdf
```

Die Auswahl `low` prüft Contarina und Andreis mit der umgekehrten Gegenprobe. Für `samone`, `corvara` und `accent` den Test ohne `--app` aufrufen. Die optionalen PDF-Prüfungen benötigen PyMuPDF.

Das **separate Stundenmodell** verwendet weiterhin das Wetterjahr aus der Studie und die dort eingestellten Nutzungszeiten. Die Stationsreihe beeinflusst die statische ProCasaClima-Rechnung. Die Ergebnisse der zwei Verfahren können sich auch bei gleicher Geometrie deutlich unterscheiden.

### Excel-Gegenprobe der drei Wohnstudien

Für jede Variante wurde unter Windows eine gesonderte Arbeitskopie von ProCasaClima 1.3.7 mit den Eingaben der jeweiligen Studie und der Stundenreihe für Bozen befüllt. Excel berechnete die sechs Kontrollen vollständig neu. Die Makros blieben dabei deaktiviert. Der Vergleich verwendet die gespeicherten XLSM-Dateien. Die folgende Tabelle zählt auswertbare Kennwerte und Einzelbeiträge getrennt von den Eingaben.

| Studie | Eingaben A | Eingaben B | Gleiche Werte A | Gleiche Werte B |
| --- | ---: | ---: | ---: | ---: |
| Außenmaße | 647 | 790 | 2.052 | 2.059 |
| Entwurf | 663 | 806 | 2.052 | 2.059 |
| Fachplanung | 772 | 919 | 2.066 | 2.074 |

Alle 12.362 auswertbaren Werte stimmen innerhalb der Vergleichstoleranz. Je Mappe fehlen neun Werte zu Lebenszyklus, Nature und Wasser. Der Vergleich der Formelzellen prüft je Mappe 811.598 Positionen. Dabei werden leere Zellen und gleiche Excel-Fehler gesondert gezählt. Sie sind keine bestätigten Ergebnisse. Die Stundenrechnung bleibt ein eigener Vergleich mit abweichenden Nutzungsannahmen.

Die beiden Prüfskripte können die Eingaben und gespeicherten Formelwerte direkt aus den XML-Blättern beider XLSM-Dateien lesen. Sie prüfen außerdem Prüfsummen, Varianten, Modell, Zellen und die Struktur der Mappen. Dazu die zugehörigen Dateipfade in der Reihenfolge A, B angeben. Ohne `--references` bleibt die Prüfung auf eine lokale Projektmappe ohne Excel-Bezug beschränkt.

```powershell
& $bp ./Entwurf.kionovbp --kh-reference A $xlsmA --kh-reference B $xlsmB --kh-dossier ./Entwurf-Vergleich --de
python tests/check_klimahaus_residential.py ./Entwurf.kionovbp ./Entwurf-Vergleich --design --references $xlsmA $xlsmB
```

Für die Außenmaße entfällt `--design`. Für die Fachplanung gilt derselbe Ablauf mit der zugehörigen Studie, den eigenen Mappen und `tests/check_klimahaus_model_amounts.py`. Eine Kontrolle mit deaktivierten Makros belegt weder die Registrierung im Launcher noch die vollständige Rückübernahme über ESPORTA und IMPORTA.

Mit `--pdf` prüft das jeweilige Skript auch die Stationsangaben im Jahresbericht und die ungedeckte Kälte der beiden verbesserten Entwürfe.

### Offizieller Export und Rückimport des Entwurfs

Für A und B wurden getrennte Projekte im Launcher angelegt, mit ProCasaClima 1.3.7 berechnet und über **ESPORTA** exportiert. Die beiden Excel-Exporte enthalten 17 Blätter. Der Versuch mit **IMPORTA** in zwei weitere leere Launcher-Projekte hat einen zweiten Übertragungsfehler neben den fehlenden Texten gezeigt. Der Ortsname Bozen und die Höhe 262 m kamen in beiden Empfängern an, die Temperatur- und Feuchtewerte blieben jedoch auf dem Stand der leeren Vorlage. Die Auswertung vergleicht jeden Zwischenschritt mit der zugehörigen ursprünglichen XLSM.

| Stand nach IMPORTA | Abweichende Stunden A / B | Eingaben A / B | Kennwerte A / B | Formelwerte A / B |
| --- | ---: | ---: | ---: | ---: |
| Direkt nach dem Import | 8.760 / 8.760 | 7 / 8 | 17 / 9 | 32.698 / 32.325 |
| Station über G18 neu geladen | 0 / 0 | 7 / 8 | 0 / 0 | 19 / 22 |
| Texte abgeglichen und Projekt gespeichert | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |

Die Schritte wurden in Excel einzeln geprüft und die Zwischenstände separat gesichert. Nach dem Speichern stimmen je Projekt alle 811.598 geprüften Formelpositionen im Rahmen der Toleranzen. Das schließt gleich gebliebene Leer- und Fehlerwerte ein. Das exportierte Blatt `Daten` enthält in B402 weiterhin `#VALUE!`. Diese Zelle gehört zu keiner der übertragenen Projekteingaben. In den XLSM-Projekten sind je Variante 145 von 154 Hauptkennwerten auswertbar. Drei Formeltexte sind leer und sechs Kennwerte zeigen Excel-Fehler. Für diese Projekte fehlt die Bilanz für Wasser und Lebenszyklus.

| Ergebnis mit Station Bozen | A | B |
| --- | ---: | ---: |
| Heizwärme in kWh/a | 5.005,80 | 4.237,67 |
| Sensible Kühlung in kWh/a | 4.364,19 | 748,99 |
| Primärenergie in kWh/a | 15.736,70 | 12.217,81 |
| CO₂ in kg/a | 647,60 | 366,73 |
| Strom aus PV in kWh/a | 4.772,63 | 6.681,69 |
| Rechenklasse | B | A0 |

Bei A ist die Sommerprüfung G16 negativ. Zur geprüften PV-Mindestleistung nach der Fläche fehlen 0,76648 kWp, obwohl G45 „soddisfatto“ meldet. Bei B ist die Sommerprüfung positiv. Die Kältemaschine liefert im Mai aber nur 199,68 von 242,26 kWh. Die Jahreszeile QH170 zählt für die ungedeckte Kälte nur Mai bis September. Die Einträge außerhalb dieses Zeitraums gehen in diese Summe nicht ein. Die 42,58 kWh sind ein eigener Hinweis auf die Anlagenauslegung. Die Rechenklasse und der Vergleich belegen keine Zertifizierung.

### Fachplanung mit Nature und Wasser

Für diese separate Studie bleiben die Gebäudegeometrie, die Anlagen, die Mengen und die Kosten der Fachplanung erhalten. Beide Varianten verwenden eine 420 m² große Musterparzelle. Das Dach wird aus dem Modell projiziert. Es umfasst 95,3296 m². Die Zuwegung misst 32 m², die Rasenfläche 30 m². Die App ordnet die übrigen 262,6704 m² der Restfläche zu. Die Eingaben für Armaturen, Betriebszeit, Regenwasser und Umweltwirkung stammen aus [Beispieldaten](Beispiel/KlimaHaus-Grundstueck.json). Die geänderten Boden-, Dach- und Fensteraufbauten der Variante B verwenden ihre eigenen Revisionskennungen. Die synthetischen Faktoren je Einheit bleiben erhalten. Die Mengen errechnet die App neu. Belege, Produktboni und die Bestätigung der Wasserangaben bleiben aus.

| Kennwert | A | B |
| --- | ---: | ---: |
| Eingaben in der Kontrollmappe | 1.027 | 1.256 |
| Übereinstimmende Prüfwerte | 2.186 | 2.194 |
| Zuordnungen für Umweltkennwerte | 34 | 45 |
| Wasserverbesserung vor Rundung | 52,6983 % | 62,8635 % |
| Punkte über 100 Jahre, Nature L53 | 389 | 514 |
| Jahreszeile für ungedeckte Kälte, kWh | 0 | 42,58 |

Zwei neu berechnete Excel-Kontrollkopien der Version 1.3.7 bestätigen alle 4.380 Vergleichswerte. Auch die neun Ergebnisse zu Wasser und Lebenszyklus liegen hier vor. Die Proben verwenden das örtliche Stundenklima und die in Excel gespeicherten Werte, mit deaktivierten Makros. Den offiziellen Rückimport mit ESPORTA und IMPORTA durchlief der **Entwurf** aus dem vorherigen Abschnitt.

Die rechnerische Wasserverbesserung erreicht in beiden Fällen die geprüfte Schwelle. Die beiden ICC-Werte liegen dagegen über der Grenze von 250 Punkten. Die Produktdaten sind unbestätigt. Deshalb bleiben die fachlichen Prüfungen zur Materialbewertung offen. Bei B liegen zusätzlich die PV-Leistung von 5,60 kWp unter den berechneten 5,719776 kWp und der Luftwechsel von 0,364 pro Stunde unter der Vorgabe von 0,4 pro Stunde. Aus diesen Beispielen lässt sich keine Freigabe zur Einreichung ableiten.

Im Jahresbericht und unter **Jahresbilanz** den vorläufigen ICC beachten. Ein Klick auf die Zeile in der App öffnet die Aufschlüsselung nach Herstellung, Nutzungsdauer und Gutschriften. Ein Klick auf **Ungedeckter Kühlbedarf** öffnet die Monatsgrafik beim ersten betroffenen Sommermonat. Standort- und Vergleichsklima werden getrennt betrachtet.

Für den Vergleich mit einem vollständigen Wetterjahr die unveränderte Bauteilstudie mit Wetterjahr als Eingabe für den ersten Befehl verwenden. Die Skripte prüfen neben der Statik auch die neu gerechneten Datensätze der Stundenrechnung. Mit den passenden Excel-Kontrollkopien kann man zusätzlich `--references $xlsmA $xlsmB` an den ersten Prüfbefehl anhängen.

```powershell
python tests/check_klimahaus_model_amounts.py ./Bilanz.kionovbp ./Bilanz-Mappe --nature --pdf
python tests/check_klimahaus_water.py ./Bilanz-Mappe --mode planning --parcel --pdf
python tests/check_klimahaus_parcel.py ./Bilanz-Mappe --cad --pdf
python tests/check_klimahaus_products.py ./Bilanz-Mappe/Berechnung --general --pdf
python tests/check_klimahaus_materials.py ./Bilanz-Mappe/Berechnung --general --pdf
```

### Nature mit mehr Zuluft und PV

**Öffnen → KlimaHaus-Beispiele → Planungsstudien → Nature · PV, Lüftung und Kühlung** öffnet eine eigene Kopie. A behält die Annahmen der Nature-Studie mit Wasser. In B ändert die App drei Angaben zusammen. Das erste PV-Feld mit 14 Modulen bleibt auf dem Dach. Ein weiteres Modul mit 400 W belegt eine freie Position. Die Investitionsmenge folgt der neuen PV-Leistung. Das zentrale Lüftungsgerät versorgt alle neun Zonen mit 176 m³/h. Die elektrische Leistung der Kältemaschine steigt auf 2,07 kW.

| Vergleich für B mit Stationsdaten Bozen | Nature und Wasser | PV, Lüftung und Kühlung |
| --- | ---: | ---: |
| PV auf 95,3296 m² Dachprojektion | 5,60 kWp | 6,00 kWp |
| Zuluft bei 439,6031 m³ Nettovolumen | 160 m³/h | 176 m³/h |
| Elektrische Kühlleistung J42 | 1,60 kW | 2,07 kW |
| Fehlende Kälte im Mai | 42,58 kWh | 0 kWh |
| Heizwärme statisch / stündlich, kWh/a | 4.556,94 / 2.258,21 | 4.653,55 / 2.315,84 |
| Sensible Kühlung statisch / Kühlung stündlich, kWh/a | 748,99 / 2.638,62 | 712,48 / 2.630,22 |
| Gesamtklasse AL24 / Winterklasse G15 | A / A | A / B |
| Primärenergie, kWh/a | 12.435,52 | 12.914,25 |
| Erstinvestition | 99.507,93 € | 99.987,93 € |
| Gesamtkosten über 30 Jahre | 142.810,75 € | 143.441,22 € |

Die [Nature-Richtlinie zur PV-Leistung](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=3) ergibt hier 5,719776 kWp. Für [Abschnitt 4.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=11) ergibt der Ansatz von 0,4 pro Stunde mindestens 175,84124 m³/h. Das Beispiel nimmt 210 m³/h Referenzluftstrom, 300 m³/h maximalen Volumenstrom und den [Ersatzwert für die Wärmerückgewinnung](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=55) von 70 % an. Bei 175 m³/h bleibt die Anforderung offen. Bei 176 m³/h steigt der Heizwärmebedarf. Die beiden Excel-Felder `Klasse-Classe!AL24` und `Zusamm-riepilogo!G15` zeigen deshalb unterschiedliche Klassen.

In der ursprünglichen Studie unter **Jahresbilanz → Prüfpunkte → Luftwechsel · Gerät 1 → Luftmenge bearbeiten** die Differenz prüfen. **176 m³/h als Entwurf einsetzen** füllt die Eingabe aus. Erst **Übernehmen und prüfen** ändert das Gerät. Den Luftwechsel im separaten Stundenmodell bei manueller Änderung eigens prüfen. Die neue Beispielstudie verwendet den geänderten Luftwechsel in beiden Rechnungen.

Die Gerätezeile zeigt die erste ganze Zuluftmenge, die den geprüften Luftwechsel erreicht und in den verfügbaren Referenzluftstrom passt. Bei dezentralen Wechselgeräten vom Typ B zählt die halbe Zuluft. Der Eingabewert gilt vor der Halbierung. Zuordnung, Betrieb und Verteilung je Wohnung bleiben zu prüfen. Die vier letzten Spalten von `Lueftungsgeraete.csv` dokumentieren Mindestwert, Fehlmenge, wirksamen Referenzluftstrom und bei Bedarf die Rechenprobe. Der Jahresbericht führt die Werte beim jeweiligen Gerät auf.

Mit mehr Zuluft beträgt der Bedarf der Kältemaschine im Mai 257,137 kWh. Die elektrische Leistung von 1,6 kW reicht für 199,68 kWh in 48 Stunden bei einem Faktor von 2,6. Bei 2,06 kW fehlen 0,049 kWh. Bei 2,07 kW entfällt die Fehlmenge im [Monatsmodell](#monatliche-kühlleistung-nachprüfen). Die Auslegung für Lastspitzen erfordert eine eigene Prüfung.

Der Beispielpreis von 1.200 €/kWp erhöht die PV-Investition um 480 €. Lüftung und Kühlung behalten die bisherigen Pauschalen. Für eine belastbare Wirtschaftlichkeitsrechnung sind Angebote und Betriebskosten zu aktualisieren. Die Beispielrechnung ergibt Mehrkosten von 630,47 € über 30 Jahre.

Zwei getrennt nachgerechnete Excel-Kontrollkopien mit deaktivierten Makros bestätigen 2.186 bzw. 2.194 Ergebniswerte. Die 8.760 Stunden der separaten Stundenrechnung verwenden das Wetterjahr aus der Studie. Der offizielle Transfer über ESPORTA und IMPORTA ist für den Entwurf dokumentiert. **Nature bleibt offen.** In B zeigt Excel 514 Punkte und `Non soddisfatto`. Die Vorprüfung führt 86 offene Punkte einschließlich möglicher Ausnahmen. Produktbelege, Wasserbestätigung und Nachweise für das Gebäude bleiben erforderlich.

Für den Test die Bauteilstudie mit einem vollständigen Wetterjahr verwenden. Die Vergleichsmappe `Bilanz-Mappe` aus dem vorigen Abschnitt muss mit denselben Stationsdaten berechnet sein. `--references` ist beim ersten Python-Test optional.

```powershell
& $bp ./Bauteile-mit-Wetter.kionovbp --kh-nature-systems-example --kh-station-hours --save ./Technik.kionovbp --de
& $bp ./Technik.kionovbp --kh-dossier ./Technik-Mappe --de
& $bp --kh-verify-dossier ./Technik-Mappe
python tests/check_klimahaus_model_amounts.py ./Technik.kionovbp ./Technik-Mappe --systems --pdf
python tests/check_klimahaus_nature_systems.py ./Technik-Mappe/Berechnung --baseline ./Bilanz-Mappe/Berechnung --pdf
```

### Nature mit Sockel und Einbau

Unter **Öffnen → KlimaHaus-Beispiele → Planungsstudien → Nature · Sockel und Einbau A.11** öffnet die App eine eigene Kopie. Grundlage ist [Nature mit mehr Zuluft und PV](#nature-mit-mehr-zuluft-und-pv) mit 160 m³/h in A und 176 m³/h in B. Der [Gerätepunkt mit 210 m³/h](#gerätepunkt-und-winterklasse-vergleichen) bleibt ein eigener Vergleich.

Für die fünf Blätter KH-15 bis KH-17 gilt im Beispiel eine Wohnung über beide Geschosse. Im Raum 0.03 **Wohnen und Essen** ergeben die drei Fenster geometrisch 9,8948 m² Glasfläche bei 34,5848 m² Nettofläche. Die Raumwahl ist eine Annahme. Der Flächenvergleich ersetzt keine Leistungserklärung und keinen Tageslichtbericht. Für die Zuluft sind alle neun beheizten Räume mit 439,6031 m³ dem Gerät V1 zugeordnet. Bei 0,4 Luftwechseln pro Stunde liegt der Bedarf bei 175,84 m³/h. A unterschreitet ihn um 15,84 m³/h, B überschreitet ihn um 0,16 m³/h. Die Grundrisse zeigen die Räume je Geschoss. Die Luftmenge gilt jeweils für die ganze Wohnung und wird nur einmal gezählt.

Die Vorprüfung verwendet für den Radonschutz die Gemeinde Bozen (021008) und den Erdkontakt aus dem Modell. Maßnahmen, Produktunterlagen und Messungen sind nicht belegt. Die automatische Zuordnung betrifft nur diese synthetische Studie. Die Eingaben selbst angelegter Projekte bleiben unverändert.

In beiden Varianten liegt die Bodenplatte F2 in der Erdreichrechnung auf Zeile 14. Das Gelände liegt 150 mm unter Innenboden. Für das Erdreich sind 2 W/(mK) und 2 MJ/(m³K) angesetzt, für das Grundwasser 40 m Tiefe ohne Strömung. Die übrigen [Annahmen zu den Sockeln](Beispiel/KlimaHaus-Sockel.json) werden in B um einen durchgehenden Dämmstreifen, zwei Auflager und eine einheitliche Einbaulage ergänzt.

| Annahme für den 2D-Schnitt | A | B |
| --- | --- | --- |
| Einbau ab Außenkante | 121 mm, an der Laibung F-20 abweichend 134 mm | 94 mm, auch an F-20 |
| Fensterüberdeckung an Sturz, Laibung und Bank | 14 / 14 / 0 mm | 32 / 32 / 32 mm |
| Wärmeleitfähigkeit der Laibungsdämmung | 0,042 W/(mK) | 0,033 W/(mK) |
| Uf des Türrahmens bei unverändertem Ud von 1,30 W/(m²K) | 1,41 W/(m²K) | 1,00 W/(m²K) |
| Randdämmung | keine | 80 mm bis 800 mm unter Gelände, oben bis Fertigfußboden |
| Auflager ab Oberkante der dritten Bodenschicht | keine eigenen Blöcke | 102 mm, Wand mit 0,15 und Schwelle mit 0,08 W/(mK) |

Die Fensterprofile haben 80 mm Tiefe und 12 mm Fuge. Diese Werte, der Türrahmen und die Auflager beschreiben einen thermischen Versuch. Für eine Ausführung müssen unter anderem Lastabtrag, Verankerung, Abdichtung und Feuchteschutz geklärt werden. Die Materialbilanz und die Preise enthalten keine zusätzlichen Produkte für diese Details.

**Jahresrechnung.** Für alle 120 Anschlüsse je Variante gilt zunächst der Ersatzwert ψ = 1 W/(mK) nach [Anlage 8, A.11, Seite 53](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=53). Die zwölf Sockelpositionen mit zusammen 38,90 m werden der Bodenplatte zugeordnet. Die Türschwelle mit 1,10 m gehört zu den 108 übrigen Anschlüssen. Die Erdreichrechnung verwendet den Außenumfang von 41,44 m. Die Summe ψ × L und der nach Korrektur wirksame Verlust sind [getrennt ausgewiesen](#wärmebrückenbilanz-bis-zur-eingabezeile).

Mit den Stationsstunden für Bozen und den Annahmen des eingebauten Beispiels ergeben sich folgende Jahreswerte. Beide Excel-Kontrollkopien wurden mit 1.3.7 und deaktivierten Makros neu berechnet. Die 2.178 Werte in A und die 2.186 Werte in B stimmen im Vergleich überein. Identische Excel-Fehler werden dabei getrennt gezählt. Der Test untersucht die Formeln. Einen offiziellen Datentransfer beschreibt der [Rückimport des Entwurfs](#zwei-rückimporte-vergleichen).

| Variante | Heizwärme in kWh | Sensible Kühlung in kWh | Wärmebrücken in W/K nach Korrektur | Rechenklasse | ICC in Punkten |
| --- | ---: | ---: | ---: | --- | ---: |
| A | 22.950,93 | 1.278,40 | 268,171 | F | 389 |
| B | 22.098,48 | 49,06 | 266,604 | F | 514 |

In B verfehlt die Studie drei Prüfpunkte, weitere 87 sind offen. Im Vergleichsklima bleiben im September 83,22 kWh Kälte ungedeckt. Die hinterlegte Betriebszeit beträgt in diesem Monat null Stunden. Die [monatliche Kälteleistung](#monatliche-kühlleistung-nachprüfen) zeigt die zugrunde liegenden Werte. Eine höhere elektrische Leistung allein schließt die Lücke bei null Betriebsstunden nicht.

**Temperaturen.** In der Jahresbilanz **Wärmebrücken → Alle 2D-Schnitte vorprüfen** wählen. Die Positionsnummer führt zum berechneten Schnitt. Mit der Station Bozen konvergieren alle 120 Positionen je Variante. In A liegen 58 unter der Prüftemperatur, in B keine. Die kleinste Reserve in B beträgt nur etwa 0,10 K. Diese Vorprüfung zieht keine Wärmebrücken von der Jahresbilanz ab.

**Einbauprobe.** In einer weiteren Kopie in B die Fensterüberdeckung an Sturz, Laibung und Bank jeweils von 32 auf 24 mm verringern. An 16 Positionen ändert sich die Bewertung zwischen den beiden Netzen. Bei J-0109 liefert das gröbere Netz 16,9895 °C und das feinere 17,0074 °C. Damit bleibt die Grenze von 17 °C offen. Diese zusätzliche Vorsicht ist eine Regel der lokalen Vorprüfung. Sie ist keine Vorgabe für den Netzvergleich durch die Agentur.

**Vergleich.** In einer eigenen Kopie unter **Anforderungen → Details → Bilanz** die Option **A.11 statt der Beispielwerte anwenden** für beide Varianten abwählen und die Änderung jeweils übernehmen. Damit gelten wieder die fiktiven 0,035 W/(mK) außerhalb des Erdreichs. Die zwölf Sockel haben dann keinen eigenen ψ-Wert. Das Beispiel dient nur zur Untersuchung des Einflusses auf den Jahresbedarf. Die separate Stundenrechnung behält ihre eigene Modellierung.

```powershell
& $bp ./Beispiel/Bauteile.kionovbp --kh-nature-details-example --kh-station-hours --save ./Sockel.kionovbp --de
& $bp ./Sockel.kionovbp --kh-dossier ./Sockel-Mappe --de
& $bp --kh-verify-dossier ./Sockel-Mappe
python tests/check_klimahaus_fem.py ./Sockel-Mappe --nature-details --pdf
python tests/check_klimahaus_nature_plans.py ./Sockel-Mappe --details
```

Der [Prüflauf](tests/check_klimahaus_fem.py) folgt den Wärmebrücken bis zu den Eingabezeilen und vergleicht die Schnitte mit den Zeichnungen. Er erwartet die unveränderten Annahmen mit A.11. Für `--pdf` wird PyMuPDF benötigt. Für die parallele Stundenrechnung bei Bedarf vor dem Speichern ein [vollständiges Wetterjahr wählen](#wetterjahr-für-das-stundenmodell-wählen).

### Gerätepunkt und Winterklasse vergleichen

Im Jahresbericht und unter **KlimaHaus → Statik → Jahresbilanz** stehen die Rechenklasse aus `Klasse-Classe!AL24` und die Heizwärmeklasse aus `Zusamm-riepilogo!G15` nebeneinander oder direkt untereinander. Die Kurzangabe **A · Winter B** bedeutet, dass für die Heizwärme Klasse B gilt. Das lässt sich mit einer Kopie der Technikstudie überprüfen.

Für B verwenden wir einen einzelnen Messpunkt aus der [Geräteliste der KlimaHaus Agentur](https://www.klimahaus.it/de/liste-wohnraumlueftungsgeraete--10-1179.html) vom 22.12.2026. Auf dem Blatt `Type 1_ducted` steht die Vitoair FS in Zeile 79. In der Ausgabe vom 05.11.2026 war es Zeile 76. Messpunkt 2 liefert bei 210 m³/h eine Wärmerückgewinnung von 80 % und eine spezifische Leistungsaufnahme von 0,19 Wh/m³. Die maximale Luftmenge beträgt 300 m³/h. Es ist keine Feuchterückgewinnung angesetzt. Das Gerät dient als Rechenbeispiel. Bei aktualisierten Listen das Blatt, die Zeile und die Messwerte prüfen.

```powershell
& $bp ./Technik.kionovbp --kh-vmc B 1 ./VMC.xlsm 1 79 2 --save ./Messpunkt.kionovbp --de
```

Der Befehl ordnet den Messpunkt zu. Für die Zuluft von 176 m³/h bleibt die Übereinstimmung mit dem Prüfvolumenstrom offen. Sie lässt sich unter **Anlagenprüfung → Lüftung** kontrollieren. Für den folgenden Vergleich die Luftmenge des ersten Geräts in B auf 210 m³/h setzen und die elektrische Leistung in `J42` prüfen. In der separaten Stundenrechnung verwenden alle neun Zonen unter **Räume und Zonen → Eigenschaften** einen Luftwechsel von 210 / 439,6031 ≈ 0,477704 pro Stunde und eine Rückgewinnung von 0,80. Diese beiden Eingaben sind unabhängig vom Messpunkt der Statik.

| B mit 6 kWp und Wetterdaten Bozen | Technik | Gleiche Ersatzwerte | Messpunkt 2 |
| --- | ---: | ---: | ---: |
| Zuluft in m³/h | 176 | 210 | 210 |
| Wärmerückgewinnung | 70 % | 70 % | 80 % |
| Spezifische Leistungsaufnahme in Wh/m³ | 0,40 | 0,40 | 0,19 |
| Heizwärme in kWh/a | 4.653,55 | 4.860,07 | 4.436,70 |
| Rechenklasse | A | B | A |
| Heizwärmeklasse | B | B | A |

Bei 210 m³/h mit dem Messpunkt steigt der Kältebedarf der Maschine im Mai auf 284,944 kWh. Mit 2,07 kW elektrisch fehlen 26,608 kWh. Bei 2,28 kW bleiben 0,400 kWh offen. 2,29 kW × 48 h × 2,6 ergeben 285,792 kWh. Damit ist der Bedarf in allen Monaten gedeckt. Die jährliche sensible Kühlung beträgt 640,81 kWh. Der Barwert der Kosten liegt mit den gleichen Pauschalen bei 143.276,05 € über 30 Jahre. Ein Gerätepreis aus einem Angebot kann das Ergebnis ändern.

Die Stunde mit der höchsten Last, die Luftverteilung je Wohneinheit und die Inbetriebnahme sind gesondert nachzuweisen. Siehe [Anlage 8, Anhang B.2](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=55) und [Nature, Abschnitt 4.1](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische_richtlinie_klimahaus_nature_2026_de.pdf#page=11). Die Beispielrechnung bleibt bei einem vorläufigen ICC von 514 Punkten. Die zwölf Kontrollrechnungen für B mit variierten Luftmengen, Modulen, Gerätewerten und Kälteleistungen stimmen in 26.328 ausgewählten Ergebnissen mit Excel überein. Das ist ein Softwarevergleich. Die Nachweise für eine Einreichung bleiben offen.

### Excel-Kopie aus der App prüfen

Für die Kontrollrechnung sind unter Windows Desktop-Excel und ProCasaClima 1.3.7 erforderlich. Unter **KlimaHaus → Statik → Excel-Abgleich** die Aktion **Excel-Kopie berechnen** wählen. Die App rechnet die aktive Variante in einer eigenen Kopie mit deaktivierten Makros und prüft das Ergebnis. Für den [offiziellen Rückimport](#zwei-rückimporte-vergleichen) sind die Dateien aus dem Launcher erforderlich. Die lokale Rechnung unter Windows und Linux bleibt davon unabhängig.

Auch beim Start der App aus PowerShell 7 verwenden die Windows-Adapter die integrierten Module der Windows PowerShell. Der Modulpfad gilt nur für den jeweils gestarteten Prozess. Die Umgebungsvariablen der aufrufenden Shell und die Sicherheitseinstellungen von Excel bleiben erhalten.

Für den gesonderten Integrationstest die oben erzeugte `Technik.kionovbp` ohne Excel-Zuordnung verwenden. `KIONOV_KH_TEMPLATE` zeigt auf die installierte Vorlage mit `clima/clima_Bolzano.csv` im Verzeichnis der Vorlage. Für `KIONOV_BP_HOME` und `KIONOV_KH_TEST_DIR` zwei neue, getrennte Ordner mit absoluten Pfaden wählen. Der Test betätigt in deutscher und italienischer Sprache die Schaltfläche für B und A, kontrolliert die Ergebnisse und prüft, dass die Ausgangsstudie unverändert bleibt.

```powershell
$env:KIONOV_KH_TEST_STUDY = (Resolve-Path ./Technik.kionovbp).Path
cargo test --release --locked --lib klimahaus_137_excel_draft_from_application -- --ignored --test-threads=1
```

### Gleiche Anschlüsse mit und ohne A.11-Ersatzwert vergleichen

Die beiden folgenden Studien verwenden dieselbe Fachplanung einschließlich ihres Außenbezugs, dieselben Einbaulagen und dieselben [Annahmen zu den Sockeln](Beispiel/KlimaHaus-Sockel.json). Die Bodenplatte ist als F2 in der Erdreichrechnung an Zeile 14 gebunden. In B ist die neue Version BP01@2 verknüpft. Leitfähigkeit und volumetrische Wärmekapazität des Bodens sind mit 2 W/(mK) und 2 MJ/(m³K) angesetzt. Das Grundwasser steht im Beispiel in 40 m Tiefe ohne Strömung. Das Gelände liegt 150 mm unter Innenboden. B hat zusätzlich eine 80 mm starke vertikale Randdämmung bis 800 mm Tiefe. Alle Einbaumaße bleiben als Annahme gekennzeichnet.

- **Einbau** behält den bisherigen fiktiven Ansatz von 0,035 W/(mK) für 108 Anschlüsse außerhalb des Erdreichs. An den zwölf Sockelpositionen fehlt ein eigener ψ-Wert. Dieses Szenario dient nur dem Vergleich. Auch die Fachplanung und der frühere Entwurf verwenden den günstigen Beispielansatz.
- **A11** verwendet durchgehend 1 W/(mK) gemäß [Anlage 8, Seite 53](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf#page=53). Alle 120 Anschlüsse bleiben berücksichtigt. Der Außenumfang von 41,44 m dient der Erdreichberechnung. Auf der Modellachse sind 38,90 m Sockel und die 1,10 m breite Türschwelle getrennt zugeordnet.

| Studie | Variante | Außenanschlüsse in W/K | Sockel in W/K | Heizwärme in kWh | Kühlung in kWh | Rechenklasse |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Einbau | A | 8,909 | ohne Ansatz | 5.274,73 | 3.932,27 | B |
| Einbau | B | 8,923 | ohne Ansatz | 4.510,53 | 593,71 | A |
| A11 | A | 254,550 | 38,900 | 22.950,93 | 1.278,40 | F |
| A11 | B | 254,950 | 38,900 | 21.986,28 | 50,82 | F |

Die W/K-Spalten zeigen ψ × L vor weiteren Korrekturen. Die parallele Stundenrechnung folgt ihren eigenen Wärmebrückenansätzen. Aus der 2D-Vorprüfung werden keine automatischen Abzüge oder Bescheinigungen abgeleitet. Die Temperaturprüfung verwendet keine bestätigte Lüftungserleichterung. In beiden Studien konvergieren alle 120 Positionen. 58 in A und 20 in B liegen unter der jeweils geltenden Prüftemperatur. In B betrifft das zwölf Sockel, vier Fensterbänke, zwei Türlaibungen, den Türsturz und die Schwelle. Details, Randbedingungen und Bezugsmaße sind vor der Verwendung fachlich zu prüfen.

```powershell
cargo run --release --locked --example klimahaus_dach -- $wohnstudie ./Einbau.kionovbp --einbau
cargo run --release --locked --example klimahaus_dach -- $wohnstudie ./A11.kionovbp --a11
& $bp ./Einbau.kionovbp --kh-dossier ./Einbau --de
& $bp ./A11.kionovbp --kh-dossier ./A11 --de
python tests/check_klimahaus_design_details.py ./Einbau.kionovbp ./Einbau
python tests/check_klimahaus_design_details.py ./A11.kionovbp ./A11 --a11
python tests/check_klimahaus_fem.py ./A11 --pdf
```

### Zwei Studien separat unter Arch Linux prüfen

Der abgekürzte Prüflauf erstellt für **Fachplanung** und **A11** je eine vollständige Projektmappe in italienischer Sprache und liest sie wieder ein. Er prüft beide Varianten, die aus den Modellmengen abgeleiteten Kosten, die Wärmebrückenbilanz, die Temperaturauswertung für die A.11-Studie, die Monatswerte und die Einreichpläne. Er verwendet die lokale, lizenzierte Vorlage. Für die zusätzlichen Prüfungen von ProCasaClima-Rückimporten und Bildschirmdarstellung bleibt der Gesamtlauf mit `--klimahaus` vorgesehen.

```powershell
$env:KIONOV_KH_PLANNING_TEST = (Resolve-Path ./Fachplanung.kionovbp).Path
$env:KIONOV_KH_DETAIL_TEST = (Resolve-Path ./A11.kionovbp).Path
python Linux/Offline-Test.py $neuerTestordner $windowsReferenz --planning --compact-work
```

`$neuerTestordner` ist ein noch freier Name unter `Testlaeufe`. Der bestehende Ordner `$windowsReferenz` enthält `Esempio.kionovbp`. `KIONOV_KH_TEMPLATE` verweist auf die lokal installierte Version 1.3.7. Mit `--compact-work` beendet der Test unter 420 MiB freiem Speicher die eigene virtuelle Maschine. Die tatsächlich benötigte Reserve hängt vom Abbild, den Projekten und der Auslastung des Hosts ab.

### ESPORTA und IMPORTA unter Arch Linux vergleichen

`--planning-copy direct` prüft die synthetischen A/B-Exporte aus Excel mit und ohne Textergänzung. Die Originalvorlage und die Prüfdateien bleiben lokal. Für die Gruppe werden je Variante `A` und `B` die folgenden Umgebungsvariablen unter dem Präfix `KIONOV_KH_HEAT_DIRECT_` verwendet. In der Tabelle ist A angegeben.

| Suffix | Geprüfte Datei oder Ordner |
|---|---|
| `SOURCE_A` | Ursprüngliche XLSM von „KIONOV Hof R Solar A“ |
| `EXPORT_A` | Mit ESPORTA gespeicherte XLSX mit 17 Blättern |
| `RETURNED_A` | Mit IMPORTA übernommene XLSM vor der Textergänzung |
| `CHECKED_A`, `COPY_A` | Externe Prüfkopie und Ordner mit `Pruefkopie.json` |
| `COMPANION_A` | Ordner der geprüften `Begleitdatei.json` |
| `LIVE_A`, `LIVE_REPORT_A` | Optional das gespeicherte Launcher-Projekt nach Textergänzung und dessen `Importvergleich.json` aus Windows |
| `OBSERVED_A` | Optional der Ordner mit `Messwerte.json` und `Excelvergleich.json` der Fensterprüfung zum selben gespeicherten Projekt |
| `SECOND_A`, `SECOND_SHA256_A` | Optional die zweite ESPORTA-Datei aus dem gespeicherten Import und ihre SHA-256-Prüfsumme |
| `YEAR`, `YEAR_SHA256` | Optional das unveränderte Bauteilbeispiel mit dem Bozner Wetterjahr 2022 und seine SHA-256-Prüfsumme, einmal für A und B |

Bei Angabe eines zweiten Exports sind beide Varianten mit Prüfsummen erforderlich. Der Gast prüft die Zahlen, Texte, Wahrheitswerte und Fehler unabhängig anhand der XML-Inhalte. `--planning-return-window A` oder `B` öffnet zusätzlich den Vergleich der beiden Exporte in der Linux-App und speichert `Linux-Exporte.png`. Mit `--grat --grat-return-window direct-A` oder `direct-B` prüft der Grat-Test dieselbe Ansicht in beiden Sprachen. Bei einem zweiten Export lädt der Grat-Test zusätzlich das mitgelieferte Bauteilbeispiel über `--kh-r-a11-example`, prüft dessen Prüfsumme vor und nach dem Aufruf und sichert die Jahresübersicht in `Sockel-de.png` und `Sockel-it.png`. Die Gastprüfung erhält nur die synthetischen Testdateien.

Mit `YEAR` erstellt der Gast die Studie R Solar selbst, ordnet die beiden gespeicherten Importe und ihre zweiten Exporte zu und schreibt die Projektmappe. Er prüft ihre Dateiliste, vier Personen im Stundenmodell, 8.760 Stunden, die Zuordnung beider Excel-Quellen und die Jahreswerte. Der Lauf erfordert beide LIVE- und SECOND-Paare.

Der Gast erstellt aus derselben Basis die Studie mit Sockel und Ersatzwerten. Bei einem hinterlegten Paar Excel-Entwürfe speichert er beide Verweise in einer neuen Studie und lädt sie für die Statik erneut. Der Gast erzeugt für beide Studien alle Pläne auf Deutsch und Italienisch. Pro Sprache prüft er 185 und 189 native Dateien oder dieselbe Anzahl an JSON-Arbeitskopien, falls kein Writer bereitgestellt wurde. Der Sprachvergleich prüft 72.660 DXF-Geometrieeinträge und die Positionen von 6.235 Beschriftungen. Für jede der vier Ausgaben prüft die App die Rückgabe der vier Grundrisse an das Modell und lehnt die falsche Variante ab. Der zusätzliche Fenstertest prüft die Jahresanzeige des Sockelbeispiels bei 980 × 720 Pixeln und sichert `Linux-Sockel.png`. Das Tagesbeispiel im Grat-Fenster hat die gleichen statischen Eingaben und einen kürzeren Wetterdatensatz.

Die optionalen LIVE-Dateien erfordern beide Varianten einschließlich Begleitdateien und Berichte. Vor dem Start werden Projektbezeichnungen, Prüfsummen von Original, Export, Vorlage und Import sowie die Windows-Ergebnisse kontrolliert. Der Gast berechnet die Vergleiche aus den Quelldateien erneut. Für jede übergebene Fensterprüfung vergleicht er das gebundene Messprotokoll mit den gespeicherten Werten und den lokalen Ergebnissen. Der zweite Weg mit XLSX und Begleitdatei verwendet die Originalmappe erst zur unabhängigen Kontrolle. Mit `PAIR_STUDY` und `PAIR_STUDY_SHA256` unter demselben Präfix lässt sich zusätzlich die passende, nicht verknüpfte Beispielstudie prüfen.

```powershell
python Linux/Offline-Test.py $neuerTestordner $windowsReferenz --planning --planning-copy-only --planning-copy direct --planning-return-window A --compact-work
```

### Dieselben drei Dateien unter Windows und Linux nachrechnen

Die Prüfserie verwendet gespeicherte ProCasaClima-Projekte. Für jeden Fall erzeugt `--kh-check-roundtrip` unter Windows den Bericht `Importvergleich.json` aus Original-XLSM, Export-XLSX und importierter XLSM. Die [XML-Kontrolle](tests/check_klimahaus_saved_cells.py) prüft den Bericht gegen die gespeicherten Formelwerte der beiden Mappen. Unter Arch Linux berechnet die App anschließend beide Mappen mit derselben lokalen Vorlage neu. Excel und VBA laufen nur bei der Herstellung der offiziellen Testdateien unter Windows.

Beispiel für einen leeren lokalen Berichtsordner und die Gruppe `direct` mit beiden in Excel gespeicherten Projekten nach der Textergänzung. Die Pfade `SOURCE`, `EXPORT` und `LIVE` sind wie oben für A und B gesetzt. `$bp` ist die Windows-App. `$neuerTestordner` und `$windowsReferenz` bezeichnen die Testverzeichnisse aus der Anleitung zum Arch-Lauf.

```powershell
$env:KIONOV_KH_SERIES_REPORTS = (New-Item -ItemType Directory -Path ./Serie).FullName
foreach ($v in 'A','B') {
    $prefix = 'Env:KIONOV_KH_HEAT_DIRECT_'
    $original = (Get-Item -LiteralPath ($prefix + 'SOURCE_' + $v)).Value
    $export = (Get-Item -LiteralPath ($prefix + 'EXPORT_' + $v)).Value
    $import = (Get-Item -LiteralPath ($prefix + 'LIVE_' + $v)).Value
    $ziel = Join-Path $env:KIONOV_KH_SERIES_REPORTS ('ESPORTA-' + $v)
    $sprache = if ($v -eq 'A') { '--de' } else { '--it' }
    & $bp --kh-check-roundtrip $original $export $import $ziel $sprache | Out-Host
    if ($LASTEXITCODE) { throw 'Dateivergleich fehlgeschlagen' }
    python -B tests/check_klimahaus_import_cells.py $ziel
    if ($LASTEXITCODE) { throw 'Zellbericht fehlerhaft' }
    python -B tests/check_klimahaus_saved_cells.py $ziel $original $import --only-random-code
    if ($LASTEXITCODE) { throw 'Gespeicherte Formelergebnisse weichen ab' }
}
python -B Linux/Offline-Test.py $neuerTestordner $windowsReferenz --planning --planning-series direct --ram-work --compact-work
```

Im Entwicklungsstand nach Alpha 12 öffnet `--planning-return-pair` beide Varianten einer Gruppe im selben Fenster. Dieser Test liest genau eine vollständige A/B-Gruppe ein, kontrolliert die beiden Einzelberichte, prüft den gemeinsamen Bericht und öffnet anschließend den Vergleich im Linux-Gast. Für Grat lädt `--grat-return-window` mit der Endung `-AB` die gemeinsame Ansicht auf Deutsch und Italienisch. Die Eingabedateien, die Referenzberichte und die eigene Programmvorlage müssen wie bei der jeweiligen Einzelprüfung vorliegen.

```powershell
python -B Linux/Offline-Test.py $testLinux $windowsReferenz --planning --planning-series direct --planning-return-pair --compact-work --ram-work
python -B Linux/Offline-Test.py $testGrat $windowsReferenz --grat --grat-return-window direct-AB --compact-work
```

Die beiden Testordner müssen neu sein. Bei einem abweichenden Ablageort kann `KIONOV_BP_GRAT_IMAGE` auf das vorhandene Grat-Abbild verweisen. Die vorgeschriebene Prüfsumme bleibt unverändert. `direct` steht hier für die in Excel ergänzten Importe. Die Gruppe `cost` prüft die Auswirkungen fehlender Kostenfelder nach der Übertragung.

Jede Gruppe hat zwei Varianten mit dem Ordnerzusatz `-A` bzw. `-B`. Nur für Direktstrom gibt es einen einzelnen Fall. Mehrere Gruppen lassen sich durch wiederholtes `--planning-series` kombinieren. Die Läufe der Prüfserie sind von den Fenster- und Entwurfsprüfungen getrennt. Bei wenig Speicher die Gruppen auf mehrere Läufe mit neuen Testordnern verteilen.

| Gruppe | Unterordner in `KIONOV_KH_SERIES_REPORTS` | Übergabe |
|---|---|---|
| `direct` | `ESPORTA-A`, `ESPORTA-B` | R Solar aus Excel mit ergänzten Texten, Ziel jeweils `LIVE` |
| `r`, `nature`, `home`, `height` | `R`, `NATURE`, `HOME`, `HEIGHT` mit Variantenbuchstaben | Launcher, zusätzlich Kontrolle der Studie und der Excel-Protokolle auf dem Host |
| `excel` | `Excel-A`, `Excel-B` | Grundstudie mit 17 Blättern, kein Kostenblock belegt |
| `cost`, `chp`, `network`, `electric` | `Kosten`, `KWK`, `Netz` mit Variantenbuchstaben und `Strom-A` | Launcher mit ausgefüllter Wirtschaftlichkeit |

Außerhalb von `direct` sind die Ziele die unveränderten Importe `RETURNED_A` und `RETURNED_B`. Die XML-Kontrolle läuft dann ohne `--only-random-code`. Für `excel` gelten `KIONOV_KH_SOURCE_A`, `KIONOV_KH_TRANSFER_A` und `KIONOV_KH_RETURNED_A` sowie die entsprechenden Namen für B. Die anderen Gruppen nutzen `KIONOV_KH_HEAT_`, den Gruppennamen in Großbuchstaben und die Suffixe `_SOURCE_A`, `_EXPORT_A`, `_RETURNED_A` usw. Die vier Gruppen mit zusätzlicher Studienprüfung verwenden auch `_STUDY` und `_EXCEL` aus dem [Anlagentest](tests/check_klimahaus_heat_exchange.py).

Die [Serienprüfung](tests/check_klimahaus_import_series.py) vergleicht die Dateiprüfsummen, die einzelnen Projekt- und Exportfelder, die Einordnung der Änderungen, die Kosten und die 154 Kennwertpositionen. Für jedes der 87 statisch geprüften Blätter werden die Zellzahlen je Kategorie abgeglichen. Der Anteil der gerundeten Treffer darf sich je nach System unterscheiden. Kein Ergebnis darf deshalb die geltende Toleranz überschreiten. Pro Fall steht im Protokoll `BP-SERIES` mit dem Fallnamen, der Referenzprüfsumme und sieben Anzahlen in dieser Reihenfolge.

1. Abweichende Eingaben
2. Übereinstimmende Kennwerte
3. Abweichende Kennwerte
4. Gleiche Excel-Fehler unter den Kennwerten
5. Beidseitig leere Kennwerte
6. Geänderte Formelwerte zwischen Original und Import
7. Im Import fehlende Kostenfelder

Ein erfolgreicher Test bestätigt die Reproduzierbarkeit. Er kann zugleich einen Verlust von Eingaben durch den Import dokumentieren. Die Dateien, Messprotokolle und Ergebnisordner bleiben lokal.

## Maßgebliche Unterlagen

Der [Quellenindex](KlimaHaus-Quellen.json) enthält Verweise, Abrufmerkmale und Prüfsummen. Die Richtlinien und gesetzlichen Grundlagen können sich ändern. Die anwendbare Fassung für den Antrag prüfen.

- Für Verfahrensschritte, grafische Unterlagen, Anschlüsse und Maßbezüge siehe die [technische Richtlinie, Anlage 8](https://www.klimahaus.it/smartedit/documents/inhalte/_Inhalte_Downloads/_published/technische-richtlinie_neubau-sanierung-bestand_anlage-8_de.pdf) sowie die [Dokumente zur Gebäudezertifizierung](https://www.klimahaus.it/de/gebaeudezertifizierung/dokumente-zur-gebaeudezertifizierung-1539.html).
- Die ergänzenden Anforderungen der [Richtlinie Nature 2026](https://www.klimahaus.it/de/technische-richtlinie-klimahaus-nature-2026--10-1367.html) sind zusammen mit den Projektbelegen zu bewerten.
- Zu Datumsgrenzen, Ausnahmen und geänderten Anforderungen siehe die [Rechtsübersicht der Agentur](https://www.klimahaus.it/de/gebaeudezertifizierung/gesetzliche-bestimmungen-prov-bozen-1403.html), [DLH 6/2025](https://bollettino.regione.taa.it/pdf/I-II/2025/12/S5/S5122501197734.pdf), [DLH 32/2026](https://bollettino.regione.taa.it/pdf/I-II/2026/47/S6/S6472601200313.pdf) und die [Berichtigung](https://bollettino.regione.taa.it/pdf/I-II/2026/48/BO/BO482601200347.pdf). Die nationale Einstufung für [erneuerbare Energien](https://www.gazzettaufficiale.it/eli/gu/2026/01/20/15/sg/pdf#page=56) und die Angabe der genutzten Dienste separat kontrollieren.

### Separater Arbeitsplan für weitere Siegel

Die [eigenständigen Nachhaltigkeitssiegel](https://www.klimahaus.it/de/nachhaltigkeitszertifizierungen-1381.html) erhalten eigene Prüffälle und Freigabestände. Geplant sind zunächst KlimaHotel und KlimaHaus Welcome, anschließend Work&Life und School sowie ein eigenständiges Profil für Wine. Für jedes Siegel zuerst Geltungsbereich, Fassung, Nutzungsdaten und geforderte Nachweise erfassen. Danach gemeinsam nutzbare Gebäude- und Nature-Daten zuordnen und besondere Fachanforderungen separat implementieren. Zum Abschluss für jede Stufe einen bestandenen Fall, einen Grenzfall und eine unvollständige Einreichung mit den offiziellen Unterlagen prüfen. Eine bestandene Nature-Prüfung löst keine Freigabe eines weiteren Siegels aus.
