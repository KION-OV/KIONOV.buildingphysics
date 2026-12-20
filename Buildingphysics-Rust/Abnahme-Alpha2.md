# KIONOV.buildingphysics · 0.6.0-alpha.2

> Dieser Bericht dokumentiert einen früheren Testlauf. Pfade unter `Testlaeufe/` verweisen auf lokale Protokolle und Bilder. Die [Anleitung zum Nachprüfen](../CONTRIBUTING.md) beschreibt die Tests im aktuellen Quellstand.
13. Dezember 2026 · Lokale Entwicklungsfassung · DE und IT

[Beispiel starten](Beispiel-Start.cmd) · [40 Ansichten je Sprache](Einblick.html) · Designstandard (`../../KIONOV-Design/Standard.md`) · Vorheriger Vergleich mit den Mockups (lokale Designstudie)

## Oberfläche

Der gemeinsame Rahmen und die Menüführung eignen sich für die nächste Erprobung. Die 17 Fachziele bleiben über das gruppierte Menü direkt erreichbar. Die Kopfzeile enthält Suche, Sprache und Dateiaktionen. Der Bericht ist ein eigenes Ziel, der Export eine Aktion. Montserrat und Inter, Auswahlmarkierung, Zahlenkolonnen, Kennwerte, Kontextleiste und Status folgen dem App-Standard. Die räumliche Darstellung und die getrennten Ergebnisfelder bleiben fachspezifisch.

| Prüffall | Beobachtung |
| --- | --- |
| Modell (`Testlaeufe/Nativ2/Ende.png`) und [Grundriss](Einblick/02-Grundriss.png) | F-21 ist im Modell und im Kontext erkennbar. Die Beschriftung von 0.03 liegt frei im Raum. |
| Relative Feuchte (`Testlaeufe/Nativ2/Feuchte1.png`) → Wetter (`Testlaeufe/Nativ2/Klima.png`) → zurück (`Testlaeufe/Nativ2/Feuchte2.png`) | 05.12.2020, 18 Uhr UTC, Schnitt 3 von 4, Messstelle und Messgröße erhalten. Die Isolinien liegen hinter den Zahlen. |
| Schallwege (`Testlaeufe/Nativ2/Schall.png`) und Rückkehr (`Testlaeufe/Nativ2/SchallZurueck.png`) | Beide Aufnahmen sind bytegleich. Bei 660 × 540 (`Testlaeufe/Nativ2/Klein.png`) sind für die vollständige Beschriftung und Legende einige Scrollschritte (`Testlaeufe/Nativ2/Klein-Scroll.png`) nötig. |
| [Varianten](Einblick/19-Varianten.png) und [Nachweise](Einblick/21-Nachweise.png) | Ein A/B-Schalter, rechtsbündige Werte, Prüfplan im Projekt. Die noch fehlende Gebietswahl bleibt sichtbar. Ein Ortsname allein aktiviert keine regionale Freigabe. |
| 90 Bedienprüfungen (`Testlaeufe/Design2-103050/Bedienpruefung.txt`) | Unter anderem beide Sprachen, Pfeiltasten und Eingabe für den zweiten Treffer, leere Suche, Abbruch aus A, Speichern, Wiederöffnen, Neuberechnung und Schutz offener Änderungen. Getestete Größen 1440 × 900, 1280 × 720, 720 × 680 und 660 × 540. |

Windows-Paket (`Testlaeufe/Windows-Alpha2/Pruefprotokoll.txt`) mit zehn neu berechneten Resultaten und zwei erhaltenen Hygrothermikläufen. PDF, CSV und JSON stimmen je Sprache byteweise mit der Vorlage überein. Offline-Galerie (`Testlaeufe/Galerie-Alpha2b/Test.txt`) mit Chromium geprüft.

Linux (`Testlaeufe/Linux-Alpha2/environment.json`) und Grat (`Testlaeufe/Grat-Alpha2/environment.json`) liefen in eigenen netzlosen Arch-Testgästen. Für Grat wurde das geprüfte Abbild labseventeen schreibgeschützt mit Niri und Xwayland verwendet. Die Paketstarter öffneten Deutsch (`Testlaeufe/Grat-Alpha2/Grat.png`) und Italienisch (`Testlaeufe/Grat-Alpha2/Italiano.png`). Die größte normierte Abweichung gegenüber Windows betrug bei den zehn internen Ergebnisgruppen 3,37 × 10⁻¹⁶ oder weniger. Die persönliche VM blieb unberührt. Neue externe Hygro3D-Läufe wurden unter Windows geprüft. Offen bleiben der echte Arbeitsplatz in Grat, Vorlesesoftware, macOS und die fachliche Freigabe.

## Was die Rechnungen belegen

43 Rust-Tests einschließlich externer Prozesse (`Testlaeufe/Volltest-Alpha2.txt`) · [Vier zusätzliche Gegenproben](tests/gegenprobe.rs) · [Methoden und Grenzen](Verfahren.md). Die Rechenverfahren blieben unverändert. Die Signaturen der Eingaben bleiben kompatibel mit Alpha 1. Gleichheit zwischen Betriebssystemen zeigt Reproduzierbarkeit. Für Genauigkeit zählen die unabhängigen Vergleichsfälle.

| Verfahren | Ergebnis im Kontrollfall | Grenze und nächster Prüfschritt |
| --- | --- | --- |
| Wärmeschutz | 20 cm bei λ = 0,5 W/(m·K), Rsi + Rse = 0,17 m²K/W. U = 1,754386 W/(m²K), bei 20 K ergibt sich 35,087719 W/m². H des Prüfraums = 99,073684 W/K. Alle Sollwerte getroffen. | Mehrschichtige und inhomogene Aufbauten gesondert beurteilen. |
| Wärmebrücken | Ungestörte Platte bestanden. Im Detail steigt Ψ von 0,10702 auf 0,11125 W/(m·K), χ von 0,00580 auf 0,00605 W/K und die innere Temperatur von 6,634 auf 7,013 °C. | Noch gitterabhängig. Weiter verfeinern und mit einem unabhängigen Referenzdetail vergleichen. |
| Wetter | Vorne, 60° schräg und rückseitig ergeben 2, 1 und 0 mm Schlagregen. Die Vorgabe 0,7 mm hat Vorrang. Vertikale Bestrahlung Ost/West 604 und 124 W/m². | Die implementierte Näherung ist rechnerisch konsistent. Die Exposition am konkreten Gebäude erfordert eigene Daten. |
| Energie und Raumklima | 24,25922064 kWh Heizbedarf in 24 h wie analytisch berechnet. Bei freier Abkühlung sinkt der Fehler von 0,202752 auf 0,025749 K bei 60 gegenüber 7,5 Minuten. CO₂-Test bestanden. | Stundenwerte haben einen messbaren Zeitdiskretisierungsfehler. Langzeittest mit 30 synthetischen Jahren prüft die Verarbeitung. |
| Tageslicht | Gleichmäßiger Himmel ohne Reflexionen, analytisch 390,295 lx, berechnet 390,510 lx. Maximale Punktabweichung 2,204 lx. | Direkte Sonne, Mehrfachreflexion und reale Verschattung separat validieren. |
| Akustik | Direktschall 5,479639 ms. Energetische Pegelsumme und Wegeanteile stimmen über sieben Bänder. Im Fassadenfall 21,28 m² Absorptionsfläche, 41,80456 dB Gesamtdämmung und 32,23966 dB innen. Fehlende Glaswerte sperren das Ergebnis. T₃₀ im Kontrollraum 0,540969 s gegenüber 0,525247 s nach Eyring. | Rund 3 % Unterschied zur Näherung. Im Modell zählt die größte angrenzende Trennwand. Glasabsorption wird mit 60 % der Wandabsorption angesetzt. Außenwände und Fenster werden für den Raum zusammengefasst. Für einzelne Fassaden, Flanken, Körperschall und tiefe Frequenzen fehlen Messvergleiche. |
| Hygrothermik | 2D, 3D und Abbruch bestanden. Letzte Halbierung auf 1,875 Minuten ergibt maximal 0,00352 K und 0,02692 Prozentpunkte Differenz. | Gesamtwasser nähert sich anfangs nicht monoton an. Der Betrag des Wärmerests steigt zuletzt von 0,000293 auf 0,010892 J. Gegen die umgesetzte Energie normieren, Toleranzen festlegen und mehrjährige Feuchtefälle prüfen. Die Probe dauert nur 24 h. |

Kein bestätigter Rechenfehler in den abgeglichenen Sollwerten. Priorität haben die Gitterstudie und die Einordnung der Wärme- und Wasserbilanz. Vor Nachweisen für Südtirol oder weitere Gebiete müssen die jeweiligen Verfahren, Eingabedaten und fachlichen Freigaben vorliegen.
