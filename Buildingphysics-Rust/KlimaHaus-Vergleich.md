# Plausibilitätsrechnung und ältere Schnittstellen

Die [Statik für ProCasaClima 1.3.7](KlimaHaus.md) führt heute durch Berechnung, Abgleich und Einreichunterlagen. Auf dieser Seite stehen die zusätzlichen Arbeitswege für ältere Studien und reproduzierbare Vergleiche. Die Einschränkungen der alten Übergabe beziehen sich auf das Skript `KlimaHaus.ps1`.

## Excel-Entwurf

Links unter **Auswertung → KlimaHaus** die gewünschte Variante wählen. Für die bisherige Arbeitsweise den Vergleich aufrufen. Für den Vergleich werden beide Varianten gleichzeitig angezeigt. Die Auswahl oben bestimmt die Quelle und die Übergabe rechts. **Excel-Entwurf öffnen** speichert einen eigenen Projektstand, erstellt mit Microsoft Excel eine Arbeitskopie und liest die geschriebenen Werte nach dem Speichern erneut ein. **Mit Zusatzdaten öffnen** ergänzt die Daten aus einer passenden JSON-Datei. Der Rechenstand der geöffneten Studie bleibt erhalten. Der Übergabeordner liegt unter `Lokal\KlimaHaus`.

Die Schaltfläche **Ergebnisordner einlesen** liest die Jahresbilanz oder einen Entwurfsordner mit `Uebergabe.json` und `Ergebnisse.json` aus diesem Lauf. Die Anwendung vergleicht Versionsnummer, Prüfsumme der Studie und Variantenname. Sie zeigt die aus der Excel-Kopie gelesenen U-Werte an. Nach Änderungen den Entwurf erneut erstellen. Änderungen in Excel werden nicht laufend synchronisiert.

Die lokale Stundenrechnung in buildingphysics liefert Heiz- und Kühlbedarf bei idealer Versorgung. Der Zeitraum richtet sich nach den geladenen Wetterstunden. ProCasaClima verwendet eigene Klimadaten und Rechenverfahren. Die Teilwerte sind weder eine vollständige Energiebilanz noch ein Zertifikat. Für die offizielle Berechnung die Eingaben im Launcher-Projekt prüfen, ergänzen und mit den offiziellen Makros berechnen.

## Vergleich der drei Rechenwege

Für eine gespeicherte Studie mit eingelesener Jahresbilanz und zugänglichen Originalmappen die Umgebungsvariable `KIONOV_KH_REFERENCE` auf den absoluten Pfad der .kionovbp-Datei setzen. Im Quellordner `cargo test --release --locked --lib klimahaus_reference_report -- --ignored` ausführen. Die Prüfung verwendet dieselbe Projekt-, Datei- und Variantenzuordnung wie die Oberfläche. Sie schreibt den Vergleich nach erfolgreicher Prüfung in `Methodenvergleich.csv` neben die Jahresbilanz. Eine dort bereits vorhandene Vergleichsdatei wird ersetzt.

Die Differenz ist jeweils der lokale Bedarf abzüglich ProCasaClima. Bei einem ProCasaClima-Wert von null bleibt das Prozentfeld leer. Der erfolgreiche Test bestätigt die Zuordnung und Berechenbarkeit. Die Abweichungen sind gesondert fachlich zu beurteilen.

## Daten und Grenzen des alten Entwurfs

* Der Export fasst Teilflächen einer Außenwand zusammen, übergibt Bruttoflächen und ordnet rechteckige Fenster und Türen zu. Die Excel-Formeln ziehen die Öffnungen ab. Die Ausrichtung bleibt bei offener Nordfrage leer. Sonst wird auf acht Richtungen gerundet.
* Innenzonen liefern Nettofläche und Volumen. Dach und Boden verwenden horizontale Projektionsflächen. Die thermische Grenze, Maßbezüge und Bruttogrößen fachlich prüfen. Flächen zu unbeheizten Nachbarräumen erfordern eine eigene Zuordnung.
* Bauteile werden von innen nach außen in Zentimetern übertragen. Materialdaten umfassen Wärmeleitfähigkeit, Dichte, Wärmekapazität in kJ/(kg K) und Diffusionswiderstandszahl. Parallele Schichten folgen denselben verschachtelten Flächenanteilen wie die Bauteilbibliothek. Höchstens 12 Schichten, 13 Materialzeilen und vier Pfade pro Aufbau. Bei inhomogenen Schichten können sich die Rechenverfahren unterscheiden.
* Beim Beispiel sind Außenwände und Flachdach als unbelüftet und Bodenplatten als vereinfacht gegen Erdreich angesetzt. Bei eigenen Modellen in den Zusatzdaten unter `Typen` je Bibliotheksschlüssel den bestätigten ProCasaClima-Typ angeben, etwa `{"AW01@1":1,"DA01@1":3,"BP01@1":12}`. Verfügbar sind Wand 1 oder 2, horizontales Dach 3 oder 4 und vereinfachter Boden 12 im Blatt T-diff. Ohne bestätigten Typ werden die Schichten vorbereitet und die Verknüpfungen bleiben frei.
* Glas, Rahmen, Abstandhalter und Tür erhalten ihre Kennwerte aus dem Projekt. Flügel, verdeckte Rahmenbreite und Einbaubedingungen prüfen. Die Klimastation Bozen wird bei passendem Ortsnamen gesetzt. Andere Standorte, Höhenlage, Nutzung und Katasterdaten prüfen oder ergänzen.
* [Beispiel für Zusatzdaten](Beispiel/KlimaHaus-Zusatz-B.json) enthält ausschließlich synthetische Testwerte. Projektkennung und Variantenname müssen passen. Alle Fachdaten sind optional. Weitere Schlüssel sind `Bruttoflaeche_m2`, `Bruttovolumen_m3`, `WRG_Sommer_Prozent`, `Separate_WW_WP_Prozent`, `Separate_WW_WP_Strom_kW` und `Separate_WW_WP_Vorlauf_C`. Verschattung bezeichnet den Gesamtenergiedurchlassgrad von Glas und Sonnenschutz je Fenster. Bis zu 31 äußere lineare Wärmebrücken mit Länge, Ψ und Quelle sind möglich. Vorschauwerte aus der Anschlussanalyse werden nicht ungeprüft übernommen.
* Die Anlagendaten sind Teilangaben. In ProCasaClima insbesondere Systeme aktivieren, Erzeuger, Energiequellen, Kennfelder, Verteilung, Regelung, Speicher, Hilfsenergie und Deckungsanteile vervollständigen. Es gibt keine automatische Vergabe einer KlimaHaus-Klasse.

## PowerShell

Erforderlich sind PowerShell 7.2 oder neuer, Windows PowerShell, Excel Desktop und die lokal installierte Vorlage 1.3.7. Die Arbeitskopie wird bei deaktivierten Makros angelegt. Excel kann beim Speichern den binären VBA-Bereich verändern. Diese Kopie ist kein registriertes Projekt und keine Importdatei für „Importa“.

```powershell
./KlimaHaus.ps1 -Projekt ./Beispiel/Bauteile.kionovbp -Variante B -NurPruefen
./KlimaHaus.ps1 -Projekt ./Beispiel/Bauteile.kionovbp -Variante B -Zusatzdaten ./Beispiel/KlimaHaus-Zusatz-B.json
./KlimaHaus-Test.ps1 -MitExcel
```

Für die direkte Übergabe ein leeres Projekt über den offiziellen Launcher erstellen und speichern. Die aktive Excel-Mappe muss schreibbar sein und AutoSpeichern ausgeschaltet. Den tatsächlichen Pfad mit `-OffenesProjekt` angeben. Während der Übertragung Excel nicht bearbeiten. Dieser Modus nutzt die aktiven Excel-Ereignisse und speichert nicht. Bei einer Teilübertragung ohne Speichern schließen. Die Direktübergabe mit aktiven Makros in Version 1.3.7 ist noch nicht validiert.

## Export und Import kontrollieren

[**XLSX mit Entwurf vergleichen**](KlimaHaus.md#xlsx-vor-der-zuordnung-prüfen) zeigt fehlende, abweichende oder nicht eindeutig zuordenbare Eingaben der aktuellen Variante. Dafür genügt die exportierte XLSX neben der Studie und der lokalen Vorlage. Die Prüfung verändert keine Belege. Für den Vergleich der Ergebnisse vor und nach dem Import sind beide berechneten XLSM-Dateien erforderlich.

**Import ohne Zuordnung prüfen** vergleicht auch unvollständige Exporte mit einer separat eingelesenen XLSM. Bei den Kostenvarianten des Hauses am Hof fehlen nach dem Import alle 109 Kostenfelder. Die bebaute Fläche fehlt schon im Export. Die ursprüngliche XLSM und die KIONOV-Studie aufbewahren. [Getestete Formate und Folgen](KlimaHaus.md#formate-und-datenverluste-beim-import).

Bei der [Prüfung der Heizungsdaten](KlimaHaus.md#fernwärme-und-direktstrom-nach-dem-import) trennt die App die beiden Exportformate. Im Launcher-Format überträgt C97 den Schalter für die Direktstromheizung. Für den erneuerbaren Fernwärmefaktor, die Einstufung des Netzes und die öffentliche Nutzung fehlt eine bestätigte Zuordnung. **Probe** zeigt die Wirkung jeder belegten Ergänzung. Die Originaldateien bleiben unverändert.

Die aktuelle Statik vergleicht auf Wunsch Originalprojekt, XLSX und eingelesene Projektmappe. Unter [Rechenwerte vor und nach dem Import](KlimaHaus.md#rechenwerte-vor-und-nach-dem-import) stehen Aufruf, Befunde und Grenzen. Die Prüfung umfasst auch Monatswerte und läuft in Windows und Linux lokal. Der offizielle Export erfolgt unter Windows in ProCasaClima.

## Jahresvergleich

Das Rust-Beispiel `cargo run --release --example klimahaus_jahr -- <neuer-Ordner>` nutzt das Wohngebäude aus Bauteile.kionovbp und die 8.760 Stunden des UTC-Jahres 2022 aus dem lokalen Wetterdatensatz Bozen-ERA5-2020-2022. Es speichert die Wetter-CSV, den Bericht und die berechnete Studie. Beim Start mit `--klimahaus` kann neben der Studie ein gleichnamiger Ordner mit Endung `.klimahaus` die passenden Excel-Ergebnisse bereitstellen.

### Haus am Hof in ProCasaClima 1.3.7

Für dieses Beispiel wurden zwei neue Launcher-Projekte in Excel berechnet. Die Eingaben stehen je Variante in `Launcher-A/Uebertragen.json` und `Launcher-B/Uebertragen.json` neben der Studie. Der normale Excel-Entwurf enthält diese Ergänzungen zur Nutzung und Anlagentechnik nur teilweise. Der Jahresimport erwartet für jede Variante ein eigenes Protokoll und ein registriertes Projekt mit passender Kennung. Er akzeptiert die vom Programm vergebenen Namen A bis Z und V27 aufwärts.

Nach einer Neuberechnung beide Mappen in Excel speichern. Aus dem App-Ordner die gespeicherten Formelwerte einlesen und die Studie starten.

```powershell
python ./KlimaHaus-Jahr.py ../../output/KlimaHaus-Jahr/Haus-am-Hof.kionovbp
./KIONOV-buildingphysics.exe ../../output/KlimaHaus-Jahr/Haus-am-Hof.kionovbp --klimahaus --de
```

Der Leser prüft die Protokolle gegen die gespeicherten Zellen und schreibt Jahresbilanz.json und Jahresvergleich.csv. Er berechnet keine Excel-Formeln. Abweichende Eingaben erfordern einen neuen protokollierten Abgleich. Bei bereits geöffneter Studie nach dem Import „Quellen erneut prüfen“ wählen. Diese Schaltfläche prüft die Dateien und lädt das Ergebnis neu. Es gibt keine laufende Synchronisierung mit Excel. Der Bericht Jahresvergleich.md neben der Studie dokumentiert die Annahmen und die Grenzen der Makroprüfung.


### Weitere Jahresläufe für Büro und Hotel

Der Vergleich mit `Beispiel/KlimaHaus-Kraft-Waerme.json` verwendet zwei neue Projekte aus dem Launcher 1.3.7 und das Modell mit geneigten Dächern. Die Jahresrechnung bezieht sich auf den synthetischen Standort Bozen. Mit `--calculate --save` wurden nach der Änderung der Geometrie auch die lokalen Stundenwerte erneuert. Die 1.033 Eingaben und 3.091 Vergleichswerte des Büros und die 1.320 Eingaben und 2.474 Vergleichswerte des Hotels stimmen mit den gespeicherten Excel-Mappen überein.

| Stundenrechnung abzüglich Excel in kWh | Oktober bis April, Heizen | Übrige Monate, Heizen | Heizen im Jahr | Mai bis September, Kühlen | Übrige Monate, Kühlen | Kühlen im Jahr |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Büro A | −396,68 | +3,74 | −392,94 | −239,06 | +237,76 | −1,30 |
| Hotel B | +750,26 | +293,30 | +1.043,56 | −1.075,62 | +0,05 | −1.075,57 |

Beide offiziellen XLSX-Dateien enthalten 16 Blätter. Der Launcher brauchte mehrere Exportversuche. Erfolgreiches Beenden des Hilfsprogramms allein garantiert keine Datei. Beim Hotel wurden die zwölf Bettenzahlen und alle Belegungsanteile einschließlich November mit 0 % kontrolliert. In beiden Exporten fehlt die für die PV-Prüfung benötigte bebaute Fläche. Die Zuordnung als identischer Beleg bleibt gesperrt. Die Jahreswerte stammen aus dem direkten Vergleich mit den registrierten XLSM-Dateien. Die [Nutzungsannahmen beider Rechenwege](KlimaHaus.md#nutzung-und-lüftung-vergleichen) stehen auch in der Berechnung.

Beim [Rückimport des Büros und Hotels](KlimaHaus.md#rückimport-von-büro-und-hotel-mit-kraft-wärme-kopplung) ändern sich 135 beziehungsweise 136 Eingabefelder. Im Büro weichen sieben Kostenwerte ab. Beim Hotel ändern sich acht Kostenwerte und die PV-Prüfung. Die Kontrolle anhand von 2.156 unabhängigen Neuberechnungswerten aus Excel bestätigt für jede Rechenstufe die lokalen Ergebnisse.

## Linux

Die Stundenrechnung und der Bereich **Auswertung → KlimaHaus** laufen auch unter Linux. Die Excel-Automatisierung bleibt auf Windows beschränkt. Für eine portable Auswertung nach dem Speichern der Launcher-Projekte auf Windows im App-Ordner ausführen.

```powershell
python ./KlimaHaus-Jahr.py ../../output/KlimaHaus-Jahr/Haus-am-Hof.kionovbp --portable
```

Der Schalter kopiert die gespeicherten XLSM-Dateien und die zugehörigen Launcher-Metadaten nach `Haus-am-Hof.klimahaus/ProCasaClima/A` und `B`. Diese Dateien können Projektinformationen enthalten. Für die Linux-Auswertung die Studie, ihren gleichnamigen .klimahaus-Ordner sowie Launcher-A und Launcher-B mit je Uebertragen.json zusammenhalten.

```sh
sh Linux/KlimaHaus.sh /pfad/zur/Haus-am-Hof.kionovbp
```


Ohne Pfadangabe öffnet das Skript die Beispielstudie aus output/KlimaHaus-Jahr im Arbeitsverzeichnis des Projekts. Linux prüft den kopierten Stand. Es besteht keine Verbindung zum Windows-Launcher. Nach Änderungen in Excel das Paket neu erstellen. Die Makros werden beim Lesen nicht ausgeführt.

## Lokale Monatsbilanz und Planableitung

Der ältere Monatsansatz arbeitet mit den Wetterdaten der Studie. Er ermöglicht eine Schätzung auch ohne lokale ProCasaClima-Vorlage. Für die Ergebnisprüfung nach 1.3.7 die Statik verwenden.

### Reproduzierbares Beispiel

Aus dem App-Ordner unter Windows mit der Jahresstudie aus dem Rust-Beispiel arbeiten. Unter Linux den Programmpfad durch `sh Linux/Start.sh` ersetzen. Die Zielpfade müssen neu sein.

```powershell
$jahr = "../../output/KlimaHaus-Jahr"
./KIONOV-buildingphysics.exe "$jahr/Haus-am-Hof.kionovbp" --kh-input Beispiel/KlimaHaus-Monatsbilanz.json --save "$jahr/Haus-am-Hof-Anlagen.kionovbp"
./KIONOV-buildingphysics.exe "$jahr/Haus-am-Hof-Anlagen.kionovbp" --kh-plans "$jahr/Pruefplaene" --de
python tests/check_klimahaus_plans.py "$jahr/Pruefplaene"
```

Der letzte Schritt benötigt PyMuPDF und ezdxf. Das Beispiel enthält erfundene Anlagenkennwerte und Kosten. Es dient ausschließlich der Funktionsprüfung. Das Ergänzen der Anlagen erzeugt einen neuen Projektstand. Die ursprüngliche Excel-Prüfsumme gilt weiterhin ausschließlich für die ursprüngliche Studie.


Die Planableitung und die Zuordnung der Unterlagen sind [im aktuellen Ablauf](KlimaHaus.md) beschrieben.

### Rechenweg und Grenzen

Die Monatsabschätzung benötigt ein vollständiges UTC-Wetterjahr einschließlich globaler, direkter und diffuser Strahlung. Sie summiert die nutzungsabhängigen internen Lasten und solaren Einträge je Stunde. Transmissions- und Lüftungswärmeverluste werden aus Leitwerten und Monatsmitteltemperaturen berechnet. Für die zeitliche Nutzbarkeit der Gewinne und Verluste wird eine vereinfachte Zeitkonstante mit 15 Stunden Bezugszeit verwendet. Das Modell benötigt einheitliche Solltemperaturen. Unbeheizte Nachbarzonen mit noch fehlender Temperaturkorrektur werden abgewiesen. Die statische Rechnung ersetzt weder die dynamische Stundenrechnung noch die Referenzklimarechnung.

Die optionale Eingabe `--kh-input` ist an Projektkennung und Variantenname gebunden. Version 1 nutzt zwölf Werte von Januar bis Dezember in kWh. Deckungsanteile, Wirkungsgrade und Raten sind Dezimalzahlen. Wirkungsgrade der Wärmepumpen entsprechen den monatlichen Leistungszahlen. Leistungen, Erzeugerkennfelder und anlagenspezifische Verluste werden hier noch nicht eigenständig dimensioniert. Ohne Brennstoffangabe nutzt der Erzeuger Strom. Strom, solare Warmwasserdeckung, begrenzter PV-Eigenverbrauch, Netzstrom, Primärenergie, Emissionen und Kosten werden getrennt bilanziert. Umweltwärme und anrechenbare Beiträge nach der offiziellen Methode sind nicht vollständig enthalten.

Für den Kapitalwert werden Investition, Zuschuss, jährliche Energiekostendifferenz, Preissteigerung, Wartung, Ersatzkosten und Abzinsung berücksichtigt. Die Amortisation bezeichnet den ersten nicht negativen kumulierten Barwert. Der Klassenvergleich setzt die gesondert ermittelte Referenzheizwärme voraus. Ohne diese Angabe wird keine Klasse aus der Standortheizwärme abgeleitet. Die ICC- und WKW-Prüfungen prüfen nur eingegebene Indizes. Die übrigen Nature-Nachweise sind offen.
