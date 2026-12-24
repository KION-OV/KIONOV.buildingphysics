# Feuchtevariable Dampfbremse im Solver 64

Für die lokale Detailrechnung mit `--detail-run` kann ein Materialpaar eine feuchteabhängige Dampfbremse erhalten. Projekte mit dieser Eingabe benötigen Version 3. Projekte ohne variable Bahn und ohne Zellrandvergleich bleiben bei Version 2. Die Eingabe erfolgt in der Projektdatei. Die grafische Bearbeitung ist offen.

Synthetisches Beispiel für zwei Materialindizes in einer ansonsten vollständigen Eingabedatei

```json
{
  "version": 3,
  "variable_foils": [
    {"pair": [0, 1], "first_weight": 0.3, "sd": [[0, 5], [0.5, 2], [1, 1]]}
  ]
}
```

Die erste Zahl jedes Stützpunkts ist die relative Feuchte als Anteil, die zweite der positive sd-Wert in Metern. Die Kennlinie muss von 0 bis 1 streng aufsteigend in der Feuchte tabelliert sein. Der Solver gewichtet die Feuchte der ersten angrenzenden Materialzelle mit `first_weight` und die der zweiten mit dem Rest. Er interpoliert den sd-Wert linear und teilt ihn durch die Wasserdampfdurchlässigkeit ruhender Luft bei Referenztemperatur. Dieser Widerstand wirkt zusätzlich zu beiden halben Zellwiderständen. Die Bahn sperrt den Flüssigtransport praktisch vollständig und hat keinen eigenen Wärme- oder Speicheranteil.

Die Zuordnung gilt an allen Berührungen des Materialpaars. Für abweichende Anschlüsse sind eigene Materialindizes nötig. Ein fester Kontakt am selben Paar ist ausgeschlossen. Die Seitenzuordnung und das Feuchtemaß sind bei der Übertragung aus anderen Programmen zu prüfen. Die Tests mit `cargo test --locked variable_foil` prüfen die Interpolation, die Orientierung des Flusses, die Übereinstimmung mit einem gleichwertigen festen Widerstand und die Eingabeprüfung.

## Vergleich mit einem anderen Rechenkern

Die zusätzliche Option `"cell_exchange": true` in Version 3 legt den Austausch an den Mittelpunkt der Randzelle. Das ist nur für Vergleiche mit entsprechend diskretisierten trockenen Randbedingungen vorgesehen. Die Flüsse pro Fläche sind β · (p_Luft − p_Zelle) und h · (T_Luft − T_Zelle) zuzüglich Strahlung und Enthalpie des Dampfstroms. Eine äußere Bahn ist im effektiven β zu berücksichtigen. Innere Materialgrenzen behalten die gekoppelte Bilanz. Die Randwerte in diesem Modus sind Zellwerte.

Nur für gekoppelte Innen- und Außenränder ohne Regenaufnahme, Film, Windkorrektur, Beschichtungsmodell oder gesonderten langwelligen Austausch verwenden. Die Wetterreihe darf keine wirksame Regenlast enthalten. Standardmäßig bleibt der bisherige Oberflächenansatz aktiv.
