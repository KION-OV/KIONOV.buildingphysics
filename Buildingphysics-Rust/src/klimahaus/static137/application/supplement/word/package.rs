//! Modify only rendered form results or the empty entry areas in the
//! three known documents. Preserve all remaining parts, including the
//! protection settings and original field instructions, byte for byte.
use super::{writer::Draft, *};
use roxmltree::{Document, Node};
use std::io::{Cursor, Read, Write};
use std::ops::Range;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAIN: &str = "word/document.xml";
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
type Changes = Vec<(Range<usize>, String)>;

pub(in crate::klimahaus::static137::application::supplement) fn fill(
    k: Kind,
    s: &Sheet,
    a: &Application,
    plan: &Fields,
    bytes: &[u8],
) -> Result<Draft> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut xml = String::new();
    archive.by_name(MAIN)?.read_to_string(&mut xml)?;
    let mut draft = Draft::default();
    let mut changes = vec![];
    let doc = Document::parse(&xml)?;
    let body = nth(doc.root_element(), "body", 0)?;
    for f in fields(k, Lang::De) {
        let v = f.value(s, a, plan);
        if v.is_empty() {
            continue;
        }
        let (id, value) = if f.control == Control::Choice {
            let option = f.options.iter().find(|q| q.id == v).context("M2")?;
            (option.widget, "X")
        } else {
            (f.widget, v.as_str())
        };
        let lines = layout(k, id, value).with_context(|| format!("DOCX · {}", f.key))?;
        match k {
            Kind::CertificateData => form_field(body, id, value, &mut changes)?,
            Kind::M2 | Kind::M2It => restriction(body, k, id, lines, &mut changes)?,
            _ => anyhow::bail!("DOCX"),
        }
        ensure!(draft.widgets.insert(id, f.key).is_none(), "DOCX · {id}");
    }
    ensure!(!changes.is_empty(), "DOCX");
    changes.sort_by_key(|(r, _)| r.start);
    let mut end = xml.len();
    for (r, new) in changes.into_iter().rev() {
        ensure!(r.end <= end, "DOCX · XML");
        end = r.start;
        xml.replace_range(r, &new);
    }
    Document::parse(&xml)?;
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let file = archive.by_index(index)?;
        if file.name() != MAIN {
            out.raw_copy_file(file)?;
        } else {
            let opt = SimpleFileOptions::default().compression_method(file.compression());
            out.start_file(MAIN, opt)?;
            out.write_all(xml.as_bytes())?;
        }
    }
    draft.bytes = out.finish()?.into_inner();
    Ok(draft)
}
fn w(n: Node<'_, '_>, tag: &str) -> bool {
    n.has_tag_name((W, tag))
}
fn nth<'a, 'b>(n: Node<'a, 'b>, tag: &str, index: usize) -> Result<Node<'a, 'b>> {
    n.children()
        .filter(|c| w(*c, tag))
        .nth(index)
        .with_context(|| format!("DOCX · {tag} {index}"))
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn form_field(body: Node<'_, '_>, id: u32, value: &str, changes: &mut Changes) -> Result<()> {
    ensure!((1..=11).contains(&id), "DOCX · {id}");
    let row = nth(nth(body, "tbl", 1)?, "tr", id as usize - 1)?;
    let p = row
        .descendants()
        .find(|n| w(*n, "instrText") && n.text().is_some_and(|s| s.trim() == "FORMTEXT"))
        .and_then(|n| n.ancestors().find(|c| w(*c, "p")))
        .context("FORMTEXT")?;
    let mut inside = false;
    let mut replaced = 0;
    for n in p.descendants() {
        if w(n, "fldChar") {
            inside = n.attribute((W, "fldCharType")) == Some("separate");
        }
        if inside && w(n, "t") {
            let text = n
                .first_child()
                .filter(|c| c.is_text() && c.text() == Some("\u{2002}"))
                .context("FORMTEXT")?;
            changes.push((
                text.range(),
                if replaced == 0 {
                    esc(value)
                } else {
                    String::new()
                },
            ));
            replaced += 1;
        }
    }
    ensure!(replaced == 5 && !inside, "FORMTEXT · {id}");
    Ok(())
}

pub(super) fn fits(k: Kind, id: u32, s: &str) -> bool {
    layout(k, id, s).is_some()
}
// Italian M2 uses fixed height cells. Use spare room around the text
// and break only at spaces. Never discard the remainder of an entry.
fn layout(k: Kind, id: u32, s: &str) -> Option<(&str, Option<&str>)> {
    if s.chars()
        .any(|c| c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'))
    {
        return None;
    }
    if k != Kind::M2It || !(1..=4).contains(&id) && !(31..=50).contains(&id) {
        return Some((s, None));
    }
    let font = ttf_parser::Face::parse(
        include_bytes!("../../../../../../assets/Inter-Regular.ttf"),
        0,
    )
    .ok()?;
    let max_pt = if id <= 4 {
        293.
    } else if id % 2 == 1 {
        100.
    } else {
        281.
    };
    let size = if id <= 4 { 10. } else { 9. };
    let width = |ch: char| {
        font.glyph_index(ch)
            .and_then(|g| font.glyph_hor_advance(g))
            .unwrap_or(font.units_per_em()) as f64
            * size
            / font.units_per_em() as f64
    };
    let total = s.chars().map(width).sum::<f64>();
    if total <= max_pt {
        return Some((s, None));
    }
    if id <= 4 || total > 2. * max_pt + width(' ') {
        return None;
    }
    let mut used = 0.;
    let mut split = None;
    for (i, c) in s.char_indices() {
        if used > max_pt {
            break;
        }
        let step = width(c);
        if c == ' ' && total - used - step <= max_pt {
            split = Some(i);
        }
        used += step;
    }
    split.map(|i| (&s[..i], Some(&s[i + 1..])))
}

fn restriction(
    body: Node<'_, '_>,
    k: Kind,
    id: u32,
    (first, second): (&str, Option<&str>),
    changes: &mut Changes,
) -> Result<()> {
    let it = k == Kind::M2It;
    let mut text = esc(first);
    if let Some(tail) = second {
        text.push_str(r#"</w:t><w:br/><w:t xml:space="preserve">"#);
        text.push_str(&esc(tail));
    }
    let size = if it && id >= 31 { 18 } else { 20 };
    let run = format!(
        r#"<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="{size}"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
    );
    if it && id <= 4 {
        let p = nth(body, "p", [9, 13, 15, 17][id as usize - 1])?;
        if id == 4 {
            // The Province line is a separate shape, with no tab stop in
            // this paragraph. Align the answer with the three fields above.
            let props = nth(p, "pPr", 0)?;
            let pos = nth(props, "spacing", 0)?.range().start;
            changes.push((
                pos..pos,
                r#"<w:tabs><w:tab w:val="left" w:pos="2260"/></w:tabs>"#.into(),
            ));
            let at = p.range().end - 6;
            changes.push((at..at, format!("<w:r><w:tab/></w:r>{run}")));
        } else {
            // The single underlined space between tab stops is the input
            // area. Preserve both stops and the printed label verbatim.
            let blank = p
                .children()
                .rev()
                .filter(|n| w(*n, "r"))
                .nth(1)
                .context("M2 · IT")?;
            let t = nth(blank, "t", 0)?;
            ensure!(t.text() == Some(" "), "M2 · IT");
            changes.push((blank.range(), run));
        }
        return Ok(());
    }
    let i = id as usize;
    let (table, row, column) = match id {
        1 => (0, 0, 1),
        2..=4 => (1, i - 2, 1),
        11..=24 => (if it { 0 } else { 2 }, 1 + (i - 11) / 2, 2 + (i - 11) % 2),
        31..=50 => (if it { 2 } else { 3 }, 1 + (i - 31) / 2, (i - 31) % 2),
        _ => anyhow::bail!("M2 · {id}"),
    };
    let cell = nth(nth(nth(body, "tbl", table)?, "tr", row)?, "tc", column)?;
    let p = nth(cell, "p", 0)?;
    ensure!(!p.descendants().any(|n| w(n, "t")), "M2 · {id}");
    let xml = p.document().input_text();
    let range = p.range();
    let src = &xml[range.clone()];
    if it {
        // Empty Italian cells include self-closing paragraphs. Use a
        // fixed 11 pt line pitch within the original 26 pt row height.
        let align = if id < 31 {
            r#"<w:jc w:val="center"/>"#
        } else {
            r#"<w:ind w:left="65" w:right="65"/>"#
        };
        let top = if id < 31 { 70 } else { 30 };
        let prefix = format!(
            r#"<w:spacing w:before="{top}" w:after="0" w:line="220" w:lineRule="exact"/>{align}"#
        );
        if let Some(start) = src.strip_suffix("/>") {
            changes.push((range, format!("{start}><w:pPr>{prefix}</w:pPr>{run}</w:p>")));
            return Ok(());
        }
        let prop = nth(p, "pPr", 0)?;
        let at = prop.range().start + "<w:pPr>".len();
        ensure!(xml[prop.range()].starts_with("<w:pPr>"), "M2 · IT");
        changes.push((at..at, prefix));
    }
    ensure!(src.ends_with("</w:p>"), "M2 · {id}");
    let at = range.end - 6;
    changes.push((at..at, run));
    Ok(())
}
