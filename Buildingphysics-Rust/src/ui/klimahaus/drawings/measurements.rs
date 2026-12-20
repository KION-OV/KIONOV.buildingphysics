//! Inspect model lengths without changing the model or the Plan working copy.
use super::*;
use egui::{Sense, vec2};
use kh::annotations::chain;

#[derive(Default)]
pub(super) struct Inspection {
    active: Option<(String, String)>,
}

struct Group<'a> {
    floor: usize,
    side: &'a str,
    rows: Vec<&'a kh::Shape>,
}
impl<'a> Group<'a> {
    fn title(&self, l: Lang) -> String {
        if let Some((side, _, role)) = self.rows.first().and_then(|q| chain::identity(q))
            && role.starts_with("W-")
        {
            let name = if side == "width" {
                l.t("Breite", "Larghezza")
            } else {
                l.t("Höhe", "Altezza")
            };
            return format!("{role} · {name}");
        }
        match self.side {
            "bottom" => l.t("Unten", "In basso"),
            "top" => l.t("Oben", "In alto"),
            "left" => l.t("Links", "A sinistra"),
            "right" => l.t("Rechts", "A destra"),
            "width" => l.t("Gesamtbreite", "Larghezza totale"),
            "height" => l.t("Gesamthöhe", "Altezza totale"),
            "heights" => l.t("Höhen", "Altezze"),
            _ => return format!("{} {}", l.t("Geschoss", "Piano"), self.floor),
        }
        .into()
    }
    fn length(&self) -> f64 {
        self.rows.iter().map(|s| len(s)).sum()
    }
}
fn groups(sheet: &Sheet) -> Vec<Group<'_>> {
    let mut groups = Vec::<Group<'_>>::new();
    for s in &sheet.shapes {
        let Some((side, _, _)) = chain::identity(s) else {
            continue;
        };
        if let Some(group) = groups.last_mut()
            && (group.floor, group.side) == (s.floor, side)
        {
            group.rows.push(s);
        } else {
            groups.push(Group {
                floor: s.floor,
                side,
                rows: vec![s],
            });
        }
    }
    groups
}
fn len(s: &kh::Shape) -> f64 {
    s.points[0].v().distance(s.points[1].v())
}
fn measure(l: Lang, length: f64) -> String {
    n(l, length, chain::decimals(length), "m")
}
pub(super) fn opening(s: &kh::Shape) -> Option<&str> {
    chain::identity(s)
        .map(|p| p.2)
        .filter(|v| v.starts_with("F-") || v.starts_with("T-"))
}
fn caption(s: &kh::Shape, l: Lang) -> String {
    if let Some(id) = opening(s) {
        return id.into();
    }
    let Some((side, pos, role)) = chain::identity(s) else {
        return String::new();
    };
    if role.starts_with("W-") {
        return role.to_string();
    }
    if side == "width" || side == "height" {
        return l.t("Gesamtmaß", "Quota totale").into();
    }
    format!("{} {pos}", l.t("Abschnitt", "Tratto"))
}
pub(super) fn info(s: &kh::Shape, l: Lang) -> String {
    let v = len(s);
    let level = if matches!(chain::identity(s), Some(("level", _, _))) {
        format!("{} {}   ·   ", l.t("Geschoss", "Piano"), s.floor)
    } else {
        String::new()
    };
    format!(
        "{level}{}   ·   {}   ·   {} mm",
        caption(s, l),
        measure(l, v),
        l.num(
            1000. * v,
            usize::from((1000. * v - (1000. * v).round()).abs() > 1e-6)
        )
    )
}
impl Inspection {
    pub fn clear(&mut self) -> bool {
        self.active.take().is_some()
    }
    pub fn select(&mut self, sheet: &Sheet, s: &kh::Shape) {
        self.active = Some((sheet.code.clone(), s.key.clone()));
    }
    pub fn selected<'a>(&self, sheet: &'a Sheet) -> Option<&'a kh::Shape> {
        let (code, key) = self.active.as_ref()?;
        if code != &sheet.code {
            return None;
        }
        sheet
            .shapes
            .iter()
            .find(|s| s.layer == "KH-CHAIN" && &s.key == key)
    }

    pub fn show(&mut self, ui: &mut Ui, l: Lang, sheet: &Sheet) -> bool {
        let Some(selected) = self.selected(sheet) else {
            return false;
        };
        let groups = groups(sheet);
        let Some(index) = groups
            .iter()
            .position(|g| g.rows.iter().any(|s| s.key == selected.key))
        else {
            return false;
        };
        if action(
            ui,
            "kh-measures-back",
            l.t("Zurück zum Plan", "Torna alla tavola"),
            "back",
            false,
        ) {
            self.clear();
            return true;
        }
        ui.add_space(8.);
        heading(ui, l.t("Maßketten", "Catene di quote"));
        let mut next = index;
        ComboBox::from_id_salt(("kh-measures", &sheet.code))
            .width(ui.available_width())
            .height(224.)
            .selected_text(groups[index].title(l))
            .show_ui(ui, |ui| {
                for (i, g) in groups.iter().enumerate() {
                    ui.selectable_value(&mut next, i, g.title(l));
                }
            });
        let g = &groups[next];
        if next != index {
            self.select(sheet, g.rows[0]);
        }
        let current = self.selected(sheet).unwrap_or(selected);
        let (a, b) = (current.points[0].v(), current.points[1].v());
        let horizontal = (a.x - b.x).abs() > (a.y - b.y).abs();
        pair(
            ui,
            l.t("Länge der Maßkette", "Lunghezza totale"),
            measure(l, g.length()),
        );
        let start = g
            .rows
            .iter()
            .take_while(|r| r.key != current.key)
            .map(|s| len(s))
            .sum::<f64>();
        pair(ui, l.t("Beginn", "Inizio"), measure(l, start));
        pair(ui, l.t("Ende", "Fine"), measure(l, start + len(current)));
        text(
            ui,
            if horizontal {
                l.t("Von links nach rechts", "Da sinistra a destra")
            } else {
                l.t("Von unten nach oben", "Dal basso verso l’alto")
            },
        );
        ui.add_space(4.);
        for s in &g.rows {
            let name = caption(s, l);
            let value = measure(l, len(s));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            let hit = hit(
                ui,
                r,
                ("kh-measure", &sheet.code, &s.key),
                &format!("{name} · {value}"),
            );
            let on = current.key == s.key;
            let p = ui.painter();
            if on || hit.hovered() {
                p.rect_filled(r, 7, MINT);
            }
            if on {
                p.rect_filled(boxat(r.left(), r.top() + 5., 3., r.height() - 10.), 1, PET);
                icon(p, r.left_center() + vec2(16., 0.), "Check", 15., PET);
            }
            fit(
                p,
                boxat(
                    r.left() + 31.,
                    r.top(),
                    (r.width() - 132.).max(40.),
                    r.height(),
                ),
                &name,
                if on { bold(14.) } else { font(14.) },
                INK,
            );
            right(p, r.right() - 8., r.center().y, value, bold(14.), INK);
            if hit.clicked() {
                self.select(sheet, s);
                ui.ctx().request_repaint();
            }
        }
        true
    }
}
