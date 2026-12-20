//! Scale-preserving landscape print of the model shared with DXF and Plan.
use super::*;
use crate::klimahaus::submission::{HEIGHT, Ink, Set, WIDTH};
use std::fmt::Write as _;

const MM: f64 = 72. / 25.4;
fn rgb(ink: Ink) -> String {
    let [r, g, b] = ink.rgb().map(|n| n as f64 / 255.);
    format!("{r:.4} {g:.4} {b:.4}")
}
pub(crate) fn render(set: &Set, l: Lang) -> Result<Vec<u8>> {
    let mut b = Book::new(l, set.model.clone())?;
    for (index, page) in set.pages.iter().enumerate() {
        if index > 0 {
            b.pages.push(std::mem::take(&mut b.content));
        }
        writeln!(b.content, "q 1 j 1 J").unwrap();
        for path in &page.paths {
            if path.points.len() < 2 {
                continue;
            }
            if let Some(fill) = path.fill {
                writeln!(b.content, "{} rg", rgb(fill)).unwrap();
            }
            writeln!(b.content, "{} RG {:.4} w", rgb(path.ink), path.stroke * MM).unwrap();
            for (i, p) in path.points.iter().enumerate() {
                writeln!(
                    b.content,
                    "{:.4} {:.4} {}",
                    p.x * MM,
                    (HEIGHT - p.y) * MM,
                    if i == 0 { "m" } else { "l" }
                )
                .unwrap();
            }
            if path.closed {
                b.content.push_str("h\n");
            }
            b.content.push_str(if path.fill.is_some() {
                if path.stroke == 0. { "f*\n" } else { "B*\n" }
            } else {
                "S\n"
            });
        }
        b.content.push_str("Q\n");
        // Book::text and Book::rect use an A4 top origin. Offset the origin,
        // never the geometry or the text glyphs, for this larger paper size.
        let top = H - (HEIGHT * MM) as f32;
        for caption in &page.captions {
            let f = usize::from(caption.bold);
            let mut size = (caption.size * MM) as f32;
            let limit = (caption.width * MM) as f32;
            let measured = b.fonts[f].measure(&caption.text, size);
            if measured > limit && measured > 0. {
                size *= limit / measured;
            }
            let width = b.fonts[f].measure(&caption.text, size);
            let x = (caption.at.x * MM) as f32 - if caption.centre { width / 2. } else { 0. };
            let y = top + (caption.at.y * MM) as f32;
            if caption.mask {
                b.rect(x - 1.6, y - 0.58 * size, width + 3.2, 1.16 * size, "1 1 1");
            }
            b.text(
                x,
                y + size * 0.355,
                &caption.text,
                size,
                f,
                &rgb(caption.ink),
                limit + 0.1,
            );
        }
    }
    b.finish_at((WIDTH * MM) as f32, (HEIGHT * MM) as f32)
}
