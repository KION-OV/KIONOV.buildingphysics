use super::*;
use floors::{ROW_H, Row};
use geometry::view;

pub(super) fn scale(need: f64) -> usize {
    [
        50, 75, 100, 125, 150, 200, 250, 300, 400, 500, 750, 1000, 1500, 2000, 2500, 5000,
    ]
    .into_iter()
    .find(|&v| v as f64 >= need)
    .unwrap_or_else(|| (need / 1000.).ceil() as usize * 1000)
}

// At 1:250 the 558 mm overview spans 139.50 m. The A1 print window in
// KIONOV.plan is 703 mm at 1:200. Reflow the panels on A2, never the model.
pub(super) const MARGIN: f64 = 18.;
pub(super) const SPAN: f64 = WIDTH - 2. * MARGIN;

fn margin(page: &Page) -> f64 {
    if page.floors.is_empty() && page.views.is_empty() {
        12.
    } else {
        MARGIN
    }
}

fn header(set: &Set, page: &mut Page, l: Lang, idx: usize, count: usize) {
    let code = page.code.clone();
    let top = |x, y| DVec2::new(x, y);
    let left = margin(page);
    page.line(top(left, 8.), top(WIDTH - left, 8.), Ink::Accent, 0.75);
    let status = if !set.exterior {
        l.t(
            "Modellkontur · Außenmaße fehlen",
            "Contorno del modello · mancano le misure esterne",
        )
    } else if !set.confirmed {
        l.t(
            "Außenmaße · Bezug prüfen",
            "Misure esterne · verificare il riferimento",
        )
    } else {
        l.t(
            "Außenmaße im Projekt bestätigt",
            "Misure esterne confermate nel progetto",
        )
    };
    let north = match set.north_deg {
        Some(n) => format!(
            "{}  {}°{}",
            l.t("Nordwinkel", "Angolo nord"),
            l.num(n, 1),
            if set.north_assumed {
                l.t(" angenommen", " ipotizzato")
            } else {
                ""
            }
        ),
        None => l.t("Nordrichtung offen", "Nord da definire").into(),
    };
    page.label(
        &code,
        left,
        15.,
        274. - left,
        3.2,
        format!(
            "{code}     /     {}    {}/{}     /     A2     /     1 : {}",
            l.t("BLATT", "TAVOLA"),
            idx + 1,
            count,
            page.scale
        ),
        Ink::Accent,
        true,
        false,
        true,
    );
    page.label(
        &code,
        left,
        24.5,
        274. - left,
        6.6,
        if page.phase.is_some() {
            l.t("Rot-Gelb-Plan  ·  Bauphasen", "Tavola comparativa  ·  Fasi")
        } else if !page.components.is_empty() {
            l.t("Holzbau  ·  Schichtaufbauten", "Legno  ·  Stratigrafie")
        } else if page.timber.is_empty() {
            l.t(
                "Einreichplan  ·  Gebäudehülle",
                "Tavola di progetto  ·  Involucro",
            )
        } else {
            l.t("Holzbau  ·  Anlage 11", "Legno  ·  Allegato 11")
        },
        Ink::Main,
        true,
        false,
        true,
    );
    page.label(
        &code,
        left,
        33.4,
        274. - left,
        3.65,
        format!(
            "{}   /   {} {}   /   {} {}",
            set.name,
            l.t("Variante", "Variante"),
            set.variant,
            l.t("Stand", "Rev."),
            set.revision
        ),
        Ink::Main,
        true,
        false,
        true,
    );
    page.label(
        &code,
        left,
        41.,
        274. - left,
        3.2,
        format!("{status}     /     {north}"),
        if set.confirmed {
            Ink::Secondary
        } else {
            Ink::Clay
        },
        false,
        false,
        true,
    );
    let n = |q: f64, unit: &str| format!("{} {unit}", l.num(q, 2));
    let metrics = [
        (
            l.t("Bruttogeschossfläche", "Superficie lorda"),
            n(set.area_m2, "m²"),
            l.t("Beheizte Geschosse", "Piani riscaldati").to_owned(),
        ),
        (
            l.t("Bruttovolumen", "Volume lordo"),
            n(set.volume_m3, "m³"),
            l.t("Beheiztes Volumen", "Volume riscaldato").to_owned(),
        ),
        (
            l.t("Wärmeübertragende Hülle", "Superficie disperdente"),
            n(set.envelope_m2, "m²"),
            format!(
                "{}  +  {}",
                n(set.vertical_m2, "m²"),
                n(set.horizontal_m2, "m²")
            ),
        ),
    ];
    for (i, (title, value, detail)) in metrics.into_iter().enumerate() {
        let x = 282. + (WIDTH - left - 282.) / 3. * i as f64;
        page.line(top(x, 14.), top(x, 43.), Ink::Rule, 0.22);
        page.label(
            &code,
            x + 7.,
            17.2,
            89.,
            3.45,
            title,
            Ink::Secondary,
            true,
            false,
            true,
        );
        page.label(
            &code,
            x + 7.,
            28.1,
            89.,
            7.65,
            value,
            Ink::Accent,
            true,
            false,
            true,
        );
        page.label(
            &code,
            x + 7.,
            39.,
            89.,
            3.15,
            detail,
            Ink::Secondary,
            false,
            false,
            false,
        );
    }
}

fn footer(page: &mut Page, set: &Set, l: Lang) {
    let code = page.code.clone();
    let left = margin(page);
    page.line(
        DVec2::new(left, 396.),
        DVec2::new(WIDTH - left, 396.),
        Ink::Rule,
        0.28,
    );
    let quality = if !page.notices.is_empty() {
        let list = page
            .notices
            .iter()
            .map(|n| match n.as_str() {
                "labels" => l.t("Beschriftungen", "Sigle"),
                "amounts" => l.t("Mengen", "Quantità"),
                "decks" => l.t("Lage der Decken", "Posizione solai"),
                "dimensions" => l.t("Maße", "Quote"),
                "unassigned" => l.t("Bauteilzuordnungen", "Associazione degli elementi"),
                "levels" => l.t("Geschosszuordnung", "Classificazione dei piani"),
                "timber-area" => l.t("Bezugsfläche", "Superficie di riferimento"),
                "view" => l.t("Ansicht nicht darstellbar", "Vista non rappresentabile"),
                _ => l.t("Kontur", "Contorno"),
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{}  ·  {list}",
            if page.timber.is_empty() && page.components.is_empty() {
                l.t("Im Einzelblatt prüfen", "Verificare nelle singole tavole")
            } else {
                l.t("Zu prüfen", "Da verificare")
            }
        )
    } else if page.phase.is_some() {
        l.t(
            "Wände und Öffnungen  ·  Mengenabgleich in Bauphasen/Bilanz.json",
            "Pareti e fori  ·  Riscontro quantità in Bauphasen/Bilanz.json",
        )
        .into()
    } else if !page.components.is_empty() {
        l.t(
            "Mengen je Material in Bauteilschichten.csv",
            "Quantità per materiale in Bauteilschichten.csv",
        )
        .into()
    } else {
        l.t(
            "Maßketten und Rechenwege in den Einzelblättern",
            "Quote e calcoli nelle tavole di dettaglio",
        )
        .into()
    };
    page.label(
        &code,
        left,
        402.7,
        260. - left,
        3.15,
        quality,
        if page.notices.is_empty() {
            Ink::Secondary
        } else {
            Ink::Clay
        },
        true,
        false,
        true,
    );
    page.label(
        &code,
        left,
        409.,
        260. - left,
        2.8,
        if page.phase.is_some(){
            l.t("Druck bei 100 %   /   Wandmengen auf der Achse, ohne Öffnungen und ohne Eckkorrektur", "Stampa al 100 %   /   Pareti in asse, al netto dei fori e senza correzioni d’angolo")
        }else if !page.components.is_empty(){
            l.t("Druck bei 100 %   /   Dicke in mm   /   Anteile schematisch","Stampa al 100 %   /   Spessori in mm   /   Quote schematiche")
        }else if page.timber.is_empty(){
        l.t(
            "Längen in m   /   Dachflächen in der Neigung   /   Volumen axonometrisch",
            "Lunghezze in m   /   Falde in pendenza   /   Volumi in assonometria",
        )}else{
            l.t("Druck bei 100 %   /   1 m entspricht 10 mm   /   Maße im Einzelblatt", "Stampa al 100 %   /   1 m corrisponde a 10 mm   /   Quote nella tavola di dettaglio")
        },
        Ink::Secondary,
        false,
        false,
        false,
    );
    page.label(
        &code,
        267.,
        402.7,
        163.,
        3.1,
        l.t(
            "Arbeitsstand · kein formeller Nachweis",
            "Bozza · documento non convalidato",
        ),
        Ink::Clay,
        true,
        false,
        true,
    );
    page.label(
        &code,
        267.,
        409.,
        163.,
        2.75,
        format!(
            "KIONOV.buildingphysics   /   {}   /   {}",
            set.project,
            set.model.chars().take(12).collect::<String>()
        ),
        Ink::Secondary,
        false,
        false,
        false,
    );
    let (w, scale_label) = if page.components.is_empty() {
        let m = (30. * page.scale as f64 / 1000.).round().max(1.);
        (m * 1000. / page.scale as f64, format!("{m:.0} m"))
    } else {
        (20., format!("{} mm", 20 * page.scale))
    };
    let x = 536. - w;
    for i in 0..4 {
        page.rect(
            Box2::new(x + w * i as f64 / 4., 402., w / 4., 2.25),
            Ink::Main,
            Some(if i % 2 == 0 { Ink::Main } else { Ink::Paper }),
            0.17,
        );
    }
    page.label(&code, x, 408., 9., 2.6, "0", Ink::Main, false, true, true);
    page.label(
        &code,
        536.,
        408.,
        22.,
        2.6,
        scale_label,
        Ink::Main,
        false,
        true,
        true,
    );
    page.label(
        &code,
        548.,
        403.5,
        WIDTH - left - 548.,
        3.2,
        if page.scale > 200 {
            format!("A2   1 : {}", page.scale)
        } else {
            format!("1 : {}", page.scale)
        },
        Ink::Main,
        true,
        false,
        true,
    );
}

pub(super) fn view_title(s: &views::View, inv: &Inventory, l: Lang) -> String {
    if let Some(a) = s.plan_angle_deg {
        let bearing = (a - inv.north_deg.unwrap_or(0.)).rem_euclid(360.);
        let names = if l == Lang::De {
            ["N", "NO", "O", "SO", "S", "SW", "W", "NW"]
        } else {
            ["N", "NE", "E", "SE", "S", "SO", "O", "NO"]
        };
        let dir = if inv.north_deg.is_some() {
            names[(bearing / 45.).round() as usize % 8]
        } else {
            l.t("Plan", "Pianta")
        };
        format!(
            "{}  {dir}   /   {}°",
            l.t("Fassade", "Facciata"),
            l.num(bearing, 1)
        )
    } else {
        let id = s.code.rsplit('-').next().unwrap_or("A");
        format!("{} {id} – {id}", l.t("Schnitt", "Sezione"))
    }
}
struct Elevation<'a> {
    sheet: &'a views::View,
    data: Sketch,
    frame: Box2,
}
impl Elevation<'_> {
    fn panel(&self) -> Box2 {
        Box2::new(
            self.frame.x + 3.,
            self.frame.y + 13.,
            self.frame.w - 6.,
            self.frame.h - 24.,
        )
    }
    fn place(self, page: &mut Page, inv: &Inventory, l: Lang) {
        let s = self.sheet;
        page.views.push(s.code.clone());
        let title = view_title(s, inv, l);
        let b = self.frame;
        page.link(b, &s.code, &title);
        let x = b.centre().x;
        page.rect(b, Ink::Rule, None, 0.18);
        page.label(
            &s.code,
            x,
            b.y + 6.6,
            b.w - 5.,
            3.25,
            title,
            Ink::Main,
            true,
            true,
            true,
        );
        page.label(
            &s.code,
            x,
            b.y + b.h - 5.3,
            b.w - 5.,
            2.85,
            &s.code,
            Ink::Secondary,
            false,
            true,
            true,
        );
        let panel = self.panel();
        self.data.place(page, panel);
    }
}

fn panels(
    views: &[views::View],
    cols: usize,
    y: f64,
    mut need: f64,
) -> (usize, Vec<Elevation<'_>>) {
    let height = (393. - y) / (views.len().div_ceil(cols).max(1) as f64);
    let mut panels = vec![];
    for (i, s) in views.iter().enumerate() {
        let row = i / cols;
        let w = SPAN / (views.len() - row * cols).min(cols) as f64;
        let frame = Box2::new(
            MARGIN + i.rem_euclid(cols) as f64 * w,
            y + row as f64 * height,
            w,
            height - 2.,
        );
        let e = Elevation {
            sheet: s,
            data: view(s),
            frame,
        };
        need = need.max(e.data.need(e.panel()));
        panels.push(e);
    }

    (scale(need), panels)
}

// A narrow return wall need not take as much space as a whole facade.
// Keep at least 52 mm for each title and check *both* axes after reflow.
fn redistribute(panels: &mut [Elevation<'_>], cols: usize, denominator: usize) -> bool {
    for row in panels.chunks_mut(cols) {
        let minimum = row
            .iter()
            .map(|item| {
                let span = item.data.bounds().map_or(0., |b| b.w);
                (10. + span * 1000. / denominator as f64).max(52.)
            })
            .collect::<Vec<_>>();
        let spare = (SPAN - minimum.iter().sum::<f64>()) / row.len() as f64;
        if spare < 0. {
            return false;
        }
        let mut x = MARGIN;
        for (item, width) in row.iter_mut().zip(minimum) {
            item.frame.x = x;
            item.frame.w = width + spare;
            x += item.frame.w;
            if item.data.need(item.panel()) > denominator as f64 + 1e-8 {
                return false;
            }
        }
    }
    true
}

const MAX_COLUMNS: usize = 10;
fn arrange(
    remaining: &[views::View],
    cols: usize,
    bands: usize,
    y: f64,
    need: f64,
) -> (usize, Vec<Elevation<'_>>) {
    let count = (cols * bands).min(remaining.len());
    let base = panels(&remaining[..count], cols, y, need);
    if remaining.len() > count && remaining.len() <= MAX_COLUMNS * bands {
        let width = remaining.len().div_ceil(bands);
        let mut fit = panels(remaining, width, y, need);
        // Fit the last few facades on this sheet only if the original
        // drawing scale can be retained. Do not shrink the floor plans.
        if fit.0 <= base.0 {
            return fit;
        }
        if redistribute(&mut fit.1, width, base.0) {
            return (base.0, fit.1);
        }
    }
    base
}

pub(super) fn pages(
    inv: &Inventory,
    docs: &Sheets,
    set: &Set,
    l: Lang,
    sheets: &[nature::Sheet],
) -> Vec<Page> {
    let mut list = vec![];
    let mut start = 0usize;
    let mut first_view = 0usize;
    while start < docs.floors.len() || first_view < inv.views.len() {
        let end = (start + 2).min(docs.floors.len());
        let rows = (start..end)
            .map(|i| Row::new(inv, docs, i, l))
            .collect::<Vec<_>>();
        let need = rows.iter().map(Row::need).fold(0., f64::max);
        let y = 48. + ROW_H * rows.len() as f64;
        let (cols, bands) = match rows.len() {
            2 => (7, 1),
            1 => (4, 2),
            _ => (3, 3),
        };
        let remaining = &inv.views[first_view..];
        let (denominator, panels) = if remaining.is_empty() && !rows.is_empty() {
            // Retain a cut at the foot of every subsequent pair of floors.
            panels(&inv.views[..inv.views.len().min(cols)], cols, y, need)
        } else {
            arrange(remaining, cols, bands, y, need)
        };
        first_view += panels.len().min(remaining.len());
        let mut page = Page::new(list.len(), denominator);
        for (i, row) in rows.into_iter().enumerate() {
            row.place(&mut page, 48. + ROW_H * i as f64, l);
        }
        for item in panels {
            item.place(&mut page, inv, l);
        }
        list.push(page);
        start = end;
    }
    if let Some(data) = &set.timber {
        timber::pages(&mut list, inv, docs, data, l);
    }
    if let Some(schedule) = &set.constructions {
        components::sheets(&mut list, schedule, l);
    }
    phases::append(&mut list, sheets, l);
    let count = list.len();
    for (index, page) in list.iter_mut().enumerate() {
        header(set, page, l, index, count);
        footer(page, set, l);
    }
    list
}
