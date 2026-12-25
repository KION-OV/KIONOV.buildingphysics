# KIONOV.buildingphysics · Gebäude in 3D

Unter **Gebäude → Modell** kannst du die Anzeige zwischen **PLAN-Original**, **Berechnungsmodell** und **Beschriftung** wechseln. **Grundriss** und **Zonen** bleiben daneben verfügbar. Die Bezeichnungen der Bedienung folgen der Sprache der Studie.

- Beim Öffnen einer `.kplan`-Datei arbeitet das Programm mit dem freigegebenen PlanReader. Das Original erscheint, wenn das Abbild zur ermittelten Revision gehört. Die Prüfung umfasst Projekt, Modell, Versionsstand und Prüfwert. Das Abbild bleibt im Arbeitsspeicher. Ein geänderter Stand muss erneut eingelesen werden.
- Im Berechnungsmodell siehst du die Wände, Öffnungen und horizontalen Begrenzungen der gewählten Variante. Boden und obere Zonengrenze enden in der Ansicht an der Wandinnenseite. Die Flächen und Volumina für die Berechnung bleiben unverändert. Dachform und CAD-Details prüfst du am Original. Für eine unabhängige Studie ohne PLAN-Datei steht das Berechnungsmodell direkt zur Verfügung.
- Wähle eine Öffnung oder Wand, um das zugeordnete Bauteil im Grundriss und in den Fachdaten zu prüfen. Gibt es keine eindeutige Beziehung zur Studie, bleibt die Auswahl im Original. Ein Zusammenhang zwischen Variante und Quelle entsteht nur bei übereinstimmenden PLAN-Schlüsseln.
- Beim Öffnen des Berechnungsmodells richtet sich der Blick nach der ausgewählten Außenöffnung. Über **F-21 zeigen** drehst du das Beispiel zurück zur zugehörigen Fassade. Der Befehl passt das ganze Gebäude ein. Bei anderen Fenstern und Türen steht dort die jeweilige Kennung. Der Blickwinkel bleibt bei einem Sprachwechsel erhalten. Filter und Schnitte wirken weiter.
- Drehe mit der linken und verschiebe mit der rechten oder mittleren Maustaste. Mit dem Mausrad zoomst du, mit Doppelklick passt du das Modell ein. **Ebenen**, **Ansicht**, **Schnitt** und **Messen** ändern nur die Anzeige. Eine geänderte Geometrie, Variante oder Quelle aktualisiert das Bild. Ausgeblendete Bauteile behalten in der Berechnung ihre Wirkung.

## Technische Einbindung

Der [Versionsnachweis](module/ansicht3d.json) hält den Stand der [gemeinsamen Bibliothek](module/ansicht3d/README.md) fest. Der Standardstart über `native` verwendet WGPU. `--cpu` nutzt die CPU-Rasterung mit Glow. Der Windows-Softwareweg und die Variante ohne `native` behalten ihre eigenen Fenster. Die Analyse liefert bereits rechtshändige Koordinaten in Metern. Nur das PLAN-Original benötigt die Umrechnung aus CAD-Koordinaten.

`src/link/raum.rs` liest das Abbild in der geprüften Transaktion. `src/ui/building/raum/geometrie.rs` baut die Geometrie aus der aktuellen Studie und die Zuordnung zu `Pick` auf. Der Schlüssel der Anzeige berücksichtigt die ausgewählte Variante und ihre Geometrie. Die Übernahme fügt keine zweite CAD-Geometrie zur gespeicherten Studie hinzu. Die vorhandenen thermischen Rechenwege und der PlanWriter bleiben eigenständig.

## Prüfung

Für die ersten beiden Aufrufe genügt das Quellprojekt mit den lokalen Abhängigkeiten. Für die Dateiprüfung muss wie beim normalen PLAN-Import der passende `KIONOV-PlanReader.exe` neben dem gebauten Programm liegen. Mit `--native-probe` jeweils eine neue Bilddatei angeben.

~~~powershell
cargo test --locked --offline --lib ui::building::raum::tests
cargo check --locked --offline --no-default-features --lib
cargo run --locked --offline -- --plan-3d --check Referenzhaus.kplan
cargo run --locked --offline -- --plan-3d --capture Ansicht.png --size 1280x720 Referenzhaus.kplan
cargo run --locked --offline -- --plan-3d --cpu --it --native-probe Vista.png Referenzhaus.kplan
~~~

Der Programmvergleich mit `Werkzeuge/abgleich.py` aus [KION-OV/ansicht3d](https://github.com/KION-OV/ansicht3d) bezieht sich auf das PLAN-Original. Eine abweichende Geometrie in einer Berechnungsvariante ist möglich. Der Geometrievergleich enthält keine Aussage zur bauphysikalischen Eignung oder Freigabe.

### PLAN-Datei unter Linux

Beim Start über `sh Linux/Plan-Suedtirol.sh Haus.kplan` die Projektdatei als Argument übergeben. Für den verknüpften Stand ist der PLAN-Leser erforderlich. Ein Export als `.bp-plan.json` enthält nur den gespeicherten Stand der Analyse. Der Dateidialog beim Aufruf von `--plan-bz` ohne Pfad steht unter Windows zur Verfügung.
