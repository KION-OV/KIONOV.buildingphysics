# Bauteileditor und Gutachten

Unter **Materialien → Gutachten** beziehungsweise **Materiali → Perizia** arbeitet jede Variante an einer eigenen Kopie des Projektaufbaus. Der Schalter zum Ersetzen übernimmt den aktuellen Projektaufbau erneut und verwirft dabei den bisherigen Schichtentwurf dieser Variante. Das Plan-Modell bleibt unverändert. Die Projektspeicherung (.kionovbp) enthält Entwurf, eigene Materialdaten, Szenarien und Auswertung. Dateien mit diesem Inhalt brauchen diese oder eine neuere Programmversion.

1. **Aufbau** von außen nach innen lesen. Im Schnitt eine Schicht wählen und ziehen oder die Pfeile verwenden. Im Eigenschaftenbereich Maße und Material ändern. Eine Bahn wird als reiner Diffusionswiderstand eingegeben. Variable Bahnen benötigen aufsteigende Stützstellen in % r. F. und m. Der Parallelpfad verwendet eine gemeinsame Breite und Teilung für alle ausgerichteten Einlagen. In der Bibliothek weist die zweite Schaltfläche (Ⅱ) das Material des Parallelpfades zu. Eigene Kennlinien im JSON-Format des lokalen Solvers über eine Vorlage bearbeiten. Die Zuordnung prüft die vier Grundkennwerte. Die physikalische Eignung der Kurven muss der Bearbeiter beurteilen.
2. **Klima & Simulation** enthält den Einzelmonat und optional mehrere dynamische Szenarien. Jedes Szenario benötigt zwei lokale, stündliche CSV-Dateien mit gleicher UTC-Zeitfolge ohne Lücken. Die Zeitmarke bezeichnet das Stundenende. Spalten außen `time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,ghi_wm2,dni_wm2,dhi_wm2,sky_longwave_wm2`, innen die ersten sechs Spalten. Beginn um 01:00 UTC, Dezimalpunkt, Komma als Trennzeichen. Beispiele für die Verwendung der Zeitachse sind 72 h für drei Tage oder 8760 h für ein gewöhnliches Jahr. Die Dauer in Stunden muss Schaltjahre berücksichtigen. Deckung und Hinterlüftung sind als äquivalente Randbedingungen über Wärmeübergang, solare Absorption, Emissivität und Regenanteil anzugeben. Das Häkchen allein ändert keinen Luftwechsel. Der Startzustand beträgt 20 °C und die eingegebene Anfangsfeuchte.
3. **Varianten** zeigt U und bei aktueller Simulation die höchste gemittelte Schichtfeuchte. Die Übernahme von A nach B ersetzt den B-Entwurf. Die sd-Auswahl variiert die innerste feste Bahn im Einzelmonat. Das ist eine Vorauswahl ohne automatische Optimierung.
4. **Gutachtentext** enthält Stammdaten und zwei getrennt redigierbare Beurteilungen. Bei freien Namen trennt ` / ` den deutschen und italienischen Text. Der Export schreibt zwei PDF-Entwürfe und die vollständige Eingabe mit Auswertung als JSON in einen neuen lokalen Ordner. Das JSON kann private Daten und lokale Dateipfade enthalten. Projektspeicherung und Export sind getrennt. Bei geändertem Aufbau oder geänderten Szenarien neu rechnen. Vor dem Export werden auch die Prüfsummen von Klima und Solver verglichen. Ohne Szenarien entsteht ein ausdrücklich stationärer Entwurf.

## Rechenumfang

- U ist der flächengewichtete Mittelwert der beiden eindimensionalen Pfade. Das Glaserdiagramm verwendet die vorhandene stationäre Monatsrechnung mit trockenem Start. Variable sd-Werte werden aus dem Mittel der relativen Feuchten an beiden Bahnseiten iteriert. Im Bericht wird der Hauptpfad betrachtet. Bei Stundenprofilen werden die Monatsmittel von Temperatur und Dampfdruck ausgewertet und der kritischste Einzelmonat nach Tauwassermenge und Druckreserve gewählt. Randmonate können unvollständig sein. Keine fortgeschriebene Jahresbilanz.
- Der lokale Hygro3D-Prozess rechnet einen halben symmetrischen Achsabstand. Das Ausgangsgitter enthält pro Feststoff zwei oder vier Zellen in Tiefenrichtung und bei Einlagen fünf quer dazu. Außen- und Innenbahnen wirken auf den Dampfübergang. Zwischenbahnen bilden einen Kontakt ohne Flüssigtransport. Feuchtevariable Bahnen sind in diesem Rechenweg gesperrt. Die numerische Prüfung wird bei Bedarf separat gestartet. Der Ergebniswert ist das räumliche Mittel des ersten Feststoffs im Hauptpfad, bezogen auf dessen Trockenrohdichte. Die Stunden über 95 % beziehen sich auf die innere Grenzfläche im äußeren Feldstreifen. Die Zeitreihe zeigt monatliche Spitzen, der 30-Tage-Wert ist das größte gleitende 720-Stunden-Mittel.
- Die bisherige Wärmeschutzansicht eines per Stapellauf erzeugten Projekts erhält beim Erstellen eine Näherung der idealen Bahn mit 0,1 mm und λ = 500 W/(m K) bei gleichem sd, bei variablen Bahnen mit dem Wert bei 50 % r. F. Der Gutachteneditor selbst rechnet ohne Wärmewiderstand der Bahnen. Änderungen im Editor überschreiben die übrigen Fachmodelle nicht.

## Lokale Stapelläufe

```text
kionov-buildingphysics --expertise Projekt.kionovbp
kionov-buildingphysics --expertise-build Bauteil.json NeuerOrdner
kionov-buildingphysics --expertise-collect Bauteil.json NeuerOrdner A.kionovbp B.kionovbp
kionov-buildingphysics --expertise-export Projekt.kionovbp NeuerOrdner
```

Build rechnet alle Szenarien des JSON erneut. Collect übernimmt je das erste Ergebnis der angegebenen Einzelprojekte in Szenarienreihenfolge und prüft die Zuordnung. Export liest die aktive Variante. Alle drei Ausgabebefehle erwarten einen noch nicht vorhandenen Zielordner. Die CLI nur mit vertrauenswürdigen lokalen Projektdateien verwenden.

## Abnahme

`cargo test --lib expertise` prüft Pfade, Folien, Feuchteinterpolation, Projekt-Rundlauf, beide PDF-Sprachen und die Bedienung. Für einen privaten Referenzfall zusätzlich jede Kombination aus Nutzung und Exposition neu rechnen. Mittel, Maximum, Endwert, gleitendes 30-Tage-Maximum und Stunden über 95 % gegen den bisherigen Rechenlauf prüfen. Die Übereinstimmung mit einem früheren Lauf desselben Solvers belegt die Reproduzierbarkeit des Arbeitsablaufs. Eine fachliche oder normative Freigabe erfordert gesonderte Prüfung. Kundendaten, Wetterarchive und lizenzierte Materialkennlinien bleiben lokal.

## Gitter und Zeitschritt prüfen

Unter **Klima & Simulation** bei aktuellen dynamischen Ergebnissen die Prüfdauer in Stunden wählen und **Konvergenz prüfen** starten. Die Prüfung umfasst alle Szenarien ab ihrem jeweiligen Beginn. Der Vorschlag von 2 904 Stunden ist eine zeitlich begrenzte Vorprüfung. **Gesamtdauer** verwendet pro Szenario die vollständige Zeitreihe. Die bisherige Rechnung bleibt erhalten, wenn die Prüfung abgebrochen wird oder ein Lauf scheitert. Nach der Prüfung das Projekt speichern und beide Gutachten neu ausgeben.

```text
kionov-buildingphysics --expertise-check Projekt.kionovbp NeuerOrdner 2904
```

Der Befehl erzeugt eine neue Projektdatei und beide Berichte für die aktive Variante. Er verwendet den gleichen Rechenkern wie das eigenständige Programm `konvergenz`. Die Zeitreihe der Ausgangsrechnung bleibt unverändert. Eingabestand, Wetter, Innenklima und Solver müssen zur Ausgangsrechnung passen.

- Die äußere massive Schicht muss durchgehend sein und an eine weitere massive Schicht grenzen. Bei deaktivierter beidseitiger Verfeinerung wird nur ihre Tiefenrichtung mit 4, 8, 16 und 32 Zellen verfeinert. Die Zeitschritte betragen 60, 30 und 15 Minuten auf der jeweils zweiten Gitterstufe. Der gemeinsame Lauf wird einmal ausgeführt.
- Das Messfeld ist der äußere Feldstreifen zwischen den Hölzern. Ohne Einlage umfasst es die gesamte Modellbreite. Maßgeblich sind die maximale stündliche Abweichung für die ganze Schicht, die innere Hälfte und das innere Viertel, separat die mit dem Gitter veränderliche Randzelle sowie Temperatur und relative Feuchte an der inneren Grenzfläche. Die Messwerte beziehen sich auf das angegebene Feld und können vom Mittel des gesamten Querschnitts abweichen.
- Interne Prüftoleranzen je Vergleich sind 0,5 Prozentpunkte Wassergehalt, 1 Prozentpunkt relative Feuchte, 0,2 K und jeweils 24 Stunden Differenz bei der Dauer über 80 und 95 % relativer Feuchte. Beide letzten Vergleiche je Folge müssen die Grenzen einhalten. Auch Zeitachse, Schrittzahl, Bilanz und Speichergrenze werden geprüft. Eine Annäherung an die Speichergrenze ab 99 % wird separat markiert.
- Die Prüfung betrifft nur den ausgewiesenen Zeitraum und die genannten Messgrößen. Eine stabile Feldfeuchte kann mit einer gitterabhängigen Randzelle einhergehen. Eine Teilprüfung ist keine Freigabe für spätere Wetterperioden oder andere Bauteilbereiche.

## Materialgrenzen beidseitig verfeinern

Unter **Klima & Simulation** lässt sich die Option je Szenario einstellen. Neue Szenarien aus der Oberfläche verwenden sie standardmäßig. Bereits gespeicherte Szenarien und JSON ohne `bilateral` behalten das bisherige Gitter und ihre Prüfsummen. Eine Änderung der Option erfordert eine neue Simulation. Für den Stapellauf im jeweiligen Szenario `"bilateral": true` setzen.

Der Editor unterteilt entlang der Schichtnormalen beide angrenzenden Zellen an jedem Materialwechsel. Ein Schnitt in einem Parallelpfad gilt für die gesamte Spalte. Alle alten Zellgrenzen bleiben erhalten. Die Teilzellen erben ihre Materialnummer. Kontaktwiderstände, Schichtdicken, Querachse und physische Messorte bleiben unverändert. Der Solver verwendet weiterhin die gemeinsame Flussbilanz der Grenzfläche. Die Verfeinerung erhöht Laufzeit und Speicherbedarf.

Die Breite der unmittelbaren Randzelle beträgt auf L0 höchstens 1 mm und höchstens die Hälfte der ursprünglichen Zellbreite. Zum Inneren der Zelle wächst der Abstand zur Materialgrenze in Zweierpotenzen. L1, L2 und L3 halbieren die Randzelle schrittweise auf höchstens 0,5, 0,25 und 0,125 mm. Der reguläre Lauf verwendet L1 und 60 Minuten. Die Gitterprüfung erfasst vier Stufen bei 60 Minuten. Die Zeitschrittprüfung verwendet L1. Die feste Messbreite und die jeweils letzte Zelle müssen getrennt interpretiert werden. Eine Grenzflächenfeuchte aus der Flussbilanz ist kein Zellmittel.

Der bisherige eigenständige Befehl `konvergenz` behält seine frei wählbare einseitige Folge. Die beidseitige Variante ist über den Bauteileditor und `--expertise-check` verfügbar.

## Adaptive Zeitschritte

Im Bauteileditor je Szenario wählbar, im JSON mit `"adaptive": true`. Die Einstellung ist wegen der zusätzlichen Rechenzeit standardmäßig aus. Ohne das Feld bleibt die Prüfsumme bestehender Szenarien erhalten. Die Ausgabe erfolgt weiterhin stündlich.

Der Solver vergleicht einen impliziten Euler-Schritt mit zwei halben Schritten und kontrolliert auch den Zwischenzustand. Beim Hauptlauf und in der Gitterfolge beträgt das maximale Zeitfenster 60 Minuten. Die akzeptierten Halbschritte dauern höchstens 30 Minuten. Lokale Toleranzen sind 0,04 K, 0,2 Prozentpunkte relative Feuchte sowie 0,04 kg/m³ und ein relativer Anteil von 0,002 für Wasser. Sie begrenzen den lokalen Fehlerschätzer und garantieren keine entsprechende Genauigkeit der gesamten Zeitreihe.

Bei der Zeitprüfung bedeuten 60, 30 und 15 Minuten die Obergrenzen der Fenster. Mit jeder Halbierung halbieren sich alle vier Toleranzen. Die Prüfung kontrolliert Schrittpaare, Zeitbereich und maximale Ausschöpfung des Fehlerbudgets. Bei gleichem Gitter muss die feinere Rechnung mehr Schritte akzeptieren. Andernfalls bleibt die Zeitprüfung offen. Die Bilanz- und Vergleichsgrenzen gelten weiterhin. Die separate CLI `konvergenz` unterstützt nur ihre bisherige feste Schrittfolge.

## Strahlungsabgleich mit tabellierten Vergleichsrechnungen

Die Option **Strahlung als äquivalente Temperatur** im Bauteileditor dient dem Vergleich mit stündlich tabellierten Klimadaten. Sie ist standardmäßig aus. Nur verwenden, wenn das Vergleichsprojekt eine äquivalente Außentemperatur für den Wärmeaustausch und die reale Lufttemperatur für den Dampfaustausch verwendet. Das ist eine Einstellung des jeweiligen Referenzprojekts, keine allgemeine Vorgabe von DELPHIN.

Im Szenario-JSON setzt `"equivalent_h": 13.4` den gesamten äußeren Wärmeübergang in W/(m² K). Den Wert aus dem Vergleichsprojekt übernehmen. Er ersetzt im dynamischen Lauf den aus Rse abgeleiteten Übergang. Der Editor setzt im Solver am Außenrand `equivalent_end` und `h`. Erforderlich sind die gekoppelte Oberflächenbilanz, Stundenendwerte, ein konstanter Übergang und kein zusätzlicher Strahlungstemperaturversatz.

Für jeden Wetterdatensatz wird zuerst der Strahlungsgewinn q in W/m² berechnet. Bei hemisphärischer Gegenstrahlung ist das die absorbierte kurzwellige Einstrahlung plus ε F_sky (L_sky − σ T_air⁴), mit T_air in Kelvin. Sonnenposition und Projektion beziehen sich weiterhin auf das zugehörige Wetterintervall. Die so gebildeten Werte T_eq = T_air + q/h liegen in diesem Vergleich als Stützstellen am Stundenende vor. Der Solver interpoliert T_air und q getrennt linear. Dies ergibt denselben Wärmestrom h (T_eq − T_surface), ohne die Oberflächenemission ein zweites Mal anzusetzen. Die erste Stützstelle wird zum Dateibeginn konstant fortgesetzt. Für den Dampfdruck verwendet der Solver weiter die tatsächliche Lufttemperatur und Luftfeuchte. Der Niederschlag bleibt eine Intervallmenge.

Diese Interpretation verschiebt die Strahlung gegenüber stückweise konstanten Stundenmitteln. Sie ist kein Ersatz für die ursprüngliche Strahlungsbilanz bei meteorologischen Mittelwerten. Als Eingabe dienen die ursprünglichen Wetterdaten, keine bereits strahlungskorrigierten Lufttemperaturen. Bei einer Gegenüberstellung von 1D und 2D die gleiche Messbreite im Gefach verwenden und die verbleibenden Unterschiede durch Geometrie, Materialmodelle und numerische Verfahren ausweisen.

Die unabhängige Option `"sdirk2": true` verwendet das zweistufige implizite Verfahren mit maximal 30 Minuten. Die Gitterprüfung läuft dann mit 30 Minuten, die Zeitprüfung mit 30, 15 und 5 Minuten. Die Ausgabe bleibt stündlich. SDIRK2 und die adaptive Euler-Option schließen sich aus. Unveränderte Szenarien behalten ihre Eingabeprüfsummen. Eine neue Solver-Version verlangt eine neue Rechnung für die zugehörige Konvergenzprüfung.
