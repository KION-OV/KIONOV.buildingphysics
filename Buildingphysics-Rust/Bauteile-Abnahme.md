# Gemeinsame Bauteile im Gebäude

> Dieser Bericht dokumentiert einen früheren Testlauf. Pfade unter `Testlaeufe/` verweisen auf lokale Protokolle und Bilder. Die [Anleitung zum Nachprüfen](../CONTRIBUTING.md) beschreibt die Tests im aktuellen Quellstand.

**Lokaler Prüfstand vom 13. Dezember 2026** · KIONOV.buildingphysics 0.6.0-alpha.6 · KIONOV.plan 0.9.9 mit Bauteilbibliothek

[Beispiel öffnen](Bauteile.cmd) · [Beide Apps öffnen](Plan-und-Bauphysik.cmd) · [Ansichten](Einblick.html#Bauteilliste) · [Bibliothek](../Bibliothek/Bibliothek.md) · [Anbindung](Gemeinsames-Modell.md)

## Eine Wand ändern und die Bilanz prüfen

1. Im [vorberechneten Haus](Beispiel/Bauteile.kionovbp) unter **Bauteile → Wände** die Variante B und W-01 auswählen. W-01 gehört zum Arbeitszimmer und zum Bad. Sie steht einmal mit 24 m² in der Bilanz. W-02 hat einen anderen Aufbau.
2. Unter **Bibliothek öffnen** den Eintrag AW01 statt AW05 wählen. Nur W-01 auswählen. **Zuordnen** zeigt den Entwurf, **Übernehmen** ändert B. Für die gemeinsame Planung den entsprechenden Schritt in Plan vornehmen und dort speichern.
3. **Wärmeschutz → Gebäudehülle** neu berechnen. A bleibt im Beispiel die Referenz. Die Summe berücksichtigt die Nettowandflächen, Öffnungen und äußeren horizontalen Flächen. Der mittlere Wand-U-Wert ist nach den opaken Nettoflächen gewichtet. Die Wand im Detail steuert dagegen das Schichtprofil. Ein reiner Detailwechsel ändert die Gesamtbilanz nicht.
4. Über **Bauteile → Schallwerte** das Band auswählen und Quelle sowie Seiten kontrollieren. Für AW05 ist kein Schalldämmmaß hinterlegt. Deshalb zeigt die App dort einen Strich. Für F-18 und F-19 ist FE01 gewählt. Bei 2,15 m und 0,80 m Breite sowie jeweils 1,50 m Höhe ergeben sich im Beispiel unterschiedliche Uw-Werte von rund 0,777 bzw. 0,879 W/(m²K).
5. Bei mehreren Teilflächen **Passende Maße**, **Gleiches Geschoss**, **Gleicher Aufbau** oder die einzelnen Kästchen verwenden. Nach einem Typwechsel im Plan zuerst kontrollieren, welche Wand, Öffnung oder Raumgrenze betroffen ist. Abhängige Ergebnisse erneut berechnen. Die Studie lässt sich unter einem eigenen Namen speichern.

Für den Einzeltausch im Beispiel ergibt sich aus der unabhängig gerechneten Differenz **24 × (0,197432 − 0,137486) = 1,4387 W/K**. Erwartet werden somit **105,98 W/K** und ein mittleres Wand-U von **0,199 W/(m²K)** anstelle von 104,54 W/K und 0,191 W/(m²K). Die 183,4575 m² Nettowandfläche bleiben gleich. Die reale Auswahl in Windows (`Testlaeufe/Wandwechsel6m/Entwurf.png`) und das Ergebnis in der geöffneten App (`Testlaeufe/Wandwechsel6m/Rechnung.png`) bestätigen die Änderung. Diese Arbeitskopie wurde verworfen, das mitgelieferte Haus beginnt weiterhin mit AW05.

## Zwei verschiedene Beispiele

Die frei bearbeitbare [Studie](Beispiel/Bauteile.kionovbp) hat neun Räume. Je Variante sind zwölf Außenwände, elf Innenwände, fünf Geschossdecken, vier Dachflächen, fünf Bodenflächen, 15 Fenster und acht Türen zugeordnet. In B kommen AW01, AW02, AW03 und AW05 nebeneinander vor. Für B enthalten die Berichte 60 Bauteile, 58 Materialanteile der einzelnen Typen und 98 Oktavzeilen für 14 verwendete Aufbauten. Ohne Messwerte bleiben Tabellenfelder leer.

| Studie | Mittleres U der Außenwände in W/(m²K) | H der Hülle in W/K |
|---|---:|---:|
| A | 0,192773 | 104,317256 |
| B | 0,191105 | 104,542916 |

[Arbeitsbericht](Beispiel/Bauteile/Deutsch/Arbeitsbericht-DE.pdf) · [Bauteile](Beispiel/Bauteile/Deutsch/Bauteile-DE.csv) · [Schichten](Beispiel/Bauteile/Deutsch/Schichten-DE.csv) · [Schallwerte](Beispiel/Bauteile/Deutsch/Schallwerte-DE.csv) · [Typen zum Einlesen](Beispiel/Bauteile/Deutsch/Bauteilbibliothek.json) · [Relazione](Beispiel/Bauteile/Italiano/Relazione-IT.pdf)

Der verknüpfte Testplan `Beispiel/Plan/Bauteile.kplan` hat eine eigene Änderungshistorie. Für diesen gesonderten Integrationstest werden der Testplan und KIONOV.plan lokal bereitgestellt. Öffentlich verfügbar ist die [Studie mit Bauteilen](Beispiel/Bauteile.kionovbp). Der Windows-Starter legt eine lokale Arbeitskopie an. In diesem Versuch ändern sich zwischen den gespeicherten Ständen W-01, W-02, ein Fenster, die Geschossdecken und das Dach. Die beim Speichern übernommenen 60 Zuordnungen führen zu 37 Außenpositionen in der Hüllbilanz. Eine unabhängige Flächen- und Widerstandsrechnung in [Python](tests/components_windows.py) prüft beide Programme. Zwischen Plan, Bauphysik und der Vergleichsrechnung gilt eine absolute Toleranz von 0,00000001 für U und H.

| Stand | Mittleres U der Außenwände in W/(m²K) | H der Hülle in W/K |
|---|---:|---:|
| [Plan 1](Beispiel/Plan/Stand-1.bp-plan.json) | 0,174917 | 101,627749 |
| [Plan 2](Beispiel/Plan/Stand-2.bp-plan.json) | 0,180269 | 102,897126 |

## Vom gezeichneten Bauteil bis zum Rechenergebnis

Beim Test des gemeinsamen Starters im entpackten Windows-Paket war die obere Wand im Grundriss (`Testlaeufe/Startplan6n/Plan.png`) zuerst dem Typ AW03 (`Testlaeufe/Startplan6n/Bauphysik.png`) zugeordnet. In Plan wurde diese Wand markiert und über **Modell → Bauteilbibliothek** auf AW02 (`Testlaeufe/Startplan6n/Auswahl.png`) umgestellt. Nach dem Speichern änderte sich der Stand in der laufenden Bauphysik von 2 auf 3 (`Testlaeufe/Startplan6n/Planstand-3.png`). Die neue Bilanz (`Testlaeufe/Startplan6n/Bilanz-3.png`) ergibt 100,71 W/K. Beim Einlesen der gespeicherten Arbeitskopie (`Testlaeufe/Startplan6n/Auswertung3.json`) waren die Geometrie und die anderen 59 Zuordnungen unverändert. Der zweite Start auf Italienisch (`Testlaeufe/Wiederstart6/Italiano.png`) öffnete dieselbe Arbeitskopie mit W-01 in AW02. Die Dateiprüfung (`Testlaeufe/Wiederstart6/Ergebnis.txt`) bestätigt den unveränderten Stand 3 und die geschützte Vorlage.

## Technische Prüfung

- 81 Rust-Tests (`Testlaeufe/Full6n.log`) mit den separat markierten Rechenfällen. Dazu gehören die [Bauteiltests](tests/components.rs) für die Schichtreihenfolge, mehrere parallele Lagen, Fenster über zwei Wandabschnitte, vertauschte Kontaktflächen, Akustik, selektive Neuberechnung und ältere Projekte. Bei gleichem Materialkürzel mit abweichenden Werten in zwei Katalogen bleiben beide Fassungen über den Export erhalten.
- Der Vergleich beider gespeicherter Planstände (`Testlaeufe/Bauteile6Paket/Test.json`) prüft die direkte Plan-Datei, die JSON-Übertragung und den manuellen Export. Bei einem Rücksprung auf die ältere Revision verweigert die Bauphysik den neuen Bericht.
- Windows-Einstieg (`Testlaeufe/BP6Final/Start.png`), Geschossdecke (`Testlaeufe/BP6Final/Deckenauswahl.png`), Dach (`Testlaeufe/BP6Final/Dachaufbau.png`), Fenster und Akustik (`Testlaeufe/BP6Final/Zweites-Fenster.png`), italienische Ansicht (`Testlaeufe/BP6Final/Valori-acustici.png`). Der Galerietest (`Testlaeufe/Galerie6n/Test.txt`) ruft 53 Ansichten je Sprache offline auf.
- Das entpackte Windows-Paket (`Testlaeufe/Windows-Huelle6/Pruefprotokoll.txt`) erzeugt je Sprache dieselben sieben Berichtsdateien. Zehn interne Ergebnisse des Bauteilbeispiels ließen sich neu berechnen. Die frühere Wandbibliothek (`Testlaeufe/Vierlagen6Paket.log`) übernimmt beide Revisionen einschließlich des Profils, das beim Lösen wieder aktiv wird. Beim Lösen der letzten Zuordnung bleibt ein abweichendes eigenes Profil in B erhalten.
- Der Test zur Fensterbreite (`Testlaeufe/Fensterbreite6n/OK.txt`) umfasst die Änderung von 2,00 auf 2,20 m, den Rücksprung auf einen älteren Planstand, eine fehlende Quelle und ihre Wiederherstellung. Der Südtirol-Import (`Testlaeufe/Suedtirol6n/OK.txt`) prüft neun Räume, Ausrichtung, Maßeinheiten und die Meldung ungültiger Stände.
- Die Grat-Prüfung (`Testlaeufe/Grat-Bauteile6/Pruefprotokoll.txt`) verwendet das lokale Grat-Systemabbild schreibgeschützt in einer getrennten, netzlosen QEMU-Umgebung mit Arch-Linux-Kernel und Wayland. Geprüft wurden das entpackte Paket, die Fenster auf Deutsch (`Testlaeufe/Grat-Bauteile6/Grat.png`) und Italienisch (`Testlaeufe/Grat-Bauteile6/Italiano.png`), die Hüllbilanz beider Beispielvarianten und die Aktualisierung über zwei Plan-Projektionen. Die größte normierte Abweichung der zehn Rechendatensätze zu Windows lag bei 3,37 × 10⁻¹⁶ oder darunter. QEMU meldete beim Beenden einen Hinweis zu XSAVE. Das Testprogramm, alle Ergebnisprüfungen und die VM beendeten sich erfolgreich. Die produktive Grat-VM blieb unverändert. Getestet wurde die Bauphysik auf Windows und Grat/Linux. Eine native Plan-App auf Linux sowie macOS sind nicht abgedeckt.
- Das bisherige Haus am Hof ließ sich mit allen zwölf Ergebnissen in beiden Sprachen wieder öffnen. Die beiden archivierten Feuchteläufe blieben identisch. Bei der Neuberechnung der anderen Verfahren änderten sich einige Energiewerte um weniger als 10⁻¹⁴. Im sehr leisen Ausklang der Schallkurve bei etwa −139 dB trat eine Differenz bis 0,002 dB auf.

## Grenzen für den Einsatz

Die Datensätze sind gezielt konstruierte Beispiele. Die Vergleiche prüfen Programmabläufe, Zuordnung und Rechenwege. Die fachliche Validierung und die Freigabe der Nachweisverfahren bleiben offen.

- Im Plan muss der Aufbau zur gezeichneten Wandstärke passen. Eine über mehrere Räume laufende Außenwand hat einen gemeinsamen Aufbau. Für einen Aufbauwechsel innerhalb dieser Wand braucht der Plan getrennte Elemente. Die Bibliothek ändert weder die gezeichnete CAD-Geometrie noch IFC-Schichtkörper.
- Das Dach verwendet die horizontale Projektionsfläche. Ein Fenster besteht aus einer rechteckigen Verglasung, umlaufendem Rahmen und Randverbund. Pfosten, Flügelteilungen und geneigte Dachfenster werden nicht geometrisch aufgelöst.
- Pro Lage lässt sich ein zweiter, mittiger Materialanteil angeben. Mehrere solche Lagen liegen zentrisch übereinander. Die Hüllbilanz erfasst die parallelen Wege. Der getrennte Hygro3D-Lauf erfordert passende Stoffkurven und sperrt parallele Streifen.
- Die Raumakustik verwendet pro Seite die Oberflächenabsorption, bei fehlendem α die jeweilige Raumvorgabe. R und Ln gelten für den gesamten Aufbau. Bei den internen Übertragungswegen wird der größte gemeinsame Kontakt zum Nachbarraum bzw. zum Raum darüber betrachtet. Eine fehlende Schalldämmung einer bewerteten Teilfläche bleibt offen. Der Luftschall zwischen übereinanderliegenden Räumen wird nicht aus dem R einer Decke abgeleitet.
- KIONOV.plan hat deutsche Menüs. Die Bauphysik und der gemeinsame Editor in der Bauphysik unterstützen Deutsch und Italienisch. Die Namen der gezeichneten Räume bleiben erhalten. Die direkte .kplan-Anbindung ist unter Windows verfügbar. Auf Grat/Linux wird eine aktualisierte .bp-plan.json verwendet.

## Die Tests lokal wiederholen

Die [Windows-Prüfung](tests/paket_windows.py) entpackt das ZIP in einen neuen Ordner. Der [Paketvergleich](tests/components_windows.py) legt zwei eigene Planstände an. Für einen weiteren Lauf jeweils einen neuen Namen im Ordner Testlaeufe verwenden. Der Desktop-Test in Grat setzt das vorhandene lokale Testabbild und die in [Offline-Test.py](Linux/Offline-Test.py) genannten Programme voraus.

```powershell
cargo test --release --locked --offline -- --include-ignored --test-threads=1
python -B tests/paket_windows.py Windows-Bauteilprobe
python -B tests/components_windows.py Bauteilprobe Testlaeufe/Windows-Bauteilprobe/KIONOV.buildingphysics
python -B tests/library_windows.py Vierlagenprobe Testlaeufe/Windows-Bauteilprobe/KIONOV.buildingphysics
node tests/ansichten.cjs Galerieprobe
python -B Linux/Offline-Test.py Grat-Bauteilprobe Design6n --grat --package
```

Der [Ausgabetest](tests/ausgaben.py) vergleicht Dokumente, Prüfsummen, Tabellen, Bilder und die zehn Datensätze zwischen Windows und Linux. Dafür ist pypdf erforderlich. Die Tests verwenden Arbeitskopien. Die mitgelieferten Planvorlagen und die installierte Grat-VM bleiben erhalten.
