//! Physical thicknesses and normalized parallel fractions. The fraction
//! blocks do not assert a regular stud width, spacing or thermal equivalence.
use super::*;
use crate::library::components::Kind;
const ROWS: usize = 14;

#[derive(Serialize)]
pub(crate) struct Panel {
    pub index: usize,
    pub product: String,
    /// Zero-based range of layers on this page, end exclusive.
    pub start: usize,
    pub end: usize,
    /// Bounds of the drawn section in paper coordinates, upper left in mm.
    pub rect_mm: [f64; 4],
}

fn parts(obj: &Component) -> Vec<(usize, usize)> {
    let mut list = vec![];
    let mut pos = 0;
    while pos < obj.courses.len() {
        let mut end = pos;
        let mut rows = 0;
        for course in &obj.courses[pos..] {
            if end > pos && rows + course.paths.len() > ROWS {
                break;
            }
            rows += course.paths.len();
            end += 1;
        }
        list.push((pos, end));
        pos = end;
    }
    list
}

fn scale(obj: &Component) -> usize {
    let max = if obj.kind.wall() { 152. } else { 90. };
    [5, 10, 20, 25, 50, 100]
        .into_iter()
        .find(|k| obj.normal_mm <= max * (*k as f64))
        .unwrap_or(100)
}

fn name(s: &str, l: Lang) -> String {
    let value = s.split_once(" / ").map(|(de, it)| l.t(de, it)).unwrap_or(s);
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn color(i: usize, path: usize) -> Ink {
    if path > 0 {
        return Ink::Gold;
    }
    [Ink::Light, Ink::Sea, Ink::Cold, Ink::Glass, Ink::Soft][i % 5]
}

fn caption(
    p: &mut Page,
    key: &str,
    x: f64,
    y: f64,
    w: f64,
    value: impl Into<String>,
    ink: Ink,
    bold: bool,
) {
    p.label(key, x, y, w, 3.15, value, ink, bold, false, true);
}

fn table(page: &mut Page, l: Lang, obj: &Component, top: f64, start: usize, end: usize) {
    let key = &obj.product;
    let x = 199.;
    let widths = [
        (x, 19.),
        (x + 22., 144.),
        (x + 169., 34.),
        (x + 206., 30.),
        (x + 239., 33.),
        (x + 275., 43.),
        (x + 321., 52.),
    ];
    let headings = [
        l.t("Nr.", "N."),
        l.t("Material", "Materiale"),
        l.t("Anteil %", "Quota %"),
        "mm",
        "kg/m³",
        "m³",
        l.t("kg · Modell", "kg · modello"),
    ];
    let base = top + 20.;
    for ((x, w), t) in widths.into_iter().zip(headings) {
        caption(page, key, x, base, w, t, Ink::Secondary, true);
    }
    page.line(
        DVec2::new(x, base + 4.),
        DVec2::new(575., base + 4.),
        Ink::Rule,
        0.22,
    );
    let mut y = base + 9.35;
    for (j, course) in obj.courses.iter().enumerate().take(end).skip(start) {
        for (i, p) in course.paths.iter().enumerate() {
            let id = obj.code(course.number, i);
            let number = if course.paths.len() > 1 {
                format!("{:02}{}", course.number, if i == 0 { "a" } else { "b" })
            } else {
                format!("{:02}", course.number)
            };
            page.rect(
                Box2::new(x, y - 1.6, 3.2, 3.2),
                Ink::Rule,
                Some(color(j, i)),
                0.13,
            );
            let values = [
                number,
                format!("{}  ·  {}", p.material, name(&p.name, l)),
                l.num(p.fraction * 100., 2),
                l.num(course.mm, 2),
                l.num(p.density_kg_m3, 1),
                l.num(p.volume_m3, 4),
                l.num(p.model_kg, 2),
            ];
            for (ix, ((x, w), v)) in widths.into_iter().zip(values).enumerate() {
                let dx = if ix == 0 { 5. } else { 0. };
                caption(
                    page,
                    &id,
                    x + dx,
                    y,
                    w - dx,
                    v,
                    if ix == 0 { Ink::Accent } else { Ink::Main },
                    ix == 0,
                );
            }
            y += 8.;
        }
    }
}

fn section(page: &mut Page, obj: &Component, y: f64, l: Lang) -> [f64; 4] {
    let centre = DVec2::new(102., y + 79.);
    let k = page.scale as f64;
    let wall = obj.kind.wall();
    let reverse = obj.kind == Kind::Floor;
    let thick = obj.normal_mm / k;
    let (w, h) = if wall { (thick, 85.) } else { (125., thick) };
    let b = Box2::new(centre.x - w / 2., centre.y - h / 2., w, h);
    let (first, last) = match obj.kind {
        Kind::Wall => (l.t("Außen", "Esterno"), l.t("Innen", "Interno")),
        Kind::Partition => ("A", "B"),
        Kind::Slab => (l.t("Oben", "Sopra"), l.t("Unten", "Sotto")),
        Kind::Floor => (l.t("Erdreich", "Terreno"), l.t("Innen", "Interno")),
        _ => (l.t("Außen", "Esterno"), l.t("Innen", "Interno")),
    };
    let direction = if wall {
        l.t("von links", "da sinistra")
    } else if reverse {
        l.t("von unten", "dal basso")
    } else {
        l.t("von oben", "dall’alto")
    };
    let key = &obj.product;
    page.label(
        key,
        centre.x,
        y + 20.,
        166.,
        3.2,
        format!(
            "{first} – {last}  ({direction})    /    {} mm",
            l.num(obj.normal_mm, 2)
        ),
        Ink::Secondary,
        true,
        true,
        true,
    );
    let n = obj.courses.len();
    let mut offset = 0.;
    for (i, c) in obj.courses.iter().enumerate() {
        let depth = c.mm / k;
        let mut fraction = 0.;
        let hook = if reverse { h - offset - depth } else { offset };
        for (j, path) in c.paths.iter().enumerate() {
            let area = if wall {
                Box2::new(b.x + offset, b.y + h * fraction, depth, h * path.fraction)
            } else {
                Box2::new(b.x + w * fraction, b.y + hook, w * path.fraction, depth)
            };
            page.paths.push(paper::PathItem {
                key: obj.code(c.number, j),
                layer: "KH-CORE",
                ink: Ink::Main,
                fill: Some(color(i, j)),
                stroke: 0.14,
                points: area.corners(),
                closed: true,
            });
            fraction += path.fraction;
        }
        let t = (i as f64 + 0.5) / (n as f64);
        let (a, d, tag) = if wall {
            let x = centre.x + (t - 0.5) * 155.;
            (
                DVec2::new(b.x + offset + depth / 2., b.y + b.h),
                DVec2::new(x, y + 135.),
                DVec2::new(x, y + 139.),
            )
        } else {
            let y = centre.y + (if reverse { 0.5 - t } else { t - 0.5 }) * 112.;
            (
                DVec2::new(b.x + w, b.y + hook + depth / 2.),
                DVec2::new(180., y),
                DVec2::new(185., y),
            )
        };
        let id = obj.code(c.number, 0);
        page.paths.push(paper::PathItem {
            key: id.clone(),
            layer: "KH-LEADER",
            ink: Ink::Secondary,
            fill: None,
            stroke: 0.13,
            points: vec![a.into(), d.into()],
            closed: false,
        });
        page.label(
            &id,
            tag.x,
            tag.y,
            if wall { (152. / n as f64).min(9.) } else { 10. },
            2.45,
            format!("{:02}", c.number),
            Ink::Main,
            true,
            true,
            true,
        );
        offset += depth;
    }
    [b.x, b.y, b.w, b.h]
}

// Preserve complete parallel groups at page breaks. The physical section is
// repeated unchanged next to each extract of a long schedule.
/// Use a remaining half sheet for an index. For multi-page assemblies the
/// reference points to the first group of layers, regardless of scale.
fn index(
    p: &mut Page,
    schedule: &Schedule,
    panels: &[(usize, usize, usize)],
    first: usize,
    l: Lang,
) {
    const LIMIT: usize = 12;
    let key = "register";
    p.rect(Box2::new(12., 214., 570., 161.), Ink::Rule, None, 0.2);
    p.rect(
        Box2::new(12., 214., 570., 12.),
        Ink::Soft,
        Some(Ink::Soft),
        0.,
    );
    p.label(
        key,
        17.,
        220.,
        340.,
        4.1,
        l.t("Bauteilverzeichnis", "Elenco delle strutture"),
        Ink::Accent,
        true,
        false,
        true,
    );
    let count = schedule.components.len();
    let status = if count > LIMIT {
        format!(
            "{} 1–{LIMIT} / {count}   ·   Bauteilpositionen.csv",
            l.t("Auszug", "Estratto")
        )
    } else {
        format!("{}  {count}", l.t("Aufbauten", "Stratigrafie"))
    };
    caption(p, key, 402., 220., 171., status, Ink::Secondary, true);
    let columns = [
        (18., 43.),
        (65., 52.),
        (121., 76.),
        (202., 193.),
        (402., 51.),
        (458., 45.),
        (508., 65.),
    ];
    let headings = [
        l.t("Erstes Blatt", "Prima tavola"),
        l.t("Kennung", "Codice"),
        l.t("Bauteil", "Elemento"),
        l.t("Aufbau", "Stratigrafia"),
        l.t("Positionen", "Posizioni"),
        l.t("Dicke mm", "Spessore mm"),
        l.t("Modellfläche m²", "Area di modello m²"),
    ];
    for ((x, w), t) in columns.into_iter().zip(headings) {
        caption(p, key, x, 234., w, t, Ink::Secondary, true);
    }
    p.line(
        DVec2::new(18., 238.),
        DVec2::new(575., 238.),
        Ink::Rule,
        0.22,
    );
    for (row, (i, (ix, _, _))) in panels
        .iter()
        .enumerate()
        .filter(|(_, (_, start, _))| *start == 0)
        .take(LIMIT)
        .enumerate()
    {
        let c = &schedule.components[*ix];
        let y = 244. + (row as f64) * 9.4;
        let values = [
            format!("KH-00-{:02}", first + i / 2 + 1),
            c.product.replace('@', " · v"),
            c.kind.name(l == Lang::It).to_string(),
            name(&c.name, l),
            c.positions.len().to_string(),
            l.num(c.normal_mm, 2),
            l.num(c.area_m2, 2),
        ];
        for (j, ((x, w), v)) in columns.into_iter().zip(values).enumerate() {
            caption(
                p,
                &c.product,
                x,
                y,
                w,
                v,
                if j < 2 { Ink::Accent } else { Ink::Main },
                j < 2,
            );
        }
        p.line(
            DVec2::new(18., y + 4.7),
            DVec2::new(575., y + 4.7),
            Ink::Rule,
            0.12,
        );
    }
    caption(p,key,18.,365.,555.,l.t("Modellflächen aus den Raumpositionen ohne Fenster und Türen. Innenwände und Zwischendecken zählen je Position einmal.",
      "Superfici dalle posizioni dei locali, escluse finestre e porte. Le pareti interne e i solai intermedi si contano una volta per posizione."),Ink::Secondary,false);
}

pub(in crate::klimahaus::submission) fn sheets(
    pages: &mut Vec<Page>,
    schedule: &Schedule,
    l: Lang,
) {
    let mut panels = vec![];
    for (ix, c) in schedule.components.iter().enumerate() {
        for (start, end) in parts(c) {
            panels.push((ix, start, end));
        }
    }
    let first = pages.len();
    for pair in panels.chunks(2) {
        let denominator = pair
            .iter()
            .map(|(i, _, _)| scale(&schedule.components[*i]))
            .max()
            .unwrap_or(5);
        let mut p = Page::new(pages.len(), denominator);
        for (row, &(i, start, end)) in pair.iter().enumerate() {
            let obj = &schedule.components[i];
            let y = 48. + 166. * row as f64;
            let key = &obj.product;
            p.rect(Box2::new(12., y, 570., 161.), Ink::Rule, None, 0.2);
            p.rect(Box2::new(12., y, 570., 12.), Ink::Soft, Some(Ink::Soft), 0.);
            p.label(
                key,
                17.,
                y + 6.,
                173.,
                4.1,
                format!(
                    "{}   /   {}",
                    obj.kind.name(l == Lang::It),
                    obj.product.replace('@', " · v")
                ),
                Ink::Accent,
                true,
                false,
                true,
            );
            p.label(
                key,
                199.,
                y + 6.,
                254.,
                4.,
                name(&obj.name, l),
                Ink::Main,
                true,
                false,
                true,
            );
            p.label(
                key,
                463.,
                y + 6.,
                112.,
                3.55,
                format!(
                    "{}   {}–{}   /   {}",
                    l.t("Schichten", "Strati"),
                    start + 1,
                    end,
                    obj.courses.len()
                ),
                Ink::Main,
                true,
                false,
                true,
            );
            p.line(
                DVec2::new(193., y + 15.),
                DVec2::new(193., y + 144.),
                Ink::Rule,
                0.15,
            );
            let section_mm = section(&mut p, obj, y, l);
            table(&mut p, l, obj, y, start, end);
            p.line(
                DVec2::new(18., y + 146.),
                DVec2::new(575., y + 146.),
                Ink::Rule,
                0.14,
            );
            let levels = obj
                .positions
                .iter()
                .map(|v| v.floor)
                .collect::<BTreeSet<_>>();
            let level_text = levels
                .iter()
                .take(6)
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let levels = format!("{level_text}{}", if levels.len() > 6 { " …" } else { "" });
            let details = format!(
                "{}   {}    /    {}   {}    /    {}   {} m²",
                l.t("Geschosse", "Piani"),
                levels,
                l.t("Positionen", "Posizioni"),
                obj.positions.len(),
                l.t("Modellfläche", "Superficie del modello"),
                l.num(obj.area_m2, 2)
            );
            caption(&mut p, key, 18., y + 153., 263., details, Ink::Accent, true);
            let positions = if obj.kind.wall() {
                let ids = obj
                    .positions
                    .iter()
                    .map(|s| s.key.as_str())
                    .take(10)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{}{}",
                    ids,
                    if obj.positions.len() > 10 { " …" } else { "" }
                )
            } else {
                l.t(
                    "Zuordnung je Raum in Bauteilpositionen.csv",
                    "Associazione per locale in Bauteilpositionen.csv",
                )
                .into()
            };
            caption(
                &mut p,
                key,
                293.,
                y + 153.,
                281.,
                positions,
                Ink::Secondary,
                false,
            );
            p.components.push(Panel {
                index: i,
                product: obj.product.clone(),
                start,
                end,
                rect_mm: section_mm,
            });
        }
        if pair.len() == 1 {
            index(&mut p, schedule, &panels, first, l);
        }
        let code = p.code.clone();
        let n = schedule.unassigned.len();
        if n > 0 {
            p.notice("unassigned");
            caption(
                &mut p,
                &code,
                12.,
                379.,
                570.,
                format!(
                    "{} · {n}   /   Bauteilpositionen.csv",
                    l.t(
                        "Positionen ohne geprüften Schichtaufbau",
                        "Posizioni senza stratigrafia verificata"
                    )
                ),
                Ink::Clay,
                true,
            );
        } else {
            caption(&mut p,&code,12.,379.,570.,
                l.t("Schichtdicken maßstäblich. Parallelanteile schematisch, ohne Vorgabe für das Achsmaß. Positionen und Materialquellen in den CSV-Dateien.",
                    "Spessori in scala. Quote parallele schematiche senza indicazione di interasse. Posizioni e fonti dei materiali nei file CSV."),Ink::Secondary,false);
        }
        caption(&mut p,&code,12.,388.,570.,
           l.t("Massen aller Schichten aus Modellflächen und Rohdichten. Zulässige Holzanteile und Baustoffnachweise im CO₂-Tool Wood gesondert prüfen.",
               "Masse di tutti gli strati da superfici e densità di modello. Verificare a parte le quote di legno ammissibili e i documenti nel CO₂-Tool Wood."),Ink::Clay,true);
        pages.push(p);
    }
    if schedule.components.is_empty() {
        for page in pages.iter_mut().filter(|p| !p.timber.is_empty()) {
            page.notice("unassigned");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(n: usize) -> Component {
        let path = || Constituent {
            material: "MA".into(),
            name: "".into(),
            source: "".into(),
            fraction: 0.5,
            density_kg_m3: 450.,
            volume_m3: 0.05,
            model_kg: 22.5,
        };
        let courses = (1..=n)
            .map(|number| Course {
                number,
                mm: 10.,
                paths: vec![path(), path()],
            })
            .collect();
        Component {
            product: "GD01@1".into(),
            name: "".into(),
            kind: Kind::Slab,
            positions: vec![],
            area_m2: 10.,
            normal_mm: 10. * n as f64,
            courses,
        }
    }

    #[test]
    fn table_does_not_split_parallel_paths() {
        let mut deck = deck(32);
        deck.courses[0].paths.pop();
        assert_eq!(
            parts(&deck),
            vec![(0, 7), (7, 14), (14, 21), (21, 28), (28, 32)]
        );
        let list = Schedule {
            components: vec![deck],
            unassigned: vec![],
        };
        let mut pages = vec![];
        sheets(&mut pages, &list, Lang::De);
        assert_eq!(pages.len(), 3);
        let last = &pages[2];
        assert_eq!(last.components[0].start, 28);
        assert!(last.name(Lang::De).contains("29–32"));
        assert!(
            last.captions
                .iter()
                .any(|v| v.text == "KH-00-01" && v.key == "GD01@1")
        );
        assert_eq!(
            last.paths.iter().filter(|v| v.layer == "KH-CORE").count(),
            63
        );
        assert_eq!(scale(&list.components[0]), 5);
    }

    #[test]
    fn dimension_choice_and_register_keep_revisions() {
        let mut second = deck(3);
        second.product = "GD01@2".into();
        second.normal_mm = 450.01;
        assert_eq!(scale(&second), 10);
        second.normal_mm = 450.;
        assert_eq!(scale(&second), 5);
        let list = Schedule {
            components: vec![deck(6), second],
            unassigned: vec![],
        };
        let mut pages = vec![];
        sheets(&mut pages, &list, Lang::It);
        assert_eq!(pages.len(), 1);
        let page = &pages[0];
        assert!(page.captions.iter().all(|v| v.key != "register"));
        assert!(page.captions.iter().any(|v| v.text.contains("GD01 · v2")));
        assert!(page.captions.iter().any(|v| v.text.contains("GD01 · v1")));
    }
    #[test]
    fn material_text_stays_literal_in_schedules() {
        for s in ["=1+2", "\tDDE", "   -3", " @field", "+15", "\r42", "\ntext"] {
            assert_eq!(text(s), format!("'{s}"));
        }
        for s in ["Gipsfaser", "GD01@2", "Holz / legno", "12-01"] {
            assert_eq!(text(s), s);
        }
    }
}
