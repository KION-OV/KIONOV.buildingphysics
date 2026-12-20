use super::*;
use kh::{
    review::automation::{Summary, Survey},
    services::automation::{ACTIVE, GROUPS},
};
pub(super) fn append(b: &mut Book, cfg: &Survey, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    b.page(l.t("Gebäudeautomation", "Automazione edificio"));
    let method = match s.detailed {
        Some(true) => l.t("Detailliertes Verfahren", "Metodo dettagliato"),
        Some(false) => l.t("Vereinfachtes Verfahren", "Metodo semplificato"),
        None => l.t("Verfahren offen", "Metodo da definire"),
    };
    b.sub(&format!("BACS    /    {method}"));
    b.para(l.t("Wirksame Klasse und Detailbewertung je Dienst. Die Vorbelegungen aus der Berechnung sind kein Beleg für die installierte Technik.","Classe applicata e valutazione dettagliata per servizio. I valori predefiniti non documentano la dotazione installata."),SLATE);
    let head = [
        l.t("Dienst", "Servizio"),
        l.t("Wirksam", "Applicata"),
        l.t("Zelle", "Cella"),
        l.t("Detail", "Dettaglio"),
        l.t("Zelle", "Cella"),
    ];
    let cols = [167., 84., 79., 104., 83.];
    b.row(&head, &cols, true);
    for (i, active, detail) in s.classes() {
        let (de, it) = GROUPS[i];
        b.wrapped_row(
            &head,
            &cols,
            &[
                l.t(de, it),
                &active,
                ACTIVE[i],
                &detail,
                &format!("AA{}", 21 + i),
            ],
            0.,
        );
    }
    b.para(
        l.t(
            "Die einzelnen Funktionen und Kennzahlen stehen in Gebaeudeautomation.csv.",
            "Le funzioni e i punteggi sono riportati in Gebaeudeautomation.csv.",
        ),
        SLATE,
    );
    if !s.legal {
        return;
    }
    b.space(125.);
    b.sub(l.t(
        "Südtirol    /    DLH 6/2025 · Art. 4 Abs. 9 und 10",
        "Alto Adige    /    DPP 6/2025 · art. 4 commi 9 e 10",
    ));
    let date = if s.explicit_date {
        l.t("Prüftag", "Data di verifica")
    } else {
        l.t("Planstand laut Antrag", "Data domanda")
    };
    b.para(
        &format!(
            "{date}    {}    /    {}    {} kW",
            if s.as_of.is_empty() { "–" } else { &s.as_of },
            l.t("Maßgebende Nennleistung", "Potenza pertinente"),
            number(l, s.capacity_kw)
        ),
        SLATE,
    );
    if let Some(deadline) = &s.deadline {
        b.para(
            &format!(
                "{}   {deadline}",
                l.t("Frist für Ausstattung", "Scadenza per la dotazione")
            ),
            SLATE,
        );
    }
    if !cfg.reference.trim().is_empty() {
        b.para(&cfg.reference, SLATE);
    }
    if s.checks.is_empty() {
        return;
    }
    let head = [
        l.t("Anforderung", "Requisito"),
        l.t("Bezug", "Rif."),
        l.t("Angabe", "Dato"),
        l.t("Prüfung", "Verifica"),
    ];
    let cols = [217., 84., 111., 105.];
    b.row(&head, &cols, true);
    for f in &s.checks {
        let value = f
            .value
            .replace('✓', l.t("Ja", "Sì"))
            .replace('×', l.t("Nein", "No"));
        b.wrapped_row(
            &head,
            &cols,
            &[
                f.label(l),
                &f.section,
                &value,
                f.outcome.map_or(l.t("Frist", "Scadenza"), |v| v.label(l)),
            ],
            0.,
        );
    }
}
