# ENE-03 · Anschlüsse und Wärmebrücken

Entwicklungsstand vom 13. Dezember 2026 mit [der zugehörigen PLAN-Analyse](https://github.com/KION-OV/KIONOV.plan/blob/main/Plan-Rust/src/analyse/ENE-03.md). Keine fachliche Freigabe. Die mitgelieferten Berichte aus Alpha 6 dokumentieren den vorherigen Stand.

## Einstieg

Unter Windows nach dem Bauen `Anschluesse.cmd` oder `Nodi.cmd` starten. Ohne Starter im Quellordner der Fach-App ausführen.

```sh
cargo run --release --locked --bin kionov-buildingphysics -- Beispiel/Bauteile.kionovbp --junctions --de
```

In **Wärmebrücken → Anschlüsse** nach Wänden, Decken, Öffnungen oder fehlenden Kennwerten filtern. Unter **Gebäude 3D** eine Linie anklicken. Der rechte Bereich zeigt Beteiligte, Längen, ggf. den Winkel, die Koordinaten und die idealisierte Rechnung. Die Farbe Orange zeigt offene Werte, Petrol eingegebene Werte und Dunkelblau die Auswahl. **Fuge und Anker** bleibt die eigenständige Detailrechnung.

In Entwurf B ψ und die Quelle für den angezeigten Anschlusstyp eintragen und speichern. Die angezeigte Anzahl umfasst alle gleich behandelten Linien. Für unterschiedliche Einbausituationen mit gleichem Schlüssel derzeit keine gemeinsamen Werte verwenden. Erst nach vollständiger Zuordnung lässt sich die Liste unter **In Bilanz verwenden** aktivieren. Dann ersetzt Σ ψL den pauschalen Linienansatz im Wärmeschutz und in der stündlichen Energiebilanz. Der Punktzuschlag χ bleibt einmal erhalten. Beim Speichern des Projekts werden die Eingaben mitgeführt.

## Bezug und Grenzen

- Plan liefert Raumachsen, Geschosshöhen, Zonen und angrenzende Flächen, Öffnungen, Platten, Niveau des Erdgeschosses, Treppenausschnitte und die im CAD angelegten Volumenkörper. Die Gebäudehülle folgt standardmäßig der waagerechten Decke. Ein ausgewähltes, überdeckendes Satteldach ohne Durchbrüche berücksichtigt Neigung, First, Giebel und zusätzliches Raumvolumen. Freie Volumenkörper sind keine zusätzlichen Räume.
- In Plan unter **Analyse → Anschlüsse** lassen sich unbeheizte Zonen und erdberührte Außenwände markieren. Die dynamische Bilanz schaltet dort die ideale Heizung und Kühlung ab bzw. ordnet die opake Fläche dem Erdkontakt zu. Die stationäre Übersicht bleibt eine Gesamtbilanz der modellierten Außenflächen mit gleicher Bezugstemperatur. Unterseiten oberhalb des Geländegeschosses ohne Nachbarraum grenzen an Außenluft.
- Der Abgleich verwendet die gespeicherte Planrevision. Die Fach-App rekonstruiert das Verzeichnis nach dem Import mit gespiegelter Y-Achse und bei lokalen Änderungen. Wandachsen und lichte Höhen bestimmen die Längen. Durchgehende Deckenränder werden einmal gezählt. Bodentiefe Öffnungen unterbrechen den Sockel. Aufgeteilte Öffnungen werden über ihre Kennung zusammengeführt. An einem Geschosswechsel ändern sich die Typen bei Rücksprung, überstehender Decke oder zusätzlicher Kragplatte. Gleiche Typen verwenden Anschlussart, beteiligte Aufbauten, Winkel und thermische Randbedingungen zur Zuordnung. Gemeinsame Linien werden für die dynamische Rechnung gleichmäßig auf die beteiligten Räume aufgeteilt.
- 2D-Vorschau mittels stationärer finiter Volumen für rechtwinklige Außen- und Innenecken, einfache T-Stöße mit durchgehender Außenwand und flache Dachränder. Je Schenkel 1 m ab Innenkante, adiabatische Schnittenden, Materialgrenzen im Netz, maximale Schrittweiten 40 und 20 mm. Die Differenz ist ein Hinweis auf Netzabhängigkeit. Ein Nachweis der Konvergenz erfordert weitere Verfeinerung und Prüfung der Schenkellängen. Die Ecküberdeckung folgt der relativen Tiefe in der jeweiligen Schichtfolge. Parallele Lagen werden flächengewichtet homogenisiert. T-Stöße enden an der Innenseite der Außenwand ohne Durchdringung. Die Bezugsflächen folgen bei Wänden dem Achsmaß und bei horizontalen Elementen der lichten Fläche. ψ ergibt sich aus L₂D abzüglich der ebenen Anteile. Negative Werte bleiben möglich.
- Die Vorschau wird nie automatisch als gesicherter Wert übernommen. Für Fenster, Türen, Gelände, geneigte Dachanschlüsse, unbekannte Ausführungsdetails und abweichende Winkel sind gesonderte Detailwerte nötig. Glasrand ψg gehört zum Fensterwert und ersetzt keinen Montageanschluss. Ein ausgefülltes Quellenfeld dokumentiert eine Zuordnung, keine unabhängige Prüfung. Gauben, Dachfenster, Teilhöhen, unbekannte Durchdringungen und thermische Trennelemente sind noch nicht vollständig modelliert.

## Prüfung und Ausgabe

Der Arbeitsbericht enthält im JSON das Verzeichnis mit Modellbezug und im CSV **Anschluesse-DE.csv** bzw. **Nodi-IT.csv** getrennte Spalten für Eingabe, Quelle, H, 2D-Vorschau, Netzänderung und Temperaturfaktor. Die Vorschau im Export ist auf 128 unterschiedliche Typen begrenzt. Leere Felder bedeuten offen.

`cargo test --release --locked --test junctions` prüft unter anderem einen 5 × 4 × 3 m großen Raum mit einem Fenster. 12 m Ecklinien, je 18 m Dach und Sockel sowie 7 m Öffnungsumfang ergeben 55 m. Mit einem synthetischen Testwert von 0,10 W/(mK) und χ = 0,22 W/K erhöht sich H um 5,72 W/K.

`python tests/components_windows.py ENE03` erwartet beide Windows-Programme im Anwendungsverzeichnis und einen freien Zielnamen unter Testlaeufe. Die Prüfung erzeugt zwei Revisionen des synthetischen L-Hauses. Je 120 Linien mit 293,45 m wurden zwischen Plan, manueller Projektion und Fach-App abgeglichen. Davon ergaben 37 Linien eine 2D-Vorschau. Die 83 weiteren Linien bleiben ohne Vorschau. Die separat gespeicherte Variante B im Starter hat durch geänderte Fenstermaße eine andere Gesamtlänge. Alle Beispiele sind synthetisch.

## Italiano

Apri **Nodi.cmd** o **sh Nodi.sh**. In **Ponti termici → Edificio 3D** seleziona un nodo e verifica elementi, lunghezza e condizioni al contorno. In B assegna ψ e la fonte al tipo indicato. L'anteprima 2D è un calcolo idealizzato senza convalida professionale. I campi vuoti restano da verificare. Attiva l'elenco completo per sostituire il contributo lineare globale. χ viene conteggiato una sola volta. Esporta la relazione e controlla **Nodi-IT.csv**.
