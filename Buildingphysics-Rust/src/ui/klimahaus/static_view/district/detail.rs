use super::*;
fn name(q: &Record, l: Lang) -> &str {
    q.name
        .split_once(" - ")
        .filter(|(de, it)| de.trim() != "Fernheizwerk" && it.trim() != "Teleriscaldamento")
        .map(|(de, it)| l.t(de, it))
        .unwrap_or(&q.name)
}
fn factors(ui: &mut Ui, l: Lang, q: &Record) {
    let label = |v: bool| {
        if v {
            l.t("Zertifikat", "Certificato")
        } else {
            l.t("Referenz", "Riferimento")
        }
    };
    let n = |v| l.num(v, 3);
    pair(
        ui,
        &format!("fp,nren   ·   {}", q.primary_cells()),
        format!("{}   ·   {}", n(q.nren), label(q.total.is_some())),
    );
    pair(ui, "fp,ren", n(q.ren));
    pair(
        ui,
        l.t("Summe der Teilfaktoren", "Somma dei fattori"),
        n(q.sum()),
    );
    if let Some(total) = q.total {
        pair(
            ui,
            &format!("{}   ·   M{}", l.t("Listenwert", "Totale elenco"), q.row),
            n(total),
        );
        if !q.consistent() {
            note(ui,l.t("Die beiden Teilfaktoren ergeben einen anderen Gesamtwert. Vor der Übernahme in die Einreichung mit dem Betreiber klären.","La somma non corrisponde al totale pubblicato. Chiarire la differenza con il gestore prima della consegna."),true);
        } else if (q.sum() - total).abs() > 1e-8 {
            text(
                ui,
                l.t(
                    "Die Abweichung liegt im Rundungsbereich von drei Nachkommastellen.",
                    "La differenza rientra nell’arrotondamento a tre decimali.",
                ),
            );
        }
    }
    pair(
        ui,
        &format!("CO₂   ·   {}", q.co2_cell()),
        format!("{} kg/kWh", l.num(q.co2, 5)),
    );
    pair(
        ui,
        l.t("Quelle CO₂", "Fonte CO₂"),
        if q.certified_co2 {
            label(true)
        } else {
            l.t("DLH · Tab. 12", "DPP · Tab. 12")
        },
    );
    pair(
        ui,
        l.t("Effizient laut Liste", "Efficiente secondo elenco"),
        if q.efficient {
            l.t("Ja", "Sì")
        } else {
            l.t("Nein", "No")
        },
    );
}
impl Draft {
    pub(super) fn choose(&mut self, ui: &mut Ui, l: Lang, list: &Catalogue, climate: &str) {
        let home = kh::review::radon::climate_station(climate).map(|p| p.0);
        ui.add(
            TextEdit::singleline(&mut self.query)
                .margin(vec2(9., 6.))
                .background_color(WHITE)
                .id_salt("network-search")
                .desired_width(f32::INFINITY)
                .hint_text(l.t(
                    "Gemeinde, Netz, Betreiber oder Nummer",
                    "Comune, rete, gestore o codice",
                )),
        );
        let terms = self.query.to_lowercase();
        let mut matches: Vec<_> = list
            .0
            .iter()
            .filter(|q| {
                let all = format!("{} {} {} {}", q.code, q.name, q.town, q.operator).to_lowercase();
                terms.split_whitespace().all(|v| all.contains(v))
            })
            .collect();
        matches.sort_by_key(|q| {
            (
                Some(q.municipality) != home,
                q.town.as_str(),
                q.name.as_str(),
            )
        });
        ui.add_space(5.);
        let here = matches
            .iter()
            .take_while(|q| Some(q.municipality) == home)
            .count();
        let counts = if home.is_some() {
            format!(
                "{} · {here}   /   {} {}",
                climate,
                matches.len(),
                l.t("Einträge", "voci")
            )
        } else {
            format!("{} {}", matches.len(), l.t("Einträge", "voci"))
        };
        tag(ui, &counts);
        if matches.is_empty() {
            text(ui,l.t("Keine passende Zuordnung gefunden. Suchbegriff kürzen oder Einzelwerte in der Anlagentechnik eingeben.","Nessun abbinamento. Ridurre la ricerca o inserire i dati nei parametri impiantistici."));
        }
        let mut chosen = None;
        for (i, q) in matches.iter().enumerate() {
            if i == here && here > 0 {
                ui.add_space(10.);
                tag(ui, l.t("Andere Gemeinden", "Altri comuni"));
            }
            let active = self
                .selection
                .as_ref()
                .is_some_and(|s| s.network.row == q.row);
            let id = format!("COD {}   ·   {}", q.code, name(q, l));
            let out = ui.push_id(q.row, |u| {
                u.selectable_label(active, &id)
                    .on_hover_text(&q.operator)
                    .clicked()
            });
            if out.inner {
                chosen = Some(*q);
            }
            let town = q
                .town
                .split_once(" - ")
                .map(|(a, b)| l.t(a, b))
                .unwrap_or(&q.town);
            let flag = if !q.consistent() {
                l.t("Gesamtwert prüfen", "Verificare il totale")
            } else if q.efficient {
                l.t("effizient", "efficiente")
            } else {
                l.t("nicht effizient", "non efficiente")
            };
            text(
                ui,
                &format!("{town}   ·   {} kg CO₂e/kWh   ·   {flag}", l.num(q.co2, 5)),
            );
            ui.separator();
        }
        if let Some(q) = chosen {
            if self.selection.as_ref().is_none_or(|s| s.network != *q) {
                let kw = self
                    .kw
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .unwrap_or_default();
                self.selection = Some(Selection {
                    network: q.clone(),
                    kw,
                    connected: None,
                    reference: String::new(),
                });
                self.clear = false;
            }
            self.tab = 1;
            self.issue.clear();
            ui.ctx().request_repaint();
        }
    }
    pub(super) fn connection(&mut self, ui: &mut Ui, l: Lang, cfg: &Settings, run: Option<&Run>) {
        let Some(q) = &mut self.selection else {
            text(ui,l.t("Bisher ist kein Netz aus der Liste zugeordnet. Die Einzelwerte stehen unter Anlagentechnik.","Nessuna rete dell’elenco assegnata. I dati manuali sono nella sezione Impianti tecnici."));
            if row(
                ui,
                "district-list",
                "Search",
                l.t("Netz auswählen", "Seleziona rete"),
            ) {
                self.tab = 0;
            }
            return;
        };
        let r = &q.network;
        heading(ui, name(r, l));
        text(ui, &format!("{}   ·   {}", r.town, r.operator));
        ui.horizontal_wrapped(|ui| {
            text(ui, l.t("Nennleistung", "Potenza nominale"));
            if ui
                .add(
                    TextEdit::singleline(&mut self.kw)
                        .margin(vec2(9., 6.))
                        .background_color(WHITE)
                        .desired_width(86.)
                        .id_salt("district-kw"),
                )
                .changed()
            {
                q.kw = self
                    .kw
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .unwrap_or_default();
                self.issue.clear();
            }
            ui.label("kW");
        });
        if q.kw <= 0. || q.kw > 1e7 {
            note(
                ui,
                l.t(
                    "Thermische Leistung der Übergabestation in kW angeben.",
                    "Inserire la potenza termica della sottostazione in kW.",
                ),
                true,
            );
        }
        if let Some(a) = run {
            let climate = a.result.string("climate");
            if kh::review::radon::climate_station(&climate).is_none_or(|q| q.0 != r.municipality) {
                note(
                    ui,
                    &format!(
                        "{}   ·   {climate}",
                        l.t("Abweichender Klimastandort", "Località climatica diversa")
                    ),
                    true,
                );
            }
            if ["L86", "L114", "L136", "L161", "L197"].iter().any(|addr| {
                matches!(
                    a.plan.fields.get(&format!("{}!{addr}", kh::HEAT)),
                    Some(Input::Flag(true))
                )
            }) {
                note(ui,l.t("Weitere Erzeuger sind aktiv. Reihenfolge und Deckungsanteile in der Anlagentechnik prüfen.","Altri generatori attivi. Verificare priorità e quote di copertura negli impianti tecnici."),true);
            }
        }
        if q.check_manual(cfg).is_err() {
            ui.checkbox(
                &mut self.clear,
                l.t(
                    "Bisherige manuelle Fernwärmewerte durch die Auswahl ersetzen",
                    "Sostituisci i dati manuali del teleriscaldamento con la selezione",
                ),
            );
        } else {
            self.clear = false;
        }
        tri(
            ui,
            l,
            l.t("Anschluss bestätigt", "Allacciamento confermato"),
            &mut q.connected,
        );
        ui.add(
            TextEdit::singleline(&mut q.reference)
                .margin(vec2(9., 6.))
                .background_color(WHITE)
                .desired_width(f32::INFINITY)
                .hint_text(l.t(
                    "Betreiberbestätigung und Datum",
                    "Attestazione gestore e data",
                )),
        );
        ui.add_space(8.);
        factors(ui, l, r);
        ui.add_space(8.);
        text(ui,l.t("Gültige Bestätigung bei den Nachweisen zuordnen. Die Versorgung der einzelnen Dienste prüfen.","Allegare l’attestazione vigente nei documenti. Verificare la copertura dei singoli servizi."));
        if row(
            ui,
            "district-detach",
            "History",
            l.t("Zurück zu den Einzelwerten", "Torna ai dati manuali"),
        ) {
            self.selection = None;
            self.issue.clear();
            self.clear = false;
        }
    }
}

pub(super) fn result(ui: &mut Ui, l: Lang, s: Option<&Summary>) {
    let Some(s) = s else {
        text(
            ui,
            l.t(
                "Für diese Variante ist noch keine Fernwärme berechnet.",
                "Per questa variante non è ancora stato calcolato il teleriscaldamento.",
            ),
        );
        return;
    };
    if let Some(q) = &s.assigned {
        heading(ui, name(&q.network, l));
        pair(
            ui,
            l.t("Originaltabelle", "Elenco originale"),
            s.source.label(l),
        );
        pair(ui, &s.climate, s.site.label(l));
        if !q.network.consistent() {
            note(
                ui,
                l.t(
                    "Teilfaktoren und Gesamtsumme widersprechen sich.",
                    "I fattori parziali sono incompatibili con il totale.",
                ),
                true,
            );
        }
    } else {
        tag(ui, l.t("Einzelwerte", "Dati manuali"));
    }
    let display =
        |n: Option<f64>, digits| n.map(|x| l.num(x, digits)).unwrap_or_else(|| "–".into());
    let sum = |c| format!("{} kWh/a", display(s.sum(c), 2));
    ui.add_space(8.);
    tag(ui, l.t("Am Gebäudestandort", "Località dell’edificio"));
    pair(ui, l.t("Fernwärmebezug", "Calore da rete"), sum('P'));
    pair(ui, l.t("Primärenergie", "Energia primaria"), sum('U'));
    pair(
        ui,
        l.t("Davon nicht erneuerbar", "Non rinnovabile"),
        sum('S'),
    );
    pair(ui, l.t("Davon erneuerbar", "Rinnovabile"), sum('T'));
    pair(ui, "CO₂", format!("{} kg/a", display(s.sum('X'), 2)));
    if s.sum('P').is_some_and(|x| x <= 0.) {
        note(
            ui,
            l.t(
                "Kein Bezug. Deckung durch andere Anlagen und Reihenfolge prüfen.",
                "Nessun prelievo. Controllare la copertura degli altri impianti e la priorità.",
            ),
            true,
        );
    }
    ui.add_space(8.);
    for b in &s.rows {
        let title = format!("{}   ·   {} kWh/a", b.label(l), display(b.value('P'), 2));
        egui::CollapsingHeader::new(title)
            .id_salt(("district-row", b.row))
            .show(ui, |ui| {
                let mut metric = |col, label: &str, digits| {
                    pair(
                        ui,
                        &format!("{}{}   ·   {label}", col, b.row),
                        display(b.value(col), digits),
                    );
                };
                metric('P', "kWh/a", 2);
                metric('Q', "fp,nren", 3);
                metric('R', "fp,ren", 3);
                metric('S', "EP,nren (kWh/a)", 2);
                metric('T', "EP,ren (kWh/a)", 2);
                metric('U', "EP (kWh/a)", 2);
                metric('V', "kg CO₂e/kWh", 5);
                metric('X', "kg CO₂e/a", 2);
            });
    }
    text(ui,l.t("Die beiden Vergleichszeilen zählen nicht zur Summe am Standort. Der Fernwärmebezug enthält auch Anlagenverluste.","Le righe di confronto sono escluse dal totale del sito. Il calore prelevato comprende anche le perdite di impianto."));
}
