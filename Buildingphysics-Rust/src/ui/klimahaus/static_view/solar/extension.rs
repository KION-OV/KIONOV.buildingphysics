use super::*;

struct Change {
    added: usize,
    turned: usize,
    kw: f64,
    required: f64,
}
pub(super) struct Offer {
    module: usize,
    rotate: bool,
    job: Option<Job<panel::Extension>>,
    last: Option<Change>,
}
impl Default for Offer {
    fn default() -> Self {
        Self {
            module: 0,
            rotate: true,
            job: None,
            last: None,
        }
    }
}
impl Draft {
    pub(super) fn poll_extension(&mut self, ui: &Ui) {
        if self.tab != 0 || self.dirty() {
            self.offer.job = None;
            return;
        }
        let Some(result) = poll(ui, &mut self.offer.job) else {
            return;
        };
        match result {
            Err(e) => self.error = e,
            Ok(q) => {
                self.offer.last = Some(Change {
                    added: q.added,
                    turned: q.turned,
                    kw: q.kw,
                    required: q.required,
                });
                self.index = q.first;
                self.data = q.survey;
                self.tab = 2;
                self.replace = false;
                self.preview = None;
                self.error.clear();
            }
        }
        ui.ctx().request_repaint();
    }

    pub(super) fn offer_extension(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        let Some(Ok(roof)) = self.roof.as_ref() else {
            return;
        };
        if b.layout.as_ref().is_none_or(|a| &a.roof != roof) {
            return;
        }
        let modules: Vec<_> = self
            .data
            .arrays
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                (0..b.limits.len()).any(|j| b.extension_count(&self.data, j, *index).is_some())
            })
            .map(|(index, m)| {
                (
                    index,
                    format!(
                        "PV-{:02}   ·   {} Wp",
                        index + 1,
                        l.num(m.peak_w.unwrap_or_default(), 2)
                    ),
                )
            })
            .collect();
        if modules.is_empty() {
            return;
        }
        if self.offer.job.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(l.t(
                    "Freie Dachfläche wird geprüft …",
                    "Verifica della superficie libera …",
                ));
            });
            return;
        }
        let selected = modules
            .iter()
            .find(|(i, _)| *i == self.offer.module)
            .unwrap_or(&modules[0]);
        self.offer.module = selected.0;
        if modules.len() > 1 {
            ComboBox::from_id_salt("solar-source-module")
                .selected_text(&selected.1)
                .width(ui.available_width() - 8.)
                .show_ui(ui, |ui| {
                    for (i, name) in &modules {
                        ui.selectable_value(&mut self.offer.module, *i, name);
                    }
                });
        }
        if roof.pitched() {
            ui.checkbox(
                &mut self.offer.rotate,
                l.t(
                    "Auch um 90° gedrehte Module prüfen",
                    "Valuta anche moduli ruotati di 90°",
                ),
            );
        }
        for (i, limit) in b.limits.iter().enumerate() {
            let Some(n) = b.extension_count(&self.data, i, self.offer.module) else {
                continue;
            };
            let target = limit.label();
            let title = match l {
                Lang::De => format!(
                    "{} für {target} einplanen",
                    if n == 1 {
                        "1 Modul".to_owned()
                    } else {
                        format!("{n} Module")
                    }
                ),
                Lang::It => format!(
                    "Prova {} per {target}",
                    if n == 1 {
                        "1 modulo".to_owned()
                    } else {
                        format!("{n} moduli")
                    }
                ),
            };
            if row(ui, &format!("solar-propose-{i}"), "Plus", &title) {
                let data = self.data.clone();
                let b = b.clone();
                let index = self.offer.module;
                let rotate = self.offer.rotate;
                self.error.clear();
                match work(move || b.extend(&data, i, index, rotate)) {
                    Ok(job) => self.offer.job = Some(job),
                    Err(msg) => self.error = msg,
                }
                ui.ctx().request_repaint();
                break;
            }
        }
    }

    pub(super) fn extension_note(&self, ui: &mut Ui, l: Lang) {
        let Some(x) = &self.offer.last else {
            return;
        };
        let peak = l.num(x.kw, 3);
        let target = l.num(x.required, 6);
        let (n, rot) = (x.added, x.turned);
        let change = match (l, n, rot) {
            (Lang::De, 1, 0) => "1 neues Modul.".to_owned(),
            (Lang::De, 1, _) => "1 neues Modul, um 90° gedreht.".to_owned(),
            (Lang::De, _, 0) => format!("{n} neue Module."),
            (Lang::De, _, _) => format!("{n} neue Module, davon {rot} um 90° gedreht."),
            (Lang::It, 1, 0) => "1 nuovo modulo.".to_owned(),
            (Lang::It, 1, _) => "1 nuovo modulo ruotato di 90°.".to_owned(),
            (Lang::It, _, 0) => format!("{n} nuovi moduli."),
            (Lang::It, _, 1) => format!("{n} nuovi moduli, di cui 1 ruotato di 90°."),
            (Lang::It, _, _) => format!("{n} nuovi moduli, di cui {rot} ruotati di 90°."),
        };
        let label = match l {
            Lang::De => format!(
                "Entwurf mit {peak} kWp für mindestens {target} kWp. {change} Montage, Kosten und Belege prüfen. Die bisherige Belegung bleibt erhalten."
            ),
            Lang::It => format!(
                "Bozza con {peak} kWp per un minimo di {target} kWp. {change} Verificare montaggio, costi e documenti. La disposizione precedente resta invariata."
            ),
        };
        note(ui, &label, false);
    }
}
impl Offer {
    pub(super) fn clear_notice(&mut self) {
        self.last = None;
    }
}
