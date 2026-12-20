# Einbau und Wasserbilanz · Posa e bilancio idrico

Stand 14.12.2026 · 0.6.0-alpha.12 · Technische Tests ohne Nachweisfreigabe

## Einbaudetails

[Windows](../../Einbaudetails.cmd) oder [Linux](../../Linux/Einbaudetails.sh) im gebauten Programmordner öffnen. In der Gebäudeansicht eine Linie auswählen. „Einzeln untersuchen“ berechnet diesen Anschluss. „Anschlüsse untersuchen“ bearbeitet alle geeigneten Linien. Unter „Schnitt“ zwischen Temperatur und relativer Feuchte wechseln und eine Zelle anklicken. Die Zeitreihe bezieht sich auf diese Zelle. Graue Linien haben kein aktuelles Ergebnis.

Der gemeinsame [Katalog](../../fixtures/Tampere/Bibliothek.json) enthält 38 Aufbauten. 20 neue Rechenvarianten nutzen die festen Aufnahme- und Abgabekurven von zehn Laborprodukten. [Herkunft und Einschränkungen](../../fixtures/Tampere/README.md). KIONOV.plan und buildingphysics verwenden dieselbe Rust-Bibliothek. Den Katalog in beiden Anwendungen importieren, falls er noch nicht eingerichtet ist.

Der synthetische Einbautest verwendet den vierlagigen Aufbau BP12-A3 und 15 Fenster. Einbautiefe 125 oder 145 mm, Rahmentiefe 82 mm, Fuge 12 mm, Überdämmung 28 mm. Für Rahmen, Fuge und Dichtung sind Ersatzkennlinien aktiv. Keine detaillierte Fensterbank, keine Aussage zur Zulässigkeit eines Produkts. Der separate Lesetest an einer vorhandenen Plan-Datei bestätigte für Fenster 125 die Werte 94, 82, 19 und 26 mm.

- Windows, 24 Stunden Beispielwetter. 120 Linien, 42 verschiedene Schnitte. 59.445 Zellstichproben, Felder und Bilanzen stimmen mit dem separat gestarteten Referenzprogramm Solver 64 überein. Das prüft die Anbindung an denselben Rechenkern.
- Änderung einer Fensterposition im verknüpften Testmodell. Beim nächsten Lauf wurden 116 Linien weiterverwendet und vier neu berechnet. Geänderte Innenfeuchte und beschädigte Felddateien wurden ebenfalls geprüft.
- 103 reguläre Rust-Tests und fünf separat ausgeführte Zusatztests einschließlich des Dreijahrestests. Windows-Paket mit deutschen und italienischen Exporten. Linux-Paket mit einer einzeln berechneten Fensterlaibung und beiden Sprachfassungen in einer isolierten Grat-Sitzung unter Niri mit Arch-Kernel. Kein Hardwaretest.
- [Gebäudemodell](Modello.png) · [Temperaturverlauf](Temperatur.png) · [Wasserbilanz](Bilanz.png)

## Außenecke W-1 / W-2 · Bozen

Separater Lauf mit der Standardwand und dem lokalen ERA5-Reanalysedatensatz für 2020–2022, keine Messung am Gebäude. 26.304 Wetterstunden, 60 Minuten Rechenschritt als Vorgabe, 24 Stunden angeforderte und 27 Stunden tatsächliche Feldausgabe. 36 Monate. Die Summe der monatlichen Änderungen entspricht der Differenz zwischen Anfang und Ende. Der Wasserbilanzfehler des Solvers beträgt rund −8,4 × 10⁻⁸ kg/m.

| Größe | Ergebnis |
|---|---:|
| Auftreffender Schlagregen | 270,70 kg/m |
| Aufgenommenes Regenwasser | 189,49 kg/m |
| Wasseränderung bis Ende August 2020 | +4.487,45 g/m |
| Wasseränderung bis Ende 2022 | −51,88 g/m |
| Tiefste Temperatur der raumseitigen Randzellen | 7,95 °C |
| Höchste relative Feuchte der raumseitigen Randzellen | 73,86 % |

Das Endergebnis allein verdeckt die zeitweise Wasseraufnahme. [Monatswerte](Wasserbilanz-DE.csv) und [Rechenweg](../../Anschlussfeuchte.md) erläutern die zeitliche Zuordnung. Das Archiv mit Wetter und vollständigen Feldern bleibt lokal. In tests/longterm12.rs ist der für die Wiederholung erwartete Archivpfad angegeben.

## Italiano

Avviare [Windows](../../Dettagli-posa.cmd) o [Linux](../../Linux/Dettagli-posa.sh). Selezionare una linea nell’edificio, avviare il calcolo e aprire la sezione 2D. Un clic su una cella ne mostra la serie temporale. Le linee grigie non hanno risultati aggiornati.

La prova sintetica di 24 ore comprende 120 nodi e 42 sezioni distinte. Dopo la modifica della posa di una finestra sono state ricalcolate quattro linee. Le altre 116 sono state riutilizzate. I materiali equivalenti di telaio, giunto e guarnizione e la parete a quattro strati sono ipotesi di prova.

La simulazione separata dell’angolo W-1 / W-2 usa la parete standard e i dati di rianalisi ERA5 per Bolzano dal 2020 al 2022. In 26.304 ore la variazione cumulata passa da +4.487,45 g/m a fine agosto 2020 a −51,88 g/m alla fine del triennio. Passo di uscita effettivo di 27 ore. [Dati mensili](Bilancio-idrico-IT.csv). Nessuna approvazione per verifiche normative.
