# Übergang von der Entwicklung zur fachlichen Prüfung

**Arbeitsvorschlag für KIONOV.buildingphysics · 0.6.0-alpha.1**

Die Programmdateien und die Bedienprüfung sind im [Prüfstand](Pruefung.md) dokumentiert. Die Freigabe bezieht sich jeweils auf ein konkretes Verfahren, seine Eingaben und seinen Anwendungsbereich. Ein erfolgreiches Öffnen der App oder ein erfolgreicher Prozesslauf belegt allein die technische Funktion.

## Wenn die Hygro3D-Validierung vorliegt

1. **Stand abgleichen.** Aus der Validierung den Programmstand, die Plattform, die Prüfsumme, die geprüften Materialdaten und die Testfälle übernehmen. Mit der im [Adapter](src/engine/hygro.rs) hinterlegten Fassung und den dokumentierten Eingabe- und Ergebnisformaten vergleichen. Änderungen am Simulator verbleiben im getrennten Projekt.
2. **Grenzen klären.** Festhalten, welche Fälle für 2D oder 3D, Materialkombination, Schlagregen, zeitliche Auflösung, Netz und Randbedingungen abgedeckt sind. Die Anwendung liest derzeit nur feste Netze im Format v2. Eine neue Ergebnisstruktur benötigt einen geprüften Importweg.
3. **Ergebnisse unabhängig reproduzieren.** Dieselben Fälle direkt mit dem freigegebenen Programm und über den App-Adapter ausführen. Bezugsgröße, Achsen, Zeiten, Einheiten, Materialzuordnung, Temperatur, relative Feuchte, Wassergehalt, Wetter und Bilanzrest vergleichen. Referenz und zulässige Abweichung vor Auswertung aus dem fachlichen Prüfauftrag entnehmen.
4. **Befunde aus der Entwicklung prüfen.** Die zeitliche Verfeinerung, die anfänglich nicht monotone Änderung der Gesamtwassermenge und den größeren Wärmesaldo beim feinsten Schritt aus [Pruefung.md](Pruefung.md) mit dem validierten Stand einordnen. Eine Erklärung oder Entscheidung zu diesen Beobachtungen gehört in die Übernahme.
5. **Freigegebenen Umfang übernehmen.** Bei geändertem Adapter oder geänderter Bedeutung der Ergebnisse die Methodenversion anpassen. Frühere Läufe behalten ihren ursprünglichen Stand. Getrennt dokumentieren, welche Plattform, welche fachlichen Fälle und welche Nachweisregeln freigegeben sind.

Für ein natives Linux-Programm sind eine eigene Programmdatei und deren Prüfsumme erforderlich. Die portablen Pakete enthalten keine Solver-Programmdatei. Die in der Beispieldatei gespeicherten Feuchteläufe stammen aus Windows.

## Prüfbedarf nach Verfahren

| Bereich | Bereits geprüft | Nächster fachlicher Vergleich |
| --- | --- | --- |
| Wärmeschutz | Homogene Wand, Parallelpfad, Kontakt und Fensterumfang | Inhomogene Aufbauten mit bekannten Referenzwerten und definierten Randwiderständen |
| Wärmebrücke | Stationäres Feld, Flussbilanz und Netzreihe | Unabhängig gerechnete 2D- und 3D-Knoten mit konkreten Bezugsmaßen für ψ, χ und die minimale Oberflächentemperatur |
| Hygrothermik | Prozessgrenze, 2D und 3D, Abbruch, Speicherwerte und Zeitschritte | Referenzfälle und Gültigkeitsbereich aus der parallelen Validierung |
| Wetter | Stundenkontinuität, Strahlungsfelder, Schlagregen und Monatsaggregation | Gegenrechnung der Fassadenlast an definierten Orientierungen und Abgleich mit den Eingabedaten des Solvers |
| Energie und Raumklima | Analytische Energiebilanz, freie Abkühlung, CO₂, Mehrzonen- und Langzeittests | Unabhängige Zeitreihen für Nachbarräume, Betriebszeiten, solare Gewinne, Spitzen und Komfort |
| Tageslicht | Diffuse Rechtecköffnung und Strahlzahlvergleich | Unabhängige Raster unter direkter Sonne, bei Verschattung und mit mehrfacher Reflexion |
| Akustik | Vergleichsraum mit Nachhall, Pfade, Oktavimport und fehlende Produktdaten | Mess- und Referenzfälle je Untersuchungsart einschließlich Flanken, Körperschall und tiefer Frequenzen |

## Nachweise in Deutschland, Österreich und Italien

Die Länderpakete [DE](Laender/DE.json), [AT](Laender/AT.json) und [IT](Laender/IT.json) haben jeweils 13 Themen. Für eine erste fachliche Übernahme können die 39 Zuordnungen einzeln mit folgenden Informationen ergänzt werden.

- Land, Gebiet, Gültigkeitszeitraum, Gebäudenutzung, Vorhaben und Ausnahmen.
- Maßgebliche Quelle, Ausgabe, Abschnitt und geklärte Nutzungsrechte.
- Erforderliche Eingaben, Einheiten, Verfahren, Entscheidungsregel und Rundung.
- Unabhängig bestätigte Beispiele für einen zutreffenden Fall, eine Ausnahme, fehlende Angaben und die Grenze auf beiden Seiten.
- Version des Prüfmoduls, geprüfte Ergebnisdarstellung auf Deutsch und Italienisch sowie dokumentierte Entscheidung mit Verantwortlichem.

Die bestehende Oberfläche kann Quellen und offene Fragen aufnehmen. Die formelle Bewertung muss pro Thema implementiert, getestet und fachlich bestätigt werden. Ein Eintrag in einer JSON-Datei oder eine vollständig ausgefüllte Quellenangabe ändert die aktuelle Sperre nicht.
