//! Drafts belong to one study variant. Switching use must not turn hotel
//! occupancy into a daily number of meals or hospital beds into showers.
use super::*;
use kh::usage::{ACTIVITY, Kind, cell};

type Edits = BTreeMap<String, String>;
#[derive(Default)]
pub(super) struct Panel {
    pub(super) open: bool,
    edited: Edits,
    invalid: std::collections::BTreeSet<String>,
    previous: BTreeMap<usize, (kh::Fields, Edits, std::collections::BTreeSet<String>)>,
}

fn keys() -> impl Iterator<Item = String> {
    std::iter::once(ACTIVITY.to_string())
        .chain((1..=12).flat_map(|m| [cell(m, false), cell(m, true)]))
}

fn empty(fields: &kh::Fields, key: &str) -> bool {
    matches!(fields.get(key), None | Some(Input::Blank))
}

fn display(value: f64) -> String {
    format!("{value:.8}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

pub(super) fn code(fields: &kh::Fields, base: &kh::Fields) -> usize {
    let k = object("I6");
    fields
        .get(&k)
        .or_else(|| base.get(&k))
        .and_then(Input::number)
        .unwrap_or_default() as usize
}

impl Panel {
    pub(super) fn valid(&self) -> bool {
        self.invalid.is_empty()
    }
    pub(super) fn switch(&mut self, fields: &mut kh::Fields, old: usize, new: usize) {
        if old == new {
            return;
        }
        let mut saved = kh::Fields::new();
        for key in keys() {
            if let Some(v) = fields.remove(&key) {
                saved.insert(key, v);
            }
        }
        self.previous.insert(
            old,
            (
                saved,
                std::mem::take(&mut self.edited),
                std::mem::take(&mut self.invalid),
            ),
        );
        if let Some((saved, edit, bad)) = self.previous.remove(&new) {
            fields.extend(saved);
            self.edited = edit;
            self.invalid = bad;
        }
        self.open = false;
    }

    pub(super) fn changed_kind(&self) -> bool {
        self.previous
            .values()
            .any(|(values, _, bad)| !values.is_empty() || !bad.is_empty())
    }

    fn set(&mut self, fields: &mut kh::Fields, kind: Kind, m: usize, factor: bool, text: String) {
        let key = cell(m, factor);
        self.invalid.remove(&key);
        let s = text.trim();
        if s.is_empty() {
            fields.remove(&key);
        } else if let Some(v) = s
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .map(|x| x / if factor { kind.scale() } else { 1. })
            .filter(|x| kind.valid(factor, *x))
        {
            fields.insert(key.clone(), v.into());
        } else {
            self.invalid.insert(key.clone());
        }
        self.edited.insert(key, text);
    }

    fn fill(&mut self, fields: &mut kh::Fields, kind: Kind) {
        for factor in [false, true] {
            if factor && !kind.has_second() {
                continue;
            }
            let src = cell(1, factor);
            let Some(v) = fields
                .get(&src)
                .and_then(Input::number)
                .filter(|x| kind.valid(factor, *x))
            else {
                continue;
            };
            if self.invalid.contains(&src) {
                continue;
            }
            for m in 2..=12 {
                let target = cell(m, factor);
                if empty(fields, &target) && !self.invalid.contains(&target) {
                    self.edited.remove(&target);
                    fields.insert(target, v.into());
                }
            }
        }
    }

    fn entry(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        fields: &mut kh::Fields,
        kind: Kind,
        m: usize,
        factor: bool,
        width: f32,
    ) {
        let key = cell(m, factor);
        let v = fields.get(&key);
        let mut raw = self.edited.get(&key).cloned().unwrap_or_else(|| match v {
            None | Some(Input::Blank) => String::new(),
            Some(Input::Number(x)) => display(*x * if factor { kind.scale() } else { 1. }),
            Some(i) => i.display(),
        });
        let bad = self.invalid.contains(&key);
        let label = if factor {
            kind.second(l).unwrap_or_default()
        } else {
            kind.first(l)
        };
        let response = ui.add_sized(
            [width, 24.],
            egui::TextEdit::singleline(&mut raw)
                .id_salt(("usage", kind.code(), m, factor))
                .desired_width(width)
                .char_limit(20)
                .text_color(if bad { WARN } else { INK })
                .hint_text("–"),
        );
        if response.changed() {
            self.set(fields, kind, m, factor, raw)
        }
        response.on_hover_text(format!("{label} · {key}"));
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        kind: Kind,
        draft: &mut Settings,
        current: Option<&Run>,
    ) {
        let fields = &mut draft.fields;
        let mut choice = fields
            .get(ACTIVITY)
            .and_then(Input::number)
            .unwrap_or_default() as usize;
        let old = choice;
        ComboBox::from_id_salt(("kh-use-type", kind.code()))
            .width((ui.available_width() - 12.).max(60.))
            .truncate()
            .selected_text(kind.label(choice, l))
            .show_ui(ui, |ui| {
                for n in kind.activities() {
                    ui.selectable_value(&mut choice, n, kind.label(n, l));
                }
            });
        if old != choice {
            fields.insert(ACTIVITY.into(), choice.into());
        }
        text(ui, kind.hint(l));
        let profile = current
            .and_then(|r| r.result.usage.as_ref())
            .filter(|p| p.kind == kind && p.activity == Some(choice) && p.complete());
        if let Some(p) = profile {
            pair(
                ui,
                l.t("Warmwasser im Jahr", "ACS annua"),
                n(l, p.hot_water.unwrap_or_default(), 2, "kWh"),
            );
        }
        let names = match l {
            Lang::De => [
                "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
            ],
            Lang::It => [
                "Gen", "Feb", "Mar", "Apr", "Mag", "Giu", "Lug", "Ago", "Set", "Ott", "Nov", "Dic",
            ],
        };
        let columns = if kind.has_second() { 2. } else { 1. };
        let complete = |fields: &kh::Fields, m: usize| {
            !empty(fields, &cell(m, false))
                && (!kind.has_second() || !empty(fields, &cell(m, true)))
        };
        let gaps = (1..=12).filter(|&m| !complete(fields, m)).count();
        if gaps > 0 && complete(fields, 1) && self.valid() {
            if row(
                ui,
                "kh-usage-fill",
                "Copy",
                l.t(
                    "Januar in leere Felder kopieren",
                    "Copia gennaio nei campi vuoti",
                ),
            ) {
                self.fill(fields, kind);
            }
        }
        ui.add_space(4.);
        let two = ui.available_width() >= 463.;
        let mut table = |ui: &mut Ui, start: usize, count: usize| {
            let narrow = ui.available_width() < 316.;
            let width = ((ui.available_width() - 134.) / columns).clamp(44., 190.);
            ui.spacing_mut().interact_size.y = 24.;
            egui::Grid::new(("kh-months", kind.code(), start))
                .min_col_width(28.)
                .spacing(egui::vec2(6., 4.))
                .striped(true)
                .show(ui, |ui| {
                    text(ui, l.t("Mon.", "Mese"));
                    text(
                        ui,
                        if narrow && kind == Kind::Catering {
                            l.t("Gäste", "Ospiti")
                        } else {
                            kind.first(l)
                        },
                    );
                    if let Some(second) = kind.second(l) {
                        text(
                            ui,
                            if narrow {
                                if kind == Kind::Hotel {
                                    "%"
                                } else {
                                    l.t("Mahlz.", "Pasti")
                                }
                            } else {
                                second
                            },
                        );
                    }
                    text(ui, "kWh");
                    ui.end_row();
                    for (i, name) in names.into_iter().enumerate().skip(start).take(count) {
                        text(ui, name);
                        self.entry(ui, l, fields, kind, i + 1, false, width);
                        if kind.has_second() {
                            self.entry(ui, l, fields, kind, i + 1, true, width);
                        }
                        let heat = profile
                            .and_then(|p| p.months.get(i))
                            .and_then(|row| row.hot_water);
                        let label = heat.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into());
                        text(ui, &label);
                        ui.end_row();
                    }
                });
        };
        if two {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 18.;
                ui.columns(2, |cols| {
                    table(&mut cols[0], 0, 6);
                    table(&mut cols[1], 6, 6);
                });
            });
        } else {
            table(ui, 0, 12);
        }
        ui.add_space(6.);
        if !self.valid() {
            note(
                ui,
                if kind == Kind::Hotel {
                    l.t(
                        "Betten ab 0 und Belegung von 0 bis 100 % angeben.",
                        "Inserire letti da 0 e occupazione tra 0 e 100 %.",
                    )
                } else {
                    l.t("Zahlen ab 0 eingeben.", "Inserire numeri da 0 in su.")
                },
                true,
            );
        } else if gaps > 0 || choice == 0 {
            note(ui,l.t("Nutzung wählen und alle Monate ausfüllen. Leere Felder bleiben offen.","Scegliere l’attività e compilare tutti i mesi. I campi vuoti rimangono aperti."),true);
        } else if profile.is_none() {
            text(
                ui,
                l.t(
                    "Die Werte in kWh erscheinen nach der Berechnung.",
                    "I valori in kWh appaiono dopo il calcolo.",
                ),
            );
        }
        text(
            ui,
            l.t(
                "Die Wasserbilanz für Nature wird getrennt erfasst.",
                "Il bilancio idrico Nature richiede dati separati.",
            ),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotel_and_catering_keep_separate_months_and_unfinished_edits() {
        let mut f = kh::Fields::new();
        let mut u = Panel::default();
        for (m, factor, text) in [
            (1, false, "12"),
            (1, true, "82,5"),
            (4, true, "0"),
            (5, true, "101"),
        ] {
            u.set(&mut f, Kind::Hotel, m, factor, text.into());
        }
        f.insert(ACTIVITY.into(), 3usize.into());
        assert!(!u.valid());
        u.switch(&mut f, 6, 11);
        assert!(u.valid());
        assert!(f.is_empty());
        u.set(&mut f, Kind::Catering, 1, true, "1,5".into());
        u.switch(&mut f, 11, 6);
        assert!(!u.valid());
        assert_eq!(f[ACTIVITY].number(), Some(3.));
        u.set(&mut f, Kind::Hotel, 5, true, String::new());
        assert!(u.valid());
        u.fill(&mut f, Kind::Hotel);
        assert_eq!(f[&cell(1, true)].number(), Some(0.825));
        assert_eq!(f[&cell(4, false)].number(), Some(12.));
        assert_eq!(f[&cell(4, true)].number(), Some(0.));
        assert_eq!(f[&cell(5, true)].number(), Some(0.825));
        u.switch(&mut f, 6, 1);
        assert!(f.is_empty());
        u.switch(&mut f, 1, 11);
        assert_eq!(f[&cell(1, true)].number(), Some(1.5));
        assert!(!f.contains_key(ACTIVITY));
    }
}
