# Ein Gebäude in KIONOV.plan und KIONOV.buildingphysics

## Das Zusammenspiel ausprobieren

[Beide Apps unter Windows starten](Plan-und-Bauphysik.cmd) legt beim ersten Aufruf eine Arbeitskopie des mitgelieferten Plans in `Arbeit/Bibliothek.kplan` an. Beim nächsten Aufruf wird sie wiederverwendet. In der Planansicht **Modell → Bauteilbibliothek** aufrufen, einen Typ auswählen, zuordnen und übernehmen. Den Plan speichern. Die Bauphysik übernimmt den neuen Stand, sobald kein Eingabedialog oder Rechenlauf mehr offen ist. In **Bauteile** die neue Fassung kontrollieren und unter **Wärmeschutz** neu rechnen. Eigene Varianten als Studie speichern und in Zukunft diese Studie wieder öffnen. Für reine Variantenstudien gibt es das separat vorberechnete [Haus mit mehreren Wandtypen](Bauteile.cmd).

## Unter Windows beginnen

1. KIONOV.plan mit Bauteilbibliothek (separate Installation) öffnen. Das Gebäude mit Räumen, Hüllflächen, Öffnungen und zugeordneten Aufbauten in einer eigenen .kplan speichern. Ältere Plan-Versionen kennen die neuen Zuordnungen unter Umständen noch nicht. Fehlende Angaben im Prüfstand kontrollieren.
2. Die lokale **.kplan** auf [Plan-Suedtirol.cmd](Plan-Suedtirol.cmd) ziehen. Gemeinde und Ausrichtung prüfen. Gebäude außerhalb Südtirols direkt über KIONOV.buildingphysics (`KIONOV-buildingphysics.exe`) öffnen.
3. Bauphysikalische Ergänzungen als **.kionovbp** speichern. Künftig diese Studie öffnen, auch wenn sich der Plan geändert hat. Für dasselbe Gebäude die ursprüngliche .kplan am gleichen Ort weiterführen.

## Was automatisch geschieht

Plan führt das Gebäude. Der mitgelieferte KIONOV-PlanReader liest den gespeicherten Stand über den Modellkern von Plan. Er baut das Analysemodell aus den Zeichnungsdaten auf und ignoriert alte Rechenergebnisse. Änderungen gelangen von Plan in alle Varianten der Studie. Es gibt keinen Rückschreibzugriff auf die Zeichnung.

Beim Öffnen und während der Arbeit prüft die App die Quelle. Sie beobachtet Dateigröße und Änderungszeit ungefähr alle zwei Sekunden. Während laufender Berechnungen, Dialoge und offener Standorteingaben wird die Übernahme verschoben. Änderungen vor dem Speichern in Plan sind nicht sichtbar. Bei identischer Größe und unverändertem Zeitstempel die Studie erneut öffnen.

Die Studie vergleicht den letzten übernommenen Stand mit der neuen Revision und den eigenen Eingaben. Sie übernimmt unter anderem Räume, Flächen, Öffnungen, Projektbezeichnung, Ausrichtung, Koordinaten und verfügbare U-Werte. Die [gemeinsame Bibliothek](../Bibliothek/Bibliothek.md) ordnet Außenwand, Trennwand, Geschossdecke, Dach, Bodenplatte, Fenster und Tür einer konkreten Fassung zu. Die Studie vergleicht Änderungen je Bauteil. Eine in B bewusst geänderte Wand kann bestehen bleiben, während eine Fensteränderung aus Plan übernommen wird. Materialien, Lagen, parallele Anteile, Verglasungen, R, Ln und Absorptionsgrade werden mit der Fassung gespeichert. Die JSON-Datei der Bibliothek muss beim späteren Öffnen nicht mehr vorliegen. Für Änderungen in weiteren Projekten die neue Fassung laden und zuordnen.

Fehlende Nutzungsprofile, Wetter, Quellen und Flankenwege ergänzt man in der Studie. Die Verknüpfung ersetzt keine fehlenden Materialdaten. Bauphysikalische Varianten bleiben erhalten, soweit die Änderungen vereinbar sind.

Nach einer Übernahme die Studie speichern. Ergebnisse mit veränderten Eingaben entfallen. Betroffene Verfahren gezielt neu rechnen. Teure Simulationen starten nicht im Hintergrund.

## Wenn die Übernahme stoppt

Bei abweichender Gebäude-ID, älterer Revision, unlesbarer Quelle oder konkurrierender Änderung desselben Werts bleibt der letzte Stand erhalten. Den Prüfstand öffnen. Bis zur Klärung sind Berechnung und Bericht gesperrt. Die gültige Datei am ursprünglichen Pfad wiederherstellen und erneut prüfen. Bei einem Konflikt die lokale Variante separat sichern und den betroffenen Wert vor dem erneuten Abgleich auf den bisherigen Planwert zurückstellen. Eine getrennte Studie erhält keine weiteren Änderungen. Absolute Pfade sind lokal und stehen in der Studie.

## Linux und Grat

Mit dem ausführbaren `KIONOV-PlanReader` neben `KIONOV-buildingphysics` lässt sich ein gespeicherter Plan unter Linux direkt verknüpfen. Das Linux-Paket mit Planleser enthält auch die synthetische Probe `Beispiel/Plan/Bauteile.kplan`. In einem entpackten Paket zum Beispiel `sh Plan-Suedtirol.sh Beispiel/Plan/Bauteile.kplan` aufrufen. Gemeinde, Ausrichtung, Geschosse und Fenster prüfen und die Studie als eigene `.kionovbp` speichern. Für spätere Revisionen die Studie öffnen und die Plandatei am bisherigen Ort behalten. Der Leser bereitet den gespeicherten Stand schreibgeschützt auf. Für die Bearbeitung einer Arbeitskopie wird KIONOV.plan separat benötigt.

Ohne nativen Leser eine passende Projektion am Rechner mit KIONOV.plan erstellen. Unter Windows im App-Ordner etwa mit `.\KIONOV-PlanReader.exe --bp-snapshot "C:\Projekte\Haus.kplan" "Haus.bp-plan.json"`. Die Ausgabe muss neu sein. Bei jeder Revision eine neue Datei erzeugen und die bisherige Projektion auf Linux am selben Ort ersetzen. Dort einmal `sh Plan-Suedtirol.sh Haus.bp-plan.json` ausführen und die Studie speichern. Aktualisiert wird die Verknüpfung zur Projektion. Es gibt keinen automatischen Transport zwischen Rechnern. Normale Analyse-JSON enthalten in der neuen Version die zugeordneten Bauteile und bleiben Einzelimporte. Im Paket stehen zwei synthetische Revisionen unter `Beispiel/Plan`. Zum Testen erst Stand 1 an einen eigenen Pfad mit Endung .bp-plan.json kopieren, daraus eine Studie speichern und dann dieselbe Projektionsdatei mit Stand 2 aktualisieren.

Für die KlimaHaus-Zeichnungen die zusammengehörigen Dateien `Haus.bp-plan.json` und `Haus.kplan` bereithalten. Die Analyse mit dem aktuellen Revisionsstand öffnen. Unter **KlimaHaus → Pläne → Geschossplan prüfen** die `.kplan` angeben. Anhand der Vorschau Geschosse, Treppen und Revision prüfen und die Zuordnung für die gewünschte Variante übernehmen. Bei einer Abweichung die Analyse zum selben Planstand erneut erstellen. Mit `--kh-cad Haus.kplan` gilt die Prüfung für alle Varianten. Das [Verfahren für Grundrisse und Details](KlimaHaus.md) erläutert den Unterschied zur Rückgabe bearbeiteter Fenster, Türen und Raumeinträge.

Die [Blätter zu Volumen und Decken](KlimaHaus.md#volumen-und-geneigte-dachflächen-nachrechnen) gehören zum Stand der jeweiligen Variante. Nach einer Änderung der Raumhöhen, der Dachform oder der thermischen Grenze die Analyse erneut übernehmen und die Blätter neu erzeugen. Eine bearbeitete Ansicht in KIONOV.plan ändert die Volumeneingaben F11 und F12 nicht.

## Italiano

Salva il progetto in KIONOV.plan. Su Windows trascina il file .kplan locale su Plan-Suedtirol.cmd. Verifica comune e orientamento, completa i dati tecnici e salva lo studio .kionovbp. Riapri lo studio per mantenere le varianti. Le modifiche salvate in Plan aggiornano il modello. Se due modifiche sono incompatibili, controlla il conflitto prima di procedere. Ripeti i calcoli interessati e salva lo studio. Su Linux con KIONOV-PlanReader apri il disegno con `sh Plan-Suedtirol.sh Casa.kplan --it`. Senza il lettore sostituisci a ogni revisione il file .bp-plan.json nello stesso percorso. Per integrare solai e scale apri l’analisi aggiornata e seleziona **CasaClima → Tavole → Verifica piano**. Indica il file .kplan della stessa revisione. Verifica l’anteprima e scegli **Applica piani**. Lo studio non modifica il disegno.

Dopo una modifica delle altezze, del tetto o del limite termico aggiorna l’analisi e rigenera le tavole **Volumi e solai**. Le modifiche grafiche nella copia aperta in KIONOV.plan non aggiornano i volumi F11 e F12.

## Technik

Der Begleitprozess verwendet unter Windows und Linux den Einstieg `--bp-snapshot` von KIONOV.plan. Quellen in bauphysik.rs (`../Plan-Rust/src/analyse/bauphysik.rs`) und [link.rs](src/link.rs). Für einen neuen Windows-Build im Verzeichnis Plan-Rust mit eingerichteter Toolchain `cargo build --offline --locked --release -p kionov-plan` ausführen und das erzeugte Programm als KIONOV-PlanReader.exe neben die App legen. Für Linux x86_64 setzt [das Manifest](Linux/PlanReader/Cargo.toml) den benachbarten Quellstand `Plan-Rust` mit seinen drei Rechenkernen voraus. Quelltext und Abhängigkeiten der Plan-App bleiben dort. Für den Linux-Build ist der Dateidialog über XDG-Portale aktiviert. Einmalig mit `cargo fetch --manifest-path Linux/PlanReader/Cargo.toml --target x86_64-unknown-linux-musl --locked` die passenden Pakete bereitstellen. Auf dem Windows-Baurechner erstellt `./Linux/Bauen-portabel.ps1 -MitPlanReader` beide Programme, `-NurPlanReader` nur den Leser. Liegt der Leser mit passender Prüfsumme vor, nimmt `Pakete.py` ihn ausführbar ins Linux-Archiv auf. Der Test `python tests/check_klimahaus_plan_windows.py` prüft auf dem jeweiligen Zielsystem eine direkte Verknüpfung, die alternative Projektion und die daraus abgeleiteten Pläne. Der Linux-Test verwendet dafür ein getrenntes System ohne Netzverbindung.

Nur eigene vertrauenswürdige Studien und lokale Dateien verwenden. Die Prüfdaten für Schall sind [getrennt dokumentiert](Validierung/README.md).
