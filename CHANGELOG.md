# Änderungen

## 0.6.0

- **[Prüfstand](Buildingphysics-Rust/KlimaHaus.md#projektmappe-pläne-und-belege)** · Jede neue Projektmappe enthält eine lokale HTML-Übersicht. Sie führt von den Varianten zu Jahreswerten, Excel-Abgleich, Kosten, Wärmebrücken, Nachweisen und Plänen. Die App prüft die Dateien vor dem Öffnen.
- **[Bodenplatte F2 und Mobilität](Buildingphysics-Rust/KlimaHaus.md#bodenplatte-f2-und-mobilität-prüfen)** · Die App liest die bestätigten Felder der ersten Bodenplatte und die Stellplätze im Excel-Export mit 17 Blättern. Mit dem Original prüft sie vor und nach der Ergänzung 154 Ergebnisfelder je Variante. Der Windows-Test mit ProCasaClima 1.3.7 umfasst zwei neue Zielprojekte. Alle 308 Kennwerte und beide Stundenreihen blieben nach der Korrektur erhalten.
- **[Neubau und Sanierung](Buildingphysics-Rust/KlimaHaus.md#rechenbeispiele-und-prüfgrenzen)** · Am selben Gebäude lassen sich Nature, KlimaHaus R und die Kosten über 30 Jahre vergleichen. Die Nature-Blätter der F2-Studie verknüpfen die Fenster des Wohnraums und die Lüftung beider Geschosse mit dem Modell. Die Ansätze in App, PDF und CSV weisen die wirksamen Wärmebrücken der Statik und die Werte des Stundenmodells getrennt aus. Die Lüftungsstudie erkennt die beiden geprüften Gerätelisten vom 22.12. und 05.11.2026.
- **[Windows und Linux](Buildingphysics-Rust/KlimaHaus.md#projektmappe-pläne-und-belege)** · Beide Programme berechnen die Kantenlängen im geneigten Dachquerschnitt mit demselben Rechenweg. Der neue Vergleich zweier Projektmappen prüft auch die genaue Zahl der FEM-Iterationen.
- **[Bearbeitung in KIONOV.plan](Buildingphysics-Rust/KlimaHaus.md#plan-komponenten-bauen)** · Die optionalen Komponenten für Windows und Linux verwenden den öffentlichen PLAN-Quellstand. Ein Prüffall übernimmt Änderungen an Fenstern, Türen und einem Raum auf zwei Geschossen und weist veraltete oder vertauschte Arbeitskopien zurück. Die gemeinsame 3D-Ansicht zeigt Original und Berechnungsmodell.
- **[3D-Ansicht](Buildingphysics-Rust/Ansicht3D.md)** · Beim Öffnen des Berechnungsmodells blickst du auf die Fassade der gewählten Außenöffnung. Mit **F-21 zeigen** holst du das Beispiel nach dem Drehen oder Vergrößern wieder ins Bild.
- Der XLSX-Vergleich zeigt die [Auswirkung des Stundenklimas](Buildingphysics-Rust/KlimaHaus.md#stundenklima-beim-export-vergleichen) auf den lokalen Jahresbedarf, den PV-Eigenverbrauch, die Emissionen und die Gesamtkosten. Im Bericht bleiben die verglichenen Eingaben und die lokale Gegenrechnung getrennt.
- Die [Feldzuordnung vor dem Export](Buildingphysics-Rust/KlimaHaus.md#feldzuordnung-vor-dem-export) zeigt für Excel und Launcher die bekannten Zielzellen und offene Eingaben je Variante. Die App weist vor der Übergabe auf mögliche Kostenverluste hin und legt die Adressen als `XLSX-Zuordnung.csv` ab.
- Die Suchleiste nutzt bei wenig Platz einen kürzeren Hinweis auf Deutsch und Italienisch.
- Die 2D-Vorprüfung kennzeichnet einen Grenzwert als offen, wenn grobes und feines Netz zu unterschiedlichen Ergebnissen für die Einhaltung führen. Das gilt getrennt für die Mindesttemperatur und das Kriterium aus A.11. Die Ansicht, die CSV-Datei und der PDF-Bericht halten beide Fälle auseinander.
- **[Nature · Sockel und Einbau A.11](Buildingphysics-Rust/KlimaHaus.md#nature-mit-sockel-und-einbau)** ergänzt die Planungsstudien um eine Bodenplatte F2 mit Türschwelle, Auflagern und Fensteranschlüssen. In beiden Varianten bleiben alle 120 Wärmebrücken in der Rechnung. Der neue Test prüft die Eingabezeilen und die Zeichnungen gegen die berechneten Schnitte.
- Beim [Rückimport](Buildingphysics-Rust/KlimaHaus.md#stundenquelle-beim-rückimport-prüfen) zeigen App und PDF an, wenn beide Dateien die 8.760 Stunden der Vorlage verwenden. Das Prüfskript vergleicht mit `--template` und `--sources` auch die tatsächliche Stundenreihe mit der Vorlage oder der Stationsdatei.
- Unter **Öffnen → KlimaHaus-Beispiele → [Wetterjahr](Buildingphysics-Rust/KlimaHaus.md#wetterjahr-für-das-stundenmodell-wählen)** ein vollständiges UTC-Jahr aus einer CSV für Bozen wählen. Das separate Stundenmodell rechnet beide Varianten auch für Schaltjahre. Windows und Linux unterstützen dafür `--kh-weather-year JAHR CSV`. Die ProCasaClima-Station der Jahresbilanz bleibt unabhängig wählbar.
- **[ICC nach Produkt](Buildingphysics-Rust/KlimaHaus.md#icc-nach-produkt)** zeigt, welche Schichten und Öffnungen den Nature-Wert bestimmen. Herstellung und Ersatz sind getrennt ausgewiesen. PDF und CSV führen die Ergebnisse bis zur Mengenliste zurück. Die App prüft die Rechnung aus den Materialmengen gegen die Nature-Felder von ProCasaClima 1.3.7.

- **[IMPORTA mit Originalabgleich](Buildingphysics-Rust/KlimaHaus.md#ergebnis-von-importa-lesen)** zeigt unter Windows, ob die Klimastation neu geladen wurde. Die App listet leere Ergebnisse und Excel-Fehler getrennt auf. **Gespeicherten Import prüfen** vergleicht die drei Dateien nach dem Speichern in Excel. Ändert sich die Klimareihe beim Ergänzen von Texten, versucht die App auch in diesem Fall, die eigenen Ergänzungen zurückzunehmen.
- **[Excel-Abgleich unter Windows](Buildingphysics-Rust/KlimaHaus.md#excel-kopie-aus-der-app-prüfen)** funktioniert auch beim Start aus PowerShell 7. Die Jahresbilanz und der PDF-Bericht zeigen die Heizwärmeklasse direkt bei der Rechenklasse. Ein [Vergleich mit einem Messpunkt der Geräteliste](Buildingphysics-Rust/KlimaHaus.md#gerätepunkt-und-winterklasse-vergleichen) zeigt die Auswirkungen auf Heizwärme und Kühlung.
- **[Luftwechsel für Nature](Buildingphysics-Rust/KlimaHaus.md#nature-mit-mehr-zuluft-und-pv)** zeigt die fehlende Zuluft und öffnet die betroffene Lüftungsanlage. Eine Rechenprobe lässt sich als Entwurf einsetzen. Die fünfte Planungsstudie verbindet Lüftung, PV-Fläche und monatliche Kühlleistung. Sie erfasst auch die Mehrkosten des zusätzlichen Moduls.

- **Kühlleistung im Monatsmodell** zeigt in der App, im PDF und in der CSV, wie ProCasaClima die monatlich verfügbare Kälte begrenzt. Bei einer elektrischen Kältemaschine mit Fehlmenge zeigt die Ansicht eine separate Rechenprobe für die Leistung J42. Die Eingaben bleiben unverändert.

- **Nachtlüftung und Verschattung** können in der Stundenrechnung unabhängig voneinander auf Mai bis September begrenzt werden. Der [Vergleich der Nutzungsprofile](Buildingphysics-Rust/KlimaHaus.md#sommerbetrieb-im-stundenmodell) zeigt die betroffenen Zonen auch im PDF und in der Raumtabelle. Bestehende Studien behalten den ganzjährigen Betrieb.

- **Planungsstudien** öffnen sechs Variantenpaare für Außenmaße, Entwurf, Fachplanung, Nature, Anlagentechnik und Einbau direkt in der App. Die Ökobilanz und die Wasserberechnung verwenden gekennzeichnete Beispielannahmen.
- **Stundenklima** berücksichtigt eine lokale Stationsdatei und die Höhenkorrektur unter Windows und Linux. Jahresbericht und Excel-Abgleich weisen die Herkunft der Werte aus. Die Jahresbilanz verlinkt auf den betroffenen Kühlmonat und die Nature-Punkte.
- **IMPORTA mit Originalabgleich** prüft unter Windows neben den Texten auch Temperatur und Feuchte aller 8.760 Stunden. Die Empfangsprojekte für den Entwurf stimmten nach dem Abgleich und Speichern in allen geprüften Eingaben und Formelwerten mit den Originalen überein.

- **Zwei Rückimporte vergleichen** zeigt für zwei Varianten oder zwei Importe desselben Originals, welche Eingaben und Ergebnisse sich nach der Übergabe an ProCasaClima 1.3.7 geändert haben. Die Zellensuche verfolgt den Weg vom Original über die XLSX bis zum importierten Projekt.
- **Wirtschaftlichkeit** prüft 20 gemeinsame Kostenansätze und warnt, wenn sich die Reihenfolge der Gesamtkosten nach dem Import umkehrt. Der Vergleich unterscheidet lokal nachgerechnete Ergebnisse von gespeicherten Excel-Werten und Fehlern.
- **Lokale Probe** zeigt schrittweise, welche Unterschiede nach der Ergänzung belegter Werte bleiben. Beim Excel-Export mit 17 Blättern umfasst das die Kosten, die PV-Bezugsfläche und die öffentliche Nutzung. Die Probe ändert keine Datei in Excel.
- **Übergabe unter Windows** lässt Excel nach der Eingabe das ganze Projekt neu berechnen. Dafür muss das Projekt allein in seiner Excel-Instanz geöffnet sein. Der Benutzer prüft und speichert die Mappe weiterhin selbst.
- **Excel-Export** verwendet den sichtbaren Befehl „Esporta“ im Menüband von ProCasaClima 2022, wenn der Reiter im geprüften Projekt geöffnet ist. Die App erklärt, wo die erzeugte XLSX liegt.
- **Prüfberichte** lassen sich auf Windows und Linux aus der Oberfläche oder über die Kommandozeile als PDF, CSV und JSON mit zwei Einzelberichten speichern. [Anleitung und Beispiel](Buildingphysics-Rust/KlimaHaus.md#zwei-rückimporte-vergleichen)

## 0.6.0-alpha.12 · Erster öffentlicher Vorabrelease

Das Beispiel „Haus am Hof“ verbindet ein Gebäudemodell mit zwei Varianten. Änderungen an Bauteilen, Anschlussdetails und Nutzung lassen sich am selben Modell vergleichen. Die Oberfläche steht auf Deutsch und Italienisch zur Verfügung.

### In dieser Ausgabe

- **Gebäude und Bauteile** mit editierbaren Aufbauten, Flächen, Zonen und einem gemeinsamen Bauteilkatalog.
- **Bauphysik** mit Wärmeschutz, Wärmebrücken, Feuchtetransport, Glaserdiagramm, Energie, Raumklima, Tageslicht und Akustik. Der eingebettete Solver 64 rechnet in einem eigenen Prozess.
- **KlimaHaus** mit lokaler statischer Auswertung für die Vorlage 1.3.7, Variantenvergleich und getrenntem Stundenmodell. Eine eigene lizenzierte Vorlage ist für die statische Auswertung erforderlich.
- **Dateivergleich** mit getrennter Prüfung von Original, Excel-Austauschdatei und zurückgelesener Projektmappe. Bei dynamischen Formeln unterscheidet die App die Ursprungsformel von fehlenden oder zusätzlichen Ausgabewerten.
- **Pläne** mit abgeleiteten Ansichten und Anschlussdetails in PDF und DXF. Native KIONOV.plan-Dateien erfordern separate Werkzeuge.
- **Entwicklung** mit getrennten Builds für Windows und Linux, reproduzierbaren Beispielen, Quellenhinweisen und einem Leitfaden für Beiträge.

### Grenzen und Voraussetzungen

Die Beispiele enthalten Annahmen und dienen zur technischen Prüfung. Die App hat keine Nachweisfreigabe. Die dynamische Simulation von ProCasaClima ist ausgenommen. Für den offiziellen Excel-Export ist Windows mit einer gesonderten Installation erforderlich. Prüfe nach dem Rückimport insbesondere Kostenangaben, Systemdaten und Bezugsflächen.

Die Pakete enthalten die Desktop-App, den eingebetteten Rechenkern, Beispiele und Dokumentation. KIONOV.plan und fremde Installationsprogramme gehören nicht zum Lieferumfang. Die portable Linux-Ausgabe setzt eine lokale X11- oder XWayland-Sitzung voraus.

[Downloads und Start](README.md) · [Verfahren](Buildingphysics-Rust/Verfahren.md) · [Prüfdaten](Buildingphysics-Rust/Validierung/README.md) · [Lizenzen](THIRD_PARTY_NOTICES.md)
