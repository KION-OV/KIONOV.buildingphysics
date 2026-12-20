use super::*;
use crate::study::Study;
use kh::methods;
mod assumptions;
mod months;

struct CaseResult {
    variant: String,
    result: Option<kh::ResultSet>,
    comparison: Option<kh::Comparison>,
    error: Option<String>,
}
#[derive(Default)]
pub(super) struct Overview {
    stamp: String,
    job: Option<Job<(String, Vec<CaseResult>)>>,
    data: Vec<CaseResult>,
    period: usize,
    error: String,
}
impl Overview {
    fn native(&self) -> bool {
        !self.data.is_empty()
            && self
                .data
                .iter()
                .all(|x| x.comparison.is_none() && x.error.is_none())
    }
    pub(super) fn working(&self) -> bool {
        self.job.is_some()
    }
    pub(super) fn invalidate(&mut self) {
        self.stamp.clear();
        self.data.clear();
        self.error.clear();
    }
    pub(super) fn sync(
        &mut self,
        ui: &Ui,
        study: &Study,
        t: Arc<Template>,
        sources: compare::Sources,
        selected: Option<&Arc<Run>>,
        project_hash: &str,
    ) {
        let stamp = store::fingerprint(&(project_hash, &t.sha256, sources.stamp()));
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok((key, data)) if key == stamp => self.data = data,
                Ok(_) => self.invalidate(),
                Err(e) => self.error = e,
            }
        }
        if self.stamp == stamp {
            return;
        }
        self.data.clear();
        self.error.clear();
        if self.job.is_some() {
            return;
        }
        self.stamp = stamp.clone();
        let p = study.project.clone();
        let ready = selected.cloned();
        let active = study.selected;
        match work(move || {
            let mut rows = vec![];
            for (i, c) in p.cases.iter().enumerate() {
                let cfg = Settings::for_case(&p, c);
                let mut row = CaseResult {
                    variant: c.name.clone(),
                    result: None,
                    comparison: None,
                    error: None,
                };
                let calc = || -> anyhow::Result<Arc<Run>> {
                    if let Some(run) = ready
                        .as_ref()
                        .filter(|r| active == i && r.result.current(&p, c))
                    {
                        return Ok(run.clone());
                    }
                    let full = cfg.reference.is_some() || sources.len() > 0;
                    Ok(Arc::new(kh::calculate(&t, &p, c, &cfg, full)?))
                };
                match calc() {
                    Err(e) => row.error = Some(e.to_string()),
                    Ok(run) => {
                        row.result = Some(run.result.clone());
                        let read = || -> anyhow::Result<Option<kh::Comparison>> {
                            if let Some(link) = &cfg.reference {
                                Ok(Some(link.verify(&t, &run)?))
                            } else if let Some(file) = sources.path(&c.name)? {
                                Ok(Some(kh::compare(&t, &run, file)?))
                            } else {
                                Ok(None)
                            }
                        };
                        match read() {
                            Ok(report) => row.comparison = report,
                            Err(e) => row.error = Some(e.to_string()),
                        }
                    }
                }
                rows.push(row);
            }
            Ok((stamp, rows))
        }) {
            Ok(job) => {
                self.job = Some(job);
                ui.ctx().request_repaint();
            }
            Err(e) => self.error = e,
        }
    }
    pub(super) fn economic_cases(&self) -> Vec<(&str, Option<&kh::economics::Balance>, bool)> {
        self.data
            .iter()
            .map(|r| {
                (
                    r.variant.as_str(),
                    r.result.as_ref().and_then(|v| v.review.economics.as_ref()),
                    r.comparison.as_ref().is_some_and(|c| c.matches()),
                )
            })
            .collect()
    }
    pub(super) fn problem(&self) -> &str {
        &self.error
    }
    fn render(&mut self, ui: &mut Ui, mut r: Rect, s: &Study, l: Lang) -> Option<usize> {
        if self.working() {
            empty(
                ui,
                r,
                "Clock",
                l.t("Varianten werden geprüft", "Verifica varianti in corso"),
                l.t(
                    "Eingaben, Jahreswerte und Quellen werden je Variante abgeglichen.",
                    "Confronto di dati, valori annuali e fonti per variante.",
                ),
            );
            return None;
        }
        if !self.error.is_empty() {
            empty(
                ui,
                r,
                "CircleAlert",
                l.t("Vergleich prüfen", "Verificare il confronto"),
                &self.error,
            );
            return None;
        }
        let labels = [
            l.t("Jahr", "Anno"),
            l.t("Heizmonate", "Riscaldamento"),
            l.t("Kühlmonate", "Raffrescamento"),
            l.t("Ansätze", "Ipotesi"),
        ];
        if let Some(i) = tabs(
            ui,
            boxat(r.left(), r.top(), r.width(), 36.),
            "kh-method-period",
            &labels,
            self.period,
        ) {
            self.period = i;
        }
        r.min.y += 46.;
        if self.period != 0
            && let Some(data) = self.data.get(s.selected)
        {
            if self.period == 3 {
                assumptions::render(ui, r, s, l, data);
            } else {
                months::render(ui, r, s, l, data, self.period == 2);
            }
            return None;
        }
        let count = self.data.len();
        // A purely local study has no Excel reference. Show the seasonal
        // breakdown in place of permanently empty comparison columns.
        let native = self.native();
        let mut comparable = 0;
        let mut verified = 0;
        let mut annual = 0;
        let mut local = 0;
        let mut rows = vec![];
        let mut detail = vec![];
        let mut locations = vec![];
        let wide = r.width() > 660.;
        let fmt = |a: Option<f64>| a.map(|x| l.num(x, 2)).unwrap_or_else(|| "–".into());
        for (i, x) in self.data.iter().enumerate() {
            let report = x.comparison.as_ref();
            let verified_row = report.is_some_and(|c| c.matches());
            if verified_row {
                verified += 1;
            }
            if x.result.as_ref().is_some_and(|r| r.annual_complete()) {
                local += 1;
            }
            let mut extra = vec![x.variant.clone()];
            if let Some(a) = &x.result {
                let comparison = methods::annual(s, i, a, report);
                let compatible = comparison.place == methods::Location::Same;
                if comparison.hours.is_some() {
                    annual += 1;
                }
                if native && comparison.items.iter().all(|q| q.change.is_some()) {
                    comparable += 1;
                }
                if !compatible && comparison.hours.is_some() {
                    locations.push(format!("{} · {}", x.variant, a.climate_label()));
                }
                for item in &comparison.items {
                    let row = &item.energy;
                    let title = if wide {
                        row.label(l)
                    } else if row.id == "heat" {
                        l.t("Heizen", "Caldo")
                    } else {
                        l.t("Kühlen", "Freddo")
                    };
                    let mut line = vec![format!("{} · {title}", x.variant), fmt(row.local)];
                    if native {
                        let amount = |x: f64| months::format_delta(l, x, 2);
                        let delta = |x: Option<f64>| x.map(amount).unwrap_or_else(|| "–".into());
                        line.push(fmt(row.hourly));
                        if wide {
                            line.push(delta(item.change.map(|d| d.inside)));
                            line.push(delta(item.change.map(|d| d.outside)));
                        }
                        line.push(delta(item.change.map(|d| d.total())));
                        if !wide {
                            line.push(delta(item.percent()));
                        }
                    } else {
                        line.push(fmt(row.excel));
                        line.push(fmt(row.difference(row.local)));
                        line.push(fmt(row.hourly));
                        if wide {
                            line.push(fmt(row.difference(row.hourly).filter(|_| compatible)));
                        }
                    }
                    rows.push(line);
                }
                for id in ["rating", "primary", "co2", "summer"] {
                    extra.push(display(l, a, id));
                }
            } else {
                for title in [l.t("Heizen", "Caldo"), l.t("Kühlen", "Freddo")] {
                    let mut line = vec!["–".to_owned(); if wide { 6 } else { 5 }];
                    line[0] = format!("{} · {title}", x.variant);
                    rows.push(line);
                }
                extra.extend(vec!["–".to_owned(); 4]);
            }
            if !native {
                extra.push(match report {
                    _ if x.error.is_some() => l.t("Prüfen", "Verificare").into(),
                    Some(c) if verified_row => format!("{} ✓", c.results.len()),
                    Some(c) if c.control_agrees() => l.t("Rundung", "Arrotondamento").into(),
                    Some(_) => l.t("Abweichung", "Differenza").into(),
                    None => "–".into(),
                });
            }
            detail.push(extra);
        }
        summary(
            ui,
            &mut r,
            &[
                (
                    l.t("Statik vollständig", "Calcolo completo"),
                    format!("{local} / {count}"),
                ),
                if native {
                    (
                        l.t("Stunden − Statik", "Orario − statico"),
                        format!("{comparable} / {count}"),
                    )
                } else {
                    (
                        l.t("Excel stimmt überein", "Excel coincide"),
                        format!("{verified} / {count}"),
                    )
                },
                (
                    l.t("Stundenjahr", "Anno orario"),
                    format!("{annual} / {count}"),
                ),
            ],
        );
        let cols = if native && wide {
            vec![
                ("kWh/a", 0.24),
                (l.t("Statik", "Statico"), 0.14),
                (l.t("Stunden", "Orario"), 0.15),
                (l.t("Δ Saison", "Δ stagione"), 0.16),
                (l.t("Außerhalb", "Fuori"), 0.15),
                (l.t("Δ Jahr", "Δ annuo"), 0.16),
            ]
        } else if native {
            vec![
                ("kWh/a", 0.22),
                (l.t("Statik", "Statico"), 0.19),
                (l.t("Stunden", "Orario"), 0.19),
                (l.t("Δ Jahr", "Δ annuo"), 0.22),
                ("Δ %", 0.18),
            ]
        } else {
            let mut cols = vec![
                ("kWh/a", if wide { 0.25 } else { 0.24 }),
                (l.t("Statik", "Statico"), if wide { 0.14 } else { 0.18 }),
                ("Excel", if wide { 0.14 } else { 0.18 }),
                (l.t("Δ Statik", "Δ Statico"), if wide { 0.14 } else { 0.19 }),
                (l.t("Stunden", "Orario"), if wide { 0.16 } else { 0.21 }),
            ];
            if wide {
                cols.push((l.t("Δ Stunden", "Δ Orario"), 0.17));
            }
            cols
        };
        if !locations.is_empty() {
            let banner = boxat(r.left(), r.top(), r.width(), 38.);
            let short = format!(
                "{}   ·   {}   /   {}",
                l.t("Ohne Δ Stunden", "Senza Δ orario"),
                locations.join(", "),
                s.project.site.city
            );
            let clipped = ui.allocate_rect(banner, egui::Sense::hover());
            fit(ui.painter(), banner, &short, bold(13.), WARN);
            clipped.on_hover_text(short);
            r.min.y += 38.;
        }
        let mut top = r;
        let both = r.height() > 374.;
        if both {
            top.max.y = r.top() + (r.height() * 0.54).min((rows.len() as f32 + 1.) * 43.);
        }
        let selected = table(ui, top, "kh-method-values", &cols, &rows, Some(usize::MAX));
        if let Some(i) = selected {
            return Some(i / 2);
        }
        if both {
            r.min.y = top.bottom() + 14.;
            let mut labels = vec![
                (l.t("Variante", "Variante"), 0.14),
                (l.t("Klasse", "Classe"), 0.11),
                (l.t("Primär kWh/a", "Primaria kWh/a"), 0.21),
                ("CO₂ kg/a", 0.15),
                (l.t("Sommer G16", "Estate G16"), 0.21),
                (l.t("Abgleich", "Confronto"), 0.18),
            ];
            if native {
                labels.pop();
                labels[2].1 += 0.06;
                labels[4].1 += 0.12;
            }
            return table(
                ui,
                r,
                "kh-method-summary",
                &labels,
                &detail,
                Some(s.selected),
            );
        }
        None
    }
}
impl App {
    pub(in crate::ui::klimahaus) fn method_page(&mut self, ui: &mut Ui, area: Rect) -> bool {
        if self
            .climate
            .annual
            .as_ref()
            .is_some_and(|(stamp, _, _)| *stamp == store::fingerprint(&self.study.project))
            && !self.study.project.cases.iter().any(|c| {
                c.kh_static
                    .as_ref()
                    .is_some_and(|cfg| cfg.reference.is_some())
            })
        {
            return false;
        }
        self.sync_static(ui);
        let l = self.lang();
        let s = &mut self.climate.local;
        if s.job.is_some() {
            empty(
                ui,
                area,
                "Clock",
                l.t("Jahresrechnung läuft", "Calcolo annuale in corso"),
                l.t(
                    "Daten und Varianten werden geprüft.",
                    "Verifica dei dati e delle varianti.",
                ),
            );
            return true;
        }
        let Some(t) = s.book.clone() else {
            return false;
        };
        let sources = s.checks.sources(&self.study, &t, None);
        s.overview.sync(
            ui,
            &self.study,
            t,
            sources,
            s.ready.as_ref(),
            &s.project_hash,
        );
        if let Some(i) = s.overview.render(ui, area, &self.study, l) {
            self.study.selected = i;
            self.climate.view = 5;
            s.page = 0;
            ui.ctx().request_repaint();
        }
        true
    }
    pub(in crate::ui::klimahaus) fn method_panel(&mut self, ui: &mut Ui) -> bool {
        let l = self.lang();
        let s = &mut self.climate.local;
        if s.book.is_none()
            || self
                .climate
                .annual
                .as_ref()
                .is_some_and(|(stamp, _, _)| *stamp == store::fingerprint(&self.study.project))
                && !self.study.project.cases.iter().any(|c| {
                    c.kh_static
                        .as_ref()
                        .is_some_and(|cfg| cfg.reference.is_some())
                })
        {
            return false;
        }
        if s.overview.period == 0 {
            if s.overview.native() {
                text(ui,l.t("Δ Jahr ist die Stundenrechnung abzüglich Statik. Dazu zählen die Differenz in der Saison und der Bedarf außerhalb. Die Stundenrechnung verwendet das Projektwetter und eigene Nutzungsannahmen.",
                    "Il Δ annuo è il calcolo orario meno quello statico. Somma lo scarto in stagione e il fabbisogno fuori stagione. Il calcolo orario usa il meteo e i profili d’uso del progetto."));
            } else if !s.overview.data.is_empty() {
                text(ui,l.t("Δ ist der Wert der jeweiligen lokalen Rechnung abzüglich Excel. Die Stundenrechnung verwendet das Projektwetter und eigene Nutzungsannahmen.","Δ è il valore del calcolo locale meno Excel. Il calcolo orario usa il meteo e i profili d’uso del progetto."));
            }
        } else if s.overview.period == 3 {
            assumptions::info(ui, l);
        } else {
            months::info(ui, l, s.overview.period == 2);
        }
        let selected = self.study.selected;
        if let Some(data) = s.overview.data.get(selected) {
            if let Some(e) = &data.error {
                note(ui, e, true);
            } else if let Some(check) = &data.comparison {
                pair(
                    ui,
                    l.t("Geprüfte Eingaben", "Dati verificati"),
                    check.fields.to_string(),
                );
                pair(
                    ui,
                    l.t("Verglichene Werte", "Valori confrontati"),
                    check.results.len().to_string(),
                );
                pair(
                    ui,
                    l.t("Abweichende Kennwerte", "Indicatori discordanti"),
                    check.deviations.to_string(),
                );
                if let Some(audit) = &check.cells {
                    let cells = &audit.total;
                    pair(
                        ui,
                        l.t("Gleiche Zellwerte", "Valori di cella uguali"),
                        cells.values().to_string(),
                    );
                    pair(
                        ui,
                        l.t("Leer / gleiche Fehler", "Vuote / errori uguali"),
                        format!("{} / {}", cells.blank, cells.same_errors),
                    );
                    pair(
                        ui,
                        l.t("Zellabweichungen", "Celle discordanti"),
                        cells.differences().to_string(),
                    );
                }
                if check.control_agrees() {
                    note(ui, l.t(
                        "Die Exporttexte weichen ab. Mit der früheren Zahlenrundung stimmen die Zellen überein.",
                        "I testi XML divergono. Con l’arrotondamento precedente le celle coincidono.",
                    ), true);
                } else if !check.matches() {
                    note(
                        ui,
                        l.t(
                            "Abgleich unvollständig oder abweichend.",
                            "Confronto incompleto o discordante.",
                        ),
                        true,
                    );
                }
            } else {
                note(
                    ui,
                    l.t(
                        "Keine Vergleichsmappe für diese Variante.",
                        "Nessun file Excel per questa variante.",
                    ),
                    false,
                );
            }
            if let Some(r) = &data.result {
                let p = &self.study.project;
                if s.overview.period != 3 {
                    assumptions::differences(ui, l, &self.study, r);
                }
                let place = methods::location(p, r);
                pair(
                    ui,
                    l.t("Klimastandort", "Località climatica"),
                    r.climate_label(),
                );
                pair(
                    ui,
                    l.t("Projektstandort", "Località progetto"),
                    &p.site.city,
                );
                text(ui, &r.elevation.summary(l));
                if let Some(w) = &r.weather {
                    text(ui, &w.summary(l));
                } else {
                    note(ui, l.t("Statik mit Stundenwerten der Vorlage. Unter Klimastandort und Nutzung die Stationsdatei prüfen.", "Calcolo statico con i dati orari del modello. Verificare il file della stazione in Località climatica e uso."), true);
                }
                if let Some(problem) = r.elevation.issue() {
                    note(ui, &kh::issue(l, problem), true);
                }
                text(ui, &methods::weather_name(p));
                if place == methods::Location::Unknown
                    && let Some(locality) = r.locality.as_ref().filter(|q| q.ambiguous)
                {
                    let qualified = format!("{} ({})", r.string("climate"), locality.code);
                    note(
                        ui,
                        &match l {
                            Lang::De => format!("Mehrere Gemeinden heißen so. Den Wetterort prüfen. Wenn er übereinstimmt, im Projekt den Ort mit Provinz angeben, etwa {qualified}."),
                            Lang::It => format!("Più comuni hanno questo nome. Verificare la località dei dati meteo. Se coincide, aggiungere la provincia nel progetto, ad esempio {qualified}."),
                        },
                        true,
                    );
                }
                if place != methods::Location::Same {
                    note(
                        ui,
                        &format!(
                            "{} · {}",
                            place.label(l),
                            l.t(
                                "Keine Differenz zur Stundenrechnung.",
                                "Differenza rispetto all’orario non calcolata."
                            )
                        ),
                        true,
                    );
                }
            }
            if methods::hourly(&self.study, selected).is_none() {
                note(
                    ui,
                    l.t(
                        "Vollständiges Wetterjahr berechnen, um die Stundenwerte zu vergleichen.",
                        "Calcolare un anno intero per il confronto orario.",
                    ),
                    false,
                );
            }
        }
        if row(
            ui,
            "kh-compare-check",
            "FileSpreadsheet",
            l.t("Excel-Abgleich", "Confronto Excel"),
        ) {
            s.page = 9;
            self.climate.view = 5;
        }
        if row(
            ui,
            "kh-compare-repeat",
            "History",
            l.t("Quellen erneut prüfen", "Verifica le fonti"),
        ) {
            s.overview.invalidate();
            s.checks.refresh();
            ui.ctx().request_repaint();
        }
        if row(
            ui,
            "kh-compare-all",
            "Table2",
            l.t("Jahresbilanz", "Bilancio annuale"),
        ) {
            s.page = 0;
            self.climate.view = 5;
        }
        true
    }
}
