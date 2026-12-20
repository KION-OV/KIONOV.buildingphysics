# Automatische Konvergenzprüfung für die äußere Platte

Der Cargo-Einstieg `konvergenz` verwendet dieselbe Solver-Auswahl und SHA-256-Prüfung wie KIONOV.buildingphysics. Aufruf im App-Verzeichnis mit einem neuen Ausgabeordner

```text
cargo run --release --locked --bin konvergenz -- studie.json Ergebnisse
```

Beispiel für eine Studie. Die Maße, Stunden und Toleranzen sind projektspezifisch festzulegen. Die Beispielwerte sind numerische Arbeitsgrenzen ohne normative Bedeutung.

```json
{
  "project": "modell.hygro.json",
  "hours": 720,
  "thickness_mm": 20,
  "field_mm": [50, 250],
  "grid": [4, 8, 16, 32, 64],
  "minutes": [60, 30, 15, 5],
  "time_grid": 8,
  "water_pp": 0.5,
  "rh_pp": 1.0,
  "temp_k": 0.2,
  "duration_h": 12
}
```

Das Projekt liegt relativ zur Studie, die Wetter- und Profil-CSV relativ zum Projekt. Die erzeugten Kopien referenzieren diese Dateien über lokale absolute Pfade. Nur mit eigenen, vertrauenswürdigen Projekten verwenden. Das Original bleibt unverändert. Rohdaten, Klimadateien und Ergebnisse gehören ins lokale Projektverzeichnis.

## Anwendungsbereich

Kartesisches 2D-Zellmodell ab Ursprung mit einer durchgehenden ersten Materialschicht von x = 0 bis thickness_mm. Das Messfeld reicht in y von der ersten bis zur zweiten Angabe in field_mm. Es sollte vollständig im Gefach oder vollständig am Holz liegen. Die Grenze zur Folgeschicht muss auf einer vorhandenen Gitterlinie liegen. Sämtliche Gitterstufen müssen durch vier teilbar sein. Startbereiche müssen auf das neue Raster passen. Kein 3D, keine Aussparungen, lokalen Randüberschreibungen oder Verfeinerungszonen.

Die Studie verfeinert nur die Plattendicke. Alle anderen Schichten und die Queraufteilung bleiben erhalten. Sie ersetzt die Messstellen in den Laufkopien. Die Zeitreihe prüft unabhängig davon die angegebenen Minuten auf time_grid. Der gemeinsame Lauf wird nur einmal berechnet. Die Eingabe bestimmt den ersten Zeitschritt der Gitterreihe über minutes[0]. Die interne Schrittteilung des Solvers kann zusätzliche Teilschritte auslösen. steps protokolliert deren Anzahl. Bewertet werden die gemeinsamen Stundenenden ab Stunde 1. Eine vollständige Konvergenzaussage für die gesamte Geometrie, identische interne Schrittfolgen oder eine Wechselwirkung beider Achsen erfordert weitere Prüfungen.

## report.json lesen

- runs enthält Zellzahl, Schritte, Bilanzfehler des Solvers, Maxima mit Zeitpunkt, Endwerte, tiefste Grenztemperatur, Temperatur bei maximaler Grenzfeuchte und Anzahl der Stundenenden über 80 und 95 % relativer Feuchte.
- Die vier Wasserwerte in Massenprozent beziehen sich der Reihe nach auf die letzte Zelle, das letzte Viertel, die letzte Hälfte und die gesamte Plattendicke im gewählten Feld. Nur die erste Breite ändert sich mit dem Gitter. Sie bleibt als empfindliche Diagnose Teil der strengen Gesamtbewertung. Die Grenzwerte für Temperatur und relative Feuchte stammen aus der Flächenauswertung des Solvers.
- grid und time enthalten die Reihenfolge der Läufe. compared benennt die tatsächlich verglichenen Paare. Für jedes benachbarte Paar zeigt max_abs den größten zeitgleichen Betrag der Differenz für die vier Wasserwerte, die Grenzfeuchte in Prozentpunkten und die Grenztemperatur in Kelvin. duration_delta_h zeigt die absoluten Unterschiede der beiden Stundenzahlen. Ein kurzer Grenzübertritt ist kein Schadensnachweis.
- Für stable müssen auf beiden Achsen jeweils die letzten zwei Vergleiche alle Toleranzen einhalten. Exitcode 0 bedeutet stabil im Prüfumfang, 2 bedeutet Toleranzüberschreitung. Ein Eingabe- oder Lesefehler kann die Studie ohne Abschlussbericht beenden. Bei einem Solverabbruch wird die betroffene Achse als unvollständig geführt und der nächste Lauf versucht. failures enthält die fehlgeschlagenen Stufen. Über Lücken hinweg erfolgt kein Vergleich. Exitcode 1 kennzeichnet einen Fehler. Zusätzliche interne Schritte schließen die positive Bewertung des jeweiligen Vergleichs aus. fixed_water_stable bewertet separat die drei physisch festgelegten Auswertungsbereiche über die Gitter hinweg. Bilanzfehler sind zusätzlich fachlich zu kontrollieren. Weder die Prüfung noch der Vergleich mit einer zweiten Software erteilt eine Bauteilfreigabe.

Tests mit `cargo test --release --locked --bin konvergenz`.

## Speicher und Bilanzen

capacity_fraction bezieht den höchsten Wassergehalt der vier Messbereiche auf das obere Ende der Plattenkennlinie. near_limit warnt ab 99 % Speicherauslastung. balance_and_gauges_ok schließt Paare mit mehr als 10⁻⁶ kg/m³ Überschreitung im stündlichen Messbereich oder über 10⁻⁵ kg bzw. 2 J Bilanzfehler von der positiven Bewertung aus. Für alle Zellen und die interne Bereichsprüfung des Solvers siehe [Sättigungsprüfung](Materialvergleich.md).
