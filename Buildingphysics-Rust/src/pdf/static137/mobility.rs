use super::*;
use kh::review::mobility::{Summary, Survey};
pub(super) fn append(b: &mut Book, cfg: &Survey, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    if s.parking.is_none() && cfg.empty() {
        return;
    }
    b.page(l.t("Mobilität", "Mobilità"));
    b.sub(l.t("Parkplatz und Ladeinfrastruktur", "Parcheggio e ricarica"));
    let n = |x: Option<usize>| x.map(|v| v.to_string()).unwrap_or("–".into());
    b.para(
        &format!(
            "{}   {}    /    {}    {}    /    {}    {}",
            cfg.location.label(l),
            s.zone,
            l.t("Autostellplätze", "Posti auto"),
            n(s.parking),
            l.t("Ladepunkte", "Punti di ricarica"),
            n(s.chargers)
        ),
        SLATE,
    );
    let head = [
        l.t("Vorverkabelt", "Precablati"),
        l.t("Davon mit Rohren", "Di cui con condotti"),
        l.t("Nur Schutzrohre", "Solo condotti"),
        l.t("Radplätze", "Posti bici"),
    ];
    let cols = [113., 148., 138., 118.];
    b.row(&head, &cols, true);
    b.wrapped_row(
        &head,
        &cols,
        &[
            &n(cfg.wired),
            &n(cfg.wired_conduits),
            &n(cfg.conduit),
            &n(cfg.bicycle),
        ],
        0.,
    );
    if !cfg.reference.trim().is_empty() {
        b.para(&cfg.reference, SLATE);
    }
    if !s.legal {
        b.para(
            l.t(
                "Die Anwendbarkeit von Art. 5 in Südtirol wurde nicht bestätigt.",
                "Applicabilità dell’art. 5 in Alto Adige da verificare.",
            ),
            SLATE,
        );
        return;
    }
    b.space(125.);
    b.sub(l.t(
        "Südtirol    /    DLH 6/2025 · Art. 5",
        "Alto Adige    /    DPP 6/2025 · art. 5",
    ));
    b.para(
        &format!(
            "{}    {}    /    {}    {}",
            l.t("Prüftag", "Data di verifica"),
            if s.as_of.is_empty() { "–" } else { &s.as_of },
            l.t("Wohneinheiten", "Unità abitative"),
            n(s.apartments)
        ),
        SLATE,
    );
    if s.residence == Some(false) {
        b.para(
            &format!(
                "{}    /    {}    {}    /    {}    {}",
                cfg.access.label(l),
                l.t("Mittlere Belegung", "Utenza media"),
                number(l, cfg.average),
                l.t("Kapazität", "Capacità"),
                n(cfg.capacity)
            ),
            SLATE,
        );
    }
    if s.checks.is_empty() {
        return;
    }
    b.para(l.t("Erforderliche Anzahlen sind auf ganze Plätze aufgerundet. Ausnahmen benötigen eine eigene Prüfung.","Le quantità minime sono arrotondate per eccesso. Le deroghe richiedono una verifica specifica."),SLATE);
    let head = [
        l.t("Anforderung", "Requisito"),
        l.t("Bezug", "Rif."),
        l.t("Angabe", "Dato"),
        l.t("Prüfung", "Verifica"),
    ];
    let cols = [190., 84., 138., 105.];
    b.row(&head, &cols, true);
    for f in &s.checks {
        let value = f.value.replace('|', l.t("oder", "oppure"));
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
