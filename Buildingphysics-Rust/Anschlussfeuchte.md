# Anschlussfeuchte · Umidità dei nodi

## Haus am Hof · 0.6.0-alpha.11

**Alle-Anschluesse.cmd** oder **sh Alle-Anschluesse.sh** öffnet die synthetische Variante B. **Anschlüsse untersuchen** rechnet die 120 Linien über 24 Stunden. Ohne Zusatzannahmen bleiben 12, im früheren Beispiel 95 Linien berechenbar. Gleichartige Schnitte werden je Lauf nur einmal gerechnet. Die Abdeckung sagt nichts über die Nachweistauglichkeit aus.

- Innenwände verwenden den zugeordneten Aufbau in Planstärke (hier H-I120). Neun T-Stöße und zwei achsgleiche Fortsetzungen an einspringenden Ecken werden unterschieden. Im Eckfall müssen beide Außenwände denselben Aufbau und rechtwinklige Außenrichtungen haben. Die Innenwand ist zentriert. Die beiden Wetterseiten behalten ihre Richtung. Ecklinie und Innenwand sind getrennte lokale Studien, ihre Bilanzen dürfen nicht addiert werden.
- Zehn ebene Dachränder verwenden den Schichtaufbau H-R von oben nach unten, mit idealisiertem Gehrungsstoß. Dachneigung, Attika und Dachüberstand sind nicht enthalten.
- Türen brauchen eine eigene Bestätigung. Sie teilen Abstand, Tiefe, Ansichtsbreite und Testmaterial mit dem Fensterersatzrahmen. Die bodengleiche Schwelle sitzt auf einer Bodenplatte mit festem Erdrand. Ohne Bodenplatte, bei Höhenversatz oder mehrdeutiger Raumzuordnung bleibt sie offen. Türblatt, Fugen und Abdichtungen fehlen. Der Ziegel im Testprofil ist ein Platzhalter.

**Detailannahmen → Herstellerdaten** zeigt die [Produktwerte](fixtures/Produkte.json) samt Einheiten. Die Auswahl gilt für die Variante und sperrt die zugehörigen vereinfachten Rechnungen. Für einen Produktnachweis fehlen Detailgeometrie und Feuchtekennlinien. Quellenstand 14.12.2026.

- [REHAU GENEO, ift 402 41339/8 R1](https://www.rehau.com/downloads/488452/ift-rosenheim-geneo.pdf#page=1) gilt nur für die geprüfte Kombination. Uf ist ein Rahmenkennwert. Betroffen sind die Fenster.
- [Schöck Isokorb XT Typ K, TI 02/2024 S. 34](https://www.schoeck.com/viewfile/8697/Technische_Information_Schoeck_Isokorb_XT_fuer_Stahlbetonkonstruktionen__8697__.pdf#page=34) beschreibt Variantenmaße. Die thermische Trennung schließt die Rechnung als durchgehende Platte aus.
- [pro clima EXTOSEAL ENCORS](https://de.proclima.com/produkte/verbindungsmittel/absperrklebebaender/extoseal-encors/technische-daten) ist hier für Fensterbänke und Schwellen vorgesehen. Der sd-Wert ist ausschließlich als Untergrenze erfasst.

### Italiano · 120 nodi

**Tutti-nodi.cmd** o **sh Tutti-nodi.sh** apre la variante B sintetica. Scegliere **Analizza nodi**. Il test di 24 ore aggiunge nove tramezzi a T e due prolungamenti centrati negli angoli rientranti (120 mm), dieci bordi di tetto piano con giunto idealizzato e quattro lati della porta. Non sommare i bilanci locali. Il telaio fittizio in laterizio usa le misure delle finestre. La soglia a filo richiede un pavimento a terra con condizioni costanti. Mancano anta, giunti e impermeabilizzazione.

In **Ipotesi di dettaglio → Dati dei produttori** le tre fonti sopra riportate valgono per la variante. Selezionando GENEO si sospende il calcolo delle finestre, con Isokorb quello dei balconi e con EXTOSEAL quello di davanzali e soglie. Il valore sd è un limite inferiore. Le schede non forniscono tutte le curve e geometrie necessarie. Nessuna approvazione tecnica.

## Neue Detailmodelle · 0.6.0-alpha.10

Mit **Fenster-Sockel.cmd** oder **Balkon.cmd** unter Windows und den entsprechenden .sh-Startern unter Linux öffnet sich Variante B eines synthetischen Beispiels. Unter **Anschlüsse untersuchen** startet die Rechnung. Das Haus am Hof zeigt in A die bisherige Standardwand. In B kommen ein vereinfachter Rahmen, Boden- und Geschossdecken hinzu. Die Ziegelkennlinie im Ersatzrahmen ist ein Platzhalter für die technische Prüfung. Keine der Testkombinationen ist eine Produktempfehlung.

In eigenen Projekten unter **Hygrothermik → Anschlüsse aus Plan → Detailannahmen** die gewählten Modelle für die aktive Variante einschalten. Die Parameter gelten jeweils für alle passenden Anschlüsse dieser Variante. Auch bei einer Planaktualisierung bleiben diese lokalen Annahmen erhalten. Abweichende Fenstertypen benötigen getrennte Varianten. Prüfen, ob Annahmen und Plan nach jeder Änderung noch zusammenpassen.

- **Fenster** benötigen Wandaufbau, nordbezogene Richtung, Öffnung und ein explizit gewähltes Ersatzmaterial. Aus dem Außenabstand, der Rahmentiefe und der Ansichtsbreite entsteht ein homogener Rahmenblock. Der Schnitt endet geschlossen am Übergang zur Verglasung. Sturz, Laibung und Brüstung unterscheiden sich in der Orientierung der dem Wetter ausgesetzten Flächen. Glas, Fugen, Dichtungen und Blechabdeckungen sind nicht modelliert.
- **Sockel** benötigen eine zugeordnete Bodenplatte mit Kennlinien. Die Schichtenfolge verläuft vom Erdreich zum Raum. An Unterseite und Stirnseite der Platte werden Temperatur und relative Feuchte direkt vorgegeben. Die Wand darüber liegt an Außenluft. Ausgeschlossen sind erdberührte Wände. Bodenvolumen, Abdichtung und Grundwasserströmung sind nicht enthalten.
- **Balkon** erfordert eine ebene, durchgehende Platte ohne Öffnungen, mit passender Dicke und identischem Wandaufbau ober- und unterhalb. Die Ermittlung der Auskragung nutzt drei Schnitte durch die Plankontur und zieht die halbe Wanddicke ab. Die Schichten der Geschossdecke laufen ohne thermische Trennung durch. Auf der Außenplatte werden Oberseite, Stirnseite und Unterseite unterschiedlich bewittert.
- **Materialien** enthalten die drei bisherigen Kurven und zehn mittlere [Tampere-Kennlinien](fixtures/Tampere/README.md). Für zugeordnete Bauteile die [Bibliothek](fixtures/Tampere/Bibliothek.json) in Plan oder buildingphysics einlesen. Quelle und Kennwerte müssen zusammenpassen. Die Kennlinien für Aufnahme und Abgabe wurden auf Dateiintegrität geprüft. Die App verwendet den mittleren Verlauf ohne Wechsel zwischen beiden Ästen.

### Italiano · Dettagli

Avviare **Finestre-Basamento.cmd** o **Balcone.cmd** oppure gli script .sh in Linux. Selezionare **Analizza nodi** nella proposta B. Gli esempi sono sintetici. Il laterizio usato nel telaio fittizio verifica il funzionamento del programma. Non rappresenta un prodotto reale.

In **Igrotermia → Nodi da Plan → Ipotesi di dettaglio** attivare i modelli per la variante selezionata. Le ipotesi sono comuni ai nodi compatibili della variante e rimangono dopo le modifiche della pianta. Controllarle a ogni revisione. Per le finestre occorrono arretramento, profondità, larghezza a vista e materiale equivalente. Sono esclusi vetro, sigillature e giunti. Il basamento richiede il pavimento a terra e condizioni costanti di temperatura e umidità sul bordo del terreno. Il balcone richiede una soletta continua, orizzontale, senza fori né taglio termico. L’aggetto deriva dalla geometria di Plan. Le [dieci curve medie di Tampere](fixtures/Tampere/README.md) sono disponibili nella [libreria di prova](fixtures/Tampere/Bibliothek.json).

## Deutsch

**Anschlussfeuchte.cmd** oder unter Linux **sh Anschlussfeuchte.sh** öffnet die Anschlussliste. Mit **Öffnen** eine aktuelle Planverknüpfung oder Studie auswählen. Im Menü **Hygrothermik → Anschlüsse aus Plan** auf **Anschlüsse untersuchen** klicken. Über **Wärmebrücken → Feuchte untersuchen** lässt sich auch der markierte Anschluss übernehmen.

1. Plan liefert Bauteile, Schichten, Orientierung und Anschlusslinien. Bei fehlender Orientierung den Standort prüfen. Eine Wetter-CSV am Standort bestätigen. Wetter für mehrere Fassaden muss richtungsneutral vorliegen. Fassade, Regen und Strahlung werden je Außenfläche angesetzt.
2. Unter **Bauteile → Bibliothek** lassen sich die [Testaufbauten](fixtures/Hygro-Aufbauten.json) im gemeinsamen Format KIONOV.library/2 laden. Die fünf Beispiele dienen der Funktionsprüfung. Materialquelle, Trockenleitfähigkeit, Dichte, Wärmekapazität und µ müssen zu einer der mitgelieferten OpenHAM- oder Tampere-Kurven passen. Auch bei gleichem Namen gibt es keine automatische Ersatzkurve. [Herkunft der Daten und Lizenz](Solver64/fixtures/OpenHAM-LICENSE.txt).
3. Für importierte Pläne sind zugeordnete Schichtaufbauten erforderlich. Das mitgelieferte Muster und im Programm erzeugte freie Raumgeometrien können ihre ausgewiesene Standardwand verwenden. Ein nicht berechenbarer Anschluss bleibt mit Begründung offen. **Offen** zeigt auch abgebrochene Einzelrechnungen mit Solverfehler. Ein manueller Abbruch verwirft den gesamten neuen Lauf.
4. Zum Ändern der Eingaben in Entwurf B **Bauteilschnitt** wählen. Dauer, Ausgabeintervall, Zeitschritt, Startwerte, Innenklima und Regenparameter gelten auch für die Anschlüsse. Die Rasterweite beträgt 1 m geteilt durch die Zahl der X-Zellen, begrenzt auf 20 bis 100 mm. Schichtgrenzen werden immer berücksichtigt. Der Schalter für 3D und die künstliche Fuge betreffen nur den einzelnen Bauteilschnitt.
5. Bei einer verknüpften Studie kann **Bei Planänderung neu rechnen** für eine Variante der laufenden Sitzung aktiviert werden. Nach erfolgreicher Übernahme einer Planrevision startet die Berechnung im Hintergrund. Bei Konflikten bleibt die Übernahme gesperrt. Änderungen an Eingaben oder Solverstand machen alte Ergebnisse inaktiv. Im Bericht erscheinen nur aktuelle Ergebnisse.
6. **Bericht** enthält eine Zusammenfassung, die vollständige Zuordnung in JSON und die Datei **Anschlussfeuchte-DE.csv**. Der Laufcode im Rechenprotokoll führt im lokalen Datenordner unter **Laeufe** zur Eingabe, Wetterreihe und den vollständigen Feldern. Identische Schnitte mit gleicher Orientierung teilen sich einen Lauf.

### Modell und Aussagekraft

Der [Solver 64](Hygro3D.md) berechnet instationäre, idealisierte 2D-Schnitte je Meter Anschluss. Außen- und Innenecken haben rechtwinklige Schenkel mit einem Meter Auslauf und eine idealisierte Gehrung. Bei T-Anschlüssen läuft die Außenwand durch. Innenwände und Zwischendecken schließen raumseitig an. Eine Geschossdecke verlangt übereinstimmende Außenwände ober- und unterhalb. Für Flachdächer wird eine horizontale Wetterfläche angesetzt. Die Enden sind geschlossen. Schwerkraft wirkt bei aktivierter Option nur im Vertikalschnitt. Für alle beheizten Räume gilt dasselbe vorgegebene Innenklima.

Gemeldet werden getrennte Extremwerte für Temperatur und relative Feuchte an den raumseitigen Materialzellen über die gespeicherten Zeitpunkte nach dem Start. Die Spitzen können unterschiedliche Orte und Zeiten haben. Δ g/m ist die Änderung der Wassermasse des gesamten Schnitts zwischen Anfang und Ende. Der Regeneintrag ist separat ausgewiesen. Diese Werte sind keine Oberflächentemperatur, Schimmelprognose oder baurechtliche Freigabe. Die Rechnung ändert keine ψ-Werte.

Türdetails, komplexe Erdanschlüsse, thermisch getrennte Kragplatten, schräge Dächer, nicht rechtwinklige Geometrien, Außenwandwechsel am T-Stoß, unbeheizte Zonen und parallele Materialpfade benötigen weitere Detaildaten. Für längere Zeiträume bei Bedarf das Ausgabeintervall vergrößern. Pro Schnitt gelten maximal zwei Millionen Rasterplätze über alle Ausgaben.

## Italiano

Aprire **Umidita-nodi.cmd** o **sh Umidita-nodi.sh**. Selezionare un progetto collegato a Plan, verificare il nord e confermare i dati climatici del sito. In **Igrotermia → Nodi da Plan** scegliere **Analizza nodi**. Il filtro **Aperti** mostra il motivo per ogni nodo escluso. Per un progetto collegato attivare **Ricalcola alle modifiche del piano** per una variante durante la sessione. Le modifiche incompatibili richiedono una verifica. Interrompendo il calcolo si conservano i risultati precedenti ancora validi.

In **Elementi** caricare la [libreria di prova](fixtures/Hygro-Aufbauten.json). Le stratigrafie sono sintetiche. Occorrono curve igrotermiche coerenti con fonte e proprietà dei materiali. I dati meteo devono essere indipendenti dall’orientamento della facciata. Periodo, clima interno, passo di calcolo e griglia si impostano in **Sezione** nella proposta B.

Il modello 2D per metro comprende angoli interni ed esterni ortogonali, tramezzi, bordi di solai e tetti piani. Le sezioni sono idealizzate con bracci da un metro. Porte, terreno complesso, strati paralleli, zone non riscaldate e geometrie speciali richiedono ulteriori dettagli. Gli estremi riguardano le celle interne ai tempi salvati dopo l’inizio. La variazione di acqua in g/m riguarda l’intera sezione. La relazione include **Umidita-nodi-IT.csv** e i dati in JSON. Il calcolo non certifica l’assenza di muffa o la conformità normativa.

## CLI

```sh
kionov-buildingphysics --joint-hygro --de --save Hof.kionovbp --export Hof-DE
kionov-buildingphysics Hof.kionovbp --it --export Hof-IT
cargo test --release --locked --test joint_hygro
cargo test --release --locked --lib moisture_batch_from_plan
```

Die CLI untersucht die aktive Variante. Die Anzahl offener und fehlgeschlagener Details steht in den Ergebniszeilen. Ein erzeugter Bericht allein belegt keine vollständige Berechnung.

## Alpha 12 · Einbaudetails und Langzeitläufe

Einbaudetails.cmd oder unter Linux Einbaudetails.sh öffnet die Gebäudeansicht. Eine Linie auswählen, einzeln untersuchen und im Schnitt eine Zelle wählen. Der Zeitregler wechselt den Feldzustand. Die Bilanz beschreibt die Wasseränderung je Meter Schnitt. Rot und Blau zeigen die Verteilung der berechneten Werte. Sie sind keine Grenzwerte.

Windows liest zusätzlich die Einbaumaße aus dem zugehörigen Stand der kplan-Datei. Beim Austausch über bp-plan.json müssen sie unter model.window_details mit der Fenster-ID übertragen werden. Fehlen Angaben, die ausgewiesenen Annahmen prüfen. Die Laibung und der Sturz bilden die Überdämmung ab. Der untere Anschluss enthält keine detaillierte Blechgeometrie. Ersatzmaterialien für Rahmen, Fuge und Dichtung sind keine geprüften Produkte.

Für einen einzelnen Anschluss im Beispiel mit einer lokalen Wetterdatei verwenden Sie im Programmordner einen neuen Ausgabepfad und eine neue Projektdatei.

```
KIONOV-buildingphysics.exe --joint-hygro --installation-example --joint-index 1 --joint-weather Bozen-ERA5-2020-2022.csv --save Bozen.kionovbp --export Ergebnis
```

Der Index zählt ab 1 in der ursprünglichen Reihenfolge. Ohne Index werden alle geeigneten Linien untersucht. Für die Wiederverwendung müssen Eingabe, Solver und geprüfte Ergebnisdateien zusammenpassen. Die Felddateien bleiben im lokalen Laufverzeichnis. Verknüpfungen allein enthalten keine Felder.

Die Bilanz ordnet jede Änderung zwischen zwei gespeicherten Zuständen dem Monat des Intervallendes unmittelbar vor dem UTC-Zeitpunkt zu. Bei Monatswechseln sind Verschiebungen bis zu einem Ausgabeintervall möglich. Zunahme und Trocknung summieren positive und negative Änderungen getrennt. Zwischenwerte und Extremwerte innerhalb eines Intervalls können fehlen. Der Solver kann das Ausgabeintervall zur Begrenzung der Datenmenge vergrößern.

## Posa e serie pluriennali

Aprire Dettagli-posa.cmd o Dettagli-posa.sh. Selezionare un nodo nell’edificio, avviare il calcolo singolo e scegliere una cella nella sezione. Il cursore cambia l’istante visualizzato. I colori non indicano la conformità. Su Windows la posa viene letta dal file kplan. Per lo scambio JSON usare model.window_details con l’identificativo della finestra. Controllare le ipotesi e i materiali equivalenti di telaio, giunto e guarnizione. La scossalina non è modellata in dettaglio.

Nel comando sopra aggiungere --it. L’indice parte da 1. Conservare i risultati locali per riaprire i campi. Il bilancio in g/m somma separatamente gli aumenti e le diminuzioni tra stati salvati. L’intervallo è assegnato al mese immediatamente precedente il suo istante finale UTC. Il solver può aumentare il passo di uscita. I picchi intermedi possono mancare. Nessuna approvazione per verifiche normative.
