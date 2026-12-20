use super::*;
fn delta(ui: &mut Ui, l: Lang, name: &str, a: Option<f64>, z: Option<f64>) {
    let value = a.zip(z).map(|(x, y)| y - x);
    let signed = if value.is_some_and(|v| v > 0.005) {
        "+"
    } else {
        ""
    };
    pair(ui, name, format!("{signed}{}", money(l, value)));
}
impl View {
    pub(super) fn cases(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
        s: &Study,
        overview: &overview::Overview,
    ) -> Option<Action> {
        let cases = overview.economic_cases();
        if !overview.problem().is_empty() {
            note(ui, overview.problem(), true);
        } else if overview.working() || cases.is_empty() {
            text(
                ui,
                l.t("Varianten werden geprüft …", "Verifica varianti in corso …"),
            );
            ui.ctx().request_repaint();
        } else if cases.len() > 1 {
            let idx = s.selected;
            let to = self.other.get_or_insert(if idx == 0 { 1 } else { 0 });
            if *to >= cases.len() || *to == idx {
                *to = if idx == 0 { 1 } else { 0 };
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(l.t("Vergleichen mit", "Confronta con"));
                ComboBox::from_id_salt("cost-other")
                    .width((ui.available_width() - 12.).clamp(124., 264.))
                    .selected_text(cases[*to].0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (i, c) in cases.iter().enumerate() {
                            if idx != i {
                                ui.selectable_value(to, i, c.0);
                            }
                        }
                    });
            });
            for c in [idx, *to] {
                let (name, balance, matched) = cases[c];
                let status = if matched {
                    l.t("Mit Excel abgeglichen", "Verificato con Excel")
                } else {
                    l.t("Lokal", "Locale")
                };
                let state = if balance.is_some_and(Balance::complete) {
                    status
                } else {
                    l.t("Unvollständig", "Incompleto")
                };
                pair(
                    ui,
                    &format!("{name} · {state}"),
                    money(l, balance.and_then(|v| v.total)),
                );
            }
            if let Some(other) = cases[*to].1 {
                if !b.complete() || !other.complete() {
                    note(ui,l.t("Für die Differenz zuerst die offenen Kosten beider Varianten ergänzen.","Per calcolare la differenza completare i costi delle due varianti."),true);
                } else if !b.same_basis(other) {
                    note(ui,l.t("Zeitraum, Zinssätze oder Preisannahmen unterscheiden sich. Für die Differenz dieselben Ansätze wählen.","Periodi, tassi o prezzi diversi. Per la differenza usare le stesse ipotesi."),true);
                } else {
                    let label = format!("{}   −   {}", cases[*to].0, cases[idx].0);
                    heading(ui, &label);
                    delta(
                        ui,
                        l,
                        l.t("Erstinvestition", "Investimento iniziale"),
                        b.initial,
                        other.initial,
                    );
                    delta(
                        ui,
                        l,
                        l.t("Ersatz", "Sostituzioni"),
                        b.replacements,
                        other.replacements,
                    );
                    delta(
                        ui,
                        l,
                        l.t("Restwert", "Valore residuo"),
                        b.residual,
                        other.residual,
                    );
                    delta(
                        ui,
                        l,
                        l.t("Eigentümer", "Proprietario"),
                        b.owner,
                        other.owner,
                    );
                    delta(
                        ui,
                        l,
                        l.t("Betrieb und Wartung", "Esercizio e manutenzione"),
                        b.operation,
                        other.operation,
                    );
                    delta(ui, l, l.t("Energie", "Energia"), b.energy, other.energy);
                    delta(
                        ui,
                        l,
                        l.t("Vergütung und Förderung", "Ricavi e incentivi"),
                        b.credits,
                        other.credits,
                    );
                    delta(ui, l, l.t("Nutzer", "Occupante"), b.user, other.user);
                    emphasized(
                        ui,
                        l.t("Differenz Gesamtkosten", "Differenza costi globali"),
                        &money(l, b.total.zip(other.total).map(|(a, b)| b - a)),
                    );
                    pair(
                        ui,
                        l.t("Differenz je m²", "Differenza per m²"),
                        opt(
                            l,
                            b.specific.zip(other.specific).map(|(a, b)| b - a),
                            2,
                            "€/m²",
                        ),
                    );
                    if b.area != other.area {
                        note(
                            ui,
                            l.t(
                                "Die Nettogrundflächen unterscheiden sich.",
                                "Le superfici nette sono diverse.",
                            ),
                            true,
                        );
                    }
                    text(ui,l.t("Positiv bedeutet Mehrkosten der gewählten Vergleichsvariante. Förderungen und Vergütungen je Variante prüfen.","Un valore positivo indica un costo maggiore della variante di confronto. Verificare incentivi e ricavi delle varianti."));
                }
            }
        }
        None
    }
    pub(super) fn history(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
        s: &Study,
        pending: bool,
    ) -> Option<Action> {
        heading(
            ui,
            l.t(
                "Gespeicherte Vergleichswerte",
                "Valori di confronto salvati",
            ),
        );
        text(ui,l.t("Zehn Zeilen je Variante. Gespeicherte Werte sind Momentaufnahmen und werden als Eingaben mit der Referenz verglichen.","Dieci righe per variante. I valori salvati restano fissi e sono confrontati con il riferimento come dati di input."));
        let free = b.next_free();
        if let Some(n) = free {
            if b.complete() && !pending {
                let caption = format!(
                    "{} · {n}",
                    l.t("Aktuellen Stand übernehmen", "Salva i valori attuali")
                );
                if row(ui, "cost-add-snapshot", "Table2", &caption) {
                    let cfg = Settings::for_case(&s.project, s.case());
                    let label = format!("{} · {} a", s.case().name, b.years.unwrap_or_default());
                    match b.record(&cfg, &label) {
                        Ok((_, next)) => {
                            self.message.clear();
                            return Some(Action::Apply(next));
                        }
                        Err(e) => self.message = e.to_string(),
                    }
                }
            }
            if row(
                ui,
                "cost-history-new",
                "Pencil",
                l.t("Vergleichswerte eingeben", "Inserisci valori di confronto"),
            ) {
                return Some(Action::Edit(3, n));
            }
        }
        if !self.message.is_empty() {
            note(ui, &self.message, true);
        }
        for n in (45..=54).filter(|r| !b.record_free(*r)) {
            let get = |c| b.value(COST, &format!("{c}{n}"));
            let name = get('E').map_or_else(|| "–".into(), Input::display);
            let info = format!(
                "Qh {}  ·  Qc {}  ·  {}",
                opt(l, get('G').and_then(Input::number), 1, ""),
                opt(l, get('H').and_then(Input::number), 1, ""),
                get('L').map_or_else(|| "–".into(), Input::display)
            );
            if super::details::item_row(
                ui,
                l,
                n,
                &name,
                &info,
                money(l, get('K').and_then(Input::number)),
            ) {
                return Some(Action::Edit(3, n));
            }
        }
        None
    }
}
