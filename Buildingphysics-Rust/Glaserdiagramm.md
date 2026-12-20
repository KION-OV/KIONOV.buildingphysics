# Glaserdiagramm · Diagramma di Glaser

Windows · `Glaserdiagramm.cmd` (DE) / `Diagramma-Glaser.cmd` (IT)

CLI · `kionov-buildingphysics --glaser --de` / `kionov-buildingphysics --glaser --it`

## Deutsch

Unter **Hygrothermik → Glaserdiagramm** wird der aktive Bauteilschnitt von außen nach innen ausgewertet. Bei Gebäuden den zugeordneten Schnitt im rechten Bereich wählen. „Schichten öffnen“ führt zum Materialaufbau. Schichtdicke, Wärmeleitfähigkeit, μ, Rsi und Rse kommen aus dem aktiven Aufbau. Änderungen daran fließen beim nächsten Anzeigen ein.

Der Prüffall beginnt trocken. Innen- und Außentemperatur kommen aus dem Wärmeschutz, die Raumfeuchte aus der Hygrothermik. Außen sind 80 % relative Feuchte voreingestellt. Manuelle Klimawerte gelten für diese Ansicht und können zum Vergleich der Varianten beibehalten werden. „Vorgaben laden“ übernimmt wieder die aktuellen Projektwerte. Die Monatsauswahl legt nur 28, 30 oder 31 Tage fest. Sie lädt keine Wetterdaten. Die Eingaben werden nicht in die Projektdatei übernommen.

- Die horizontale Achse zeigt die Summe der diffusionsäquivalenten Luftschichtdicken sd in Metern oder die geometrische Tiefe in Millimetern. Druckangaben in Pa. Nummern im Diagramm entsprechen der Schichtfolge.
- Die durchgezogenen Kurven zeigen den berechneten Wasserdampfteildruck p und den Sättigungsdampfdruck ps. Bei Tauwasser erscheint zusätzlich der freie Druckverlauf zwischen den Luftzuständen. Punkte kennzeichnen gespeichertes Wasser. Die Tabelle enthält die kumulierten Positionen der Schichtenden sowie feuchte Zwischenknoten (*). An der Mausposition erscheinen die Werte des nächstgelegenen Rechenknotens.
- Die ausgewiesene Masse im Bauteil umfasst keine Oberflächenkondensation. Diese wird separat gemeldet. Die Ansicht zeigt die Hauptschichten ohne parallele Holzpfade oder Wärmebrücken.
- In der **Monatsbilanz** der KlimaHaus-Feuchteprüfung verwendet dasselbe Diagramm die dort berechneten Monatszustände einschließlich Feuchteübertrag und Rücktrocknung. Maßgeblich sind dort der gewählte Pfad und das konfigurierte Monatsklima.

## Italiano

In **Igrotermia → Diagramma di Glaser** si esamina la sezione attiva dall’esterno all’interno. Con “Apri strati” si accede ai materiali. La vista usa spessori, conduttività, μ e resistenze superficiali del progetto.

Il mese di prova inizia a secco. Le temperature e l’umidità interna provengono dal progetto. L’umidità esterna predefinita è dell’80 %. I valori manuali rimangono nella vista anche cambiando variante. “Ripristina valori” ricarica i dati del progetto. Il mese determina solo la durata di 28, 30 o 31 giorni. La vista non importa il meteo e non salva il clima di prova nel progetto.

L’asse orizzontale mostra la somma degli sd in metri oppure la profondità in millimetri. Le curve indicano pressione di vapore p e pressione di saturazione ps in Pa. In presenza di condensa, la linea tratteggiata rappresenta il profilo libero e i punti indicano l’acqua accumulata. La tabella riporta i valori a fine strato e i nodi interni umidi (*). Il rischio di condensa superficiale viene segnalato separatamente. La vista considera solo gli strati principali. Nel bilancio mensile CasaClima il grafico segue il mese e il percorso selezionati, compresa l’umidità residua del mese precedente.

## Rechenweg und Grenzen · Metodo e limiti

Der vorhandene Monatskern in `src/klimahaus/static137/review/moisture/cycle.rs` berechnet die Temperaturen über die Wärmewiderstände und den Dampfdruck über sd = μ · d. Die Steigungsänderung des Druckprofils an den aktiven Kondensationsebenen ergibt mit der Wasserdampfdurchlässigkeit der Luft und der Zeit die flächenbezogene Masse. Die stationäre Näherung berücksichtigt weder Luftleckagen noch Schlagregen, kapillare Rückverteilung oder feuchteabhängige Materialkennwerte. Der Einzelmonat ist kein Jahresnachweis und keine Freigabe.

Il modello stazionario non considera infiltrazioni d’aria, pioggia battente, trasporto capillare o proprietà variabili con l’umidità. Il singolo mese non dimostra l’asciugatura annuale e non costituisce una certificazione.

Test · `cargo test --release --locked --lib glaser`
