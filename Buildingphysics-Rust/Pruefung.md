# Prüfstand · KIONOV.buildingphysics

> Dieser Bericht dokumentiert einen früheren Testlauf. Pfade unter `Testlaeufe/` verweisen auf lokale Protokolle und Bilder. Die [Anleitung zum Nachprüfen](../CONTRIBUTING.md) beschreibt die Tests im aktuellen Quellstand.

[Gemeinsame Bibliothek und Mehrfachzuordnung · Alpha 6](Bauteile-Abnahme.md)

[Fachprüfung und Plan-Anbindung](Fachpruefung-Alpha3.md) · [Südtirol](Suedtirol-IT-BZ.md) · [Plan-Import für Südtirol](Plan-Suedtirol.cmd)

[Früherer Prüfbericht zur Alpha 2](Abnahme-Alpha2.md) · Die folgenden Ergebnisse beschreiben den vorherigen Stand.

**12. Dezember 2026 · 0.6.0-alpha.1 · Lokale Entwicklungsfassung**

Die technische Prüfung umfasst Start, Bedienung, Projektübernahme, Rechenwege, Abbruch, Datenvergleich und Ausgabe. Die fachliche Validierung der Verfahren bleibt offen. Alle 39 Kombinationen aus Prüfthema und Land warten auf die fachliche Freigabe. Die Zahlen unten dienen der Reproduktion der Testfälle.

[Projekt öffnen](Beispiel-Start.cmd) · [40 Ansichten in zwei Sprachen](Einblick.html) · [Arbeitsbericht](Beispiel/Deutsch/Arbeitsbericht-DE.pdf) · [Relazione](Beispiel/Italiano/Relazione-IT.pdf) · [Verfahren und Grenzen](Verfahren.md)

Gebaut wurde mit Rust und Cargo 1.100.1, festgeschriebenen Abhängigkeiten und abgeschaltetem Netzwerkzugriff für Cargo. Der optionale Linter Clippy war in der lokalen Toolchain nicht verfügbar. Sie wurde für den Auftrag nicht erweitert.

## Was erfolgreich gelaufen ist

| Prüfung | Beobachtung | Beleg |
| --- | --- | --- |
| Rust unter Windows x86-64 | 39 Tests bestanden, kein Fehler und kein ausgelassener Test im vollständigen Durchlauf. Format und Typprüfung erfolgreich. | Vollständiges Protokoll (`Testlaeufe/Komplett-07.txt`) |
| Windows-Desktop | EXE und Beispielstarter öffneten ein natives Fenster. OpenGL und die CPU-Ausgabe über GDI ergaben je ein Bild mit 1.600 × 950 Pixeln bei 125 % Skalierung. | Standard (`Testlaeufe/UI-07/Windows.png`) · CPU (`Testlaeufe/UI-07/Software.png`) · Beispiel (`Testlaeufe/UI-07/Beispiel-Start.png`) |
| Bedienung | 79 erfolgreiche Prüfungen mit der EXE. Beide Sprachen, 17 Hauptbereiche, sechs Akustikfälle, drei Stoffkennlinien, Fensteränderung und neues Fenster, Neuberechnung, Datei, Suche, Hilfe, ungespeicherte Eingaben und Bericht. | Bedienprotokoll (`Testlaeufe/UI-07/Bedienpruefung.txt`) |
| Fenstergrößen | 1.440 × 900 und 1.280 × 720, kompakte Navigation, wechselnde Ansichten bei 720 × 680 und Mindestgröße 660 × 540. | Kompakt (`Testlaeufe/UI-07/Kompakt.png`) · Details (`Testlaeufe/UI-07/Schmal-Details.png`) · Minimum (`Testlaeufe/UI-07/Minimum.png`) |
| Vorschau im Browser | Alle 40 Aufnahmen je Sprache geladen. Gruppen, Auswahl, Pfeiltasten, Direktlinks und Sprachwechsel offline in Chromium geprüft. | Protokoll (`Testlaeufe/Galerie-02/Test.txt`) · Ansicht (`Testlaeufe/Galerie-02/Einblick.png`) |
| Plan und frühere Studie | Die EXE hat den lokalen Plan-Analyseexport und die Pilotdatei als Projekte gespeichert und in beiden Sprachen exportiert. Je neun Zonen und 35 Flächen übernommen. Beide Originaldateien blieben bytegleich. Bei veraltetem Plan verweigert die App die abhängige Rechnung. | Importprotokoll (`Testlaeufe/Import-07/Pruefprotokoll.txt`) |
| Beispiel und Berichte | Zwei gespeicherte Varianten mit je sechs Rechenständen. Je Sprache 23 Kennwerte in CSV und JSON geprüft. Je drei A4-Seiten mit auswählbarem Text, Quellen und offenen Themen. | [DE](Beispiel/Deutsch/Arbeitsbericht-DE.json) · [IT](Beispiel/Italiano/Relazione-IT.json) |
| Windows-Paket | Entpackte EXE mit reduziertem Programmsuchpfad. Beide Berichte bytegleich reproduziert. Zehn interne Resultate unverändert neu gerechnet und zwei Feuchteläufe erhalten. Geänderte Projektdatei, fehlender Solver und bestehende Zieldatei korrekt abgefangen. | Protokoll (`Testlaeufe/Windows-07/Pruefprotokoll.txt`) |
| Linux x86-64 | Statische Programmdatei auf einer eigenen Arch-Testplatte gestartet. Windows-Projekt eingelesen, intern neu gerechnet, gespeichert und in beiden Sprachen exportiert. Zehn Rechenergebnisse direkt verglichen. | Linux-Protokoll (`Testlaeufe/Linux-07/Pruefprotokoll.txt`) · Umgebung (`Testlaeufe/Linux-07/environment.json`) |
| Grat-Fenster | Getrennte grafische Sitzung aus dem lokalen Grat-Testabbild. Niri, Xwayland, Fenster in beiden Sprachen, maximieren, Bildschirmaufnahme, regulär schließen. | DE (`Testlaeufe/Grat-03/Grat.png`) · IT (`Testlaeufe/Grat-03/Italiano.png`) · Protokoll (`Testlaeufe/Grat-03/Pruefprotokoll.txt`) |

**So wurden die Fenster geprüft.** Die Rust-Bedienprobe speist Eingaben in denselben egui-Kontext wie das Programm. Sie prüft Auswahl und Modelländerungen direkt. Die getrennten Betriebssystemtests erfassen echte Fenster. Bei der Linux-Protokollprüfung erzeugt [ein kleines Testprogramm](Linux/Test-Display.py) eine Größenänderung und F1 und nimmt die übertragenen Pixel entgegen. Das Bild der Hilfe (`Testlaeufe/Linux-07/Linux.png`) zeigt das Ergebnis. Die Grat-Prüfung verwendet zusätzlich die tatsächlich im Testabbild enthaltenen Grafikprogramme.

**Start aus dem Windows-Archiv.** Beim ersten parallelen Fenstertest endete die Wartezeit von 70 Sekunden, bevor der Prüfprozess beendet war. Das Bild wurde noch geschrieben. Beim anschließenden Einzellauf aus dem entpackten Archiv öffnete [Beispiel-Start.cmd](Beispiel-Start.cmd) das Projekt und schloss sich nach der Aufnahme mit Rückgabewert 0. Für den gesamten Vorgang vergingen 6,645 Sekunden. Das Bild stimmt bytegenau mit dem aus dem Entwicklungsordner überein. Das ist eine einzelne Zeitmessung auf diesem PC. Messprotokoll (`Testlaeufe/Windows-07/Fensterprobe.txt`) · Deutsch (`Testlaeufe/Windows-07/Start-Zeit.png`) · Italiano (`Testlaeufe/Windows-07/Avvio.png`) · CPU (`Testlaeufe/Windows-07/CPU.png`)

**Erstes Bild unter Grat.** Beim ersten Start aus dem entpackten Linux-Paket war nach 2,1 Sekunden unter hoher Last ein leerer Rahmen (`Testlaeufe/Grat-02/Grat.png`) sichtbar. Die italienische Ansicht war bereits vollständig. Der Test hat den unvollständigen Lauf verworfen. Für die Wiederholung wartete der Test auf zwei aufeinanderfolgende Aufnahmen mit Bildinhalt. Das gelang beim deutschen Start nach drei Stichproben und beim italienischen nach zwei. Die Bildprüfsummen stimmen mit denen aus dem vorherigen Fenstertest überein. Die kontrollierten Programmdateien blieben unverändert.

## Fachübergreifende Geometrie

Das Beispiel enthält neun Zonen auf zwei Geschossen. Die Außenwand W-05 ist vor Abzug der Öffnungen 36,00 m² groß. Die Referenz A bleibt unverändert. Die B-Variante ist bewusst breiter und hat weitere Änderungen. Eine Differenz zwischen A und B lässt sich deshalb nicht allein der Fensterbreite zuschreiben.

| F-21 | Breite | Höhe | Öffnung | Opake Wand W-05 |
| --- | ---: | ---: | ---: | ---: |
| A | 2,00 m | 1,50 m | 3,00 m² | 22,80 m² |
| B | 2,20 m | 1,50 m | 3,30 m² | 22,50 m² |
| B nach Eingabe im Dialog | 2,10 m | 1,50 m | 3,15 m² | 22,65 m² |

Der Fenstertest überprüft die betroffenen Hüll- und Raumergebnisse und das weiterhin gültige unabhängige Anschlussdetail. Die Änderung der inneren Oberfläche wird ebenfalls getrennt verfolgt. Im Prüffall ändert sich die mittlere Beleuchtung von 864,37 auf 1.029,34 lx und die Nachhallzeit von 0,406 auf 0,129 s. Ohne Änderung der thermischen Werte bleibt die Wärmerechnung gültig. Ein weiterer Test erzeugt und prüft 132 Varianten einschließlich der Referenz.

[Geometrie und Oberflächen](tests/geometrie.rs) · [Austausch und Speicherung](tests/projekt.rs) · [Ausgabe und Ergebnisgültigkeit](tests/ausgabe.rs) · [Eingabegrenzen](tests/grundlagen.rs)

## Physikalische Kontrollfälle

### Wärmebrücke und Netz

Im homogenen Kontrollfall wird das stationäre Ergebnis gegen den eindimensionalen Wärmedurchgang geprüft. Die Anschlussstudie zeigt die Abhängigkeit von der Netzauflösung. Die Werte stammen aus [raumphysik.rs](tests/raumphysik.rs) und [waerme.rs](tests/waerme.rs).

| Grundauflösung | Zellen | ψ in W/(mK) | χ in W/K | Kleinste Innenoberfläche in °C |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 891 | 0,1035345 | 0,0062199 | 6,4966 |
| 16 | 5.491 | 0,1091357 | 0,0060526 | 6,8324 |
| 24 | 15.600 | 0,1112500 | 0,0060506 | 7,0129 |
| 32 | 38.148 | 0,1128404 | 0,0061452 | 7,1345 |

Der Betrag der Wärmebilanzabweichung bleibt in dieser Reihe unter 2 × 10⁻¹⁰ W. Zwischen den letzten beiden Stufen verändert sich ψ noch um 0,00159 W/(mK) und die minimale Oberflächentemperatur um rund 0,12 K. χ nähert sich nicht streng monoton an. Die Verfeinerungsreihe zeigt, weshalb eine kleine Bilanzabweichung allein keine ausreichende Auflösung des Details belegt.

### Zeitabhängige Wärme-, Luft- und Feuchtebilanz

Ein stationär gehaltener Prüfraum benötigt über 24 Stunden rechnerisch 24,25922064 kWh. Die dynamische Rechnung ergibt denselben Wert auf acht Nachkommastellen. Bei freier Abkühlung beträgt die analytische Endtemperatur 4,632614 °C. Mit Zeitschritten von 60, 30, 15 und 7,5 Minuten sinkt der Fehler von 0,202752 über 0,102294 und 0,051380 auf 0,025749 K. Geprüft sind auch CO₂, Feuchte, Trennflächen und temperaturabhängige Lasten.

Der lokale Wettertest mit 26.304 Stunden umfasst neun Zonen und 36 Monate. Die protokollierte Bilanzabweichung liegt bei 6,33 × 10⁻⁵ Wh. Ein synthetischer 30-Jahre-Test mit einem Raum und konstanten Wetterwerten verarbeitet 262.968 Stunden und 360 Monate einschließlich CSV-Rückimport. Die beigelegte Wetterprobe im Beispielprojekt umfasst dagegen nur **24 Stunden**.

Beim zusätzlichen [Größentest](tests/skala.rs) mit 48 Zonen und 8.760 Stunden erreichte die Rechnung 420.480 Zonenstunden. Der gezielt synthetische Jahresverlauf enthält Heiz- und Kühlphasen. Die Monatswerte summieren sich zur Jahresbilanz. Ein gesonderter Durchlauf (`Testlaeufe/Skala-07.txt`) ergab folgende Zeiten auf diesem Windows-PC. Sie sind Einzelmessungen.

| Vorgang | Ergebnis |
| --- | ---: |
| Gekoppelte Jahresrechnung | 604 ms |
| Wärmebilanzabweichung | 0,000242 Wh |
| Projektdatei mit allen Stundenwerten | 81.210.382 Byte |
| Speichern | 1.297 ms |
| Wiederöffnen | 1.544 ms |

Die Prüfsumme des vollständigen Ergebnisdatensatzes blieb erhalten. Ein Auftrag über 6.144.000 Zonenstunden wurde bereits vor der großen Speicherzuweisung zurückgewiesen. Die technische Grenze liegt derzeit bei sechs Millionen Zonenstunden je einzelner Rechnung. Die zusätzliche Dateigrenze von 512 MiB kann bei mehreren Varianten früher wirksam werden.

[Analytische Fälle](tests/analytik.rs) · [Zonen und Bilanz](tests/energie.rs) · [Langzeittest](tests/raumphysik.rs)

### Licht und Schall

- Bei der analytisch integrierten diffusen Fensteröffnung ergibt die Vergleichsrechnung 390,295 lx und die Strahlverfolgung 390,510 lx. Über die Messpunkte liegt die Wurzel des mittleren quadratischen Fehlers bei 1,20 lx, die größte Abweichung bei 2,20 lx. Ein weiterer Kontrollraum liefert bei 256, 1.024 und 4.096 Strahlen je Messpunkt Mittelwerte von 390,79, 394,21 und 396,91 lx.
- Im quaderförmigen Kontrollraum werden sieben frühe Schallwege ermittelt. Die Vergleichsrechnung nach Eyring liefert 0,52525 s. Das Strahlverfahren ergibt 0,54097 s. Diese Übereinstimmung gilt für den Kontrollraum und ersetzt keine Messung.
- Die Akustikprüfung behandelt alle sechs Bereiche. Die Datenvorlage enthält angenommene Werte. Fehlende Übertragungsdaten sperren betroffene Pfade. Fachlich bestätigte Produktprüfungen und amtliche Einzahlbewertungen sind nicht Teil dieses Tests.

[Licht- und Schalltests](tests/raum.rs) · [Kontrollräume](tests/raumphysik.rs) · [Oktavdaten und Kopplung](tests/uebergaben.rs)

### Hygro3D als eigener Prozess

Geprüfter Windows-Entwicklungsstand mit SHA-256 `177c3aac4b9b2144ce0a19055610666c71af959fcd7c60be0b600470484de0bf`. Die Tests erzeugen eigene Laufordner. Der Prozessversuch startet eine 2D-Rechnung, bricht den eigenen zweiten Prozess ab und startet 3D neu. Die Prüfsumme der ersten Ergebnisdatei bleibt unverändert. Der separate 3D-Test ohne die im Entwurf B eingestellte Unterbrechung endet mit 0,670152 kg.

Die mitgelieferte Studie enthält zwei weitere Läufe mit jeweils neun Ausgabezeitpunkten über 24 Stunden und 48 akzeptierten Schritten. A hat 12 × 6 × 1 Zellen und endet mit 1,396150 kg Wasser, B mit Unterbrechung hat 12 × 6 × 4 und endet mit 0,668150 kg. Ihre Bezugstiefen unterscheiden sich. Für den Vergleich werden die Wassermengen auf die Außenfläche bezogen. Die Rohmassen sind nicht direkt vergleichbar.

| Maximaler Schritt in Minuten | Schritte | Endmasse in kg | Massensaldo in kg | Wärmesaldo in J |
| ---: | ---: | ---: | ---: | ---: |
| 30 | 48 | 1,396150194 | −1,53 × 10⁻¹⁰ | −5,08 × 10⁻⁴ |
| 15 | 96 | 1,396117185 | −4,03 × 10⁻¹¹ | −9,47 × 10⁻⁵ |
| 7,5 | 192 | 1,396180457 | −1,66 × 10⁻¹¹ | −5,26 × 10⁻⁵ |
| 3,75 | 384 | 1,396208165 | −8,83 × 10⁻¹¹ | −2,93 × 10⁻⁴ |
| 1,875 | 768 | 1,396223808 | −4,28 × 10⁻⁹ | −1,09 × 10⁻² |

Bei Halbierung des Zeitschritts sinkt die maximale Abweichung der Endfelder bei der Temperatur von 0,02762 auf 0,00352 K und bei der relativen Feuchte von 0,2266 auf 0,0269 Prozentpunkte. **Die Gesamtwassermenge nähert sich anfangs nicht monoton an.** Die letzte Massendifferenz beträgt 0,00001564 kg. Der Wärmesaldo ist beim feinsten Schritt größer als zuvor. Die getrennte fachliche Validierung muss diese Beobachtung einordnen und geeignete Toleranzen festlegen.

[Prozess und Abbruch](tests/solver.rs) · [Zeitschrittversuch](tests/uebergaben.rs) · 2D- und 3D-Laufordner (`Testlaeufe/UI-07/Laeufe`)

## Länder und Arbeitsberichte

[Die Kontextprüfungen](tests/laender.rs) durchlaufen DE, AT und IT mit jeweils 13 Prüfthemen. Deutschland enthält 16, Österreich 9 und Italien 22 Einträge in der Gebietsauswahl. Der Test durchläuft pro Thema jedes angebotene Gebiet. Ein unpassendes Land, fremdes Gebiet, fehlende Angaben, eine teilweise oder vollständig beschriebene Quelle, gültige und ungültige Schalttage sowie Wechsel von Stichtag, Nutzung, Vorhaben und Paketversion werden getrennt geprüft. Die Ausgabe eines früheren Kontexts wird nicht automatisch übernommen.

Damit ist die Auswahl und Zuordnung geprüft. Es sind **keine rechtsverbindlichen Grenzwerte** implementiert. Die Prüfung eines Datums oder eines Vermerks ersetzt keine fachliche Grenzwertprüfung. Ohne freigegebene Verfahrensregeln bleiben alle Themen auch bei vollständig ausgefüllter Quelle offen. Die drei Pakete lassen sich unabhängig weiterentwickeln.

## Was der Plattformvergleich abdeckt

Die Windows-Datei wurde im Linux-Gast erneut geöffnet. Für beide Varianten wurden die darin enthaltenen Eingaben für Wärmeschutz, Wärmebrücke, Energie und Raumklima, Licht und Schall neu berechnet. Die Feuchtefelder wurden aus den beiden gespeicherten Läufen gelesen. Beim Zahlenvergleich wird die Differenz durch das Maximum aus 1 und den beiden Beträgen geteilt. Verglichen werden die Ergebniswerte und ihre Struktur. Laufnummern und verstrichene Zeiten sind davon ausgenommen.

Die normierte Abweichung lag beim Vergleich der zehn Ergebnisgruppen unter 4 × 10⁻¹⁶. Die beiden Kontrollbilder des Gebäudes und des Entwurfs stimmen im CPU-Renderer unter Windows und Linux bytegenau überein. Für die grafische Grat-Prüfung wurde ein eigener Arch-Gast ohne Netzwerkkarte, Freigaben oder persönliche Daten eingerichtet und das Dateisystem aus einem geprüften Grat-Test-ISO schreibgeschützt eingehängt. Ein lokaler virtueller Bildschirm zeigt die Niri-Fenster über Xwayland. Im Paketversuch (`Testlaeufe/Grat-03/environment.json`) wurde das mitgelieferte Linux-Archiv im Testgast entpackt und jede darin verzeichnete Prüfsumme kontrolliert. Die beiden Startskripte öffneten Haus am Hof jeweils in ihrer Sprache. Niri 26.04 meldete KIONOV.buildingphysics als fokussiertes Fenster. Die Aufnahmen stammen aus dem virtuellen Bildschirm dieser Sitzung. Die Arch-Basis und das Test-ISO `Grat-labthree.iso` wurden vor und nach dem Lauf anhand ihrer Prüfsummen kontrolliert.

Die persönliche Grat-Sitzung, die Dateizuordnung und die Installation in einer dauerhaft genutzten Grat-VM waren kein Teil des Versuchs. QEMU hat in seinen Startprotokollen einzelne Hinweise zum WHPX-Zustand und zu Windows-Ereignissen ausgegeben. In der absichtlich netzlosen Testumgebung meldete der Gast Wartezeiten beim Netzwerkstart und beim Anhalten der seriellen Anmeldung. Für die technische Bewertung zählen die vollständigen Ergebnisvergleiche, die Bildprüfsummen, die Rückgabe des Gasts und das reguläre Ende der VM.

- **Offen für Linux** sind ein separat bereitgestelltes und geprüftes natives Hygro3D-Programm, die alternative eframe-Ausgabe mit nativem Wayland und weitergehende Tests auf anderen Distributionen. Die portable Ausgabe setzt X11 oder Xwayland voraus.
- **Offen für macOS** sind Build, Paket und Bedienprüfung.
- **Offen für die fachliche Freigabe** bleiben unabhängige Benchmarks, Messreihen, eine belastbare Datenbasis für Produkte, die Validierung der numerischen Verfahren und je Gebiet freigegebene Regelstände. Die Fachgrenzen sind in [Verfahren.md](Verfahren.md) beschrieben.
- **Offen für dauerhafte Nutzung** bleiben größere reale Planungsmodelle, Dauerbetrieb, signierte Pakete und die Übergabe an CORE und site. Der bestehende Plan-Export wird lesend übernommen.

[Aufbau und Schnittstellen](Architektur.md) · [Befehle zur Reproduktion](Entwicklung.md) · Prüfsummen (`Pruefsummen.sha256`) · [Übergabe an die fachliche Prüfung](Freigabe.md)
