# KIONOV.buildingphysics

[PLAN-Original und Berechnungsmodell in 3D vergleichen](Ansicht3D.md)

[Downloads und Prüfsummen](../README.md#fertige-downloads) · [Lizenzen](../THIRD_PARTY_NOTICES.md) · [Mitentwickeln](../CONTRIBUTING.md) · [Italiano](Leggimi.md)

Die folgenden Starter setzen eine gebaute Anwendung voraus. Die öffentlichen Pakete enthalten die Desktop-App, den eingebetteten Solver und die Beispiele. Für native Projekte von KIONOV.plan sind separate Programme nötig. Für die offizielle Übergabe benötigst du ProCasaClima und Excel unter Windows.

[KlimaHaus unter Windows und Linux](KlimaHaus.md) · **Auswertung → KlimaHaus → Statik** öffnet die lokale Berechnung für ProCasaClima 1.3.7. [Haus am Hof öffnen](KlimaHaus.cmd), die [Seehöhe und die Höhendifferenz](KlimaHaus.md#bezugshöhe-und-seehöhe) prüfen, Varianten vergleichen und unter **Pläne** vom Grundriss zum Anschlussdetail wechseln. PDF, DXF und bearbeitbare Ansichten für KIONOV.plan stehen direkt dort zur Verfügung. Unter **Vergleich → Ansätze** lassen sich die statische Nutzung und die täglichen Raumprofile der Stundenrechnung gegenüberstellen. Eine [gespeicherte XLSM](KlimaHaus.md#gespeicherte-xlsm-nachrechnen) lässt sich auf beiden Systemen ohne Excel und ohne Zuordnung zu einer Variante nachrechnen. Das registrierte Excel-Projekt dient dem offiziellen Export unter Windows. [XLSX mit Projektstand vergleichen](KlimaHaus.md#xlsx-vor-der-zuordnung-prüfen) prüft den Export unter Windows und Linux, bevor er dem Antrag oder Endstand zugeordnet wird. Die [Probe nach dem Rückimport](KlimaHaus.md#fernwärme-und-direktstrom-nach-dem-import) zeigt auch, wie sich verlorene Angaben zu Fernwärme und öffentlicher Nutzung auf die Rechnung auswirken.

**0.6.0** · In der [Projektmappe](KlimaHaus.md#projektmappe-pläne-und-belege) führt **Prüfstand öffnen** vom Variantenvergleich zur Berechnung, zu den Plänen und zu offenen Nachweisen. Der [Abgleich für Bodenplatte F2 und Mobilität](KlimaHaus.md#bodenplatte-f2-und-mobilität-prüfen) prüft in Excel und KIONOV denselben Projektstand. Unter **KlimaHaus → Statik → Rückimport prüfen** lassen sich [zwei Rückimporte vergleichen](KlimaHaus.md#zwei-rückimporte-vergleichen). Bei fehlenden Kosten oder geänderten Kennwerten zeigen die Eingaben, wie sich ein Wert zwischen Original, exportierter XLSX und importiertem Projekt verändert.

Über **KlimaHaus → Jahresbilanz → Ungedeckter Kühlbedarf** kannst du [Leistung und Stunden im Monatsmodell nachprüfen](KlimaHaus.md#monatliche-kühlleistung-nachprüfen). Die Rechenprobe bei einer elektrischen Kältemaschine lässt den Entwurf unverändert.

Unter **Öffnen → KlimaHaus-Beispiele → Planungsstudien** gibt es eine [Nature-Studie zu PV, Lüftung und Kühlung](KlimaHaus.md#nature-mit-mehr-zuluft-und-pv). In der Jahresbilanz führt **Prüfpunkte → Luftwechsel · Gerät 1** zur Luftmenge. Du kannst einen Wert als Entwurf einsetzen und die Bilanz nach dem Übernehmen neu berechnen. Die Jahresbilanz und der PDF-Bericht zeigen die [Heizwärmeklasse und die Rechenklasse](KlimaHaus.md#gerätepunkt-und-winterklasse-vergleichen) gemeinsam. **A · Winter B** kennzeichnet die abweichende Heizwärmeklasse B.

In [Nature · Sockel und Einbau A.11](KlimaHaus.md#nature-mit-sockel-und-einbau) zeigt **Wärmebrücken**, welche der 120 Anschlüsse in die Jahresbilanz eingehen. Alle erhalten zunächst den Ersatzwert von 1 W/(mK). Die Temperaturprüfung der Schnitte bleibt eine Vorprüfung. Mit `--kh-nature-details-example` kannst du die Studie unter Windows und Linux aus dem Bauteilbeispiel erzeugen.

Mit **Öffnen → KlimaHaus-Beispiele → Wetterjahr** kannst du für das [separate Stundenmodell](KlimaHaus.md#wetterjahr-für-das-stundenmodell-wählen) eine eigene Wetter-CSV für Bozen prüfen. Wähle ein vollständiges UTC-Jahr und anschließend das Beispiel. Beide Varianten verwenden die ausgewählten 8.760 oder 8.784 Stunden. Die ProCasaClima-Station der Jahresbilanz bleibt unabhängig davon wählbar.

Unter **KlimaHaus → Statik → ProCasaClima und XLSX → [Feldzuordnung anzeigen](KlimaHaus.md#feldzuordnung-vor-dem-export)** siehst du, welche Eingaben sich vor dem Export einer Zielzelle zuordnen lassen. Die Vorschau unterscheidet Excel mit 17 Blättern und den Launcher mit 16 Blättern. Bei Kostenangaben verwende in Excel **ESPORTA** und im neuen, leeren Projekt in Excel **IMPORTA**. Bewahre die ursprüngliche XLSM zum Vergleich auf.

Nach **Export prüfen** zeigt [Stundenklima vergleichen](KlimaHaus.md#stundenklima-beim-export-vergleichen) für Projekte mit Station, wie sich die Jahreswerte gegenüber den Stunden der Vorlage ändern. Die XLSX belegt das Stundenklima nicht. Zum Prüfen aller 8.760 Stunden die gespeicherten XLSM-Dateien vor und nach dem Import vergleichen.

Unter Windows kannst du in **KlimaHaus → Statik → Excel-Abgleich** die [Excel-Kopie berechnen](KlimaHaus.md#excel-kopie-aus-der-app-prüfen), auch wenn du die App aus PowerShell 7 startest. Die Kontrollrechnung erfordert Excel und ProCasaClima 1.3.7. Die Kopie wird mit deaktivierten Makros berechnet.

Nach [IMPORTA mit Originalabgleich](KlimaHaus.md#ergebnis-von-importa-lesen) zeigt **Stundenklima**, ob ProCasaClima die Station neu geladen hat. Die 154 Ergebnisfelder sind nach vorhandenen Werten, leeren Ergebnissen und Excel-Fehlern aufgeschlüsselt. Unter **Betroffene Zellen** stehen die Zelladressen. Prüfe und speichere das Zielprojekt in Excel am selben Ort. Mit **Gespeicherten Import prüfen** vergleichst du alle drei Dateien ohne erneute Auswahl. Im Bericht kennzeichnet **Keine Stationsdatei geprüft** eine Übereinstimmung mit den Klimawerten der Vorlage. Mit der [Quellenprüfung](KlimaHaus.md#stundenquelle-beim-rückimport-prüfen) kannst du beide Varianten gegen die Vorlage oder die angegebene Stationsdatei prüfen.

Welche Bauteile tragen am meisten zum ICC bei? Unter **KlimaHaus → Statik → Jahresbilanz → Ökobilanz im Detail → [ICC nach Produkt](KlimaHaus.md#icc-nach-produkt)** siehst du die Produktbeiträge über 100 Jahre. Öffne ein Produkt und anschließend eine Schicht, um Menge, Austausch und Quelle zu prüfen.

Im Entwicklungsstand unter **Räume und Zonen → Eigenschaften** kannst du für das Stundenmodell die [Monate für Verschattung und Nachtlüftung](KlimaHaus.md#sommerbetrieb-im-stundenmodell) einstellen. **KlimaHaus → Vergleich → Ansätze** zeigt die Zahl der betroffenen Zonen.

Unter **KlimaHaus → Pläne → Flächen** zeigen die [Volumenblätter](KlimaHaus.md#volumen-und-geneigte-dachflächen-nachrechnen) je Geschoss das Höhenprofil, die Teilkörper und die geneigten Dachflächen. Der [Hüllflächenvergleich](KlimaHaus.md#hüllflächen-bis-zur-eingabezeile-verfolgen) führt bis zur Eingabezeile der Berechnung.

**Alpha 12** · [Einbaudetails und Dreijahrestest](Beispiel/Details12/README.md) · Start mit `Einbaudetails.cmd` oder `sh Linux/Einbaudetails.sh`.

[120 Anschlüsse starten](Alle-Anschluesse.cmd) · [Prüfung und Grenzen](Beispiel/Details11/README.md) · [Herstellerdaten](fixtures/Produkte.json)

[Fenster und Sockel](Fenster-Sockel.cmd) · [Balkon](Balkon.cmd) · [Tampere](fixtures/Tampere/README.md)

[Anschlussfeuchte öffnen](Anschlussfeuchte.cmd) · [Planverknüpfung, Ergebnisse und Grenzen](Anschlussfeuchte.md)

[Hygrothermik starten](Hygrothermik.cmd) · [Solver 64 und Rechenweg](Hygro3D.md) · [Wärmebrücken](Anschluesse.md)

**[Beispiel mit mehreren Wandtypen öffnen](Bauteile.cmd)** · [Plan und Bauphysik zusammen starten](Plan-und-Bauphysik.cmd) · [Ansichten der Bibliothek](Einblick.html#Bauteilliste) · [Materialien und Bauteile](../Bibliothek/Bibliothek.md) · [Prüfung der Bibliothek](Bauteile-Abnahme.md)

[Bauteile ansehen](Einblick.html#Bauteilliste) · [Bilanz und Aufbauten als PDF](Beispiel/Bauteile/Deutsch/Arbeitsbericht-DE.pdf) · [Alle Schichten](Beispiel/Bauteile/Deutsch/Schichten-DE.csv) · [Akustikbänder](Beispiel/Bauteile/Deutsch/Schallwerte-DE.csv)

**Bauteile → Bibliothek öffnen** zeigt die Aufbauten jeder Wand, Geschossdecke, Dachfläche, Bodenplatte, Tür und jedes Fensters. In B über **Zuordnen → Übernehmen** einzelne Bauteile oder eine Gruppe ändern. **Schallwerte** vergleicht die sieben Oktaven. Unter **Wärmeschutz → Gebäudehülle** steht die Bilanz des ganzen Gebäudes, unter **Wand im Detail** das gewählte Profil. Das Beispiel umfasst 60 Zuordnungen je Variante. Die Werte sind synthetisch. Unter Linux im Paket `sh Bauteile.sh` starten.

[KIONOV.plan](Gemeinsames-Modell.md) · Unter Windows die gespeicherte .kplan-Datei auf Plan-Suedtirol.cmd ziehen und als .kionovbp speichern. Diese Studie wieder öffnen. Gespeicherte Planänderungen werden übernommen. Unter Linux mit installiertem Planleser `sh Plan-Suedtirol.sh Haus.kplan` aufrufen. Ohne Planleser die aktualisierte .bp-plan.json öffnen. Unter **Pläne → Geschossplan prüfen** lassen sich auf beiden Systemen Decken und Treppen aus der passenden gespeicherten .kplan übernehmen. Ein einfacher JSON-Export bleibt eine Momentaufnahme. Bei Konflikten den Prüfstand öffnen und betroffene Berechnungen nach der Klärung neu starten.


[Fachprüfung und Plan-Anbindung](Fachpruefung-Alpha3.md) · [Südtirol](Suedtirol-IT-BZ.md) · [Plan-Import für Südtirol](Plan-Suedtirol.cmd)

Lokale Rust-Anwendung für Bauphysik · **0.6.0** · Deutsch und Italienisch

[Windows herunterladen](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0/KIONOV.buildingphysics-0.6.0-Windows-x86_64.zip) · [Windows ohne OpenGL](Grafik-ohne-OpenGL.cmd) · [Linux](Linux/Start.sh) · [Italiano](Leggimi.md) · [Aktuelle Ansichten](Einblick.html)

**Direkt in das gerechnete Beispiel** · [Beispiel-Start.cmd](Beispiel-Start.cmd) öffnet Haus am Hof mit beiden Hygro3D-Ergebnissen. In der Variante B die **Hygrothermik** wählen. Über die räumliche Ansicht oder einen Schnitt lassen sich Temperatur und Feuchte am gewählten Zeitpunkt ablesen.

[Prüfbericht zu Oberfläche und Rechenverfahren](Abnahme-Alpha2.md)

## Windows und Linux

Das Windows-Programm enthält das K mit blauem Thermometer als Ressource in 18 Größen aus `assets/Icon.ico`. Beide Fensterpfade verwenden die transparente 512-Pixel-Datei `assets/Icon.png`. Nach dem Build prüft `python tests/check_windows_icon.py KIONOV-buildingphysics.exe` die eingebetteten Bilder über den Windows-Ressourcenlader.

Im entpackten Windows-Ordner erstellt `.\Verknuepfungen.ps1` in PowerShell die Einträge auf Desktop und im Startmenü für den aktuellen Benutzer. Mit `-Shortcut` lässt sich gezielt eine bestehende Projektverknüpfung zur selben EXE aktualisieren. Die Argumente bleiben erhalten.

| System | Start | Download |
| --- | --- | --- |
| Windows x86-64 | `KIONOV-buildingphysics.exe` oder [Beispiel](Beispiel-Start.cmd) | [Windows-ZIP](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0/KIONOV.buildingphysics-0.6.0-Windows-x86_64.zip) |
| Linux x86-64 mit X11 oder Xwayland | Im entpackten Paket `sh Start.sh` oder `sh Beispiel.sh` | [Linux-Archiv](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0/KIONOV.buildingphysics-0.6.0-Linux-x86_64.tar.gz) |

Die Pakete sind für lokale Tests vorgesehen. Jeweils vollständig in einen beschreibbaren Ordner entpacken. Eine Installation ist dafür nicht nötig. Beide enthalten das Beispiel und die zweisprachigen Ansichten. Solver 64 ist in beiden Anwendungen enthalten. Aus dem Quellordner unter Linux zuerst `chmod +x Linux/KIONOV-buildingphysics` und dann `sh Linux/Start.sh` ausführen. Für die portable Fassung muss ein lokaler X11-Socket erreichbar sein. Die Tests mit dem Grat-Abbild fanden in einer eigenen Sitzung statt.

Die [Vorschau](Einblick.html) enthält 59 Aufnahmen je Sprache, darunter [Grundriss](Einblick.html#KH-Grundriss), [Schnitt](Einblick.html#KH-Schnitt) und [Fassade](Einblick.html#KH-Fassade). Die Pfeiltasten wechseln das Bild. DE und IT wechseln auch die eingebetteten Ansichten. Die Originalgröße öffnet sich per Klick. Die Werte lassen sich im Rust-Programm bearbeiten.

## In fünf Minuten ausprobieren

1. **KIONOV-buildingphysics.exe** per Doppelklick öffnen. Die Anwendung startet mit dem Muster **Haus am Hof**. Sie benötigt unter Windows keine Rust-Installation. Falls der Grafiktreiber nicht mitspielt, **Grafik-ohne-OpenGL.cmd** im selben Ordner öffnen.
2. **Gebäude** zeigt das räumliche Modell. Mit der Maus drehen, mit dem Rad zoomen, doppelt klicken zum Einpassen. Unten zwischen Modell, Grundriss und Zonen wechseln. Die Suche mit **Strg+K** findet unter anderem „F-21“, „Tageslicht“ und „Acustica“.
3. **A** enthält die unveränderte Referenz. In **B** das Stiftsymbol für F-21 wählen. Der vorbereitete Entwurf hat 2,20 m Fensterbreite statt 2,00 m. Die Öffnung wächst von 3,00 auf 3,30 m². Die verbleibende Fläche der Außenwand W-05 sinkt von 22,80 auf 22,50 m². Unter **Varianten** einen weiteren Entwurf für einen eigenen Versuch duplizieren. B unterscheidet sich auch bei Verglasung, Verschattung und weiteren Annahmen.
4. Über **Materialien** den Wandaufbau und seine Feuchtekennlinien prüfen. Unter **Wetter und Klima** die Stundenwerte und die Fassadenbelastung ansehen. **Wärmebrücken** enthält Schnitte und das 3D-Netz. Die Auswahl eines Messpunkts zeigt seinen Wert. Für die instationären Felder **Hygrothermik** öffnen.
5. **Energie**, **Raumklima**, **Tageslicht** und **Akustik** führen zu den Fachansichten. Bei Licht und Schall den jeweiligen Raum auswählen. In Akustik zwischen Raum, Luftschall, Trittschall, Anlagen, Außenlärm und Fenstern wechseln. Bei Raumakustik zeigen „Schallwege“ die Quelle, den Empfänger und frühe Reflexionen.
6. Über **Prüfstand** Eingaben und Rechenstände prüfen. In **Varianten** die internen Verfahren neu berechnen. **Bericht** erzeugt PDF, CSV und JSON in der gewählten Sprache. Für jede Ausgabe einen neuen Ordner verwenden. Mit **Strg+S** als eigene `.kionovbp`-Datei speichern. Ein Export ersetzt das Speichern des Projekts nicht.

Der normale Programmstart ruft Hygro3D nicht auf. Um bereits gerechnete Entwicklungsergebnisse anzusehen, über **Öffnen** das [Beispiel mit 2D- und 3D-Feuchtelauf](Beispiel/Haus-am-Hof.kionovbp) wählen. Die Datei enthält die Daten beider Varianten. Die [deutsche](Beispiel/Deutsch/Arbeitsbericht-DE.pdf) und die [italienische Beispielausgabe](Beispiel/Italiano/Relazione-IT.pdf) zeigen denselben fachlichen Stand.

## Eigener Arbeitsstand

**Strg+N** legt ein Projekt als Gebäude oder Einzelbauteil an. Für ein Gebäude gelten die Maße pro Raum. Nebeneinanderliegende Räume und Geschosse erhalten gemeinsame Trennflächen. Alternativ über **Strg+O** eine lokale Analysedatei aus KIONOV.plan oder eine frühere unterstützte Pilotdatei auswählen. Mit KIONOV-PlanReader liest die App auf beiden Plattformen auch eine gespeicherte .kplan. Ansonsten eine Projektion .bp-plan.json oder den Analyseexport `KIONOV.plan Studie 1` öffnen. Für die Übernahme braucht der Grundriss zugeordnete Räume und eine auswertbare Hülle.

- **Bauteile und Gebäude** bieten Auswahl und Bearbeitung. Eine Außenwand anklicken und „Fenster einsetzen“ wählen. Der Abstand bezieht sich auf den im Dialog angegebenen Startpunkt des Wandabschnitts. Bei unzulässigen Maßen oder Überschneidungen bleibt der bisherige Stand bestehen.
- **Materialien** zeigt die ausgewählte Außenwand von außen nach innen. Bei Zuordnungen die Bauteilbibliothek öffnen und eine eigene Fassung anlegen. Beim freien Profil ersetzt ein Material die Stoffwerte einer einzelnen Schicht und behält ihre Dicke. Bei manuell geänderten Stoffwerten ist die zugehörige Feuchtekurve erneut zu prüfen. Optional steuert die innerste Schicht auch die Lichtreflexion und die Schallabsorption der Wandflächen.
- **Räume und Zonen** enthält gemeinsame oder individuelle Nutzungsprofile. **Standort und Nutzung** legt Land, Gebiet, Ort, Koordinaten, Nordrichtung, Nutzungsart, Vorhaben und Stichtag fest. Den Standort übernehmen und die Wetterzuordnung prüfen. Ein Wechsel der Sprache ändert das Land nicht.
- **Wetter und Klima** liest eine lokale CSV mit stündlichen UTC-Endzeitpunkten. Nach dem Import bewusst dem Ort zuordnen. [Wettervorlage](fixtures/Bozen-24h.csv) und [Vorlage für Oktavdaten](fixtures/Pruefdaten-Akustik.csv) dienen als Formatbeispiele. Bozen ist nur der Ort der verfügbaren kurzen Wetterprobe. DE, AT und IT sind gleichrangige Arbeitsbereiche.
- **Varianten** kann den gewählten Entwurf als Ausgangsstand eines neuen Projekts übernehmen. Der bisherige Projektstand bleibt in seiner eigenen Datei erhalten. Eigene Entwürfe vorher speichern.
- **Hygrothermik** startet Solver 64 in einem eigenen lokalen Prozess. Die Eingaben und Ergebnisse liegen in einem neuen Laufordner. Die App kann nur ihren eigenen gestarteten Lauf abbrechen. Ein importiertes Ergebnisarchiv bleibt getrennt.

Das Symbol links oben klappt das Menü ein und aus. Bei kleinen Fenstern zwischen Arbeitsfläche und Eigenschaften wechseln. **F1** zeigt Hilfe, Quellen und die Einstellung für reduzierte Bewegung. **Esc** schließt einen Dialog. Die Schaltflächen **DE** und **IT** wechseln die Sprache.

## Status und Grenzen

Die App berechnet mit den lokal hinterlegten Verfahren und den gewählten Eingaben. Das Muster enthält angenommene Material-, Nutzungs- und Produktdaten. Seine Wetterreihe deckt 24 Stunden ab. Es gibt keine Hochrechnung zum Jahresbedarf. Ein aktueller Lauf sagt aus, dass seine Eingaben zum Projekt passen. Die fachliche Validierung und die Freigabe formeller Nachweise stehen aus.

Unter **Nachweise** sind für Deutschland, Österreich und Italien je 13 Themen erfasst. Quellen, Ausgaben, Abschnitte und Fragen können dokumentiert werden. Alle 39 Zuordnungen sind fachlich offen. Eine neue Quelle oder ein ausgefülltes Formular erteilt keine Freigabe. Die Ausgabe ist ein Arbeitsbericht.

[Verfahren und Grenzen](Verfahren.md) · [Prüfungen](Pruefung.md) · [Lokaler Aufbau und Integration](Architektur.md) · [Bauen und Startoptionen](Entwicklung.md) · [Übernahme nach der Validierung](Freigabe.md)
