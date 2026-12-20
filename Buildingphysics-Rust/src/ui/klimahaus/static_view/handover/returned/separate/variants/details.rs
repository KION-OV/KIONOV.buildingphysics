//! The first page always shows the two actual totals before the diagnostics.
use super::*;
use imported::variants::{priority, reading};

fn table<const N: usize>(
    ui: &mut Ui,
    head: [&str; N],
    rows: &[[String; N]],
    widths: [f32; N],
    highlight_last: bool,
) {
    let width = ui.available_width();
    let mut render = |cells: [&str; N], header: bool, emphasis: bool| {
        let color = if header {
            PET
        } else if emphasis {
            INK
        } else {
            DIM
        };
        let fill = if header { PALE } else { WHITE };
        egui::Frame::new()
            .fill(fill)
            .inner_margin(egui::Margin::symmetric(0, 3))
            .show(ui, |ui| {
                ui.set_min_width(width);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    for (i, (cell, portion)) in cells.into_iter().zip(widths).enumerate() {
                        let font_id = if header || emphasis || i == 0 {
                            bold(12.5)
                        } else {
                            font(13.)
                        };
                        ui.add_space(4.);
                        let align = if i == 0 {
                            egui::Align::LEFT
                        } else {
                            egui::Align::RIGHT
                        };
                        let value = egui::RichText::new(cell).font(font_id).color(color);
                        ui.allocate_ui_with_layout(
                            egui::vec2((width * portion - 8.).max(20.), 15.),
                            egui::Layout::top_down(align),
                            |ui| {
                                ui.set_min_width((width * portion - 8.).max(20.));
                                ui.add(egui::Label::new(value).halign(align).wrap());
                            },
                        );
                        ui.add_space(4.);
                    }
                });
            });
    };
    render(head, true, false);
    for (n, cells) in rows.iter().enumerate() {
        render(
            cells.each_ref().map(String::as_str),
            false,
            highlight_last && n + 1 == rows.len(),
        );
    }
}

fn overview(ui: &mut Ui, l: Lang, c: &Comparison, compact: bool) {
    let mut title = c.headline(l).to_string();
    if compact
        && matches!(&c.cost,Effect::Variants(change) if change.order==imported::variants::Order::Reversed)
    {
        title.push_str(l.t("   ·   Originale verwenden", "   ·   Usare gli originali"));
    }
    ui.label(
        egui::RichText::new(title)
            .font(bold(if compact { 13. } else { 14. }))
            .color(if c.caution() { WARN } else { PET }),
    );
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        table(
            ui,
            [
                l.t("Gesamtkosten", "Costi globali"),
                l.t("Original", "Originale"),
                l.t("Import", "Importazione"),
                l.t("Änderung", "Variazione"),
            ],
            &c.cost_rows(l),
            [0.22, 0.26, 0.26, 0.26],
            matches!(&c.cost, Effect::Variants(_)),
        );
    });
    if compact {
        ui.add_space(7.);
    }
    text(ui, c.next_step(l));
    if let Some(changes) = &c.returns {
        text(ui, &changes.summary(l));
    }
    if !c.complete_basis() {
        text(ui,l.t("Die Kostenansätze sind unvollständig oder unterschiedlich. Die Differenzen zeigen nur die Übertragungsfolgen.",
            "Le ipotesi sono incomplete o diverse. Le differenze mostrano solo gli effetti del trasferimento."));
    }
    for (tag, s) in c.sides() {
        let name = format!("{tag}   ·   {}", s.report.project);
        heading(ui, &name);
        text(ui, &s.counts(l));
    }
    for (title, messages) in c.notices(l) {
        heading(ui, title);
        note(ui, &messages.join("\n"), true);
    }
    if !compact {
        text(ui,l.t("R45 liefert die gespeicherten Gesamtkosten. Die Differenzen sind nach der Subtraktion gerundet. Ein Strich kennzeichnet fehlende oder unbestätigte Beträge.",
            "I costi globali salvati provengono da R45. Differenze arrotondate dopo la sottrazione. Il trattino indica un importo assente o non confermato."));
    }
}

fn basis(ui: &mut Ui, l: Lang, c: &Comparison) {
    text(ui,l.t("Daten-Dati   ·   Direkte Eingaben. Ein Strich kennzeichnet fehlende oder ungültige Angaben.",
        "Daten-Dati   ·   Dati inseriti. Il trattino indica un dato assente o non valido."));
    table(
        ui,
        [
            l.t("Kostenansatz", "Ipotesi"),
            l.t("A Original", "A Originale"),
            "A Import",
            l.t("B Original", "B Originale"),
            "B Import",
        ],
        &c.basis.rows(l),
        [0.4, 0.15, 0.15, 0.15, 0.15],
        false,
    );
}

fn sources(ui: &mut Ui, l: Lang, c: &Comparison) {
    heading(ui, "SHA-256");
    text(ui,l.t("Die Prüfsummen gehören zu den gelesenen Dateien. Die XLSX belegt das Exportformat. Wie importiert wurde, ist daraus allein nicht ablesbar.",
        "Le impronte identificano i file letti. Lo XLSX indica il formato di esportazione. Da solo non documenta come è avvenuta l’importazione."));
    text(
        ui,
        &format!(
            "{}   ·   {}",
            l.t("Vorlage", "Modello"),
            c.a.report.template_sha256
        ),
    );
    for (tag, s) in c.sides() {
        heading(
            ui,
            &format!(
                "{tag}   ·   {}   /   {}",
                s.report.project,
                s.report.layout.label(l)
            ),
        );
        let f = s.files();
        for (role, file, hash) in [
            (
                l.t("Original", "Originale"),
                &f.original,
                &s.audit().original_sha256,
            ),
            (
                l.t("Export", "Esportazione"),
                &f.export,
                &s.report.export_sha256,
            ),
            (
                l.t("Import", "Importazione"),
                &f.imported,
                &s.report.import_sha256,
            ),
        ] {
            ui.label(
                egui::RichText::new(format!("{role}   ·   {}", filename(file)))
                    .font(bold(13.))
                    .color(INK),
            )
            .on_hover_text(file.display().to_string());
            text(ui, hash);
        }
    }
}

fn results(ui: &mut Ui, l: Lang, c: &Comparison, sel: &mut Selection) {
    sel.search_hint(
        ui,
        ui.make_persistent_id("result-ab"),
        l.t(
            "Kennwert, Blatt oder Zelle suchen",
            "Cerca indicatore, foglio o cella",
        ),
    );
    if ui
        .checkbox(
            &mut sel.show_all,
            l.t("Alle Kennwerte anzeigen", "Mostra tutti i risultati"),
        )
        .changed()
    {
        sel.page = 0;
    }
    let filter = sel.filter.trim().to_lowercase();
    let mut rows = Vec::new();
    for (tag, s) in c.sides() {
        for r in &s.audit().results {
            if (sel.show_all || r.attention())
                && (filter.is_empty()
                    || [&r.xlsm, &r.id, &r.label(l)]
                        .iter()
                        .any(|v| v.to_lowercase().contains(&filter)))
            {
                rows.push((tag, r));
            }
        }
    }
    rows.sort_by_key(|(_, r)| priority(r));
    if rows.is_empty() {
        text(
            ui,
            l.t(
                "Keine Kennwerte für diese Auswahl.",
                "Nessun risultato per questa selezione.",
            ),
        );
    }
    let start = sel.first(ui, l, rows.len());
    for (tag, r) in rows.into_iter().skip(start).take(PAGE_SIZE) {
        let name = r.label(l);
        let (a, b) = reading(r, l);
        heading(
            ui,
            &format!("{name}   ·   {tag}   /   {}", r.state.label(l)),
        );
        ui.label(
            egui::RichText::new(format!("{a}   →   {b}   {}", r.unit))
                .font(font(13.))
                .color(INK),
        );
        text(ui, &r.xlsm);
    }
}

fn inputs(ui: &mut Ui, l: Lang, c: &Comparison, sel: &mut Selection) {
    sel.search_hint(
        ui,
        ui.make_persistent_id("input-ab"),
        l.t(
            "Blatt, XLSX-Zelle oder Projektfeld suchen",
            "Cerca foglio, cella XLSX o dato del progetto",
        ),
    );
    ui.horizontal_wrapped(|ui| {
        let all = ui
            .checkbox(&mut sel.show_all, l.t("Alle Eingaben", "Tutti i dati"))
            .changed();
        let costs = ui
            .checkbox(&mut sel.only_costs, l.t("Nur Kosten", "Solo costi"))
            .changed();
        if all || costs {
            sel.page = 0;
        }
    });
    let filter = sel.filter.trim().to_lowercase();
    let mut fields = Vec::new();
    for (tag, s) in c.sides() {
        for f in &s.audit().fields {
            let item = Entry::Field(f);
            if (sel.show_all || item.attention())
                && (!sel.only_costs || item.is_cost())
                && (filter.is_empty() || item.includes(&filter, l))
            {
                fields.push((tag, f));
            }
        }
    }
    fields.sort_by_cached_key(|(_, f)| {
        let rank = match f.xlsm.as_str() {
            "Daten-Dati!D20" => 0,
            "Daten-Dati!D21" => 1,
            "Daten-Dati!D22" => 2,
            "Solaranlage - Impianti solari!J40" => 3,
            _ => 4,
        };
        (rank, f.xlsm.clone())
    });
    text(ui,l.t("Original → XLSX → Import. Leere Felder und fehlende Zuordnungen sind getrennt ausgewiesen.",
        "Originale → XLSX → importazione. I campi vuoti sono distinti dai dati senza associazione."));
    if fields.is_empty() {
        text(
            ui,
            l.t(
                "Keine Eingaben für diese Auswahl.",
                "Nessun dato per questa selezione.",
            ),
        );
    }
    let start = sel.first(ui, l, fields.len());
    for (tag, f) in fields.into_iter().skip(start).take(PAGE_SIZE) {
        let first = f
            .first_difference()
            .map(|point| point.label(l))
            .or_else(|| {
                f.export_status
                    .filter(|s| s.changed())
                    .map(|_| l.t("Export prüfen", "Verificare esportazione"))
            })
            .unwrap_or_else(|| f.state.label(l));
        heading(ui, &format!("{tag}   ·   {}   /   {first}", f.xlsm));
        let show = imported::checklist::show;
        let mut sent = show(f.sent.as_ref(), l);
        if let Some(label) = &f.type_label {
            sent.push_str(&format!(" ({})", show(Some(label), l)));
        }
        let line = format!(
            "{}   →   {sent}   →   {}",
            show(Some(&f.original), l),
            show(Some(&f.received), l)
        );
        ui.label(egui::RichText::new(line).font(font(13.)).color(INK));
        if let Some(address) = &f.xlsx {
            text(ui, &format!("XLSX   ·   {address}"));
        }
    }
}

fn trial(ui: &mut Ui, l: Lang, c: &Comparison) {
    for (tag, side) in c.sides() {
        heading(ui, &format!("{tag}   ·   {}", side.report.project));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            let rows = side.trial_rows(l);
            table(
                ui,
                Comparison::trial_head(l),
                &rows,
                [0.46, 0.17, 0.13, 0.24],
                rows.len() > 1,
            );
        });
        text(ui, &side.trial_note(l));
    }
    text(ui, Comparison::trial_intro(l));
}

impl Review {
    pub(super) fn details(&mut self, ui: &mut Ui, l: Lang, c: &Comparison, compact: bool) {
        if !compact {
            heading(ui, c.title(l))
        }
        let labels = [
            l.t("Überblick", "Riepilogo"),
            l.t("Kennwerte", "Risultati"),
            if ui.available_width() < 630. {
                l.t("Kosten", "Costi")
            } else {
                l.t("Kostenansätze", "Ipotesi di costo")
            },
            l.t("Eingaben", "Dati"),
            l.t("Quellen", "Fonti"),
            l.t("Probe", "Prova"),
        ];
        let labels = if c.has_trial() {
            &labels[..]
        } else {
            &labels[..5]
        };
        self.tab = self.tab.min(labels.len() - 1);
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.), egui::Sense::hover());
        if let Some(i) = tabs(ui, r, "pair-details", labels, self.tab) {
            self.tab = i;
            ui.ctx().request_repaint();
        }
        if self.tab == 5 {
            trial(ui, l, c);
        }
        if matches!(self.tab, 1 | 3 | 4 | 5) {
            let picked = ui.columns(2, |cols| {
                let a = row(
                    &mut cols[0],
                    "detail-a",
                    "FileSpreadsheet",
                    l.t("A einzeln prüfen", "Verifica solo A"),
                );
                let b = row(
                    &mut cols[1],
                    "detail-b",
                    "FileSpreadsheet",
                    l.t("B einzeln prüfen", "Verifica solo B"),
                );
                if a {
                    Some(0)
                } else if b {
                    Some(1)
                } else {
                    None
                }
            });
            if let Some(which) = picked {
                let (tag, side) = c.sides()[which];
                let mut check = Box::new(ImportCheck {
                    pair_tag: Some(tag),
                    stamp: side.report.template_sha256.clone(),
                    file: filename(&side.files().imported),
                    phase: filename(&side.files().export),
                    view: match self.tab {
                        1 => 2,
                        3 => 1,
                        5 if side.audit().preview.is_some() => 3,
                        _ => 0,
                    },
                    ..Default::default()
                });
                check.show_report(side.report.clone(), Some(side.files().clone()));
                self.detail = Some(check);
                ui.ctx().request_repaint();
                return;
            }
        }
        match self.tab {
            1 => results(ui, l, c, &mut self.selection),
            2 => basis(ui, l, c),
            3 => inputs(ui, l, c, &mut self.inputs),
            4 => sources(ui, l, c),
            5 => {}
            _ => overview(ui, l, c, compact),
        }
        if let Some(p) = &self.output {
            text(ui, &p.display().to_string());
        }
    }
}
