use super::*;
impl View {
    pub(super) fn calendar(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        let Some(last) = b.calendar.last() else {
            note(
                ui,
                l.t(
                    "Für jeden Kauf die Menge, den Preis und die Lebensdauer angeben.",
                    "Specificare quantità, prezzo e durata per ogni acquisto.",
                ),
                true,
            );
            return;
        };
        if b.items.is_empty() {
            return;
        }
        let yr = self.year.get_or_insert(last.year);
        *yr = (*yr).min(last.year);
        let amount = |v: &cost::Year| v.purchases * v.discount;
        let initial = b.calendar.iter().map(amount).fold(0., f64::max);
        let credit = (-last.residual * last.discount).max(0.);
        let w = ui.available_width();
        let h = (w * 0.26).clamp(174., 238.);
        let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let area = boxat(r.left() + 14., r.top() + 30., r.width() - 28., h - 62.);
        let scale = area.height() as f64 / (initial + credit).max(1.);
        let zero = area.top() + (scale * initial) as f32;
        let dx = area.width() / b.calendar.len() as f32;
        if (response.clicked() || response.dragged())
            && let Some(p) = response.interact_pointer_pos()
        {
            *yr = (((p.x - area.left()) / dx) as u32).min(last.year);
        }
        let p = ui.painter();
        p.rect_filled(r, 6., WHITE);
        let title = l.t("Barwerte in €", "Valori attuali in €");
        fit(
            p,
            boxat(r.left() + 10., r.top(), w * 0.55, 25.),
            title,
            bold(13.),
            INK,
        );
        right(
            p,
            r.right() - 10.,
            r.top() + 13.,
            format!("{} {}", l.t("Jahr", "Anno"), *yr),
            bold(13.),
            PET,
        );
        for i in &b.calendar {
            let x = area.left() + (i.year as f32 + 0.5) * dx;
            let bw = (0.58 * dx).clamp(3., 34.);
            if *yr == i.year {
                p.rect_filled(
                    boxat(x - dx * 0.5, area.top() - 2., dx, area.height() + 25.),
                    3.,
                    MINT,
                );
            }
            let top = if amount(i) > 0. {
                ((amount(i) * scale) as f32).max(1.0)
            } else {
                0.
            };
            let bottom = (-i.residual * i.discount * scale) as f32;
            if top > 0. {
                p.rect_filled(boxat(x - bw * 0.5, zero - top, bw, top), 2., PET);
            }
            if bottom > 0. {
                p.rect_filled(boxat(x - bw * 0.5, zero, bw, bottom), 2., DIM);
            }
            if i.year % 5 == 0 {
                p.text(
                    pos2(x, area.bottom() + 13.),
                    Align2::CENTER_CENTER,
                    i.year.to_string(),
                    font(12.),
                    if *yr == i.year { PET } else { DIM },
                );
            }
        }
        p.line_segment(
            [pos2(area.left(), zero), pos2(area.right(), zero)],
            Stroke::new(1.0_f32, LINE),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = 30.;
            ComboBox::from_id_salt("cost-calendar")
                .width(134.)
                .height(260.)
                .selected_text(format!("{} {}", l.t("Jahr", "Anno"), *yr))
                .show_ui(ui, |ui| {
                    for v in &b.calendar {
                        if !v.positions.is_empty() || v.year == last.year {
                            ui.selectable_value(
                                yr,
                                v.year,
                                format!("{} {}", l.t("Jahr", "Anno"), v.year),
                            );
                        }
                    }
                });
            ui.label(
                egui::RichText::new(l.t(
                    "Käufe (+) und Restwert (−)",
                    "Acquisti (+) e valore residuo (−)",
                ))
                .font(font(12.))
                .color(DIM),
            );
        });
        let current = &b.calendar[*yr as usize];
        pair(
            ui,
            l.t("Kauf zum Ausgangspreis", "Acquisto al prezzo iniziale"),
            money(l, Some(current.base)),
        );
        pair(
            ui,
            l.t("Kaufpreis im jeweiligen Jahr", "Prezzo nell’anno scelto"),
            money(l, Some(current.purchases)),
        );
        if current.year == last.year {
            pair(
                ui,
                l.t("Restwert im letzten Jahr", "Valore residuo finale"),
                money(l, Some(current.residual)),
            );
        }
        pair(
            ui,
            l.t("Abzinsungsfaktor", "Fattore di sconto"),
            opt(l, Some(current.discount), 6, ""),
        );
        emphasized(
            ui,
            l.t("Barwert im Ausgangsjahr", "Valore all’anno iniziale"),
            &money(l, Some(current.present)),
        );
        if current.year == last.year && !current.positions.is_empty() {
            text(ui,l.t("Ein Ersatz zum Ende der Laufzeit hat noch seinen vollen Restwert. Kauf und Abzug gleichen sich für diese Position aus.","Alla fine del periodo la nuova sostituzione conserva l’intero valore residuo. Acquisto e detrazione di questa voce si compensano."));
        }
        for id in &current.positions {
            if let Some(item) = b.items.iter().find(|i| i.row == *id) {
                pair(
                    ui,
                    &format!("{} · {}", id, item.name),
                    money(
                        l,
                        item.total
                            .zip(b.parameter(26))
                            .map(|(v, g)| v * (1. + g).powi(*yr as i32)),
                    ),
                );
            }
        }
        if current.positions.is_empty() {
            text(
                ui,
                l.t(
                    "In diesem Jahr ist kein Kauf angesetzt.",
                    "Nessun acquisto previsto in questo anno.",
                ),
            );
        }
    }
}
