use super::*;

#[derive(Default)]
pub(super) struct Filter {
    tab: usize,
    a11: bool,
    find: String,
}

#[derive(Default, Debug, PartialEq)]
pub(super) struct Counts {
    pub below: usize,
    pub open: usize,
}

fn threshold(row: &Row, a11: Option<f64>, deduction: bool) -> Option<f64> {
    if deduction { a11 } else { row.minimum }
}
impl Counts {
    pub fn new(data: &Preview, s: &Summary, a11: Option<f64>, deduction: bool) -> Self {
        let mut counts = Self::default();
        for (f, row) in data.rows.iter().zip(&s.rows) {
            match f.below(threshold(row, a11, deduction)) {
                None => counts.open += 1,
                Some(true) => counts.below += 1,
                Some(false) => {}
            }
        }
        counts
    }
}
fn margin(t: Option<f64>, min: Option<f64>) -> Option<f64> {
    Some(t? - min?)
}
fn compare(a: Option<f64>, b: Option<f64>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        _ => a.is_none().cmp(&b.is_none()),
    }
}
fn temperature(l: Lang, t: Option<f64>) -> String {
    t.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into())
}
impl Filter {
    pub fn initial(data: &Preview, s: &Summary) -> Self {
        let counts = Counts::new(data, s, None, false);
        Self {
            tab: if counts.below > 0 {
                1
            } else if counts.open > 0 {
                2
            } else {
                0
            },
            ..Default::default()
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        data: &Preview,
        s: &Summary,
        a11: Option<f64>,
    ) -> Option<usize> {
        heading(
            ui,
            &format!(
                "{} · {} {} · {} {}",
                l.t("2D-Vorprüfung", "Verifica 2D"),
                s.rows.len(),
                l.t("Positionen", "nodi"),
                data.sections.len(),
                l.t("Schnitte", "sezioni")
            ),
        );
        text(ui,l.t("Rechenwerte zur Planung. Die Vorprüfung ändert weder Nachweise noch die Jahresbilanz.",
             "Valori di progetto. La verifica non modifica i documenti o il bilancio annuale."));
        if a11.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.a11, false, l.t("Oberfläche", "Superficie"));
                ui.selectable_value(&mut self.a11, true, l.t("Abzug A.11", "Detrazione A.11"));
            });
        } else {
            self.a11 = false;
        }
        if self.a11 {
            text(ui,l.t("Nur das Temperaturkriterium. Für den Abzug bleibt ein geprüfter Nachweis erforderlich.",
                "Solo il requisito termico. La detrazione richiede una verifica documentata."));
        }
        let counts = Counts::new(data, s, a11, self.a11);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.tab,
                1,
                format!(
                    "{} · {}",
                    l.t("Unter Grenze", "Sotto il limite"),
                    counts.below
                ),
            );
            ui.selectable_value(
                &mut self.tab,
                2,
                format!("{} · {}", l.t("Offen", "Aperti"), counts.open),
            );
            ui.selectable_value(
                &mut self.tab,
                0,
                format!("{} · {}", l.t("Alle", "Tutti"), s.rows.len()),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.find)
                    .desired_width(157.)
                    .hint_text("J-… · KH-… · F-…"),
            );
        });
        if counts.open > 0
            && data.rows.iter().zip(&s.rows).any(|(pos, row)| {
                let limit = threshold(row, a11, self.a11);
                pos.samples.is_some() && limit.is_some() && pos.below(limit).is_none()
            })
        {
            note(ui, l.t(
                "Bei einigen Positionen hängt die Bewertung vom Netz ab. Beide Werte stehen unter „Offen“.",
                "Per alcuni nodi l’esito dipende dalla griglia. Entrambi i valori si trovano in «Aperti».",
            ), true);
        }
        let needle = self.find.trim().to_lowercase();
        let indices = data
            .rows
            .iter()
            .zip(&s.rows)
            .enumerate()
            .filter_map(|(i, (f, row))| {
                let limit = threshold(row, a11, self.a11);
                let below = f.below(limit);
                if self.tab == 1 && below != Some(true) || self.tab == 2 && below.is_some() {
                    return None;
                }
                let link = &row.link;
                if !needle.is_empty()
                    && !format!(
                        "{} {} {} {} {} {}",
                        link.id,
                        link.detail,
                        link.kind.name(l == Lang::It),
                        link.parts.join(" "),
                        link.component_marks(),
                        link.rooms()
                    )
                    .to_lowercase()
                    .contains(&needle)
                {
                    return None;
                }
                Some((i, margin(f.temperature(), limit)))
            });
        let mut rows: Vec<_> = indices.collect();
        rows.sort_by(|x, y| compare(x.1, y.1).then(x.0.cmp(&y.0)));
        if rows.is_empty() {
            text(
                ui,
                l.t("Keine passende Position.", "Nessun nodo corrispondente."),
            );
            return None;
        }
        text(
            ui,
            l.t(
                "Tiefste Oberflächentemperatur / Grenze in °C, nach Abstand zur Grenze sortiert.",
                "Temperatura superficiale minima / limite in °C, in ordine di scarto dal limite.",
            ),
        );
        for (i, _) in rows {
            let row = &s.rows[i];
            let pos = &data.rows[i];
            let limit = threshold(row, a11, self.a11);
            let title = format!(
                "{} · {} · {}",
                row.link.id,
                row.link.kind.name(l == Lang::It),
                row.link.detail
            );
            let values = format!(
                "{} / {}",
                temperature(l, pos.temperature()),
                temperature(l, limit)
            );
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, 34.), egui::Sense::hover());
            let response = hit(ui, r, ("fem-series", i), &format!("{title} · {values}"));
            let p = ui.painter();
            if response.hovered() {
                p.rect_filled(r, 6, MINT);
            }
            let details = if w < 430. {
                format!("{} · {}", row.link.id, row.link.kind.name(l == Lang::It))
            } else {
                title
            };
            fit(
                p,
                boxat(r.left(), r.top(), w - 139., 34.),
                &details,
                bold(13.),
                PET,
            );
            right(
                p,
                r.right() - 23.,
                r.center().y,
                &values,
                bold(13.),
                if pos.below(limit) != Some(false) {
                    WARN
                } else {
                    INK
                },
            );
            let opens = pos.section.is_ok() || focus::Edit::available(row);
            if opens {
                icon(
                    p,
                    egui::pos2(r.right() - 8., r.center().y),
                    "ArrowRight",
                    14.,
                    DIM,
                );
            }
            line(p, r, r.bottom());
            if response
                .on_hover_text(format!(
                    "{} · {}\n{}",
                    row.link.id,
                    row.link.detail,
                    row.link.component_marks()
                ))
                .clicked()
                && opens
            {
                return Some(i);
            }
            if let Err(reason) = &pos.section {
                note(ui, reason, true);
            } else if pos.samples.is_none() {
                note(ui, l.t("Netz verfeinern.", "Raffinare la griglia."), true);
            } else if let Some(pair) = pos.samples
                && limit.is_some()
                && pair.below(limit).is_none()
            {
                note(ui, &pair.label(l), true);
            } else if limit.is_none() {
                text(
                    ui,
                    l.t(
                        "Keine Grenze für diese Position hinterlegt.",
                        "Nessun limite definito per il nodo.",
                    ),
                );
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn most_critical_first_before_accepted_and_unavailable() {
        let mut m = [None, Some(0.), Some(0.5), Some(-0.02), Some(-2.2)];
        m.sort_by(|a, b| compare(*a, *b));
        assert_eq!(m, [Some(-2.2), Some(-0.02), Some(0.), Some(0.5), None]);
        assert_eq!(margin(Some(14.), Some(17.)), Some(-3.));
        assert_eq!(margin(None, Some(17.)), None);
        assert_eq!(margin(Some(17.), None), None);
    }
}
