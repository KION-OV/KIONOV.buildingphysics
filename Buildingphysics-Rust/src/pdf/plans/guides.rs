//! A3 paper companion for the editable KH-31 measurement aids. The same
//! paths, labels and tile layout are used by the DXF and the work set.
use super::*;
use crate::klimahaus::aid::Aid;

const MM: f64 = 72. / 25.4;
const WIDTH: f32 = (420. * MM) as f32;
const RIGHT: f32 = WIDTH - X;

type Point = (f32, f32);

#[derive(Clone, Copy)]
struct Bounds(f32, f32, f32, f32);

impl Bounds {
    fn around((x, y): Point, w: f32, h: f32) -> Self {
        Self(x - w * 0.5, y - h * 0.5, x + w * 0.5, y + h * 0.5)
    }

    fn contains(self, other: Self) -> bool {
        self.0 <= other.0 && self.1 <= other.1 && other.2 <= self.2 && other.3 <= self.3
    }

    fn intersects(self, other: Self) -> bool {
        self.0 < other.2 && self.2 > other.0 && self.1 < other.3 && self.3 > other.1
    }

    fn area(self) -> f32 {
        (self.2 - self.0) * (self.3 - self.1)
    }
}

fn caption(text: &str) -> String {
    if let Some(raw) = text.strip_suffix(" m2") {
        let (prefix, number) = raw.rsplit_once(' ').unwrap_or(("", raw));
        return format!("{} {} m²", prefix, number.replace('.', ","))
            .trim_start()
            .to_owned();
    }
    text.to_owned()
}

// A DXF can be zoomed indefinitely. Printed identifiers need a minimum size
// and leaders to narrow pieces. Place the inside labels before any callouts.
fn labels(
    b: &mut Book,
    page: &crate::klimahaus::aid::Page,
    xy: impl Fn(Pt) -> Point,
) -> Result<()> {
    let area = Bounds(X + 1., 138., RIGHT - 1., 775.);
    let regions: Vec<_> = page
        .shapes
        .iter()
        .map(|shape| {
            shape.points.iter().map(|p| xy(*p)).fold(
                Bounds(
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                ),
                |r, (x, y)| Bounds(r.0.min(x), r.1.min(y), r.2.max(x), r.3.max(y)),
            )
        })
        .collect();
    let mut placed = Vec::<Bounds>::new();
    let mut notes = Vec::new();
    let mut leaders = Vec::new();
    for label in &page.captions {
        let at = xy(label.at);
        let text = caption(&label.text);
        let title = usize::from(label.key.contains("/tile/"));
        let size = if title == 1 {
            let gap = page
                .captions
                .iter()
                .filter(|other| other.key != label.key && other.key.contains("/tile/"))
                .map(|other| xy(other.at))
                .filter(|p| (p.1 - at.1).abs() < 5.)
                .map(|p| (p.0 - at.0).abs())
                .fold((RIGHT - at.0).min(at.0 - X) * 2., f32::min);
            ((gap - 10.) / b.fonts[1].measure(&text, 1.).max(1.)).clamp(8.5, 11.)
        } else {
            9.
        };
        let rect = Bounds::around(at, b.fonts[title].measure(&text, size) + 4., size + 4.);
        let own = regions
            .iter()
            .filter(|r| r.contains(Bounds::around(at, 0., 0.)))
            .min_by(|p, q| p.area().total_cmp(&q.area()));
        if area.contains(rect)
            && (title != 0 || own.is_some_and(|r| r.contains(rect)))
            && placed.iter().all(|other| !rect.intersects(*other))
        {
            placed.push(rect);
            notes.push((at, text, size, title));
        } else {
            leaders.push((at, text, size, title));
        }
    }

    for (at, text, size, title) in leaders {
        let width = b.fonts[title].measure(&text, size) + 5.;
        let mut best = None;
        for allow_crossing in [false, true] {
            for i in 1..=90 {
                let d = i as f32 * 7.;
                for (dx, dy) in [
                    (0., 1.),
                    (0., -1.),
                    (1., 0.),
                    (-1., 0.),
                    (1., 1.),
                    (-1., 1.),
                    (1., -1.),
                    (-1., -1.),
                ] {
                    let pos = (at.0 + d * dx, at.1 + d * dy);
                    let rect = Bounds::around(pos, width, size + 4.);
                    if !area.contains(rect)
                        || rect.contains(Bounds::around(at, 2., 2.))
                        || placed.iter().any(|r| r.intersects(rect))
                        || (!allow_crossing && regions.iter().any(|r| r.intersects(rect)))
                    {
                        continue;
                    }
                    let segment = Bounds(
                        at.0.min(pos.0) - 1.,
                        at.1.min(pos.1) - 1.,
                        at.0.max(pos.0) + 1.,
                        at.1.max(pos.1) + 1.,
                    );
                    if !allow_crossing && placed.iter().any(|r| r.intersects(segment)) {
                        continue;
                    }
                    best = Some((pos, rect, allow_crossing));
                    break;
                }
                if best.is_some() {
                    break;
                }
            }
            if best.is_some() {
                break;
            }
        }
        let (pos, rect, mask) = best.with_context(|| format!("{} · {text}", page.code))?;
        let end = (at.0.clamp(rect.0, rect.2), at.1.clamp(rect.1, rect.3));
        line(b, at, end, 0.75, PET);
        b.rect(at.0 - 1.6, at.1 - 1.6, 3.2, 3.2, PET);
        if mask {
            b.rect(rect.0, rect.1, rect.2 - rect.0, rect.3 - rect.1, "1 1 1");
        }
        placed.push(rect);
        notes.push((pos, text, size, title));
    }
    for ((x, y), text, size, title) in notes {
        let w = b.fonts[title].measure(&text, size);
        b.text(
            x - w * 0.5,
            y + size * 0.35,
            &text,
            size,
            title,
            DARK,
            w + 1.,
        );
    }
    Ok(())
}

pub(crate) fn guides(aid: &Aid) -> Result<Printed> {
    let l = aid.language;
    let mut b = Book::new(l, format!("{}   /   {}", aid.project, aid.variant))?;
    for page in &aid.pages {
        b.page(&format!("{}   {}", page.code, page.title));
        b.mark_drawing(&page.code);
        b.page_sizes
            .insert(b.pages.len(), (WIDTH, (297. * MM) as f32));
        b.rect(R, 64., RIGHT - R, 0.65, GREY);
        b.rect(R, 786., RIGHT - R, 0.65, GREY);
        let size = page.size;
        anyhow::ensure!(size.is_finite() && size.min_element() > 0., "{}", page.code);
        let need = (size.x / 1070.).max(size.y / 598.) * MM * 1000.;
        let scale = crate::klimahaus::annotations::scale(need, false);
        let step = MM * 1000. / scale;
        let xy = |p: Pt| {
            let v = (p.v() - size * 0.5) * step;
            (WIDTH * 0.5 + v.x as f32, 451. - v.y as f32)
        };
        b.right(
            RIGHT,
            46.,
            l.t(
                "ZEICHENHILFE   /   FLÄCHEN",
                "AUSILIO GRAFICO   /   SUPERFICI",
            ),
            10.,
            1,
            PET,
            480.,
        );
        b.right(
            RIGHT,
            96.,
            &format!("A3     ·     1 : {scale}"),
            17.,
            1,
            DARK,
            220.,
        );
        b.text(
            588.,
            93.,
            l.t(
                "Flächen und Abzüge je Abschnitt prüfen.",
                "Verificare superfici e detrazioni per sezione.",
            ),
            11.,
            1,
            DARK,
            355.,
        );
        b.text(
            588.,
            114.,
            l.t(
                "Die Anordnung auf dem Blatt dient dem Aufmaß.",
                "La disposizione sul foglio serve per il computo.",
            ),
            10.,
            0,
            SLATE,
            440.,
        );
        for shape in &page.shapes {
            let (ink, fill) = match shape.layer {
                "KH-VOID" | "KH-WINDOW" | "KH-DOOR" => (AMBER, "1 0.955 0.89"),
                "KH-AREA" | "KH-CHECK" => (PET, "0.91 0.973 0.972"),
                _ => (DARK, PALE),
            };
            for (i, p) in shape.points.iter().enumerate() {
                let (x, y) = xy(*p);
                if i == 0 {
                    writeln!(
                        b.content,
                        "q {fill} rg {ink} RG 0.68 w 1 j {x:.3} {:.3} m",
                        H - y
                    )
                    .unwrap();
                } else {
                    writeln!(b.content, "{x:.3} {:.3} l", H - y).unwrap();
                }
            }
            if !shape.points.is_empty() {
                b.content.push_str("h B Q\n");
            }
        }
        labels(&mut b, page, xy)?;
        let metres = [10., 5., 2., 1., 0.5]
            .into_iter()
            .find(|v| v * step <= 140.)
            .unwrap_or(0.5);
        let start = RIGHT - 156.;
        let end = start + (metres * step) as f32;
        line(&mut b, (start, 802.), (end, 802.), 1., DARK);
        for x in [start, end] {
            line(&mut b, (x, 798.), (x, 806.), 1., DARK);
        }
        b.right(
            start - 12.,
            805.,
            &format!("{} m", l.num(metres, usize::from(metres < 1.))),
            9.,
            1,
            SLATE,
            95.,
        );
        b.text(
            588.,
            805.,
            l.t("Bei 100 % drucken", "Stampare al 100 %"),
            9.,
            0,
            SLATE,
            230.,
        );
    }
    b.finish_drawings()
}
