use super::*;
pub(super) fn item_row(
    ui: &mut Ui,
    l: Lang,
    id: u32,
    name: &str,
    detail: &str,
    val: String,
) -> bool {
    let w = ui.available_width();
    let narrow = w < 392.;
    let ht = if narrow { 78. } else { 57. };
    let (r, _) = ui.allocate_exact_size(vec2(w, ht), Sense::hover());
    let desc = if name.trim().is_empty() {
        cost::position(id, l)
    } else {
        name.to_string()
    };
    let title = format!("{id} · {desc}");
    let response = hit(ui, r, &format!("cost-entry-{id}"), &title);
    let p = ui.painter();
    if response.hovered() {
        p.rect_filled(r, 6., MINT);
    }
    let width = if narrow { w - 32. } else { w - 148. };
    fit(
        p,
        boxat(r.left() + 6., r.top() + 2., width, 25.),
        &title,
        bold(13.),
        INK,
    );
    fit(
        p,
        boxat(r.left() + 6., r.top() + 25., w - 36., 25.),
        detail,
        font(12.5),
        DIM,
    );
    let value_r = boxat(
        r.right() - 137.,
        r.top() + if narrow { 48. } else { 2. },
        110.,
        26.,
    );
    let clip = p.with_clip_rect(p.clip_rect().intersect(value_r));
    right(
        &clip,
        value_r.right(),
        value_r.center().y,
        val,
        bold(13.),
        PET,
    );
    icon(p, r.right_center() - vec2(11., 0.), "Pencil", 15., DIM);
    line(p, r, r.bottom());
    response
        .on_hover_text(format!("{title}\n{detail}"))
        .clicked()
}
impl View {
    pub(super) fn items(&self, ui: &mut Ui, l: Lang, b: &Balance) -> Option<Action> {
        let capital = self.tab == 1;
        let entered = if capital {
            b.items.len()
        } else {
            b.running.len()
        };
        let totals = if capital {
            b.initial
        } else {
            b.running.iter().map(|v| v.annual).sum::<Option<f64>>()
        };
        emphasized(
            ui,
            if capital {
                l.t("Investition inkl. Abgaben", "Investimenti incluse imposte")
            } else {
                l.t("Laufende Kosten ohne Energie", "Esercizio senza energia")
            },
            &opt(l, totals, 2, if capital { "€" } else { "€/a" }),
        );
        let add = if capital {
            l.t("Investition hinzufügen", "Aggiungi investimento")
        } else {
            l.t("Betriebskosten hinzufügen", "Aggiungi costi d’esercizio")
        };
        if row(ui, "cost-add", "Pencil", add) {
            let empty = (7..=158)
                .find(|r| {
                    cost::group(*r) != 0
                        && !cost::labour_only(*r)
                        && if capital {
                            !b.items.iter().any(|i| i.row == *r)
                        } else {
                            !b.running.iter().any(|i| i.row == *r)
                        }
                })
                .unwrap_or(0);
            return Some(Action::Edit(self.tab, empty));
        }
        if entered == 0 {
            text(
                ui,
                l.t(
                    "Eine Position wählen und die Annahmen ergänzen.",
                    "Selezionare una voce e completare le ipotesi.",
                ),
            );
        }
        if capital {
            for i in &b.items {
                let detail = format!(
                    "{} × {} · {} {}",
                    opt(l, i.amount, 2, ""),
                    money(l, i.unit),
                    i.years.map(|y| y.to_string()).unwrap_or_else(|| "–".into()),
                    l.t("Jahre", "anni")
                );
                if item_row(ui, l, i.row, &i.name, &detail, money(l, i.total)) {
                    return Some(Action::Edit(1, i.row));
                }
            }
        } else {
            for i in &b.running {
                if let Some(amount) = i.excluded() {
                    let msg = format!(
                        "{} {} · {} {}",
                        l.t("Zeile", "Riga"),
                        i.row,
                        opt(l, Some(amount), 2, "€/a"),
                        l.t(
                            "nicht berücksichtigt. Position prüfen.",
                            "esclusi. Verificare la voce."
                        )
                    );
                    note(ui, &msg, true);
                }
                let detail = format!(
                    "{} · {} × {}",
                    cost::position(i.row, l),
                    opt(l, i.inputs[5], 2, "h"),
                    opt(l, i.inputs[6], 2, "€/h")
                );
                if item_row(ui, l, i.row, &i.name, &detail, opt(l, i.annual, 2, "€/a")) {
                    return Some(Action::Edit(2, i.row));
                }
            }
        }
        if !capital {
            heading(ui, l.t("Jahreskosten", "Costi annuali"));
            for r in [26, 27, 28, 29, 30, 31, 33, 34, 36, 37, 39, 40, 41, 42, 43] {
                pair(
                    ui,
                    cost::label(r, l),
                    opt(l, b.line(r).and_then(|v| v.base), 2, "€/a"),
                );
            }
            pair(
                ui,
                l.t("Steuerliche Förderung", "Incentivo fiscale"),
                opt(l, b.num(ECON, "E17"), 0, "a"),
            );
        }
        None
    }
    pub(super) fn electricity(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        let months = [
            l.t("Gesamtjahr", "Anno intero"),
            l.t("Januar", "Gennaio"),
            l.t("Februar", "Febbraio"),
            l.t("März", "Marzo"),
            l.t("April", "Aprile"),
            l.t("Mai", "Maggio"),
            l.t("Juni", "Giugno"),
            l.t("Juli", "Luglio"),
            l.t("August", "Agosto"),
            l.t("September", "Settembre"),
            l.t("Oktober", "Ottobre"),
            l.t("November", "Novembre"),
            l.t("Dezember", "Dicembre"),
        ];
        ComboBox::from_id_salt("cost-month")
            .width((ui.available_width() - 12.).min(276.))
            .selected_text(months[self.month])
            .show_ui(ui, |ui| {
                for (i, c) in months.iter().enumerate() {
                    ui.selectable_value(&mut self.month, i, *c);
                }
            });
        let r = if self.month == 0 { 16 } else { self.month + 3 };
        let cell = |col: usize| b.num(ECON, &format!("{}{r}", (b'G' + col as u8) as char));
        let price = b.parameter(12);
        let sum = |n| (n..n + 5).map(cell).sum::<Option<f64>>();
        pair(
            ui,
            l.t("Strombedarf", "Fabbisogno elettrico"),
            opt(l, sum(0), 2, "kWh"),
        );
        pair(
            ui,
            l.t("Durch Eigenstrom gedeckt", "Coperto in sito"),
            opt(l, sum(5), 2, "kWh"),
        );
        pair(
            ui,
            l.t("Netzbezug", "Prelievo dalla rete"),
            opt(l, sum(10), 2, "kWh"),
        );
        pair(
            ui,
            l.t("Strompreis", "Tariffa elettrica"),
            opt(l, price, 4, "€/kWh"),
        );
        emphasized(
            ui,
            l.t("Kosten des Netzbezugs", "Costo del prelievo"),
            &money(l, sum(10).zip(price).map(|(x, p)| x * p)),
        );
        for j in 0..5 {
            let q = cell(10 + j);
            pair(
                ui,
                cost::label(39 + j as u32, l),
                format!(
                    "{} · {}",
                    opt(l, q, 2, "kWh"),
                    money(l, q.zip(price).map(|(x, p)| x * p))
                ),
            );
        }
        heading(ui, l.t("Stromvergütung im Jahr", "Ricavi elettrici annui"));
        for (i, d, t) in [
            (20, "Im Gebäude genutzt", "Usata nell’edificio"),
            (21, "Exportiert", "Esportata"),
            (22, "Wieder bezogen", "Reimportata"),
        ] {
            let q = |ch| b.num(ECON, &format!("{ch}{i}"));
            pair(
                ui,
                l.t(d, t),
                format!("{} · {}", opt(l, q('G'), 2, "kWh"), money(l, q('I'))),
            );
        }
        pair(
            ui,
            l.t("Dauer der Vergütung", "Durata della tariffa"),
            opt(l, b.num(ECON, "E14"), 0, "a"),
        );
        pair(
            ui,
            l.t("Gutschrift pro Jahr", "Accredito annuo"),
            money(l, b.num(ECON, "I23")),
        );
        text(ui,l.t("Strombezug je Dienst aus der Kostenrechnung. Weitere Energieträger sind unter Betrieb enthalten.","Prelievo per servizio dal calcolo dei costi. Gli altri vettori sono inclusi in Esercizio."));
    }
    pub(super) fn checks(&mut self, ui: &mut Ui, l: Lang, b: &Balance) -> Option<Action> {
        let n = b.checks.iter().filter(|v| v.ok).count();
        emphasized(
            ui,
            l.t("Übereinstimmende Prüfungen", "Controlli riusciti"),
            &format!("{n} / {}", b.checks.len()),
        );
        for k in &b.issues {
            let msg = cost::issue(k, l);
            let (name, r) = k.split_once('-').unwrap_or((k.as_str(), ""));
            let target = match name {
                "invest" => Some(1),
                "running" | "excluded" => Some(2),
                "rate" | "duration" | "period" => Some(0),
                _ => None,
            };
            if let Some(g) = target {
                if row(ui, &format!("item-check-{k}"), "Pencil", &msg) {
                    return Some(Action::Edit(
                        g,
                        if g > 0 { r.parse().unwrap_or(0) } else { 0 },
                    ));
                }
            } else {
                note(ui, &msg, true);
            }
        }
        for (addr, v) in &b.errors {
            pair(ui, addr, v);
        }
        for c in b.checks.iter().filter(|v| !v.ok) {
            pair(
                ui,
                &c.id,
                format!(
                    "{} / {}",
                    opt(l, c.expected, 4, ""),
                    opt(l, c.actual, 4, "")
                ),
            );
        }
        heading(ui, l.t("Einzelposten im Barwert", "Voci al valore attuale"));
        if b.lines.is_empty() {
            return None;
        }
        self.line = self.line.min(b.lines.len() - 1);
        ComboBox::from_id_salt("cost-line")
            .width((ui.available_width() - 12.).min(400.))
            .height(360.)
            .truncate()
            .selected_text(cost::label(b.lines[self.line].row, l))
            .show_ui(ui, |ui| {
                for (i, v) in b.lines.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.line,
                        i,
                        format!("{} · {}", v.row, cost::label(v.row, l)),
                    );
                }
            });
        let v = &b.lines[self.line];
        pair(
            ui,
            l.t("Basis", "Base"),
            opt(l, v.base, 2, if v.row < 26 { "€" } else { "€/a" }),
        );
        if v.row != 22 && v.growth.is_some() {
            pair(
                ui,
                l.t("Preisfaktor", "Fattore di prezzo"),
                opt(l, v.growth, 6, ""),
            );
        }
        pair(
            ui,
            l.t("Abzinsung", "Attualizzazione"),
            opt(l, v.discount, 6, ""),
        );
        if v.row >= 26 {
            pair(
                ui,
                l.t("Barwertfaktor", "Fattore di attualizzazione"),
                opt(l, v.factor, 6, ""),
            );
        }
        let name = format!(
            "{} · {}{}",
            l.t("Barwert", "Valore attuale"),
            if v.row < 26 { 'K' } else { 'L' },
            v.row
        );
        emphasized(ui, &name, &money(l, v.present));
        text(ui,l.t("Die Kontrolle rechnet die Beträge mit den ausgewiesenen Faktoren nach. Der Vergleich mit einer externen Mappe steht unter Excel-Abgleich.","La verifica ricalcola gli importi con i fattori esposti. Il confronto con un file esterno è in Confronto Excel."));
        None
    }
}
