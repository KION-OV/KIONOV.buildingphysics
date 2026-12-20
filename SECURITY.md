# Sicherheit und vertrauliche Daten

## Eine Schwachstelle melden

Nutze für eine Sicherheitslücke die [private Meldung an das Projekt](https://github.com/KION-OV/KIONOV.buildingphysics/security/advisories/new). Beschreibe die betroffene Version, das Betriebssystem, die Auswirkung und die kleinste reproduzierbare Schrittfolge. Sende zunächst nur synthetische Eingaben. Entferne persönliche Pfade und Identifikatoren auch aus Protokollen und Bildern.

Öffne für vertrauliche Funde kein öffentliches Issue. Wenn die private Meldung in deinem Konto nicht verfügbar ist, bitte die Projektleitung über einen bestehenden privaten Kontakt um einen sicheren Kanal. Veröffentliche keine technischen Einzelheiten, solange die vertrauliche Prüfung läuft.

Für gewöhnliche Rechen- oder Darstellungsfehler genügt ein [Issue mit einem synthetischen Beispiel](https://github.com/KION-OV/KIONOV.buildingphysics/issues/new/choose). Gib den Referenzwert, seine Herkunft und die verwendete Einheit an. Geht es um die Vertraulichkeit von Daten oder die Ausführung fremder Inhalte, verwende die private Meldung.

## Lokale Dateien

- Arbeite mit Kopien und sichere die Originale außerhalb des Projektordners. Studien, Exporte und Prüfberichte können Projekt- oder Kontaktdaten enthalten.
- Die [Akustiktests](Buildingphysics-Rust/Validierung/README.md) verwenden CSV-Auszüge. Wenn du sie aus den Originalmappen der Forschungsdatensätze neu erzeugen willst, prüfe die Dateien lokal mit dem mitgelieferten Skript. Halte externe Verknüpfungen deaktiviert.
- Die lokale Open-XML-Auswertung führt keine Makros aus. Das separate Öffnen einer Arbeitsmappe in Excel ist ein eigener Vorgang. Prüfe deren Quelle und verwende die offiziellen Installationswege. Belasse die allgemeinen Sicherheitseinstellungen von Office unverändert.
- Verwende vertrauenswürdige Versionen externer Programme wie PlanReader und PlanWriter. Speichere lokale Rechenstände und ausführbare Werkzeuge in getrennten Verzeichnissen.
- Für den ersten öffentlichen Vorabstand sind `main` und das aktuelle Vorabrelease die Bezugspunkte für Meldungen. Bei älteren Ständen hilft ein Vergleich mit dem aktuellen Quellstand.
