# Südtirol · Provincia autonoma di Bolzano

**13.12.2026 · Alpha 3 · Interne Prüfung, 0 von 13 Verfahren fachlich freigegeben.**  
**Verifica interna. Nessuno dei 13 procedimenti è approvato per attestazioni.**

Die [Italien-Datei](Laender/IT.json) enthält Gebiete und Prüfthemen. Für die fachliche Freigabe fehlen im Projekt die für den jeweiligen Einsatz bestätigten Quellen, Fassungen, Abschnitte, Anwendungsgrenzen und Akzeptanzkriterien. Die Softwaretests (`Testlaeufe/Fachtest3.txt`) ersetzen diese Prüfung nicht. Berechnungen bleiben als Arbeitsstand nutzbar. Neue Unterlagen können je Thema unter **Nachweise** erfasst werden.

In **Verifiche** registra per ogni ambito la fonte, l’edizione e il punto applicabile, il comune, la data, il tipo di intervento e la destinazione d’uso. Le prove numeriche allegate riguardano casi specifici. Le relazioni prodotte restano documenti di lavoro.

| ID | Thema · Ambito | Technischer Stand | Noch zu prüfen · Da verificare |
|---|---|---|---|
| THERMAL | Wärmeschutz · Isolamento termico | Einschichtige Wand und Parallelpfade geprüft | Produktwerte, inhomogene Aufbauten · Prodotti e strati non omogenei |
| BRIDGE | Wärmebrücken · Ponti termici | Separate 2D- und 3D-Rechnung | Reale Knoten, Bezugsmaße und Gitterfehler · Nodi reali, dimensioni ed errore di discretizzazione |
| MOISTURE | Feuchteschutz · Protezione dall’umidità | Adapter getestet | Externe Validierung und Langzeitbilanz · Validazione esterna e bilancio pluriennale |
| ENERGY | Energiebedarf · Fabbisogno | Kontrollräume mit konstanten Randbedingungen | Jahresfälle mit Anlagen und Klimadaten · Casi annuali con impianti e clima |
| SUMMER | Sommerkomfort · Comfort estivo | Freie Abkühlung geprüft | Überhitzung, Sonnenschutz und Nachtlüftung · Surriscaldamento, schermature e ventilazione notturna |
| VENT | Lüftung · Ventilazione | CO₂ und Luftfeuchte bei konstanter Belegung | Luftwechsel und Nutzerprofile · Ricambi e profili di occupazione |
| LIGHT | Tageslicht · Luce naturale | Diffuse Öffnung und direkte Strahlung | Reflexionen und Verschattung durch Nachbargebäude · Riflessioni e ombre esterne |
| RT | Raumakustik · Acustica degli ambienti | Geometrische Näherung | Gemessene Abklingkurven · Decadimenti misurati |
| AIR | Luftschall · Rumore aereo | Hauptweg und Flanken getrennt variiert | Senderaum und Empfangsraum, Flanken · Locali emittente e ricevente, percorsi laterali |
| IMPACT | Trittschall · Calpestio | Eingabedaten und Übertragung im Modell | Messaufbau und Deckenaufbau · Configurazione di prova e solaio |
| HVAC | Anlagen · Impianti | Luft- und Körperschall getrennt variiert | Betriebszustand, Quellen und Entkopplung · Regime, sorgenti e disaccoppiamento |
| NOISE | Außenlärm · Rumore esterno | Kontrollfassade mit einem Fenster | Außenpegel und Fassadenmessung · Livello esterno e misura in facciata |
| GLAZING | Fenster · Finestre | Flächengewichtung und fehlende Glasdaten geprüft | Bauteilwerte und Einbausituation · Prestazioni del serramento e posa |

### Freigabeprotokoll · Verbale di verifica

Je Thema dokumentieren, welche Quelle für welche Fälle gilt, welche unabhängigen Prüffälle und Messprotokolle verwendet wurden, welche Toleranz **vorab** festgelegt war, welche Abweichung die konkrete Programmversion ergab und wer das Ergebnis mit Datum geprüft hat. Ausnahmen und Grenzen explizit vermerken. Die aktuelle Software führt eine erfasste Quelle weiterhin als Entwurf. Die JSON-Ausgabe enthält `approved: false`.

Per ogni procedimento documentare il campo di applicazione, le fonti, i casi indipendenti, i rapporti di misura, le tolleranze stabilite in anticipo, gli scostamenti, la versione dell’applicazione, la persona responsabile e la data. Indicare le esclusioni. L’inserimento della fonte non abilita automaticamente l’approvazione.
