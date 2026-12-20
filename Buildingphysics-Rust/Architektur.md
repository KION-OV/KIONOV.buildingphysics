# Aufbau der Anwendung

**KIONOV.buildingphysics · Entwicklungsstand 0.6.0-alpha.1**

Die Anwendung arbeitet lokal. Sie meldet sich an keinem Dienst an und benötigt für ihre internen Verfahren weder KIONOV.core noch einen laufenden Simulator. Die fachliche Freigabe steht aus.

## Einstieg für die Entwicklung

| Bereich | Datei oder Verzeichnis | Aufgabe |
| --- | --- | --- |
| Programmstart | [src/entry.rs](src/entry.rs) | Desktopfenster, Projektargument, Stapelbetrieb, Fehlerausgabe |
| Oberfläche | [src/ui](src/ui) | Gemeinsame egui-Ansicht für Windows, Linux und automatisierte Bedienproben |
| Modell | [src/model.rs](src/model.rs) | Geometrie in Metern, Bauteile in mm, Geschosse, Zonen, Belegung, Varianten, Materialdaten und Importe |
| Wetter | [src/weather.rs](src/weather.rs) | Lokale UTC-Reihe, Einstrahlung, Schlagregen und Aggregation |
| Berechnung | [src/study.rs](src/study.rs) | Methodenversion, Eingabefingerabdruck, Job, Abbruch, Übernahme und Gültigkeit |
| Verfahren | [src/engine](src/engine) | Wärme, Energie, Raum, Licht, Schall und Übergabe an Hygro3D |
| Akustikdaten | [src/product.rs](src/product.rs) | Prüfung der Oktavreihen, Herkunft und Vollständigkeit |
| Nachweise | [src/rules.rs](src/rules.rs) und [Laender](Laender) | Zuständigkeit, Stand, Thema und Projektvermerke |
| Ausgabe | [src/report.rs](src/report.rs) und [src/pdf.rs](src/pdf.rs) | Kennwerte, Vergleich, offene Punkte, JSON, CSV und PDF |
| Plattform | [Linux](Linux) | Eframe-Manifest, eigenständige Linux-Ausgabe und isolierter Starttest |

## Was gemeinsam ist und was separat bleibt

Die Projektdaten in `.kionovbp` bestehen aus einer versionierten JSON-Hülle mit SHA-256 über die serialisierten Nutzdaten. Darin liegen Geometrie, Herkunft, Klima, Nutzungsprofile, Materialwerte, Eingaben, Varianten, lokale Notizen und die zuletzt übernommenen Ergebnisse je Variante, Verfahren und gegebenenfalls Raum. Eine Prüfsumme entdeckt eine unbeabsichtigte Änderung. Eine digitale Signatur oder fachliche Prüfung leistet sie nicht.

- **A** enthält den geometrischen und bauphysikalischen Ausgangsstand. Änderungen an Bauteilen und Parametern erfolgen in **B** oder einem weiteren Entwurf. Die Anzahl ist durch Speicher und Dateigröße begrenzt. Standort, Wetterquelle und Prüfanlass sind für alle Varianten gemeinsam.
- Jeder Auftrag arbeitet auf dem Stand beim Start. Der Hintergrundthread meldet Ergebnisse an die Oberfläche zurück. Diese prüft vor der Übernahme die aktuellen Eingaben. Ein abgebrochener oder erfolgloser Auftrag ersetzt kein früheres Ergebnis.
- Ändert sich eine Eingabe, berücksichtigt die App nur noch dazu passende Ergebnisse. Beim Wechsel der Methode oder der Programmversion werden frühere Ergebnisse vorsichtshalber inaktiv. Eine Rückkehr zum unveränderten Stand kann den letzten gespeicherten Wert wieder nutzbar machen.
- Eine Fensteränderung betrifft Hülle, Bilanz, Raumlicht und Akustik. Das unabhängig definierte Anschlussdetail und sein Feuchtelauf behalten ihren Stand. Die Übernahme von ψ und χ in die Hülle erfolgt im Entwurf ausdrücklich über die Detailansicht. Die maßgebliche Länge ist separat zu prüfen.
- Der Projektstand bleibt in einem lokalen Ordner. Das Speichern nutzt eine temporäre Datei im selben Ordner und prüft vor dem Umbenennen die Größe. Der Export erzeugt einen neuen Ordner. Die JSON-Ausgabe enthält auch Geometrie, Eingaben, Quellen und lokale Laufpfade. Vor einer Weitergabe sind sie zu prüfen.

## KIONOV.plan, KIONOV.core und KIONOV.site

Die App liest `KIONOV.plan Studie 1` mit Revision, Fingerabdruck, `zones`, `faces`, `horizontal`, `gaps`, Azimuten, `open_inputs` und `stale`. Fehlende optionale Metadaten erhalten einen lokalen Namen und eine Kennung. Ungelöste Geometrie oder eine veraltete Revision sperren modellabhängige Berechnungen. Offene Eingabefragen erscheinen separat. Die fachlichen Vorgaben im Projekt müssen vor einer Rechnung kontrolliert werden. Der Import ist eine Momentaufnahme. Eine Bearbeitung hier ändert den Plan nicht.

Das Beispiel wird aus einem festgehaltenen Modell des Projekts Haus am Hof erzeugt. [Modell.cjs](fixtures/Modell.cjs) dokumentiert die Ableitung aus dem Pilotmodell. Die App bindet das Ergebnis bereits beim Bauen ein. Der Start benötigt keine aktive Plan-Instanz und kein Node.js. Die ältere Studie wird über einen gesonderten Adapter mit geprüftem Referenzbezug gelesen. Getrennt geöffnete Hygro3D-Archive bleiben außerhalb des Projektberichts.

Für eine spätere Übergabe an CORE oder site bietet sich das vorhandene Berichtsformat `KIONOV.buildingphysics/report/1` an. Ein künftiger Empfänger sollte Projektkennung, Revision, Variante, Objektkennung, Methode, Eingabefingerabdruck, Einheit, Status und Freigabe getrennt verarbeiten. Für bidirektionale Änderungen fehlen ein abgestimmtes Änderungsformat, Rechteprüfung und Konfliktauflösung. Derzeit gibt es keine Live-Verbindung.

## Lokaler Hygro3D-Prozess

1. [Solver 64](Hygro3D.md) wird aus dem eingefrorenen Quellstand für das Zielsystem gebaut und eingebettet. Beim ersten Lauf schreibt die App die ausführbare Datei in den lokalen Solverordner und prüft vor jedem Start den SHA-256.
2. Jedes Starten erzeugt einen eigenen Laufordner mit `input/project.hygro.json`, `input/weather.csv`, `run.json` und `stderr.txt`. Die App ruft ausschließlich das gewählte lokale Programm mit `--run input/project.hygro.json result.tmp.json` auf. Projektdateien können keine Programme auswählen.
3. Der Abbruch wirkt auf den eigenen Kindprozess. Bei einem Neustart entsteht ein neuer Lauf. Nach einem Fehler bleiben Laufstatus und Diagnosedateien für die Untersuchung erhalten. Die angezeigte Zeit ist die verstrichene Laufzeit. Der externe Prozess liefert hier keinen belastbaren prozentualen Fortschritt.
4. Übernommen wird erst nach Prozessende ohne Fehler, Prüfung von Eingaben und Wetter, Achsen, Zellen, Zeiten, Einheitenzuordnung und Ergebnissen. Erst dann entsteht `result.json`. Es gibt keine automatische Übernahme einer neuen Solverfassung. Ein gespeicherter Lauf kann auf einem zweiten Rechner angesehen werden, auch wenn dort sein ursprünglicher Solver fehlt.
5. Die Umgebungsvariablen `KIONOV_BP_SOLVER` und `KIONOV_BP_SOLVER_SHA256` sind für einen explizit gewählten lokalen Programmstand vorgesehen. Die normale Windows- und Linux-Anwendung benötigt keine dieser Vorgaben. Das jeweilige Betriebssystem, die Version und die Prüfergebnisse müssen vor einer fachlichen Übernahme dokumentiert werden.

Für die parallele Validierung bleibt ihr eigener Arbeitsordner maßgeblich. Dieser Arbeitsbereich ändert weder ihren Solver noch ihren Aufgabenstatus. Die App greift beim Start auf keine laufenden Berechnungen zu.

## Grat und Linux

Grat verwendet im lokalen Projekt eine Arch-Basis mit niri und Xwayland Satellite. Die portable Ausgabe zeichnet dieselben egui-Flächen auf der CPU und überträgt sie an den lokalen X11-Socket. Sie benötigt unter Wayland ein funktionierendes Xwayland. Die alternative eframe-Ausgabe ist für X11 und Wayland konfiguriert. Plattformabhängige System- und Cargo-Bibliotheken müssen für diesen Build lokal vorhanden sein.

Für eine Grat-Integration sind eine normale Benutzeranwendung, das Startskript, ein lokaler Projektordner und der eingebettete Solver vorgesehen. Ein Desktop-Eintrag, die Dateizuordnung und die Bereitstellung im Grat-Image gehören in einen eigenen freigegebenen Image-Bau. Das Testverfahren nutzt ausschließlich eine eigene kurzlebige Testplatte mit der unveränderten Arch-Basis als lesender Unterlage. Eine bestehende Nutzersitzung, die installierte Grat-Platte, der Grat-Builder und Netzwerkverbindungen sind dafür nicht erforderlich.

Für die zusätzliche Fensterprüfung wird das per SHA-256 identifizierte Grat-Testabbild schreibgeschützt als weiteres Laufwerk bereitgestellt. Die App startet unter einem Benutzer ohne Administratorrechte im Dateisystem dieses Abbilds. Eine eigene Wegwerf-Schicht nimmt Änderungen im Gast auf. Cage stellt die virtuelle Ausgabe. Niri übernimmt die Grat-Fensterregeln ohne die sonstigen Autostarts. Xwayland Satellite stellt die lokale Verbindung zur App her. Kontrolliert werden die beiden Arbeitssprachen, das Maximieren, der Inhalt des sichtbaren Fensters und das Schließen. Der Gast nutzt den Arch-Kernel. Der vollständige Startprozess des Grat-Installationsmediums und die persönliche Sitzung gehören nicht zu diesem Test.

Die portable Ausgabe hat eine eigene einfache Eingabe- und Zwischenablagebehandlung. Dateipfade lassen sich direkt eintragen. Weitere Fenstergrößen, gemischte DPI-Skalierung, deutsche und italienische Hardwaretastaturen, Kopieren zwischen Anwendungen und Öffnen aus dem Grat-Dateimanager bleiben zu prüfen. Eine separate macOS-Ausgabe ist offen.

## Lokale Quellen und Rechte

- App-Standard (`../../KIONOV-Design/Standard.html`) und Gesamtstudie (lokale Designstudie) sind die Gestaltungsreferenzen. KIONOV-Zeichen, lokale Schriften und Symbole liegen eingebettet vor. Laufende Änderungen an Designstudien verändern dieses Programm nicht.
- Lizenztexte für [Inter](assets/Inter-Lizenz.txt), [Montserrat](assets/Montserrat-Lizenz.txt) und [Lucide](assets/Lucide-Lizenz.txt) liegen bei. Rust-Abhängigkeiten sind in den jeweiligen Cargo-Sperrdateien festgehalten.
- Die drei Materialdatensätze stammen aus dem vorhandenen lokalen Hygro3D-Beispiel. Die Ursprungsangaben stehen je Material in [Materialdaten.json](fixtures/Materialdaten.json). Das Fenster für Wetterprüfungen stammt aus dem lokalen ERA5-Beispiel für Bozen. Für Akustik sind ausschließlich als Muster gekennzeichnete Datensätze beigelegt. Es gibt keine mitgelieferten Produktzertifikate.
- Die Quellen sind Arbeitsmaterial für die lokale Entwicklung. Vor einer Verteilung sind die Rechte für Daten, Marken, Bibliotheken und eine eventuelle Solver-Beigabe getrennt zu klären.
