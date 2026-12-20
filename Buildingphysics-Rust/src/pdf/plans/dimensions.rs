//! Project the same measures as DXF and Plan. The drawing numbers and the
//! ledger both come from endpoint distances in model coordinates.
use super::*;
use crate::klimahaus::{Shape, annotations::chain};

pub(super) fn label(b: &mut Book, l: Lang, s: &Shape, (x, y): (f32, f32)) -> (f32, f32, f32) {
    let len = s.points[0].v().distance(s.points[1].v());
    let name = if matches!(s.layer, "KH-SIZE" | "KH-CHAIN") {
        l.num(len, chain::decimals(len))
    } else {
        s.label.clone()
    };
    let size = if s.layer == "KH-CHAIN" { 7.25 } else { 8. };
    let width = b.fonts[1].measure(&name, size);
    if s.layer == "KH-CHAIN" {
        b.rect(
            x - width / 2. - 0.8,
            y - size * 0.57,
            width + 1.6,
            size * 1.14,
            "1 1 1",
        );
    }
    b.text(
        x - width / 2.,
        y + size / 3.,
        &name,
        size,
        1,
        if s.layer == "KH-CUT" { PET } else { DARK },
        width + 2.,
    );
    (x - width / 2. - 2., y, width + 4.)
}

pub(super) fn notes(b: &mut Book, l: Lang, rows: &[&Shape]) {
    let mut groups = std::collections::BTreeMap::new();
    for s in rows {
        if let Some((key, _, _)) = chain::identity(s) {
            groups
                .entry((s.floor, key))
                .or_insert_with(Vec::new)
                .push(*s);
        }
    }
    if groups.is_empty() {
        return;
    }
    b.para(
        l.t(
            "Maßketten in m. Waagrecht von links nach rechts, senkrecht von unten nach oben.",
            "Quote in m. Orizzontali da sinistra a destra, verticali dal basso verso l’alto.",
        ),
        SLATE,
    );
    if groups.keys().any(|(_, key)| *key == "level") {
        b.para(
            l.t(
                "G bezeichnet das Geschoss der jeweiligen Maßkette.",
                "P indica il piano a cui si riferisce la catena di quote.",
            ),
            SLATE,
        );
    }
    for ((floor, code), values) in groups {
        if !values.iter().any(|v| v.label.is_empty()) {
            continue;
        }
        let side = match code {
            "bottom" => l.t("unten", "in basso"),
            "top" => l.t("oben", "in alto"),
            "left" => l.t("links", "a sinistra"),
            "right" => l.t("rechts", "a destra"),
            "level" => l.t("Breiten", "Larghezze"),
            "heights" => l.t("Höhen", "Altezze"),
            _ => code,
        };
        let measures = values
            .iter()
            .map(|s| {
                let len = s.points[0].v().distance(s.points[1].v());
                let v = l.num(len, chain::decimals(len));
                match chain::identity(s) {
                    Some((_, _, role)) if role.starts_with("F-") || role.starts_with("T-") => {
                        format!("{role} ({v})")
                    }
                    _ => v,
                }
            })
            .collect::<Vec<_>>()
            .join(" + ");
        let prefix = if code == "heights" {
            String::new()
        } else {
            format!("{} {floor} · ", l.t("Geschoss", "Piano"))
        };
        b.para(&format!("{prefix}{side} · {measures}"), DARK);
    }
}

/// At most four rows fit below the elevation at this plotted scale. On
/// taller buildings repeat the same measured view with the next floors.
/// Only the vertical offset of the row is different in the PDF.
pub(super) struct Panel<'a> {
    pub view: &'a crate::klimahaus::views::View,
    pub number: usize,
    pub count: usize,
    common: Vec<&'a Shape>,
    floors: Vec<(usize, Vec<&'a Shape>)>,
}

pub(super) fn panels(view: &crate::klimahaus::views::View) -> Vec<Panel<'_>> {
    let mut floors = std::collections::BTreeMap::new();
    let mut common = vec![];
    for s in view.shapes.iter().filter(|s| s.annotation()) {
        if s.key.contains("/chain/level/") {
            floors.entry(s.floor).or_insert_with(Vec::new).push(s);
        } else {
            common.push(s);
        }
    }
    let rows = floors.into_iter().collect::<Vec<_>>();
    let count = rows.len().div_ceil(4).max(1);
    (0..count)
        .map(|i| Panel {
            view,
            number: i + 1,
            count,
            common: common.clone(),
            floors: rows[4 * i..rows.len().min(4 * i + 4)]
                .iter()
                .rev()
                .cloned()
                .collect(),
        })
        .collect()
}
impl<'a> Panel<'a> {
    pub fn lines(
        &self,
        b: &mut Book,
        l: Lang,
        lo: DVec2,
        xy: impl Fn(Pt) -> (f32, f32),
    ) -> Vec<&'a Shape> {
        let mut rows = vec![];
        let mut print = |b: &mut Book, row: &[&'a Shape], dy: f32| {
            let pos = |p| {
                let (x, y) = xy(p);
                (x, y + dy)
            };
            for s in row {
                let width = if s.layer == "KH-MARK" { 0.4 } else { 0.55 };
                line(b, pos(s.points[0]), pos(s.points[1]), width, SLATE);
            }
            for &s in row.iter().filter(|s| s.layer == "KH-CHAIN") {
                if !s.label.is_empty() {
                    label(b, l, s, pos(s.anchor));
                }
                rows.push(s);
            }
        };
        print(b, &self.common, 0.);
        let (left, bottom) = xy(lo.into());
        for (i, (floor, row)) in self.floors.iter().enumerate() {
            let Some(first) = row.iter().find(|q| q.layer == "KH-CHAIN") else {
                continue;
            };
            let y = bottom + (chain::elevation::BASE + chain::elevation::STEP * i as f64) as f32;
            b.text(
                left - 43.,
                y + 2.5,
                &format!("{} {floor}", l.t("G", "P")),
                7.5,
                1,
                PET,
                36.,
            );
            print(b, row, y - xy(first.points[0]).1);
        }
        rows
    }
}
