use super::*;
use crate::{library::Material, model::Case};
use cl::{Extra, Resistance, Row};
fn ui_name(raw: &str, l: Lang) -> String {
    raw.split_once(" / ")
        .map(|(de, it)| l.t(de, it))
        .unwrap_or(raw)
        .to_string()
}
fn item(ui: &mut Ui, label: &str, value: &mut String, n: usize) {
    ui.label(RichText::new(label).color(DIM).font(font(13.)));
    ui.add(
        egui::TextEdit::singleline(value)
            .char_limit(n)
            .desired_width((ui.available_width() - 12.).max(60.)),
    );
}
#[derive(Default)]
pub(super) struct Form {
    pub open: bool,
    name: String,
    source: String,
    role: String,
    mm: String,
    lambda: String,
    rho: String,
    cp: String,
    mu: String,
    error: String,
}
impl Form {
    fn number(v: &str) -> Option<f64> {
        v.trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite() && *x > 0.)
    }
    fn fill(&mut self, v: &Material) {
        let number = |x: f64| x.to_string().replace('.', ",");
        self.name = v.name.clone();
        self.source = v.source.clone();
        self.role = v.role.clone();
        self.lambda = number(v.lambda);
        self.rho = number(v.rho);
        self.cp = number(v.cp);
        self.mu = number(v.mu);
    }
    fn entry(&self) -> Option<Extra> {
        if self.name.trim().is_empty() || self.source.trim().is_empty() {
            return None;
        }
        Some(Extra {
            mm: Self::number(&self.mm)?,
            material: Material {
                name: self.name.trim().into(),
                source: self.source.trim().into(),
                role: if self.role.is_empty() {
                    "CLADDING".into()
                } else {
                    self.role.clone()
                },
                lambda: Self::number(&self.lambda)?,
                rho: Self::number(&self.rho)?,
                cp: Self::number(&self.cp)?,
                mu: Self::number(&self.mu)?,
                alpha: None,
            },
        })
    }
    fn edit(&mut self, ui: &mut Ui, l: Lang, c: &Case) -> Option<Extra> {
        if row(
            ui,
            "cover-cancel",
            "back",
            l.t("Zurück ohne Ergänzung", "Indietro senza aggiungere"),
        ) || ui.input(|a| a.key_pressed(egui::Key::Escape))
        {
            *self = Default::default();
            return None;
        }
        heading(ui, l.t("Neue Außenschicht", "Nuovo strato esterno"));
        let mut sources = BTreeMap::new();
        for p in c.parts.products.values() {
            for m in p.materials.values() {
                let id = (
                    ui_name(&m.name, l),
                    m.source.clone(),
                    m.rho.to_bits(),
                    m.lambda.to_bits(),
                    m.cp.to_bits(),
                    m.mu.to_bits(),
                );
                sources.entry(id).or_insert(m);
            }
        }
        ComboBox::from_id_salt("cladding-material")
            .width((ui.available_width() - 12.).max(68.))
            .selected_text(l.t(
                "Kennwerte aus dem Projekt übernehmen",
                "Riprendi proprietà dal progetto",
            ))
            .show_ui(ui, |ui| {
                for ((n, _, _, _, _, _), m) in sources {
                    if ui
                        .selectable_label(false, format!("{} · {} kg/m³", n, l.num(m.rho, 1)))
                        .on_hover_text(&m.source)
                        .clicked()
                    {
                        self.fill(m);
                    }
                }
            });
        item(ui, l.t("Material", "Materiale"), &mut self.name, 115);
        item(ui, l.t("Datenquelle", "Fonte"), &mut self.source, 265);
        ui.columns(2, |cols| {
            item(
                &mut cols[0],
                l.t("Dicke in mm", "Spessore in mm"),
                &mut self.mm,
                18,
            );
            item(
                &mut cols[1],
                l.t("Rohdichte in kg/m³", "Densità in kg/m³"),
                &mut self.rho,
                18,
            );
            item(&mut cols[0], "λ   W/(mK)", &mut self.lambda, 18);
            item(&mut cols[1], "c   J/(kgK)", &mut self.cp, 18);
            item(&mut cols[0], "μ   –", &mut self.mu, 18);
        });
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        if action(
            ui,
            "cladding-add-apply",
            l.t("Außenschicht ergänzen", "Aggiungi strato esterno"),
            "Check",
            true,
        ) {
            if let Some(q) = self.entry() {
                return Some(q);
            }
            self.error = l
                .t(
                    "Name, Quelle und positive Zahlen angeben.",
                    "Inserire nome, fonte e valori positivi.",
                )
                .into();
        }
        None
    }
}
impl Draft {
    fn store(&mut self, key: &str, v: Selection) {
        if v.empty() {
            self.data.cladding.remove(key);
        } else {
            self.data.cladding.insert(key.to_owned(), v);
        }
        self.err.clear();
    }
    pub(super) fn extras(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        base: &Spec,
        key: &str,
        b: Boundary,
        id: &str,
    ) {
        let mut x = self.data.cladding.get(key).cloned().unwrap_or_default();
        if self.add.open {
            if let Some(q) = self.add.edit(ui, l, c) {
                x.extra.insert(0, q);
                match x.whole(base, key) {
                    Ok(_) => {
                        self.store(key, x);
                        self.add = Default::default();
                    }
                    Err(e) => self.add.error = e.to_string(),
                }
            }
            return;
        }
        text(ui,l.t("Nur zusätzliche Verkleidungen außerhalb der Belüftungsebene erfassen. Der ursprüngliche Aufbau und die Geometrie bleiben erhalten. Die Ergänzungen fließen in die Ökobilanz ein.","Inserire solo rivestimenti aggiuntivi oltre lo strato ventilato. Stratigrafia e geometria originali restano invariate. Le integrazioni rientrano nel bilancio ambientale."));
        if !b.code(id, &self.data).is_ok_and(cl::ventilated) {
            note(
                ui,
                l.t(
                    "Zuerst in Schichten einen hinterlüfteten Bauteiltyp wählen.",
                    "Scegliere prima un elemento ventilato nella scheda Strati.",
                ),
                true,
            );
            if row(
                ui,
                "cladding-to-layers",
                "Layers",
                l.t("Schichtaufbau prüfen", "Verifica stratigrafia"),
            ) {
                self.tab = 1;
            }
            return;
        }
        let count = x.extra.len();
        if base.part.layers.len() + count < 12
            && row(
                ui,
                "cladding-add",
                "Plus",
                l.t("Neue Außenschicht", "Nuovo strato esterno"),
            )
        {
            self.add.open = true;
            return;
        }
        if count == 0 {
            text(
                ui,
                l.t(
                    "Keine zusätzlichen Schichten.",
                    "Nessuno strato aggiuntivo.",
                ),
            );
            return;
        }
        note(ui,l.t("Nach Übernahme unter Umweltdaten der Produkte die Kennwerte der Ergänzungen hinterlegen. Entfernen löst auch deren Zuordnung im Entwurf.","Dopo l’applicazione inserire gli indicatori delle integrazioni in Dati ambientali prodotti. La rimozione elimina anche la loro associazione nella bozza."),false);
        let mut delete = None;
        let old = x.clone();
        for (i, q) in x.extra.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                heading(
                    ui,
                    &format!("{}  ·  {}", i + 1, ui_name(&q.material.name, l)),
                );
                text(ui, &q.material.source);
                ui.horizontal(|ui| {
                    ui.label(l.t("Dicke", "Spessore"));
                    ui.add(
                        egui::DragValue::new(&mut q.mm)
                            .speed(0.1)
                            .max_decimals(3)
                            .range(0.1..=5000.)
                            .suffix(" mm"),
                    );
                    ui.label(opt(l, Some(q.mm * q.material.rho / 1000.), 3, "kg/m²"));
                });
                if row(
                    ui,
                    &format!("cladding-delete-{i}"),
                    "X",
                    l.t("Ergänzung entfernen", "Rimuovi integrazione"),
                ) {
                    delete = Some(i);
                }
            });
        }
        if let Some(i) = delete {
            let removed = x.extra.remove(i);
            let name = removed.id(key);
            if !x.extra.iter().any(|q| q.id(key) == name) {
                let field = format!("{id}/material/{name}");
                self.data.environment.remove(&field);
                self.data.audit.products.products.remove(&field);
            }
        }
        if x != old {
            self.store(key, x);
        }
    }
    pub(super) fn section(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: Boundary,
        id: &str,
        base: &Spec,
        result: Option<&Row>,
    ) {
        let key = b.key(id);
        let mut x = self.data.cladding.get(&key).cloned().unwrap_or_default();
        let code = b.code(id, &self.data).unwrap_or_default();
        let mut selected = code;
        let has_extra = !x.extra.is_empty();
        ComboBox::from_id_salt(("ventilated-type", &key))
            .selected_text(boundary::title(code, l))
            .width((ui.available_width() - 12.).max(40.))
            .show_ui(ui, |ui| {
                for &n in b.choices() {
                    if cl::films(n).is_none() {
                        continue;
                    }
                    ui.add_enabled_ui(!has_extra || cl::ventilated(n), |ui| {
                        ui.selectable_value(&mut selected, n, boundary::title(n, l));
                    });
                }
            });
        if selected != code {
            self.data.types.insert(key.clone(), selected);
            if !cl::ventilated(selected) {
                x.outside = 0;
                self.store(&key, x.clone());
            }
        }
        let ventilated = cl::ventilated(selected);
        if ventilated {
            text(ui,l.t("Von außen bis zur Belüftungsebene auswählen. Ergänzte Bekleidungen liegen immer außerhalb.","Selezionare dall’esterno fino allo strato ventilato. I rivestimenti aggiuntivi sono sempre esterni."));
            let title = |i: usize| {
                if i == 0 {
                    return l
                        .t(
                            "Alle Modellschichten thermisch aktiv",
                            "Tutti gli strati originali attivi",
                        )
                        .into();
                }
                let Some(layer) = base.part.layers.get(i - 1) else {
                    return l.t("Zuordnung prüfen", "Verificare assegnazione").into();
                };
                format!(
                    "{} {:02} · {}",
                    l.t("Nach Schicht", "Dopo lo strato"),
                    i,
                    ui_name(&base.materials[&layer.material].name, l)
                )
            };
            let old = x.outside;
            ComboBox::from_id_salt(("ventilated-outer", &key))
                .selected_text(title(old))
                .truncate()
                .width((ui.available_width() - 12.).max(40.))
                .show_ui(ui, |ui| {
                    for i in 0..base.part.layers.len() {
                        ui.selectable_value(&mut x.outside, i, title(i));
                    }
                });
            if old != x.outside {
                self.store(&key, x.clone());
            }
        } else {
            text(ui,l.t("Für eine Belüftungsebene den zugehörigen hinterlüfteten Bauteiltyp wählen.","Per indicare uno strato di ventilazione scegliere la relativa tipologia ventilata."));
        }
        if let Some(q) = result {
            let keys = (15..=26)
                .map(|i| format!("{}!BA{i}", q.sheet))
                .filter(|n| self.data.fields.contains_key(n))
                .collect::<Vec<_>>();
            if !keys.is_empty() {
                note(
                    ui,
                    &format!(
                        "{}   {}",
                        l.t("Manuelle Schichtmarkierung", "Caselle manuali"),
                        keys.join(", ")
                    ),
                    true,
                );
                if row(
                    ui,
                    "cladding-manual",
                    "History",
                    l.t(
                        "Manuelle Markierungen zurücksetzen",
                        "Azzera caselle manuali",
                    ),
                ) {
                    for k in keys {
                        self.data.fields.remove(&k);
                    }
                }
            }
        }
        heading(ui, l.t("Außen nach innen", "Dall’esterno all’interno"));
        let Ok(all) = x.whole(base, &key) else {
            note(
                ui,
                l.t(
                    "Schichtgrenze und Dicken kontrollieren.",
                    "Controllare il confine e gli spessori.",
                ),
                true,
            );
            return;
        };
        let mut energy = 0.;
        let mut outside = 0.;
        for (i, p) in all.part.layers.iter().enumerate() {
            let excluded = i < x.count();
            let extra = i < x.extra.len();
            if i == x.count() && ventilated {
                tag(ui, l.t("Belüftungsebene", "Strato ventilato"));
            }
            let mut title = ui_name(&all.materials[&p.material].name, l);
            if let Some(other) = &p.parallel {
                title.push_str(" + ");
                title.push_str(&ui_name(&all.materials[&other.material].name, l));
            }
            let no = if extra {
                format!("+{}", i + 1)
            } else {
                format!("{:02}", i + 1 - x.extra.len())
            };
            let scope = if excluded {
                l.t("Nur Bilanz", "Solo bilancio")
            } else {
                l.t("Thermisch", "Termico")
            };
            pair(
                ui,
                &format!("{no}   {title}"),
                format!("{} mm   ·   {scope}", l.num(p.mm, 2)),
            );
            if excluded {
                outside += p.mm;
            } else {
                energy += p.mm;
            }
        }
        heading(ui, l.t("Wärmedurchgang", "Trasmittanza"));
        pair(
            ui,
            l.t("Thermisch wirksame Dicke", "Spessore termico"),
            opt(l, Some(energy), 2, "mm"),
        );
        if outside > 0. {
            pair(
                ui,
                l.t("Außerhalb der Belüftung", "Oltre la ventilazione"),
                opt(l, Some(outside), 2, "mm"),
            );
        }
        if let Ok(active) = cl::effective(base, &self.data, &key, selected)
            && ventilated
        {
            let r = Resistance::from(&active);
            pair(
                ui,
                "Rsi / Rse",
                format!("{} / {} m²K/W", l.num(r.rsi, 2), l.num(r.rse, 2)),
            );
            pair(
                ui,
                "R′ / R″",
                format!("{} / {} m²K/W", l.num(r.upper, 4), l.num(r.lower, 4)),
            );
            pair(
                ui,
                l.t(
                    "U der Hülle und Stundenrechnung",
                    "U per involucro e calcolo orario",
                ),
                opt(l, Some(r.u), 5, "W/(m²K)"),
            );
        }
        if !self.changed()
            && let Some(q) = result
        {
            pair(ui, "ProCasaClima 1.3.7", opt(l, q.program, 3, "W/(m²K)"));
            if !q.check() {
                note(
                    ui,
                    l.t(
                        "Markierungen, Bauteiltyp und U-Wert kontrollieren.",
                        "Verificare caselle, tipologia e trasmittanza.",
                    ),
                    true,
                );
            }
        }
        if row(
            ui,
            "cladding-extras",
            "Layers",
            l.t(
                "Zusätzliche Verkleidungen und Folien",
                "Rivestimenti e membrane aggiuntivi",
            ),
        ) {
            self.tab = 2;
        }
    }
}
