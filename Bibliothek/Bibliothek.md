# KIONOV · Materialien und Bauteile

KIONOV.plan und KIONOV.buildingphysics verwenden denselben Editor und dieselben Daten. Das Beispiel [Bauteile.json](Bauteile.json) enthält 20 Materialien und 17 Typen. Die Werte sind synthetisch und haben keine fachliche Freigabe. Das bisherige [Format für vierlagige Wände](Beispiele.json) lässt sich weiterhin einlesen.

## Lizenz · Licenza

Der eigene Code und die synthetischen Beispiele in diesem Ordner stehen unter der [Apache License 2.0](LICENSE). Für übernommene Daten gelten die jeweiligen Quellenhinweise.

Il codice originale e gli esempi sintetici di questa cartella sono distribuiti con la [licenza Apache 2.0](LICENSE). Per i dati di terzi valgono le condizioni delle rispettive fonti.

## Ein Haus mit mehreren Wandtypen

1. **Nur die Bauphysik ansehen** geht über `Bauteile.cmd` unter Windows oder `sh Bauteile.sh` im Linux-Paket. Die vorbereitete Studie hat zwei Varianten. A dient als Referenz. B lässt sich bearbeiten. Das Beispiel öffnet als Arbeitskopie.
2. **Beide Apps verwenden** geht unter Windows über `Plan-und-Bauphysik.cmd`. Beim ersten Start legt es `Arbeit/Bibliothek.kplan` an. Spätere Starts verwenden denselben Plan. Eine bereits gespeicherte Studie mit eigenen Varianten künftig direkt als `.kionovbp` öffnen. Den Plan mit der dazugehörigen KIONOV.plan-Version weiterbearbeiten.
3. In **KIONOV.plan** im Grundriss **Modell → Bauteilbibliothek** öffnen. Eine zuvor markierte Wand oder Öffnung ist vorausgewählt, sofern sie im Analysemodell vorkommt. In **KIONOV.buildingphysics** unter **Bauteile** die Zeile auswählen und **Bibliothek öffnen** anklicken. Bei wenig Platz wechselt **Aufbau** von den Bauteilen zur Typauswahl.
4. Zum Beispiel **Außenwand → AW01 → Passende Maße → Zuordnen** wählen. Dann auf den **Namen** von W-01 klicken und AW05 zuordnen. Der Klick auf den Namen begrenzt die Auswahl auf dieses Bauteil. Die Kästchen erlauben Mehrfachauswahl. **Gleicher Aufbau** wählt alle Treffer mit derselben Fassung, **Ohne Zuordnung** die freien Treffer. Der Suchfilter gilt auch für Gruppen. Bei verdeckten ausgewählten Zeilen zuerst die Auswahl oder den Filter ändern.
5. Ebenso Geschossdecken, Dächer, Bodenplatten, Innenwände, Fenster und Türen zuordnen. **Zuordnen** ändert zunächst den Entwurf im Dialog. **Übernehmen** bestätigt alle Änderungen gemeinsam. **Schließen → Verwerfen** verwirft den Dialogentwurf. In Plan gibt es zusätzlich Rückgängig und Wiederholen. Anschließend die Datei speichern.
6. In der Studie **Wärmeschutz → Gebäudehülle** berechnen. Sortiert wird nach Wärmeverlust. Jede Zeile öffnet die zugehörige Bibliotheksauswahl. **Wand im Detail** zeigt das Profil einer einzelnen Wand für Temperaturverlauf, Anschluss oder Feuchteprüfung. Ein Wechsel der Detailwand ändert die Hüllbilanz nicht.
7. Unter **Bauteile → Schallwerte** das Oktavband wählen. Eine Zeile zeigt die Werte der zugeordneten Fassung. Der Inspektor benennt die Seiten und die Quelle. Ein Strich bedeutet fehlende Angaben. Die Ansicht zeigt die Eingabedaten, das Ergebnis für den gewählten Raum steht unter **Akustik**.

## Wo die Stärke herkommt

In einem frei angelegten Rechenmodell bestimmen die Schichten die Wandstärke. Die Raummaße bleiben fest. Auch das Einzelbauteil mit 1 m² kann einen eigenen Wandaufbau erhalten. Bei einem Plan oder der vorbereiteten Hausgeometrie muss die Summe der Schichten zur gezeichneten Wandstärke passen. Eine Abweichung ab 0,1 mm sperrt die Zuordnung. Für eine andere Stärke die Zuordnung in Plan lösen, dort das Wanddetail ändern und den passenden Aufbau zuordnen.

Eine Wand über mehrere Räume erhält eine gemeinsame Zuordnung. Außen- und Innenabschnitte einer Achse lassen sich getrennt belegen. Soll innerhalb desselben Außenabschnitts der Aufbau wechseln, die Wand in Plan in eigene Bauteile teilen. Decken werden je Raumkontakt, Dach und Boden je äußerer Raumfläche geführt. Das Analysemodell liefert die **horizontale Projektion** des Dachs. Neigung, Gauben, Sparrenlage im CAD und zeichnerische Schraffuren folgen daraus nicht. Die Bibliothek ändert die bauphysikalische Zuordnung. Die Detaillierung in CAD und IFC bleibt eigenständig.

Sobald eine Außenwand zugeordnet ist, verlangt die Bilanz einen Aufbau für alle Außenwände. Ohne einzelne Außenwandzuordnung gilt der bisherige allgemeine Aufbau. Beim Lösen der letzten Zuordnung wird das vorherige freie Profil wiederhergestellt. Für freie Fenster, Türen, Dächer und Böden gelten die jeweiligen Vorgaben. Trennwände und Geschossdecken koppeln Räume. Ihre Innenflächen tragen nicht zum Wärmeverlust der Außenhülle bei.

**Für die Feuchteprüfung** braucht jede Schicht passende Stoffkurven. Die getrennte Schnittstelle zu Hygro3D unterstützt keine parallelen Streifen. Bei einem Holzrahmen wie AW05 bleiben Wärmebilanz und thermisches Detail möglich. Für eine instationäre Feuchterechnung stoppt die App bei diesem Aufbau und erklärt den Grund.

## Eigene Materialien und Fassungen

Unter **Eigene Fassung anlegen** einen bestehenden Typ als Ausgangspunkt wählen. Für eine neue Fassung schlägt die App die nächste Versionsnummer vor. Für einen anderen Typ eine eigene ID und den gewünschten Namen eintragen. Material und Dicke pro Lage wählen. Über **Duplizieren**, die Pfeile und **Entfernen** lässt sich der Aufbau ändern. Für ein eigenes Material die ausgewählte Lage aufklappen, einen freien Materialschlüssel anlegen und die Werte samt Quelle prüfen. In der Vorschau stehen Dicke und U-Wert. Bei einem Fenster werden die Werte für die ausgewählten Öffnungsmaße geprüft.

Beim Erstellen einer Fassung werden die akustischen Prüfdaten des Gesamtbauteils und ein deklarierter Uw zurückgesetzt. Nur Angaben für den exakten Aufbau und die passende Quelle eintragen. Mit **Fassung anlegen** steht der Typ zur Zuordnung bereit. Vor dem Schließen zuordnen oder unter **Datei** speichern. Dort den gewählten Typ, alle zugeordneten Typen oder die geladene Bibliothek in eine **neue lokale JSON-Datei** schreiben. Unter Linux einen absoluten Pfad angeben. **Datei → Laden** macht die gespeicherten Typen in der jeweils anderen App verfügbar.

Projekte speichern die tatsächlich eingesetzten Fassungen. Eine nachträglich bearbeitete Bibliotheksdatei verändert vorhandene Projekte nicht. Die neue Fassung in Plan laden, zuordnen und den Plan speichern. Offene verknüpfte Studien übernehmen den gespeicherten Stand nach der laufenden Bearbeitung. Eigene Varianten behalten abweichende Zuordnungen, soweit der neue Plan sie zulässt. Ein gelöschtes Bezugsbauteil oder eine unpassende Stärke erfordert eine Konfliktprüfung. Die Studie schreibt weder Geometrie noch Zuordnungen nach Plan zurück.

## Datenformat KIONOV.library/2

Die JSON-Datei enthält `schema`, die sieben Frequenzen `hz`, die Materialtabelle `materials` und die Liste `components`. Der Schlüssel eines Typs besteht aus `id` und `revision`. Name und Quelle sind Pflichtfelder. Optional trennt „ / “ den deutschen vom italienischen Namen. Gleicher Schlüssel mit unterschiedlichem Inhalt wird abgewiesen. Pro Datei gelten höchstens 8 MiB, 500 Typen und 4096 Materialien.

| Feld | Inhalt |
|---|---|
| `kind` | `wall`, `partition`, `slab`, `roof`, `floor`, `window`, `door` |
| `layers` | 1 bis 32 Lagen mit `material` und `mm`. Mindestens 0,1 mm je Lage und höchstens 5000 mm insgesamt. Wand und Dach von außen nach innen, Trennwand A nach B, Geschossdecke von oben nach unten, Bodenplatte vom Erdreich zum Raum. |
| `parallel` | Optionales zweites Material einer Lage mit `material` und `fraction` von 0,001 bis 0,999. Zum Beispiel 0,14 für 14 % Holzanteil. Mehrere parallele Lagen liegen mittig übereinander. Die Berechnung gewichtet die Leitwerte der so entstehenden Wege mit ihren Flächenanteilen. Frei versetzte oder gekreuzte Rippen erfordern eine gesonderte Modellierung. |
| `lambda`, `rho`, `cp`, `mu` | Wärmeleitfähigkeit in W/(m·K), Dichte in kg/m³, Wärmekapazität in J/(kg·K), Wasserdampfdiffusionswiderstandszahl. Dazu `name`, `role`, `source` und optional `alpha`. |
| `rsi`, `rse` | Wärmeübergangswiderstände des Aufbaus in m²K/W. |
| `window` | `ug`, `uf` in W/(m²K), `edge_psi` in W/(m·K), `frame_mm`, `g`, `tau` und optional `declared_uw`. Ein rechteckiges Glasfeld mit umlaufendem Rahmen. Uw ergibt sich aus Glas, Rahmen und Randverbund je Öffnung oder aus dem ausdrücklich gewählten deklarierten Wert. Für solare Gewinne und Tageslicht bleibt die Glasfläche maßgeblich. |
| `ud` | U-Wert der kompletten Tür einschließlich Zarge in W/(m²K). |
| `alpha`, `opening_alpha` | Absorptionsgrad je Oktave am Material bzw. an der Öffnung. Bei Geschossdecken werden Unter- und Oberseite unterschieden, bei Innenwänden die Seiten B und A in der Reihenfolge der stabilen Raumkennungen. |
| `r_db`, `ln_db`, `acoustic_source` | Optionales Schalldämmmaß des Gesamtaufbaus und bei Geschossdecken optionaler Norm-Trittschallpegel in dB. Bei Prüfdaten für das Bauteil ist die Quelle verpflichtend. |

Reihenfolge der Oktavmitten in Hz ist 63, 125, 250, 500, 1000, 2000, 4000. Nur vollständige Reihen eintragen. Ein fehlendes Feld oder JSON-`null` bedeutet unbekannt, die Zahl 0 bleibt ein Wert. Die Raumrechnung verwendet die innere Oberfläche und unterscheidet Öffnungen. Für einen Übertragungsweg werden die durchgelassenen Schallleistungen der Teilflächen zusammengerechnet. Ein fehlendes R eines zugeordneten Bauteils lässt den betreffenden Weg offen. Türen einer bewerteten Trennfläche brauchen eigene Daten. Die Raumansicht verwendet die größte gemeinsame Trennfläche und den größten Kontakt zum Raum darüber. Flanken, Schallquellen, Raumdaten, Wetter und die Stoffkurven für die instationäre Feuchteberechnung brauchen eigene Grundlagen.

## Aus dem Bericht weiterarbeiten

Der Bericht enthält zugeordnete Bauteile und Flächen. In der gewählten Variante entstehen zusätzlich **Bauteile-DE.csv**, bei Schichtaufbauten **Schichten-DE.csv**, **Schallwerte-DE.csv** und **Bauteilbibliothek.json**. Bei kollidierenden Materialcodes aus verschiedenen Bibliotheken wird die Ausgabe in nummerierte, einzeln ladbare Bibliotheken aufgeteilt. Die JSON-Datei des Arbeitsberichts enthält das Projekt mit den Zuordnungen. Eine Bibliotheksdatei enthält wiederverwendbare Typen ohne Projektgeometrie.

## Italiano

Su Windows apri **Elementi.cmd**, su Linux **sh Elementi.sh**. Per lavorare con entrambe le applicazioni su Windows avvia **Plan-und-Bauphysik.cmd --it**. Il disegno di lavoro si trova in `Arbeit/Bibliothek.kplan`. In KIONOV.plan usa **Modell → Bauteilbibliothek** nella vista in pianta. Per i progetti reali salva il piano e apri il file .kplan tramite **Plan-Suedtirol.cmd**. Salva lo studio .kionovbp e riaprilo per conservare le varianti. Su Linux e Grat si aggiorna la proiezione .bp-plan.json nello stesso percorso.

In KIONOV.buildingphysics apri **Elementi → Apri libreria**. A è il riferimento. Nella proposta B scegli **Parete esterna**, seleziona un tipo e premi **Misure compatibili → Assegna**. Clicca sul nome di una parete per cambiare solo quella. Le caselle permettono selezioni multiple. **Stesso tipo** seleziona gli elementi con la medesima revisione. Per completare le assegnazioni usa **Non assegnati**. Procedi con pareti interne, solai interpiano, coperture, pavimenti a terra, finestre e porte. **Applica** conferma le modifiche. Le varianti dello studio restano locali.

Lo spessore di un modello di calcolo creato in app segue la stratigrafia. Con un disegno collegato deve coincidere con lo spessore in pianta. Il bilancio richiede tutte le pareti esterne una volta assegnata la prima. Il valore medio U è ponderato sulle aree opache nette. Il dettaglio mostra una singola parete. Per le coperture si usa la proiezione orizzontale. La finestra ha un campo vetrato rettangolare. Si distinguono vetro, telaio e bordo. I percorsi termici paralleli di più strati sono centrati e sovrapposti.

Per il calcolo igrotermico dinamico occorrono le curve dei materiali. L’interfaccia di Hygro3D non accetta strisce parallele. Per la parete a telaio AW05 sono disponibili il bilancio termico e il dettaglio termico. Il calcolo igrotermico rimane bloccato.

Con **Crea una versione** puoi modificare da 1 a 32 strati, inserire un nuovo materiale e documentare le fonti. Gli strati seguono l’ordine dall’esterno all’interno, dall’alto al basso per i solai e dal terreno al locale per il pavimento. La sezione **File** consente di salvare su un nuovo percorso locale e ricaricare le versioni. Per aggiornare un edificio occorre assegnare la nuova versione in Plan e salvare. I risultati che dipendono dai dati modificati richiedono un nuovo calcolo.

In **Elementi → Dati acustici** confronta R, Ln e α per le sette ottave da 63 a 4000 Hz. Un trattino indica un dato assente. I valori acustici del nuovo tipo richiedono una fonte riferita all’intera costruzione. Per il calpestio conta il solaio condiviso con il locale superiore. Sorgenti e percorsi laterali richiedono dati specifici. Nella cartella della relazione trovi **Elementi-IT.csv**, **Strati-IT.csv** per gli elementi stratificati, **Dati-acustici-IT.csv** e **Libreria-elementi.json**. Tutti gli esempi sono sintetici. Il rapporto di lavoro non è un’attestazione.
