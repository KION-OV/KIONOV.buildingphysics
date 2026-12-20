//! A3 landscape sheet. The report's normal A4 column remains available
//! for materials, project references and notices. No re-scaling on print.
use super::*;

mod labels;

const PT: f64 = 72. / 25.4;
const CENTRE: DVec2 = DVec2::new(867., 420.);
const PANEL: &str = "0.981 0.985 0.991";

fn denominator(extent: DVec2) -> f64 {
    // All geometry, including the dimension ticks, must fit in the frame.
    let need = (extent.x / 564.).max(extent.y / 698.) * 1000. * PT;
    [
        2., 5., 10., 12.5, 15., 20., 25., 30., 40., 50., 75., 100., 200.,
    ]
    .into_iter()
    .find(|x| *x >= need)
    .unwrap_or_else(|| need.ceil())
}

mod jpg;
pub(crate) use jpg::render as picture;

/// Coordinates and annotation offsets stay in print points on both targets.
trait Plot {
    fn shape(&mut self, pts: &[DVec2], stroke: &str, sw: f32, fill: Option<&str>);
    fn width(&self, name: &str) -> f32;
    fn leader(&mut self, start: (f32, f32), end: (f32, f32));
    fn block(&mut self, x: f32, y: f32, w: f32, h: f32, color: &str);
    fn label(&mut self, x: f32, y: f32, name: &str, color: &str, width: f32);
}

impl Plot for Book {
    fn shape(&mut self, pts: &[DVec2], stroke: &str, sw: f32, fill: Option<&str>) {
        let mut path = String::new();
        for (i, p) in pts.iter().enumerate() {
            writeln!(
                path,
                "{:.4} {:.4} {}",
                p.x,
                H as f64 - p.y,
                if i == 0 { "m" } else { "l" }
            )
            .unwrap();
        }
        if let Some(fill) = fill {
            writeln!(
                self.content,
                "q {stroke} RG {} rg {sw} w {path} h B Q",
                fill
            )
            .unwrap();
        } else {
            writeln!(self.content, "q {stroke} RG {sw} w {path} S Q").unwrap();
        }
    }
    fn width(&self, name: &str) -> f32 {
        self.fonts[1].measure(name, 9.)
    }
    fn leader(&mut self, a: (f32, f32), b: (f32, f32)) {
        line(self, a, b, 0.52, SLATE)
    }
    fn block(&mut self, x: f32, y: f32, w: f32, h: f32, color: &str) {
        self.rect(x, y, w, h, color)
    }
    fn label(&mut self, x: f32, y: f32, name: &str, color: &str, width: f32) {
        self.text(x, y, name, 9., 1, color, width)
    }
}

struct View {
    centre: DVec2,
    scale: f64,
}
impl View {
    fn frame(d: &Section) -> Option<Self> {
        let (a, z) = d.shapes.iter().flat_map(|x| &x.points).fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
        );

        if !a.is_finite() || !z.is_finite() || !(z - a).is_finite() {
            return None;
        }
        Some(Self {
            centre: (a + z) * 0.5,
            scale: denominator(z - a),
        })
    }
    fn draw(&self, b: &mut impl Plot, d: &Section) {
        let k = PT * 1000. / self.scale;
        let xy = |p: Pt| CENTRE + (p.v() - self.centre) * DVec2::new(k, -k);
        let mut notes = labels::Notes::default();
        for s in &d.shapes {
            let pts = s.points.iter().copied().map(xy).collect::<Vec<_>>();
            let stroke = match s.layer {
                "KH-DIM" | "KH-TICK" | "KH-SPAN" => PET,
                "KH-OPEN" => AMBER,
                "KH-THERMAL" | "KH-RETURN" => THERMAL,
                _ => DARK,
            };
            let sw = match s.layer {
                "KH-WINDOW" | "KH-DOOR" => 1.65,
                "KH-THERMAL" | "KH-RETURN" => 1.8,
                "KH-DIM" | "KH-TICK" => 0.72,
                _ => 0.52,
            };

            b.shape(&pts, stroke, sw, s.closed.then(|| fill(s.layer)));
            if s.layer == "KH-SPAN" {
                let centre = xy(s.anchor);
                let width = b.width(&s.label);
                b.label(
                    centre.x as f32 - width * 0.5,
                    centre.y as f32 + 3.,
                    &s.label,
                    PET,
                    width + 1.,
                );
            } else {
                notes.add(pts, xy(s.anchor), &s.label, s.closed, s.layer == "KH-DIM");
            }
        }
        notes.draw(b);
    }
}

pub(super) fn view(b: &mut Book, d: &Section, l: Lang) {
    let Some(frame) = View::frame(d) else {
        b.para(
            l.t(
                "Schnittgeometrie fehlt.",
                "Geometria della sezione mancante.",
            ),
            AMBER,
        );
        return;
    };
    b.page_sizes
        .insert(b.pages.len(), ((420. * PT) as f32, (297. * PT) as f32));
    heading(b, frame.scale, l);
    b.rect(574., 62., 586., 716., PANEL);
    frame.draw(b, d);
    legend(b, d, l);
}

fn heading(b: &mut Book, scale: f64, l: Lang) {
    b.text(578., 45., l.t("SCHNITT", "SEZIONE"), 9.5, 1, PET, 62.);
    b.text(
        641.,
        46.,
        &format!("1 : {scale}").replace('.', ","),
        15.,
        1,
        DARK,
        78.,
    );
    b.text(
        724.,
        45.,
        l.t(
            "A3   ·   Druck 100 %   ·   Maße in mm",
            "A3   ·   Stampa 100 %   ·   Quote in mm",
        ),
        9.5,
        0,
        SLATE,
        201.,
    );
    let end = 1095.;
    let start = end - (100. * PT / scale) as f32;
    line(b, (start, 41.), (end, 41.), 1.8, DARK);
    for x in [start, end] {
        line(b, (x, 37.), (x, 45.), 1., DARK);
    }
    b.text(end + 9., 45., "100 mm", 9.5, 1, DARK, 53.);
}

fn legend(b: &mut Book, d: &Section, l: Lang) {
    let mut n = 0;
    for (layer, name) in [
        ("KH-CORE", "λ > 0,30"),
        ("KH-LIGHT", "0,08 < λ ≤ 0,30"),
        ("KH-INSULATION", "λ ≤ 0,08"),
        ("KH-FRAME", l.t("F · Rahmen", "F · Telaio")),
        ("KH-JOINT", l.t("J · Fuge", "J · Giunto")),
        ("U", l.t("U · Überdämmung", "U · Sormonto")),
        ("KH-SOIL", l.t("S · Erdreich", "S · Terreno")),
        ("KH-OPEN", l.t("Offen", "Da definire")),
        ("KH-CLADDING", l.t("Außerhalb", "Esterno")),
        ("KH-THERMAL", l.t("Thermische Grenze", "Limite termico")),
    ] {
        if !d.shapes.iter().any(|s| {
            s.layer == layer
                || (layer == "U" && s.label == "U")
                || (layer == "KH-THERMAL" && s.layer == "KH-RETURN")
        }) {
            continue;
        }
        let x = 578. + (n % 5) as f32 * 115.;
        let y = 797. + (n / 5) as f32 * 16.;
        n += 1;
        if layer == "KH-THERMAL" {
            line(b, (x, y - 3.), (x + 11., y - 3.), 1.8, THERMAL);
        } else {
            b.rect(
                x,
                y - 8.,
                11.,
                9.,
                fill(if layer == "U" { "KH-INSULATION" } else { layer }),
            );
            line(
                b,
                (x, y + 1.),
                (x + 11., y + 1.),
                0.5,
                if layer == "KH-OPEN" { AMBER } else { SLATE },
            );
        }
        b.text(x + 16., y, name, 8.5, 0, SLATE, 96.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_is_the_largest_fitting_standard_detail_scale() {
        assert_eq!(denominator(DVec2::new(0.454, 1.228)), 5.);
        assert_eq!(denominator(DVec2::new(1.412, 1.872)), 10.);
        assert_eq!(denominator(DVec2::new(1.9562, 1.218)), 10.);
        for a in [0.02, 0.6, 1.02, 2., 5., 7., 35., 210.] {
            for p in [DVec2::new(a, a * 0.1), DVec2::new(a * 0.1, a)] {
                let size = p * 1000. * PT / denominator(p);
                assert!(size.x <= 564. && size.y <= 698.);
            }
        }
    }
}
