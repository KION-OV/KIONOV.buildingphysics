//! Nature water declarations share the normal form's Apply and Discard actions.
//! The displayed balance always refers to the last completed calculation.
use super::*;
use kh::review::{
    Outcome,
    water::{self as wk, Balance, Declaration, Survey},
};

/// Keep each choice's workbook value for calculation and its original caption on hover.
pub(super) fn caption(
    l: Lang,
    item: &Item,
    choices: &[(Input, String)],
    value: &Input,
) -> Option<&'static str> {
    if item.sheet != wk::SHEET {
        return None;
    }
    let i = u8::try_from(choices.iter().position(|(v, _)| v == value)? + 1).ok()?;
    let (col, row) = item.cell.split_at_checked(1)?;
    let row = row.parse::<u32>().ok()?;
    Some(match (col, row, choices.len()) {
        ("B", 16..=32, 14) => wk::site_label(i, l),
        ("G", 16..=32, 6) => wk::route_label(i, l),
        ("G", 39, 5) => wk::use_label(i, l),
        ("B", 52..=61, 5) => wk::fixture_label(i, l),
        ("D", 52..=61, count @ (2 | 3)) => match count - i as usize {
            2 => l.t("Sehr geringer Verbrauch", "Consumo molto basso"),
            1 => l.t("Geringer Verbrauch", "Consumo basso"),
            _ => l.t("Standardverbrauch", "Consumo standard"),
        },
        ("E" | "F", 52..=61, 2) => {
            if i == 1 {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            }
        }
        _ => return None,
    })
}

#[derive(Clone, Default)]
struct Data {
    kind: u8,
    name: String,
    flow: String,
    dual: Option<bool>,
}
fn raw(x: Option<f64>) -> String {
    x.map(|n| n.to_string().replace('.', ","))
        .unwrap_or_default()
}
fn positive(s: &str, row: u32) -> anyhow::Result<Option<f64>> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(
        s.trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n > 0.)
            .ok_or_else(|| anyhow::anyhow!("Wkw {row} · Wert > 0 / Valore > 0"))?,
    ))
}
impl Data {
    fn new(survey: &Survey, row: u32, kind: u8) -> Self {
        if let Some(d) = survey.fixtures.get(&row).filter(|d| d.kind == kind) {
            Self {
                kind,
                name: d.name.clone(),
                flow: raw(d.rate),
                dual: d.dual,
            }
        } else {
            Self {
                kind,
                ..Default::default()
            }
        }
    }
    fn parse(&self, row: u32) -> anyhow::Result<Option<Declaration>> {
        let name = self.name.trim().to_owned();
        let rate = positive(&self.flow, row)?;
        if name.is_empty() && rate.is_none() && self.dual.is_none() {
            return Ok(None);
        }
        Ok(Some(Declaration {
            kind: self.kind,
            name,
            rate,
            dual: self.dual,
        }))
    }
}
#[derive(Default)]
pub(super) struct Editor {
    data: BTreeMap<u32, Data>,
    depth: BTreeMap<u32, String>,
    confirm: Option<bool>,
}
impl Editor {
    pub(super) fn len(&self) -> usize {
        self.data.len() + self.depth.len() + usize::from(self.confirm.is_some())
    }
    pub(super) fn apply(&self, cfg: &mut Settings, changed_cells: bool) -> anyhow::Result<()> {
        let survey = &mut cfg.audit.water;
        for (&row, d) in &self.data {
            if let Some(item) = d.parse(row)? {
                survey.fixtures.insert(row, item);
            } else {
                survey.fixtures.remove(&row);
            }
        }
        for (&row, v) in &self.depth {
            if let Some(x) = positive(v, row)? {
                survey.vegetation_cm.insert(row, x);
            } else {
                survey.vegetation_cm.remove(&row);
            }
        }
        survey.validate()?;
        if changed_cells {
            cfg.reference = None;
        }
        if changed_cells
            || self.confirm == Some(false)
            || !self.data.is_empty()
            || !self.depth.is_empty()
        {
            cfg.audit.facts.remove("water_verified");
        } else if self.confirm == Some(true) {
            cfg.audit.facts.insert("water_verified".to_owned());
        }
        Ok(())
    }
    fn reset(&mut self, row: u32) {
        if row >= 52 {
            self.data.insert(row, Data::default());
        } else {
            self.depth.insert(row, String::new());
        }
        self.confirm = None;
    }
    fn fixture(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        cfg: &Settings,
        b: &Balance,
        row: u32,
        changed_kind: bool,
    ) {
        let Some(q) = b.fixtures.iter().find(|q| q.row == row) else {
            return;
        };
        if changed_kind || q.kind == 0 {
            text(
                ui,
                l.t(
                    "Zuerst den neuen Objekttyp übernehmen.",
                    "Applicare prima il nuovo tipo di sanitario.",
                ),
            );
            return;
        }
        heading(
            ui,
            &format!(
                "{} · {} · {}",
                l.t("Datenblatt", "Scheda tecnica"),
                wk::fixture_label(q.kind, l),
                row
            ),
        );
        let survey = &cfg.audit.water;
        let mut d = self
            .data
            .get(&row)
            .filter(|d| d.kind == q.kind)
            .cloned()
            .unwrap_or_else(|| Data::new(survey, row, q.kind));
        let mut changed = false;
        let mut clear = false;
        egui::Frame::new().fill(WHITE).corner_radius(8).inner_margin(10).show(ui,|ui|{
        ui.push_id(("kh-wkw-declaration",row),|ui|{
            ui.spacing_mut().item_spacing.y=5.;
            let w=ui.available_width();
            text(ui,l.t("Hersteller und Modell","Produttore e modello"));
            changed|=ui.add_sized([w,33.],egui::TextEdit::singleline(&mut d.name).char_limit(180)
                .margin(egui::Margin::symmetric(8,6)).hint_text("–")).changed();
            ui.horizontal_wrapped(|ui|{
                ui.label(if q.kind==5 {l.t("Vollspülung","Scarico completo")}else{l.t("Durchfluss","Portata")});
                changed|=ui.add_sized([85.,32.],egui::TextEdit::singleline(&mut d.flow)
                    .margin(egui::Margin::symmetric(8,6)).hint_text("–").char_limit(18)).changed();
                ui.label(if q.kind==5 {"l"}else{"l/min"});
                if q.kind==5{
                    let options=[(None,l.t("Spültechnik","Sistema")),(Some(true),l.t("Zwei Mengen","Doppio tasto")),
                        (Some(false),l.t("Eine Menge","Tasto singolo"))];
                    ComboBox::from_id_salt("wc").selected_text(options.iter().find(|o|o.0==d.dual).unwrap().1)
                        .show_ui(ui,|ui|{
                            for (v,s) in options{changed|=ui.selectable_value(&mut d.dual,v,s).changed();}
                        });
                }
                if survey.fixtures.contains_key(&row)||self.data.contains_key(&row){
                    clear=ui.button(l.t("Angaben leeren","Svuota dati")).clicked();
                }
            });
            if positive(&d.flow,row).is_err(){
                note(ui,l.t("Positive Zahl eingeben.","Inserire un numero positivo."),true);
            }
            if let Some(limit)=q.limit{
                text(ui,&format!("{} · {} {}",l.t("Ansatz laut Tabelle 3","Valore da tabella 3"),
                    l.num(limit,1),q.unit(l)));
                if let Ok(Some(flow))=positive(&d.flow,row) && flow>limit{
                    note(ui,l.t("Die Produktangabe übersteigt den Ansatz der gewählten Verbrauchsklasse.","Il dato del prodotto supera il valore della classe di consumo scelta."),true);
                }
            }
            text(ui,l.t("Das technische Datenblatt unter Anforderungen beim zugehörigen Produkt hinterlegen.",
                "Allegare la scheda tecnica al prodotto corrispondente nella pagina Requisiti."));
        });
        });
        if clear {
            self.reset(row);
        } else if changed {
            self.data.insert(row, d);
            self.confirm = None;
        }
    }
    fn surface(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        cfg: &Settings,
        b: &Balance,
        row: u32,
        changed_kind: bool,
    ) {
        let Some(q) = b.surfaces.iter().find(|q| q.row == row) else {
            return;
        };
        if changed_kind {
            return;
        }
        heading(ui, l.t("Horizontale Projektion", "Proiezione orizzontale"));
        text(
            ui,
            &format!(
                "{}    ·    {}    ·    {}",
                wk::site_label(q.kind, l),
                wk::route_label(q.route, l),
                q.state.label(l)
            ),
        );
        if let Some((f, s)) = q.factor.zip(q.sealed) {
            pair(
                ui,
                l.t(
                    "Beiwert und versiegelte Fläche",
                    "Coefficiente e superficie impermeabile",
                ),
                format!("{} · {} m²", l.num(f, 2), l.num(s, 4)),
            );
        }
        if (8..=12).contains(&q.kind) {
            let mut depth = self
                .depth
                .get(&row)
                .cloned()
                .unwrap_or_else(|| raw(cfg.audit.water.vegetation_cm.get(&row).copied()));
            ui.push_id(("kh-depth",row),|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.label(l.t("Vegetationsschicht","Spessore del substrato"));
                    if ui.add_sized([88.,32.],egui::TextEdit::singleline(&mut depth).background_color(WHITE).hint_text("–")).changed(){
                        self.depth.insert(row,depth.clone());
                        self.confirm=None;
                    }
                    ui.label("cm");
                });
                if let Ok(Some(cm))=positive(&depth,row){
                    if let Some(index)=wk::green_roof(cm){
                        if index!=q.kind{note(ui,&format!("{} · {}",l.t("Tabelle 2","Tabella 2"),wk::site_label(index,l)),true);}
                    }else{note(ui,l.t("Schichtdicke liegt außerhalb der eindeutigen Bereiche der Tabelle 2.","Spessore fuori dagli intervalli univoci della tabella 2."),true);}
                }
            });
        }
    }
}
impl Guide {
    pub(super) fn water_page(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        cfg: &Settings,
        b: Option<&Balance>,
        index: usize,
        num: u32,
    ) {
        ui.spacing_mut().item_spacing.y = 6.;
        ui.add_space(6.);
        let Some(b) = b else {
            if index == 3 {
                note(ui,l.t("Unter Nutzung und Regenwasser die Standortdaten ergänzen. Dann die Grundstücksflächen und Sanitärobjekte eintragen.",
                    "Inserire i dati del sito in Uso e acqua piovana, poi completare superfici e sanitari."),false);
            } else if index == 0 {
                text(
                    ui,
                    l.t(
                        "Für Wohngebäude nach Nature 2026 mit 350 Nutzungstagen rechnen.",
                        "Per gli edifici residenziali usare 350 giorni secondo Nature 2026.",
                    ),
                );
            }
            return;
        };
        let changed_kind =
            self.parcel.changed() || self.pending.contains_key(&format!("{}!B{num}", wk::SHEET));
        match index {
            0 | 3 => {
                if index == 3 {
                    overview(ui, l, b, self.changed());
                }
                if (b.dwelling || b.use_kind == 4) && b.days() != Outcome::Met {
                    note(ui,l.t("Für Wohngebäude verlangt Nature 2026 in Abschnitt 3.2 genau 350 Nutzungstage.",
                        "Per gli edifici residenziali il punto 3.2 di Nature 2026 richiede 350 giorni di utilizzo."),true);
                    if !self.pending.contains_key("Wkw-idrico!I41")
                        && action(
                            ui,
                            "kh-water-days",
                            l.t("350 Tage einsetzen", "Inserisci 350 giorni"),
                            "Calendar",
                            false,
                        )
                    {
                        self.residential_days(l);
                        ui.ctx().request_repaint();
                    }
                }
                if index == 3 {
                    self.water.confirmation(
                        ui,
                        l,
                        b,
                        !self.pending.is_empty() || self.parcel.changed(),
                    );
                    if !b.unused.is_empty() {
                        note(
                            ui,
                            &format!(
                                "{} · {:?}",
                                l.t("Zuordnung prüfen", "Verificare assegnazioni"),
                                b.unused
                            ),
                            true,
                        );
                        if action(
                            ui,
                            "kh-water-reset",
                            l.t(
                                "Nicht zugeordnete Angaben leeren",
                                "Svuota dati non assegnati",
                            ),
                            "History",
                            false,
                        ) {
                            for row in &b.unused {
                                self.water.reset(*row);
                            }
                            ui.ctx().request_repaint();
                        }
                    }
                    amounts(ui, l, b);
                }
            }
            1 => self.water.surface(ui, l, cfg, b, num, changed_kind),
            2 => self.water.fixture(ui, l, cfg, b, num, changed_kind),
            _ => (),
        }
    }
    fn residential_days(&mut self, l: Lang) {
        if let Some(item) = services::forms(services::WATER, l)
            .remove(0)
            .items
            .into_iter()
            .find(|q| q.cell == "I41")
        {
            self.pending.insert(
                item.id(),
                Field {
                    item,
                    edit: Edit::Set(Input::Number(wk::DAYS)),
                },
            );
            self.water.confirm = None;
            self.error.clear();
        }
    }
}
impl Editor {
    fn confirmation(&mut self, ui: &mut Ui, l: Lang, b: &Balance, fields: bool) {
        if fields || !self.data.is_empty() || !self.depth.is_empty() {
            text(
                ui,
                l.t(
                    "Nach dem Übernehmen die vollständigen Angaben erneut bestätigen.",
                    "Confermare nuovamente la completezza dopo l’applicazione delle modifiche.",
                ),
            );
            return;
        }
        let mut yes = self.confirm.unwrap_or(b.confirmed);
        if ui
            .checkbox(
                &mut yes,
                l.t(
                    "Alle Wasser- und Grundstücksdaten erfasst",
                    "Tutti i dati idrici e di lotto inseriti",
                ),
            )
            .changed()
        {
            self.confirm = (yes != b.confirmed).then_some(yes);
        }
    }
}

fn overview(ui: &mut Ui, l: Lang, b: &Balance, pending: bool) {
    let val = |v: Option<f64>, n| v.map(|q| l.num(q, n)).unwrap_or_else(|| "–".into());
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 64.), egui::Sense::hover());
    summary(
        ui,
        &mut Rect::from_min_size(r.min, egui::vec2(r.width(), 324.)),
        &[
            ("ProCasaClima", format!("{} %", val(b.displayed_pct, 0))),
            (
                l.t("Aus Jahressummen", "Dai totali annui"),
                format!("{} %", val(b.improvement_pct, 3)),
            ),
            (
                l.t("Nutzung", "Utilizzo"),
                format!("{} d/a", val(b.n("I41"), 0)),
            ),
        ],
    );
    if pending {
        text(
            ui,
            l.t(
                "Letzter Rechenstand vor den offenen Änderungen.",
                "Ultimo calcolo prima delle modifiche in sospeso.",
            ),
        );
    }
    if b.rounded_limit() {
        note(ui,l.t("Die Rundung berührt die Grenze von 30 %. Das Ergebnis vor der Einreichung mit der Agentur klären.",
            "L’arrotondamento incide sulla soglia del 30 %. Chiarire il risultato con l’Agenzia prima della consegna."),true);
    }
    ui.horizontal_wrapped(|ui| {
        tag(ui, "Nature 2026 · WKW ≥ 30 %");
        let s = b.index();
        ui.label(
            egui::RichText::new(s.label(l))
                .font(bold(14.))
                .color(if s == Outcome::Met { PET } else { WARN }),
        );
    });
    text(
        ui,
        &format!(
            "{} {} m³/a    ·    {} {} m³/a    ·    {} / {} {}",
            "Nature",
            val(b.n("I79"), 3),
            "Standard",
            val(b.n("J79"), 3),
            b.checks.iter().filter(|q| q.equal).count(),
            b.checks.len(),
            l.t("Kontrollen", "controlli")
        ),
    );
    if !b.verified() {
        let mut items = b
            .checks
            .iter()
            .filter(|q| !q.equal)
            .map(|q| q.cell.as_str())
            .chain(b.errors.keys().map(String::as_str))
            .collect::<Vec<_>>();
        items.sort();
        items.dedup();
        note(
            ui,
            &format!(
                "{} · {}",
                l.t("Werte prüfen", "Controllare i valori"),
                items.join(", ")
            ),
            true,
        );
    }
    if b.use_data() != Outcome::Met {
        note(
            ui,
            l.t(
                "Nutzung, Auslastung, Niederschlag und Speicher prüfen.",
                "Controllare uso, occupazione, precipitazioni e accumulo.",
            ),
            true,
        );
    }
}
fn amounts(ui: &mut Ui, l: Lang, b: &Balance) {
    let val = |v: Option<f64>, n| v.map(|q| l.num(q, n)).unwrap_or_else(|| "–".into());
    heading(ui, l.t("Grundstück", "Lotto"));
    pair(
        ui,
        l.t("Fläche · versiegelt", "Area · impermeabile"),
        format!("{} · {} m²", val(b.n("I6"), 2), val(b.n("I7"), 2)),
    );
    for s in &b.surfaces {
        pair(
            ui,
            &format!("{} · {}", s.row, wk::site_label(s.kind, l)),
            format!("{} m² × {}", val(s.area, 4), val(s.factor, 2)),
        );
        if s.state != Outcome::Met {
            text(ui, s.state.label(l));
        }
    }
    heading(
        ui,
        l.t(
            "Sanitärobjekte und Produktangaben",
            "Apparecchi sanitari e prodotti",
        ),
    );
    for q in &b.fixtures {
        pair(
            ui,
            &format!(
                "{} · {} × {}",
                q.row,
                val(q.count, 0),
                wk::fixture_label(q.kind, l)
            ),
            format!(
                "{} {} · {}",
                val(q.rate, 1),
                q.unit(l),
                if q.product == Outcome::Missing {
                    l.t("Produktangabe fehlt", "Manca dato prodotto")
                } else {
                    q.product.label(l)
                }
            ),
        );
        if q.state != Outcome::Met {
            text(ui, q.state.label(l));
        }
    }
    text(ui,l.t("Die Werte aus den Produktdatenblättern unter Sanitärausstattung erfassen. Den Grundstücksplan und die Datenblätter unter Anforderungen hinterlegen.",
        "Inserire le portate delle schede in Installazioni idrauliche. Allegare la planimetria e le schede in Requisiti."));
    heading(
        ui,
        l.t(
            "Jahresmengen · Nature und Standard",
            "Quantità annue · Nature e standard",
        ),
    );
    for row in wk::ITEMS {
        let i = val(b.n(&format!("I{row}")), 3);
        let unit = if row == 80 { "l/(p d)" } else { "m³/a" };
        let qty = if (64..=68).contains(&row) {
            format!("{i} {unit}")
        } else {
            format!("{i} · {} {unit}", val(b.n(&format!("J{row}")), 3))
        };
        pair(ui, wk::item_label(row, l), qty);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nature_edit_is_atomic_and_requires_fresh_confirmation() -> anyhow::Result<()> {
        let mut cfg = Settings::default();
        cfg.audit.facts.insert("water_verified".into());
        let mut guide = Guide::default();
        guide.residential_days(Lang::De);
        guide.water.data.insert(
            53,
            Data {
                kind: 2,
                name: "Muster".into(),
                flow: "8,0".into(),
                ..Default::default()
            },
        );
        guide.water.depth.insert(17, "-25".into());
        assert!(guide.updated(cfg.clone()).is_err());
        assert!(
            cfg.audit.water.empty() && cfg.fields.is_empty() && cfg.audit.has("water_verified")
        );
        guide.water.depth.insert(17, "25".into());
        let next = guide.updated(cfg.clone())?;
        assert!(!next.audit.has("water_verified"));
        assert_eq!(next.fields["Wkw-idrico!I41"], Input::Number(350.));
        assert_eq!(next.audit.water.fixtures[&53].rate, Some(8.));
        assert_eq!(next.audit.water.vegetation_cm[&17], 25.);
        guide.invalidate();
        assert_eq!(guide.updated(cfg.clone())?, cfg);
        guide.water.confirm = Some(true);
        assert!(guide.changed() && guide.updated(next)?.audit.has("water_verified"));
        Ok(())
    }
}
