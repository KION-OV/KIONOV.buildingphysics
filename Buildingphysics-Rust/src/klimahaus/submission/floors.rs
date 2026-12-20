use super::*;
use geometry::{decks, gross, isometric, plan};
use layout::{MARGIN, SPAN};
use paper::{Box2, Sketch};

/// Each portion is kept at its true length, including offsets and returns.
/// The ordering is by orientation and distance along the facade plane.
fn walls(inv: &Inventory, floor: usize) -> Sketch {
    let mut groups = Vec::new();
    let mut start = 0.;
    let mut high = 0f64;
    let mut sum = 0.;
    for f in &inv.facets {
        let Some(w) = f.shapes.first().filter(|s| s.floor == floor) else {
            continue;
        };
        let Some(b) = Box2::bounds(f.shapes.iter().flat_map(|s| s.points.iter().map(|p| p.v())))
        else {
            continue;
        };
        let a = inv
            .surfaces
            .iter()
            .find(|r| r.floor == floor && r.source == w.key && r.id == w.label)
            .and_then(|r| r.azimuth)
            .map_or(-1., |a| a.rem_euclid(360.));
        let group = (a * 100.).round() as i32;
        sum += b.w;
        high = high.max(b.h);
        groups.push((group, b, f));
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.x.total_cmp(&b.1.x)));
    let mut best = f64::INFINITY;
    let mut lengths = vec![];
    // Try several line lengths. Spacing between groups preserves the
    // individual extents when disconnected parts have the same direction.
    let splits = |target: f64| {
        let mut spans = vec![];
        let (mut width, mut begin, mut prev) = (0., 0usize, None);
        for (i, (a, b, _)) in groups.iter().enumerate() {
            let gap = if Some(*a) == prev { 0.12 } else { 0.75 };
            if width > 0. && width + gap + b.w > target {
                spans.push((begin, i, width));
                begin = i;
                width = 0.;
            }
            width += if width > 0. { gap } else { 0. };
            width += b.w;
            prev = Some(*a);
        }
        if width > 0. {
            spans.push((begin, groups.len(), width));
        }
        spans
    };
    for rows in 1..=groups.len().min(24) {
        let t = (sum + groups.len() as f64 * 0.4) / rows as f64;
        for extra in [0., 1., 2., 4., 8.] {
            let spans = splits(t + extra);
            let w = spans.iter().map(|s| s.2).fold(0., f64::max);
            let h = (high + 2.35) * spans.len() as f64;
            let need = (w / 150.).max(h / 78.);
            if need < best {
                best = need;
                lengths = spans;
            }
        }
    }
    let mut drawing = Sketch::default();
    let mut colours = BTreeMap::new();
    for (begin, end, width) in lengths {
        let mut left = -width * 0.5;
        let mut prev = None;
        for &(angle, b, f) in &groups[begin..end] {
            let i = colours.len();
            let index = *colours.entry(angle).or_insert(i);
            if let Some(last) = prev {
                left += if last == angle { 0.12 } else { 0.75 };
            }
            let delta = DVec2::new(left - b.x, start - b.y);
            for s in &f.shapes {
                let (ink, fill) = match s.layer {
                    "KH-WINDOW" => (Ink::Sky, Ink::Glass),
                    "KH-DOOR" => (Ink::Clay, Ink::Cold),
                    _ => (Ink::Secondary, Ink::family(index)),
                };
                let points = s
                    .points
                    .iter()
                    .map(|p| (p.v() + delta).into())
                    .collect::<Vec<_>>();
                drawing.path(&s.key, s.layer, points, s.closed, ink, Some(fill), 0.23);
                let pos = if s.layer == "KH-WALL" {
                    DVec2::new(left + b.w * 0.5, start + b.h + 0.58)
                } else {
                    s.anchor.v() + delta
                };
                drawing.tag(&s.key, pos.into(), &s.label, Ink::Main);
            }
            left += b.w;
            prev = Some(angle);
        }
        start -= high + 2.35;
    }
    drawing
}

pub(super) const ROW_H: f64 = 121.;
const XS: [f64; 6] = [MARGIN, 124., 214., 315., 418., WIDTH - MARGIN];
pub(super) struct Row<'a> {
    floor: &'a Floor,
    volume: &'a volume::Sheet,
    q: &'a Quantities,
    sketches: [Sketch; 5],
    decks: Vec<Deck>,
    views: usize,
}
fn panel(i: usize, y: f64) -> Box2 {
    Box2::new(XS[i] + 3., y + 18., XS[i + 1] - XS[i] - 6., 79.)
}

fn count(l: Lang, n: usize, one: (&str, &str), many: (&str, &str)) -> String {
    format!("{n} {}", l.pair(if n == 1 { one } else { many }))
}

fn wall_note(l: Lang, level: usize, sheets: usize) -> String {
    if sheets == 0 {
        return l
            .t("Keine Detailblätter", "Nessuna tavola di dettaglio")
            .into();
    }
    let quantity = count(
        l,
        sheets,
        ("Detailblatt", "tavola di dettaglio"),
        ("Detailblätter", "tavole di dettaglio"),
    );
    let legend = l.t(
        "F  Fenster     T  Türen     W  Wände",
        "F  Finestre     T  Porte     W  Pareti",
    );
    format!("KH-06-{level}   ·   {quantity}   ·   {legend}")
}

impl<'a> Row<'a> {
    pub(super) fn new(inv: &'a Inventory, docs: &'a Sheets, index: usize, l: Lang) -> Self {
        let f = &docs.floors[index];
        let v = &docs.volumes[index];
        let (drawing, decks) = decks(inv, v, &docs.shell.rows);
        Self {
            floor: f,
            volume: v,
            q: &inv.floors[&f.floor],
            sketches: [
                plan(inv, f.floor, l),
                gross(inv, f),
                isometric(v),
                drawing,
                walls(inv, f.floor),
            ],
            decks,
            views: docs.pages.iter().filter(|p| p.floor == f.floor).count(),
        }
    }
    pub(super) fn need(&self) -> f64 {
        self.sketches
            .iter()
            .enumerate()
            .map(|(i, s)| s.need(panel(i, 0.)))
            .fold(0., f64::max)
    }
    pub(super) fn place(self, page: &mut Page, y: f64, l: Lang) {
        let f = self.floor;
        let level = f.floor;
        page.floors.push(level);
        let unmapped = self
            .decks
            .iter()
            .filter(|d| matches!(d.basis, Basis::Unlocated | Basis::Partial))
            .count();
        let net = self
            .decks
            .iter()
            .filter(|d| d.basis == Basis::Interior)
            .count();
        page.decks.extend(self.decks);
        let q = self.q;
        let v = self.volume;
        let m2 = |n: f64| format!("{} m²", l.num(n, 2));
        let m3 = |n: f64| format!("{} m³", l.num(n, 2));
        let reduction = f.deductions.iter().map(|d| d.m2).sum::<f64>();
        let openings = q.windows_m2 + q.doors_m2;
        let headings = [
            format!(
                "{} {level}   /   {}",
                l.t("Geschoss", "Piano"),
                l.t("Grundriss", "Pianta")
            ),
            l.t("Bruttogeschossfläche", "Superficie lorda").to_owned(),
            l.t("Bruttovolumen", "Volume lordo").to_owned(),
            l.t("Decken und Dach", "Solai e tetto").to_owned(),
            l.t(
                "Wände und Öffnungen  /  Abwicklung",
                "Pareti e aperture  /  Sviluppo",
            )
            .to_owned(),
        ];
        let details = [
            format!(
                "{} {}   ·   {} {}",
                l.t("Netto", "Netta"),
                m2(q.net_m2),
                l.t("Hülle", "Involucro"),
                m2(q.surface())
            ),
            m2(f.model_m2),
            m3(v.model_m3),
            m2(q.horizontal_m2),
            format!(
                "{} {}   +   {} {}   =   {}",
                l.t("Opak", "Opaco"),
                m2(q.opaque_m2),
                l.t("Öffnungen", "Aperture"),
                m2(openings),
                m2(q.wall_m2)
            ),
        ];
        let hints = [
            format!(
                "KH-02-{level}   ·   {}",
                l.t("Maße und Öffnungskennungen", "Quote e sigle aperture")
            ),
            if reduction > 1e-8 {
                format!(
                    "{}   ·   {} {}",
                    f.code,
                    l.t("Abzug", "Detrazione"),
                    m2(reduction)
                )
            } else {
                format!(
                    "{}   ·   {}",
                    f.code,
                    count(
                        l,
                        f.pieces.len(),
                        ("Teilfläche", "parte"),
                        ("Teilflächen", "parti")
                    )
                )
            },
            format!(
                "{}   ·   {}",
                v.code,
                count(
                    l,
                    v.parts.len(),
                    ("Teilkörper", "volume"),
                    ("Teilkörper", "volumi")
                )
            ),
            if net > 0 {
                format!(
                    "{}   ·   {} {}   ·   {} {}",
                    v.code,
                    net,
                    l.t("nach Innenmaß", "con misura netta"),
                    unmapped,
                    l.t("offen", "da definire")
                )
            } else if unmapped > 0 {
                format!(
                    "{}   ·   {} {}",
                    v.code,
                    unmapped,
                    l.t("ohne Lagebezug", "senza contorno")
                )
            } else {
                format!(
                    "{}   ·   {}",
                    v.code,
                    count(
                        l,
                        v.decks.len(),
                        ("Fläche", "superficie"),
                        ("Flächen", "superfici")
                    )
                )
            },
            wall_note(l, level, self.views),
        ];
        if unmapped > 0 {
            page.notice("decks");
        }
        if !v.equal || !f.equal {
            page.notice("amounts");
        }
        if !f.grid_complete {
            page.notice("dimensions");
        }
        page.rect(Box2::new(XS[0], y, SPAN, ROW_H - 3.), Ink::Rule, None, 0.2);
        page.rect(
            Box2::new(XS[0], y, SPAN, 13.),
            Ink::Soft,
            Some(Ink::Soft),
            0.,
        );
        for (i, s) in self.sketches.into_iter().enumerate() {
            let x = XS[i];
            let w = XS[i + 1] - x;
            let key = format!("floor/{level}/{i}");
            let target = match i {
                0 => Some(format!("KH-02-{level}")),
                1 => Some(f.code.clone()),
                2 | 3 if !v.shapes.is_empty() => Some(v.code.clone()),
                4 if self.views > 0 => Some(format!("KH-06-{level}")),
                _ => None,
            };
            if let Some(code) = target {
                page.link(Box2::new(x, y, w, ROW_H - 3.), &code, &headings[i]);
            }
            if i > 0 {
                page.line(
                    DVec2::new(x, y),
                    DVec2::new(x, y + ROW_H - 3.),
                    Ink::Rule,
                    0.18,
                );
            }
            page.label(
                &key,
                x + 4.,
                y + 6.6,
                w - 8.,
                3.55,
                &headings[i],
                if i == 0 { Ink::Accent } else { Ink::Main },
                true,
                false,
                true,
            );
            if s.paths.is_empty() {
                let empty = if i == 3 && v.decks.is_empty() {
                    l.t("Keine Außenfläche", "Nessuna superficie disperdente")
                } else {
                    page.notice("outline");
                    l.t("Kontur prüfen", "Verificare il contorno")
                };
                page.label(
                    &key,
                    x + w / 2.,
                    y + 56.,
                    w - 8.,
                    3.,
                    empty,
                    Ink::Secondary,
                    false,
                    true,
                    true,
                );
            } else {
                s.place(page, panel(i, y));
            }
            page.label(
                &key,
                x + 4.,
                y + 103.,
                w - 8.,
                3.85,
                &details[i],
                Ink::Main,
                true,
                false,
                true,
            );
            page.label(
                &key,
                x + 4.,
                y + 111.3,
                w - 8.,
                2.8,
                &hints[i],
                if i == 3 && unmapped > 0 {
                    Ink::Clay
                } else {
                    Ink::Secondary
                },
                false,
                false,
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legend_uses_the_actual_number_of_detail_sheets() {
        for (l, none, one, many) in [
            (
                Lang::De,
                "Keine Detailblätter",
                "1 Detailblatt",
                "2 Detailblätter",
            ),
            (
                Lang::It,
                "Nessuna tavola di dettaglio",
                "1 tavola di dettaglio",
                "2 tavole di dettaglio",
            ),
        ] {
            assert_eq!(wall_note(l, 4, 0), none);
            for (n, expected) in [(1, one), (2, many)] {
                let note = wall_note(l, 4, n);
                assert!(
                    note.starts_with(&format!("KH-06-4   ·   {expected}   ·   ")),
                    "{note}"
                );
            }
        }
    }
}
