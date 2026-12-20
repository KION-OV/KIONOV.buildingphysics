use super::*;
use data::Series;
fn input(ui: &mut Ui, l: Lang, v: &mut f64, lo: f64, hi: f64) {
    ui.add_sized(
        [77., 24.],
        egui::DragValue::new(v)
            .speed(0.1)
            .range(lo..=hi)
            .clamp_existing_to_range(false)
            .custom_formatter(move |v, _| l.num(v, 2))
            .custom_parser(|s| {
                s.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
            }),
    );
}
fn series(
    ui: &mut Ui,
    l: Lang,
    data: &mut Option<Series>,
    generated: Option<[f64; 2]>,
    i: usize,
    inside: bool,
) {
    if let Some(t) = data {
        input(ui, l, &mut t[i][0], if inside { -50. } else { -80. }, 70.);
        input(ui, l, &mut t[i][1], 0.01, 100.);
    } else {
        for k in 0..2 {
            text(
                ui,
                &generated.map_or_else(|| "–".into(), |m| l.num(m[k], 2)),
            );
        }
    }
}
pub(super) fn adjacent(ui: &mut Ui, l: Lang, q: &mut Choice, v: &Entry) {
    if v.outdoor {
        if row(
            ui,
            "kh-clear-adj",
            "History",
            l.t(
                "Gesonderte Randwerte entfernen",
                "Rimuovi dati del vano adiacente",
            ),
        ) {
            q.boundary = None;
        }
        return;
    }
    heading(
        ui,
        l.t("Angrenzender Raum oder Boden", "Vano adiacente o terreno"),
    );
    if q.boundary.is_some() {
        if row(
            ui,
            "kh-drop-adj",
            "History",
            l.t("Randwerte entfernen", "Rimuovi dati"),
        ) {
            q.boundary = None;
            return;
        }
        egui::Grid::new("kh-board").striped(true).show(ui, |ui| {
            for n in [l.t("Monat", "Mese"), "T [°C]", "φ [%]"] {
                text(ui, n);
            }
            ui.end_row();
            for i in 0..12 {
                text(ui, &format!("{:02}", i + 1));
                series(ui, l, &mut q.boundary, None, i, false);
                ui.end_row();
            }
        });
    } else if row(
        ui,
        "kh-new-adj",
        "Plus",
        l.t(
            "Randwerte mit 10 °C und 80 % beginnen",
            "Inizia con 10 °C e 80 %",
        ),
    ) {
        q.boundary = Some([[10., 80.]; 12]);
    }
}
pub(super) fn show(ui: &mut Ui, l: Lang, cfg: &mut Survey, m: &Summary) {
    ComboBox::from_id_salt("kh-moisture-occupancy")
        .width(ui.available_width() - 9.)
        .selected_text(cfg.interior.label(l))
        .show_ui(ui, |ui| {
            for k in [
                Interior::Unknown,
                Interior::Normal,
                Interior::High,
                Interior::Monthly,
            ] {
                ui.selectable_value(&mut cfg.interior, k, k.label(l));
            }
        });
    let manual = cfg.interior == Interior::Monthly;
    if manual && cfg.inside.is_none() {
        if row(
            ui,
            "kh-monthly-new",
            "Plus",
            l.t(
                "Innen mit 20 °C und 50 % beginnen",
                "Inizia all’interno con 20 °C e 50 %",
            ),
        ) {
            cfg.inside = Some([[20., 50.]; 12]);
        }
    }
    if cfg.outside.is_some() {
        if row(
            ui,
            "kh-site-reset",
            "History",
            l.t(
                "Eigene Außendaten entfernen und Standort verwenden",
                "Rimuovi dati esterni e usa la località",
            ),
        ) {
            cfg.outside = None;
        }
    } else if let Some(v) = m.weather {
        if row(
            ui,
            "kh-site-fill",
            "Pencil",
            l.t(
                "Standortwerte als eigene Monatsdaten übernehmen",
                "Copia i dati locali per modificarli",
            ),
        ) {
            cfg.outside = Some(v);
        }
    } else if row(
        ui,
        "kh-site-new",
        "Plus",
        l.t(
            "Außen mit 10 °C und 80 % beginnen",
            "Inizia all’esterno con 10 °C e 80 %",
        ),
    ) {
        cfg.outside = Some([[10., 80.]; 12]);
    }
    field(
        ui,
        l.t(
            "Quelle zu UNI 10349 und Nutzung",
            "Fonte per UNI 10349 e utilizzo",
        ),
        &mut cfg.source,
    );
    let name = if cfg.outside.is_some() {
        l.t("Eigene Monatswerte", "Valori mensili inseriti")
    } else {
        "ProCasaClima 1.3.7"
    };
    heading(
        ui,
        &format!("{name} · {}", l.t("Außen und innen", "Esterno e interno")),
    );
    egui::Grid::new("kh-months")
        .min_col_width(64.)
        .spacing(egui::vec2(12., 4.))
        .striped(true)
        .show(ui, |ui| {
            for n in [
                l.t("Monat", "Mese"),
                "Te [°C]",
                "φe [%]",
                "Ti [°C]",
                "φi [%]",
            ] {
                text(ui, n);
            }
            ui.end_row();
            for i in 0..12 {
                text(ui, &format!("{:02}", i + 1));
                series(ui, l, &mut cfg.outside, m.weather.map(|v| v[i]), i, false);
                let inside = cfg
                    .outside
                    .or(m.weather)
                    .and_then(|v| cfg.interior.values(v[i][0]));
                if manual {
                    series(ui, l, &mut cfg.inside, None, i, true);
                } else {
                    series(ui, l, &mut None, inside, i, true);
                }
                ui.end_row();
            }
        });
    text(ui,l.t("Alle Monate prüfen. Änderungen hier gelten nur für den Feuchteschutz. Für Boden und Nebenräume gelten am Bauteil eigene Randwerte.","Verificare tutti i mesi. Questi dati valgono solo per la condensa. Terreno e vani adiacenti hanno condizioni proprie nella stratigrafia."));
}
