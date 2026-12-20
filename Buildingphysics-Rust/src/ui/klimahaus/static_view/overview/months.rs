//! Monthly contributions to the selected variant's annual comparison.
use super::*;

pub(super) fn format_delta(l: Lang, x: f64, digits: usize) -> String {
    let sign = if x >= 0.5 * 10f64.powi(-(digits as i32)) {
        "+"
    } else {
        ""
    };
    format!("{sign}{}", l.num(x, digits))
}

pub(super) fn render(
    ui: &mut Ui,
    mut r: Rect,
    s: &Study,
    l: Lang,
    data: &CaseResult,
    cooling: bool,
) {
    let Some(result) = data.result.as_ref() else {
        empty(
            ui,
            r,
            "CircleAlert",
            l.t("Berechnung prüfen", "Verificare il calcolo"),
            l.t(
                "Für diese Variante fehlen die Monatswerte.",
                "Dati mensili assenti per questa variante.",
            ),
        );
        return;
    };
    let mut profile =
        methods::months::profile(s, s.selected, result, data.comparison.as_ref(), cooling);
    if data.error.is_some() {
        profile.basis = None;
    }
    let narrow = r.width() < 660.;
    let difference = profile.difference();
    if let Some(d) = difference {
        let amount = |x| format!("{} kWh", format_delta(l, x, 2));
        summary(
            ui,
            &mut r,
            &[
                (l.t("Δ im Jahr", "Δ annuo"), amount(d.total())),
                (l.t("Δ in der Saison", "Δ in stagione"), amount(d.inside)),
                (l.t("Außerhalb", "Fuori stagione"), amount(d.outside)),
            ],
        );
    }
    let period = if cooling {
        l.t("Mai–Sep", "Mag–Set")
    } else {
        l.t("Okt–Apr", "Ott–Apr")
    };
    let status = if let Some(b) = profile.basis {
        let base = b.label(l);
        let y = profile.year.unwrap_or_default();
        let delta = difference
            .filter(|_| r.height() < 246.)
            .map(|d| format!("  ·  {} kWh", format_delta(l, d.total(), 2)))
            .unwrap_or_default();
        match l {
            Lang::De => format!("{y} UTC  ·  Δ Stunden − {base}  ·  Saison {period}{delta}"),
            Lang::It => format!("{y} UTC  ·  Δ Orario − {base}  ·  Stagione {period}{delta}"),
        }
    } else if profile.year.is_none() {
        l.t(
            "Für den Vergleich ein vollständiges UTC-Wetterjahr berechnen.",
            "Calcolare un anno meteo UTC completo per il confronto.",
        )
        .into()
    } else if methods::location(&s.project, result) != methods::Location::Same {
        l.t(
            "Ortsbezug prüfen. Die Differenz bleibt offen.",
            "Verificare la località. Differenza non calcolata.",
        )
        .into()
    } else {
        l.t(
            "Monate, Jahressumme und Excel-Quelle prüfen.",
            "Verificare mesi, totale annuo e origine Excel.",
        )
        .into()
    };
    let rect = boxat(r.left() + 6., r.top(), r.width() - 12., 31.);
    let hint = ui.allocate_rect(rect, egui::Sense::hover());
    fit(
        ui.painter(),
        rect,
        &status,
        bold(13.),
        if difference.is_some() { DIM } else { WARN },
    );
    hint.on_hover_text(status);
    r.min.y += 38.;
    let names = match l {
        Lang::De => [
            "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
        ],
        Lang::It => [
            "Gen", "Feb", "Mar", "Apr", "Mag", "Giu", "Lug", "Ago", "Set", "Ott", "Nov", "Dic",
        ],
    };
    let decimals = if narrow { 1 } else { 2 };
    let fmt = |x: Option<f64>| x.map(|n| l.num(n, decimals)).unwrap_or_else(|| "–".into());
    let stage = |m: &methods::months::Line, x: Option<f64>| {
        if m.included || x.is_none() {
            fmt(x)
        } else {
            "·".into()
        }
    };
    let rows: Vec<_> = profile
        .lines
        .iter()
        .enumerate()
        .map(|(i, m)| {
            vec![
                names[i].into(),
                stage(m, m.local),
                stage(m, m.excel),
                fmt(m.hourly),
                m.delta(profile.basis)
                    .map(|d| format_delta(l, d, decimals))
                    .unwrap_or_else(|| "–".into()),
                fmt(m.static_temperature),
                fmt(m.weather_temperature),
            ]
        })
        .collect();
    let cols = [
        ("kWh", 0.10),
        (l.t("Statik", "Statico"), 0.15),
        ("Excel", 0.14),
        (l.t("Stunden", "Orario"), 0.15),
        ("Δ kWh", 0.15),
        (l.t("Statik °C", "Statico °C"), 0.155),
        (l.t("Wetter °C", "Meteo °C"), 0.155),
    ];
    let _ = table(
        ui,
        r,
        if cooling {
            "kh-monthly-cool"
        } else {
            "kh-monthly-heat"
        },
        &cols,
        &rows,
        None,
    );
}

pub(super) fn info(ui: &mut Ui, l: Lang, cooling: bool) {
    text(
        ui,
        if cooling {
            l.t(
                "Die statische Jahreskühlung zählt Mai bis September.",
                "Il raffrescamento statico annuo comprende i mesi da maggio a settembre.",
            )
        } else {
            l.t(
                "Die statische Jahresheizung zählt Oktober bis April.",
                "Il riscaldamento statico annuo comprende i mesi da ottobre ad aprile.",
            )
        },
    );
    text(ui,l.t("Der Punkt markiert Monate außerhalb der Saison. Dort zählt nur der Stundenbedarf zur Differenz. Ein Strich bedeutet, dass ein Wert fehlt.",
    "Il punto indica i mesi fuori stagione. Solo il fabbisogno orario contribuisce alla differenza in questi mesi. Un trattino indica un dato mancante."));
    text(ui,l.t("Die letzten Spalten zeigen die mittleren Außentemperaturen aus der Statik und dem Wetterjahr. Die Nutzung kann ebenfalls abweichen.",
    "Le ultime colonne mostrano le temperature esterne medie del calcolo statico e dell’anno meteo. Anche i profili d’uso possono differire."));
}
