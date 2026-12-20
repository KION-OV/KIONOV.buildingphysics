use super::*;
use std::fmt::Write as _;
use views::native::Drawing;

fn latin(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let symbol = match c {
            'Ä' | 'ä' | 'à' | 'á' => 'A',
            'ö' | 'Ö' | 'ò' => 'O',
            'Ü' | 'ü' | 'ù' => 'U',
            'ì' => 'I',
            'è' | 'é' => 'E',
            'ß' => {
                out.push('S');
                'S'
            }
            '²' | '₂' => '2',
            '³' => '3',
            '’' | '‘' => continue,
            '·' => '/',
            '–' | '−' => '-',
            '°' => ' ',
            c if c.is_ascii_alphanumeric() || " /-.,:+=()".contains(c) => c.to_ascii_uppercase(),
            _ => ' ',
        };
        out.push(symbol);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Page {
    /// Uniform conversion into metres, including the scale bar. The CAD
    /// drawing is full size. The paper rectangle itself is in the manifest.
    pub fn drawing(&self, dir: &Path) -> Result<()> {
        let factor = self.scale as f64 / 1000.;
        let to_model = |p: Pt| Pt {
            x: p.x * factor,
            y: (HEIGHT - p.y) * factor,
        };
        let model = self
            .paths
            .iter()
            .filter(|s| s.stroke > 0. && s.points.len() > 1)
            .map(|s| Shape {
                floor: 0,
                layer: match s.layer {
                    "KH-MARK" => "KH-EXTEND",
                    "KH-SLAB" | "KH-ROOF" => "KH-OUTER",
                    v => v,
                },
                points: s.points.iter().copied().map(to_model).collect(),
                closed: s.closed,
                anchor: to_model(s.points[0]),
                label: String::new(),
                key: s.key.clone(),
            })
            .collect::<Vec<_>>();
        let lines = model.iter().collect::<Vec<_>>();
        let mut dxf = super::super::dxf(&lines);
        let suffix = "0\nENDSEC\n0\nEOF\n";
        ensure!(dxf.ends_with(suffix), "DXF");
        dxf.truncate(dxf.len() - suffix.len());
        let mut doc = views::drawing(None, &self.code, &lines, Drawing::default(), false)?;
        // Give the model IDs priority. Plan's native 2D format uses editable
        // segments for short labels. DXF supports actual TEXT records.
        let mut labels = self.captions.iter().filter(|c| c.cad).collect::<Vec<_>>();
        labels.sort_by_key(|c| !c.mask);
        for caption in labels {
            let text = latin(&caption.text);
            if text.is_empty() {
                continue;
            }
            let origin = to_model(caption.at);
            let width = caption.width * factor;
            let h = (caption.size * factor * 0.72).min(width / (text.len() as f64 * 0.84));
            let (x, y) = (origin.x, origin.y);
            let centred = u8::from(caption.centre);
            writeln!(dxf,"0\nTEXT\n8\nKH-ID\n10\n{x:.6}\n20\n{y:.6}\n30\n0\n40\n{h:.6}\n1\n{text}\n72\n{centred}\n73\n2\n11\n{x:.6}\n21\n{y:.6}\n31\n0").unwrap();
            let offset = if caption.centre {
                0.
            } else {
                (text.len() as f64 * 0.825 - 0.325) * h * 0.5
            };
            let source = Shape {
                floor: 0,
                layer: "KH-ID",
                points: vec![],
                closed: false,
                anchor: origin,
                label: caption.text.clone(),
                key: caption.key.clone(),
            };
            views::lettering::strokes(
                &mut doc,
                &source,
                &text,
                origin.v() + DVec2::X * offset,
                h,
                DVec2::X,
            );
        }
        dxf.push_str(suffix);
        fs::write(dir.join(format!("{}.dxf", self.code)), dxf)?;
        views::output(dir, &self.code, &doc, None)
    }
}
