//! A2 comparison drawings. Reuse the exact KH-22/23 model (including
//! projected openings) and its quantity ledger. No phase is inferred here.
use super::*;
use nature::{Sheet, Subject};
use phase::Stage;

const ROWS: usize = 22;
const NOTES: usize = 7;

#[derive(Serialize)]
pub(crate) struct Panel {
    pub code: String,
    pub floor: usize,
    pub title: String,
    pub legend: String,
    pub world_m: [f64; 4],
    pub body_mm: [f64; 4],
    pub start: usize,
    pub end: usize,
    pub total: usize,
    pub notes: Vec<String>,
}

fn frame(b: Box2) -> [f64; 4] {
    [b.x, b.y, b.w, b.h]
}

// Source IDs can run over several lines. Keep all of them across pages
// instead of shrinking the proof references to an illegible size.
fn wrap(lines: &[String]) -> Vec<String> {
    let mut out = vec![];
    for s in lines {
        let mut line = String::new();
        for word in s.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > 87 {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

fn sketch(sheet: &Sheet) -> Sketch {
    let mut drawing = Sketch::default();
    for sh in &sheet.shapes {
        let wall = sh.closed && sh.key.contains("/W-");
        let (ink, fill, stroke) = match sh.layer {
            "KH-KEEP" => (Ink::Keep, None, if sh.closed { 0.29 } else { 0.60 }),
            "KH-DEMO" => (
                Ink::Remove,
                wall.then_some(Ink::RemoveFill),
                if sh.closed { 0.50 } else { 0.80 },
            ),
            "KH-NEW" => (
                Ink::Build,
                wall.then_some(Ink::BuildFill),
                if sh.closed { 0.38 } else { 0.65 },
            ),
            _ => (Ink::Secondary, None, 0.35),
        };
        drawing.shape(sh, ink, fill, stroke);
        drawing.tag(&sh.key, sh.anchor, &sh.label, Ink::Main);
    }
    drawing
}

fn legend(p: &mut Page, code: &str, l: Lang) {
    for (i, (stage, ink)) in [
        (Stage::Keep, Ink::Keep),
        (Stage::Remove, Ink::Remove),
        (Stage::Build, Ink::Build),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 390. + i as f64 * 64.;
        p.line(DVec2::new(x, 54.), DVec2::new(x + 10., 54.), ink, 2.1);
        p.label(
            code,
            x + 13.,
            54.,
            49.,
            3.8,
            format!("{}  {}", stage.prefix(l), stage.name(l)),
            Ink::Main,
            true,
            false,
            true,
        );
    }
}

fn line(p: &mut Page, key: &str, row: &[String; 5], y: f64, head: bool) {
    let mut x = 390.;
    for (i, w) in [36., 31., 45., 40., 40.].into_iter().enumerate() {
        let number = i >= 3;
        p.label(
            key,
            x + if number { w / 2. } else { 2. },
            y,
            w - 4.,
            if head { 3.15 } else { 3.35 },
            &row[i],
            if head { Ink::Secondary } else { Ink::Main },
            head || i == 0,
            number,
            true,
        );
        x += w;
    }
}

fn table(p: &mut Page, sheet: &Sheet, panel: &Panel, l: Lang) {
    let code = &sheet.code;
    legend(p, code, l);
    if panel.start < panel.end {
        let label = if sheet.subject == Subject::Phases {
            l.t(
                "Öffnungen und betroffene Wände",
                "Fori e pareti interessate",
            )
        } else {
            l.t("Positionen der Wand", "Posizioni della parete")
        };
        p.label(
            code,
            390.,
            71.,
            135.,
            4.3,
            label,
            Ink::Main,
            true,
            false,
            true,
        );
        p.label(
            code,
            530.,
            71.,
            52.,
            3.4,
            format!("{}–{}  /  {}", panel.start + 1, panel.end, panel.total),
            Ink::Accent,
            true,
            false,
            true,
        );
        p.rect(
            Box2::new(390., 80., 192., 10.),
            Ink::Soft,
            Some(Ink::Soft),
            0.,
        );
        line(p, code, &sheet.header, 85., true);
        for (i, row) in sheet.rows[panel.start..panel.end].iter().enumerate() {
            let y = 95. + 10. * i as f64;
            let key = format!("{code}/{}", row[0]);
            line(p, &key, row, y, false);
            p.line(
                DVec2::new(390., y + 5.),
                DVec2::new(582., y + 5.),
                Ink::Rule,
                0.14,
            );
        }
    }
    if !panel.notes.is_empty() {
        let top = if panel.start < panel.end {
            105. + (panel.end - panel.start) as f64 * 10.
        } else {
            70.
        };
        p.label(
            code,
            390.,
            top,
            192.,
            3.75,
            l.t("Vergleichsgrundlage", "Riferimenti del confronto"),
            Ink::Accent,
            true,
            false,
            true,
        );
        for (i, note) in panel.notes.iter().enumerate() {
            p.label(
                code,
                390.,
                top + 9. + i as f64 * 7.,
                192.,
                3.15,
                note,
                Ink::Main,
                false,
                false,
                true,
            );
        }
    }
}

pub(super) fn append(list: &mut Vec<Page>, sheets: &[Sheet], l: Lang) {
    let area = Box2::new(12., 48., 366., 340.);
    let body = Box2::new(18., 68., 354., 314.);
    for s in sheets
        .iter()
        .filter(|s| matches!(s.subject, Subject::Phases | Subject::Facade))
    {
        let notes = wrap(&s.info);
        let total = s.rows.len();
        let count = total.div_ceil(ROWS).max(notes.len().div_ceil(NOTES)).max(1);
        for i in 0..count {
            let drawing = sketch(s);
            let world = drawing
                .bounds()
                .unwrap_or_else(|| Box2::new(0., 0., 0., 0.));
            let mut page = Page::new(list.len(), layout::scale(drawing.need(body)));
            let offset = if notes.len() <= NOTES {
                0
            } else {
                (i * NOTES).min(notes.len())
            };
            let panel = Panel {
                code: s.code.clone(),
                title: s.title.clone(),
                legend: s.legend.clone(),
                floor: s.floor,
                world_m: frame(world),
                body_mm: frame(body),
                start: (i * ROWS).min(total),
                end: ((i + 1) * ROWS).min(total),
                total,
                notes: notes[offset..(offset + NOTES).min(notes.len())].to_vec(),
            };
            page.rect(area, Ink::Rule, None, 0.22);
            page.link(area, &s.code, &s.title);
            page.label(
                &s.code,
                18.,
                56.,
                264.,
                4.7,
                &s.title,
                Ink::Main,
                true,
                false,
                true,
            );
            let id = if count > 1 {
                format!("{}   ·   {}/{}", s.code, i + 1, count)
            } else {
                s.code.clone()
            };
            page.label(
                &s.code,
                288.,
                56.,
                84.,
                3.55,
                id,
                Ink::Accent,
                true,
                false,
                true,
            );
            page.line(DVec2::new(18., 63.), DVec2::new(372., 63.), Ink::Rule, 0.20);
            if drawing.paths.is_empty() {
                page.notice("view");
            } else {
                drawing.place(&mut page, body);
            }
            table(&mut page, s, &panel, l);
            page.phase = Some(panel);
            list.push(page);
        }
    }
}
