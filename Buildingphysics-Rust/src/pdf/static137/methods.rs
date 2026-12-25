//! Matched-period comparison. Use the same calendar and signs as the UI.
use super::*;
use kh::methods::{self, months::Profile};

fn amount(l: Lang, x: Option<f64>) -> String {
    x.map(|n| {
        if n >= 0.005 {
            format!("+{}", l.num(n, 2))
        } else {
            l.num(n, 2)
        }
    })
    .unwrap_or_else(|| "–".into())
}

fn assumptions(b: &mut Book, s: &Study, i: usize, r: &kh::ResultSet, l: Lang, year: bool) {
    use methods::assumptions::{self, Assumptions, Line};
    let a = Assumptions::read(&s.project.cases[i], r);
    let name = assumptions::use_name(a.use_code, l);
    b.page(l.t(
        "Nutzung und Lüftung im Vergleich",
        "Confronto di uso e ventilazione",
    ));
    b.para(
        &format!(
            "{} · {name}   /   {} {} / {}   /   {}",
            l.t("Statik I6", "Statico I6"),
            l.t("Geregelte Zonen", "Zone regolate"),
            a.zones,
            a.total,
            if year {
                l.t("Stundenrechnung mit Wetterjahr", "Calcolo orario annuale")
            } else {
                l.t(
                    "Zonenprofile ohne gültigen Jahreslauf",
                    "Profili senza calcolo annuale valido",
                )
            }
        ),
        if year { SLATE } else { AMBER },
    );
    let widths = [164., 58., 97., 91., 107.];
    b.row(
        &[
            l.t("Größe", "Grandezza"),
            l.t("Einheit", "Unità"),
            l.t("Quelle", "Fonte"),
            l.t("Statik", "Statico"),
            l.t("Stundenmodell", "Modello orario"),
        ],
        &widths,
        true,
    );
    for line in a.lines(l) {
        b.row(
            &[
                line.label,
                line.unit,
                line.source,
                &Line::number(l, line.value),
                &Line::number(l, line.hourly),
            ],
            &widths,
            false,
        );
    }
    b.para(assumptions::explanation(l), SLATE);
    if let Some(msg) = a.bridge_note(l) {
        b.para(&msg, AMBER);
    }
    b.para(assumptions::ventilation_note(l), SLATE);
    if let Some(msg) = a.season_note(l) {
        b.para(&msg, PET);
        b.para(
            l.t(
                "Es zählt die Projektzeit zur Stundenmitte. Die maximale Lüftung enthält die im Sommer mögliche Zusatzlüftung.",
                "Vale l’ora locale del progetto a metà dell’intervallo. Il massimo comprende il ricambio aggiuntivo possibile in estate.",
            ),
            SLATE,
        );
    }
    if let Some(msg) = a.pause_note(l) {
        b.para(&msg, AMBER);
    }
    b.para(l.t("Statik aus den Objektdaten und der Heiz- und Kühlbilanz. Die Stundenprofile umfassen alle temperaturgeregelten Räume. Ein Strich kennzeichnet eine fehlende oder nicht gegenübergestellte Angabe.",
    "Il calcolo statico usa i dati dell’oggetto e i bilanci di riscaldamento e raffrescamento. I profili orari includono i locali con temperatura regolata. Il trattino indica un dato assente o senza confronto."),SLATE);
    b.para("Methodenansaetze.csv   ·   Methodenzonen.csv", PET);
    let periods = a.periods();
    if periods.is_empty() {
        return;
    }
    b.sub(l.t(
        "Tagesprofil der geregelten Zonen",
        "Giornata tipo delle zone regolate",
    ));
    b.para(l.t("Projektzeit in Stunden. Die Zeitabschnitte zeigen die gleichzeitige Belegung, die interne Wärmeleistung und die Obergrenze des Lüftungswärmeverlusts je Kelvin.",
    "Ore locali del progetto. Ogni intervallo mostra le presenze simultanee, la potenza degli apporti interni e il limite superiore delle dispersioni per ventilazione per kelvin."),SLATE);
    let cols = [111., 106., 151., 149.];
    for (j, p) in periods.iter().enumerate() {
        let page = b.pages.len();
        b.space(if j == 0 { 41. } else { 19. });
        if j == 0 || b.pages.len() != page {
            b.row(
                &[
                    l.t("Uhrzeit", "Orario"),
                    l.t("Personen", "Persone"),
                    l.t("Interne Gewinne W", "Apporti interni W"),
                    l.t("Lüftung max. W/K", "Ventilazione max. W/K"),
                ],
                &cols,
                true,
            );
        }
        b.row(
            &[
                &p.clock(),
                &l.num(p.people, 2),
                &l.num(p.gains, 2),
                &l.num(p.upper, 2),
            ],
            &cols,
            false,
        );
    }
}

pub(super) fn page(
    b: &mut Book,
    s: &Study,
    i: usize,
    r: &kh::ResultSet,
    source: Option<&Comparison>,
    l: Lang,
) {
    let hour = methods::hourly(s, i);
    assumptions(b, s, i, r, l, hour.is_some());
    let Some(hour) = hour else {
        return;
    };
    let place = methods::location(&s.project, r);
    let profiles = [false, true].map(|cool| methods::months::profile(s, i, r, source, cool));
    let year = profiles[0].year.unwrap_or_default();
    b.page(l.t("Statik und Stundenrechnung", "Calcolo statico e orario"));
    b.para(
        &format!(
            "{} {}   /   {} {}   ·   {year} UTC   ·   {} h   ·   {}",
            l.t("Statik", "Statico"),
            r.string("climate"),
            l.t("Projekt", "Progetto"),
            s.project.site.city,
            hour.hours,
            methods::weather_name(&s.project)
        ),
        SLATE,
    );
    if place != methods::Location::Same {
        b.para(
            l.t(
                "Abweichender oder ungeklärter Ortsbezug. Die Differenzen bleiben offen.",
                "Località diverse o da verificare. Le differenze non sono calcolate.",
            ),
            AMBER,
        );
    }
    let head = [
        "kWh/a",
        l.t("Statik", "Statico"),
        "Excel",
        l.t("Stunden", "Orario"),
        l.t("Basis", "Base"),
        l.t("Δ Saison", "Δ stagione"),
        l.t("Außerhalb", "Fuori"),
        l.t("Δ Jahr", "Δ annuo"),
    ];
    let w = [48., 68., 69., 68., 56., 69., 70., 69.];
    b.row(&head, &w, true);
    for (j, a) in methods::rows(r, source, Some(hour)).iter().enumerate() {
        let p = &profiles[j];
        let d = p.difference();
        b.row(
            &[
                if j == 0 { "Qh" } else { "Qc,s" },
                &number(l, a.local),
                &number(l, a.excel),
                &number(l, a.hourly),
                p.basis.map_or("–", |x| x.label(l)),
                &amount(l, d.map(|x| x.inside)),
                &amount(l, d.map(|x| x.outside)),
                &amount(l, d.map(|x| x.total())),
            ],
            &w,
            false,
        );
    }
    b.para(l.t("Δ Jahr ist die Stundenrechnung abzüglich der angegebenen Basis. Sie setzt sich aus der Differenz innerhalb der Saison und dem Stundenbedarf außerhalb zusammen.",
        "Il Δ annuo è il calcolo orario meno la base indicata. Somma la differenza in stagione e il fabbisogno orario fuori stagione."),SLATE);
    b.sub(l.t(
        "Monatsbeiträge in kWh und Außentemperatur in °C",
        "Contributi mensili in kWh e temperatura esterna in °C",
    ));
    let h = match l {
        Lang::De => [
            "Monat",
            "Qh Basis",
            "Qh Std.",
            "Δ Qh",
            "Qc,s Basis",
            "Qc,s Std.",
            "Δ Qc,s",
            "°C Statik",
            "°C Wetter",
        ],
        Lang::It => [
            "Mese",
            "Qh base",
            "Qh or.",
            "Δ Qh",
            "Qc,s base",
            "Qc,s or.",
            "Δ Qc,s",
            "°C statico",
            "°C meteo",
        ],
    };
    let w = [43., 62., 60., 60., 62., 60., 60., 55., 55.];
    b.row(&h, &w, true);
    for j in 0..12 {
        let base = |p: &Profile| {
            let m = &p.lines[j];
            if !m.included && p.basis.is_some() {
                return "·".to_owned();
            }
            number(
                l,
                p.basis.and_then(|b| match b {
                    methods::months::Basis::Local => m.local,
                    methods::months::Basis::Excel => m.excel,
                }),
            )
        };
        let [heat, cool] = &profiles;
        let (a, c) = (&heat.lines[j], &cool.lines[j]);
        b.row(
            &[
                &(j + 1).to_string(),
                &base(heat),
                &number(l, a.hourly),
                &amount(l, a.delta(heat.basis)),
                &base(cool),
                &number(l, c.hourly),
                &amount(l, c.delta(cool.basis)),
                &number(l, a.static_temperature),
                &number(l, a.weather_temperature),
            ],
            &w,
            false,
        );
    }
    b.para(l.t("Qh ist Heizwärme von Oktober bis April, Qc,s sensible Kühlung von Mai bis September. Ein Punkt kennzeichnet Monate außerhalb der statischen Saison. Ein Strich steht für einen fehlenden oder nicht vergleichbaren Wert.",
        "Qh indica il riscaldamento da ottobre ad aprile, Qc,s il raffrescamento sensibile da maggio a settembre. Un punto indica un mese fuori stagione. Un trattino indica un dato mancante o non confrontabile."),SLATE);
    b.para(l.t("Die Temperaturspalten zeigen die Monatsmittel aus der Statik und dem Wetterjahr. Nutzung, Modell und Wetterdaten können abweichen. Die Temperaturdifferenz allein erklärt keinen bestimmten Anteil der Energiedifferenz.",
    "Le colonne della temperatura mostrano le medie mensili statiche e dell’anno meteo. Uso, modello e meteo possono differire. Lo scarto di temperatura da solo non quantifica lo scarto energetico."),SLATE);
    b.para(
        "Methodenmonate.csv   ·   monatliche Berechnung   ·   BB17–28 / BJ68–79 / C158–169",
        PET,
    );
}
