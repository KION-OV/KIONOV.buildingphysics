use super::*;

pub fn issue(l: Lang, k: &str) -> String {
    match k {
        "climate-selection"=>l.t("Gemeinde und Bezugshöhe stimmen nicht eindeutig mit dem Ortsverzeichnis der Vorlage überein. Unter Klimastandort und Nutzung den Ort prüfen.","Comune e quota di riferimento non corrispondono in modo univoco all’elenco del modello. Verificare il comune in Località climatica e uso."),
        "balcony-helper" => balcony::notice(l),
        "usage-missing"=>l.t("Unter Klimastandort und Nutzung die Warmwassernutzung und alle zwölf Monate erfassen. Bei Schließung ausdrücklich 0 eintragen.","In Località climatica e uso indicare l’attività per ACS e tutti i dodici mesi. Inserire 0 in caso di chiusura."),
        "usage-sum"=>l.t("Warmwasser prüfen. Die Monatswerte sind unvollständig oder ihre Summe weicht vom Jahresbedarf ab.","Verificare l’ACS. I valori mensili sono incompleti oppure la somma non corrisponde al totale annuo."),
        "district-source"=>l.t("Die Original-Netzliste vom 01.12.2026 auf diesem Gerät laden. Die gespeicherten Werte sind vorläufig.","Caricare l’elenco originale delle reti del 01.12.2026. Valori memorizzati provvisori."),
        "cooling-unmet"=>l.t("Die Kälteerzeugung deckt den Bedarf teilweise. Unter Anlagen die ungedeckten Monate und Leistungen prüfen.","La produzione di freddo copre solo parte del fabbisogno. Verificare mesi e potenze in Impianti."),
        "economic-data"=>l.t("Kostenpositionen, Laufzeit und Vergütungen unter Wirtschaftlichkeit prüfen.","Verificare voci di costo, durata e incentivi in Analisi economica."),
        "economic-check"=>l.t("Die Kosten sind nicht durchgängig nachvollziehbar. Einzelabgleich in der Wirtschaftlichkeit prüfen.","I costi non sono del tutto verificabili. Controllare i dettagli in Analisi economica."),
        "production-check"=>l.t("Beleuchtung, KWK und Kälteerzeugung prüfen. Der Einzelabgleich steht unter Anlagen.","Verificare illuminazione, cogenerazione e raffrescamento nella sezione Impianti."),
        "solar-check"=>l.t("Solar · Monatswerte, Nutzung und Abgleich mit den Energieträgern prüfen.","Solare · Verificare dati mensili, uso e confronto con i vettori energetici."),
        "district-check"=>l.t("Fernwärme · Leistung, Standort, Quelle und Teilfaktoren prüfen.","Teleriscaldamento · Verificare potenza, località, fonte e fattori parziali."),
        "stock-check"=>l.t("Anhang C · Zuordnung, Nachweise und Dämmdicken prüfen.","Allegato C · Verificare assegnazioni, prove e spessori isolanti."),
        "dormer-check"=>l.t("A.9 · Die Vereinfachung gilt für alle Gauben gemeinsam. Voraussetzungen prüfen oder die Hülle im Detail erfassen.","A.9 · La semplificazione vale per tutti gli abbaini. Verificare i requisiti o rilevare l’involucro in dettaglio."),
        "shaft-check"=>l.t("A.5 · Anwendung, Türen und Flächen des Treppenraumes prüfen.","A.5 · Controllare applicabilità, porte e superfici del vano scala."),
        "partition-match"=>l.t("Temperaturkorrektur prüfen. Fläche, U, fi oder Wärmefluss in T-diff weichen ab.","Verificare area, U, fi e flusso termico in T-diff."),
        "adjacent-renovation"=>l.t("A.6 ist nur bei einer Sanierung oder Sanierung mit Erweiterung zulässig. Bauvorhaben und Raumnutzung prüfen.","A.6 è ammesso solo per risanamento, anche con ampliamento. Verificare intervento e uso."),
        "opening-match"=>l.t("Öffnungsbilanz prüfen. Fläche, U-Wert oder Wärmefluss stimmen nicht mit der Wand überein.","Verificare le aperture. Superficie, trasmittanza o flusso termico non corrispondono alla parete."),
        "opaque-orphan"=>l.t("Für Wände oder Dach gespeicherte Flächen stimmen nicht mit dem Modell überein.","Le superfici di pareti o tetto registrate non coincidono con il modello."),
        "sun-orphan"=>l.t("Sonnenschutz enthält nicht mehr vorhandene Fenster. Zuordnung prüfen.","Sono presenti schermature di finestre non più disponibili. Verificare le associazioni."),
        "sun-incomplete"=>l.t("Nicht jedes Außenfenster ist im Sonnenschutz erfasst.","Alcune finestre esterne sono prive di indicazioni sulla schermatura."),
        "sun-detail"=>l.t("Für ein äußeres Hindernis detaillierte Verschattung wählen.","Per gli ostacoli esterni usare il calcolo dettagliato."),
        k if k.starts_with("sun-data-")=>return format!("{} · {}",l.t("Angaben zum Sonnenschutz ergänzen","Completare i dati della schermatura"),&k[9..]),
        "bdt-conflict"=>l.t("F28 enthält einen abweichenden manuellen Wert. In den Anlagen den Wert für n50 prüfen und gegebenenfalls zurücksetzen.","F28 contiene un valore manuale diverso. Verificare n50 negli impianti ed eventualmente ripristinarlo."),
        "missing-G18"=>l.t("Die Seehöhe am Gebäude eingeben oder „Bezugshöhe verwenden“ wählen. Die App berechnet daraus die Differenz G18.","Inserire la quota dell’edificio o scegliere «Usa quota di riferimento». L’app calcola la differenza G18."),
        "height-reference"=>l.t("Bezugshöhe F18 fehlt. Klimastandort prüfen.","Manca la quota di riferimento F18. Verificare la località."),
        "height-range"=>l.t("Seehöhe am Gebäude aus F18 und G18 prüfen. Die Summe liegt außerhalb des Eingabebereichs.","Controllare la quota dell’edificio. La somma di F18 e G18 è fuori intervallo."),
        "height-repeat"=>l.t("G18 entspricht der Bezugshöhe F18. Prüfen, ob diese Höhe doppelt angesetzt wurde. Bei gleicher Höhenlage 0 m wählen.","G18 coincide con la quota di riferimento F18. Verificare se la quota è stata sommata due volte. Alla stessa quota scegliere 0 m."),
        "custom-zone"=>l.t("Bei der eigenen Klimareihe bleibt die Klimazone in der Vorlage leer. Zonenvorgaben gesondert prüfen.","La zona climatica non è indicata per la serie personalizzata. Verificare separatamente i requisiti della zona."),
        _ if k.starts_with("list-")=>return format!("{} · {}",l.t("Abhängige Auswahl prüfen","Verificare elenco dipendente"),&k[5..]),
        "phase-review"=>l.t("Rot-Gelb-Plan · Erhalt oder Ersatz bei geänderten Aufbauten prüfen.","Tavola comparativa · controllare mantenimento o sostituzione delle stratigrafie modificate."),
        "cladding-orphan"=>l.t("Hinterlüftung keinem Bauteil zugeordnet. Prüfstand und Typ kontrollieren.","Ventilazione non assegnata. Verificare revisione e tipo."),
        "cladding-manual"=>l.t("Belüftungsmarkierungen von Hand gesetzt. Für die Stundenrechnung die Schichtgrenze am Bauteil festlegen.","Caselle di ventilazione manuali. Per il calcolo orario indicare il confine termico sull’elemento."),
        "manual-envelope" => l.t(
            "Hülle manuell zugeordnet. Vollständigkeit mit Plan vergleichen.",
            "Involucro manuale. Confrontare i dati con le tavole.",
        ),
        "project-name" => l.t("Projektname in E13 für den Launcher anpassen.", "Adattare il nome in E13 al launcher."),
        "contour" => l.t(
            "Bruttofläche und Bruttovolumen prüfen.",
            "Verificare area e volume lordi.",
        ),
        "north" | "materials" | "use" | "gaps" => crate::model::question_text(k, l),
        "bridge-fallback"=>l.t("Für unbestimmte Anschlüsse gilt ψ = 1 W/(mK) nach A.11. Erdreich separat zuordnen.","Per nodi non definiti si applica ψ = 1 W/(mK) secondo A.11. Assegnare il terreno separatamente."),
        "bridge-ground"=>l.t("Wärmebrücken am Erdreich im Detailblatt zuordnen. In der Außenlufttabelle sind sie nicht enthalten.","Assegnare i ponti controterra nel foglio di dettaglio. Sono esclusi dalla tabella verso l’esterno."),
        "bridges" => l.t("Wärmebrücken ergänzen.", "Completare i ponti termici."),
        "junction-geometry" => l.t(
            "Geometrie der Anschlüsse prüfen.",
            "Controllare la geometria dei nodi.",
        ),
        "example" => l.t(
            "Beispielannahmen zu Nutzung und Technik.",
            "Dati di esempio per uso e impianti.",
        ),
        "annual-incomplete" => l.t("Jahreswerte unvollständig.", "Dati annuali incompleti."),
        "heat-emission" => l.t("Für die Wärmeabgabe fehlt der Wirkungsgrad. Raumhöhe und Auswahl der Heizung in L7 prüfen.",
            "Rendimento di emissione mancante. Verificare altezza e terminale di riscaldamento in L7."),
        "seasonal-sum" => l.t(
            "Monatswerte und Saisonbilanz prüfen.",
            "Verificare i valori mensili e stagionali.",
        ),
        "primary-sum" => l.t("Primärenergie prüfen.", "Verificare l’energia primaria."),
        "bonus-fields" => l.t("Zuordnung der Nature-Bonusfelder und der Kontrollkästchen prüfen.","Verificare l’assegnazione delle caselle dei bonus Nature."),
        "bonus-score" => l.t("Punktsumme und Begrenzung des Nature-Bonus prüfen.","Verificare il punteggio e il limite dei bonus Nature."),
        "materials-check" => l.t("Ökobilanz im Detail prüfen. Flächen, Mengen oder Nutzungsdauern sind offen.","Verificare il bilancio ambientale. Superfici, quantità o durate da chiarire."),
        "missing-epd" => l.t(
            "Umweltdaten der Hüllprodukte ergänzen.",
            "Completare i dati ambientali dei prodotti dell’involucro.",
        ),
        "orphan-epd" => l.t(
            "Umweltdaten ohne aktuelle Produktrevision.",
            "Dati ambientali senza revisione attuale.",
        ),
        _ if k.starts_with("geometry-")=>crate::klimahaus::geometry::warning(&k[9..],l),
        "ground-material"=>l.t("Erdreich · Wärmeleitfähigkeit und Wärmekapazität des Bodens müssen positiv sein.","Terreno · conduttività e capacità termica positive richieste."),
        "ground-water"=>l.t("Erdreich · Grundwassertiefe über 0 m und Fließgeschwindigkeit ab 0 m/s angeben. Ohne Tiefe fällt die Jahresbilanz aus.","Terreno · indicare profondità della falda positiva e velocità non negativa. Senza profondità manca il bilancio annuo."),
        "ground-edge"=>l.t("Randdämmung · Widerstand, Dicke und Ausdehnung zusammen angeben.","Isolamento perimetrale · inserire resistenza, spessore ed estensione."),
        "ground-type"=>l.t("Gründung und gewählte Erdreichzeile passen nicht zusammen.","Fondazione e riga del terreno non corrispondono."),
        "ground-wall-u"=>l.t("U-Wert oder Oberflächenwiderstände der Kellerwand weichen vom Aufbau ab.","Trasmittanza o resistenze superficiali della parete interrata diverse dalla stratigrafia."),
        "ground-walls"=>l.t("Mehrere Kellerwandaufbauten. Den gemeinsamen U-Wert und die Widerstände belegen.","Più stratigrafie interrate. Documentare la trasmittanza comune e le resistenze."),
        "ground-basement"=>l.t("Erdberührte Wand mit dem beheizten Keller abgleichen.","Verificare la parete controterra con l’interrato riscaldato."),
        "ground-orphan"=>l.t("Aufbau im Erdreichblatt fehlt im aktuellen Modell.","Stratigrafia nel foglio terreno assente nel modello corrente."),
        "ground-manual"=>l.t("Erdreich · manuelle Abweichung von Maßen oder Wärmebrücken prüfen.","Terreno · verificare le differenze manuali nelle dimensioni o nei ponti termici."),
        "ground-match"=>l.t("Erdreich · Fläche oder Leitwert im Detailblatt nicht bestätigt.","Terreno · area o conduttanza nel dettaglio non confermata."),
        "ground-parameters"=>l.t("Detaillierte Berechnung gegen Erdreich vervollständigen.","Completare il calcolo dettagliato controterra."),
        "internal-mass"=>l.t("Innere Bauteile aktiv. Für Nature eine getrennte Variante ohne diese Bauteile erstellen.","Elementi interni attivi. Per Nature creare una variante separata senza questi elementi."),
        _ if k.starts_with("boundary-opening-")=>return format!("{} · {}",l.t("Öffnung an Sondergrenze gesondert berechnen","Calcolare separatamente l’apertura sul confine speciale"),&k[17..]),
        _ if k.starts_with("type-") => {
            return format!(
                "{} · {}",
                l.t("Bauteiltyp bestätigen", "Confermare il tipo di elemento"),
                &k[5..]
            );
        }
        _ if k.starts_with("material-") => {
            return format!(
                "{} · {}",
                l.t("Aufbau zuweisen", "Assegnare stratigrafia"),
                &k[9..]
            );
        }
        _ if k.starts_with("missing-") => {
            return format!(
                "{} · {}",
                l.t("Objektdaten ergänzen", "Completare dati edificio"),
                &k[8..]
            );
        }
        _ => k,
    }
    .into()
}
