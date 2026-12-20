//! Visible, printable appearances for AcroForm text. The original widget
//! remains editable. Typed input never becomes a PDF instruction.
use super::{BOLD, Font, Result};
use lopdf::{Document, Object, ObjectId, Stream, dictionary};
use std::fmt::Write as _;
pub(crate) struct Appearance {
    font: Font,
    id: ObjectId,
}
impl Appearance {
    pub fn new(doc: &mut Document) -> Result<Self> {
        Ok(Self {
            font: Font::new("Inter-SemiBold", BOLD)?,
            id: doc.new_object_id(),
        })
    }
    pub fn draw(
        &mut self,
        doc: &mut Document,
        w: f32,
        h: f32,
        text: &str,
        multi: bool,
        center: bool,
        choice: bool,
    ) -> Result<Option<ObjectId>> {
        if text.chars().any(|c| {
            !(multi && c == '\n') && (c.is_control() || self.font.face.glyph_index(c).is_none())
        }) {
            return Ok(None);
        }
        let left = if choice { 4. } else { 2. };
        let width = w - 2. * left - if choice { 16. } else { 0. };
        let mut pt = 10.;
        let rows = loop {
            let lines = if multi {
                let mut rows = Vec::new();
                for line in text.split('\n') {
                    if line.trim().is_empty() {
                        rows.push(String::new())
                    } else {
                        rows.extend(self.font.wrapped(line, pt, width))
                    }
                }
                rows
            } else {
                vec![text.to_string()]
            };
            if (lines.len() as f32) * pt * 1.22 <= h - 2.
                && lines.iter().all(|l| self.font.measure(l, pt) <= width)
            {
                break lines;
            }
            pt -= 0.25;
            if pt < 6.0 {
                return Ok(None);
            }
        };
        let mut stream = String::from("q\n");
        if choice {
            writeln!(
                stream,
                "0.917648 g 0 0 {w} {h} re f 0.6 G 0.5 w 0 0 {w} {h} re S"
            )?
        }
        writeln!(stream, "/Tx BMC 0 0 {w} {h} re W n BT 0 g /Inter {pt} Tf")?;
        let mut y = if multi {
            h - pt - 2.
        } else {
            (h - pt * 0.72) * 0.5
        };
        for line in rows {
            let x = if center {
                left + (width - self.font.measure(&line, pt)) * 0.5
            } else {
                left
            };
            let glyphs = self.font.encode(&line);
            writeln!(stream, "1 0 0 1 {x:.3} {y:.3} Tm <{glyphs}> Tj")?;
            y -= pt * 1.22;
        }
        stream.push_str("ET EMC Q\n");
        let resources = dictionary! {"Font"=>dictionary!{"Inter"=>self.id}};
        let s = Stream::new(
            dictionary! {"Type"=>"XObject","Subtype"=>"Form","FormType"=>1,
            "BBox"=>vec![0.into(),0.into(),w.into(),h.into()],"Resources"=>resources},
            stream.into_bytes(),
        );
        Ok(Some(doc.add_object(s)))
    }
    pub fn finish(self, doc: &mut Document) -> Result<()> {
        let font = self.font;
        let (cmap, metrics) = font.mapping()?;
        let mut widths = Vec::<Object>::new();
        for (id, w) in metrics {
            widths.push((id as i64).into());
            widths.push(Object::Array(vec![(w as i64).into()]));
        }
        let mut data = Stream::new(
            dictionary! {"Length1"=>font.raw.len() as i64},
            font.raw.to_vec(),
        );
        data.compress()?;
        let file = doc.add_object(data);
        let name = font.name;
        let coord = |x: i16| (x as f32 * 1000. / font.face.units_per_em() as f32).round() as i64;
        let b = font.face.global_bounding_box();
        let bounds = vec![b.x_min, b.y_min, b.x_max, b.y_max]
            .into_iter()
            .map(|x| Object::Integer(coord(x)))
            .collect::<Vec<_>>();
        let descriptor = doc.add_object(dictionary! {
           "Type"=>"FontDescriptor","FontName"=>name,"Flags"=>32,"FontBBox"=>bounds,
           "Ascent"=>coord(font.face.ascender()),"Descent"=>coord(font.face.descender()),
           "CapHeight"=>coord(font.face.capital_height().unwrap_or(font.face.ascender())),
           "ItalicAngle"=>0,"StemV"=>90,"FontFile2"=>file
        });
        let cid=doc.add_object(dictionary!{
       "Type"=>"Font","Subtype"=>"CIDFontType2","BaseFont"=>name,
       "CIDSystemInfo"=>dictionary!{"Registry"=>Object::string_literal("Adobe"),"Ordering"=>Object::string_literal("Identity"),"Supplement"=>0},
       "FontDescriptor"=>descriptor,"CIDToGIDMap"=>"Identity","W"=>widths
    });
        let unicode = doc.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
        doc.set_object(self.id,dictionary!{
       "Type"=>"Font","Subtype"=>"Type0","BaseFont"=>name,"Encoding"=>"Identity-H","DescendantFonts"=>vec![cid.into()],"ToUnicode"=>unicode
    });
        Ok(())
    }
}
