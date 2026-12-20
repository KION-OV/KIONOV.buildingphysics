//! Small, deterministic PDF writer. Glyph widths and Unicode maps come from the
//! very same embedded fonts as the native application. Coordinates are in pt.
use crate::{model::*, report, rules, study::*};
pub mod plans;
pub mod expertise;
pub mod static137;
pub(crate) mod submission;
pub(crate) mod junction;
pub(crate) mod photos;
pub(crate) mod forms;
pub(crate) mod application;
pub(crate) mod import;
pub(crate) mod workbook;
use anyhow::{Context, Result};
use flate2::{Compression, write::ZlibEncoder};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use ttf_parser::Face;
const REG: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/Inter-SemiBold.ttf");
const DARK: &str = "0.067 0.125 0.2";
const SLATE: &str = "0.32 0.39 0.47";
const PET: &str = "0 0.43 0.51";
const PALE: &str = "0.925 0.963 0.97";
const GREY: &str = "0.85 0.88 0.91";
const AMBER: &str = "0.55 0.26 0.03";
const H: f32 = 842.;
const W: f32 = 595.;
const X: f32 = 39.;
const R: f32 = W - X;

#[derive(Default)]
struct Pdf {
    list: Vec<Vec<u8>>,
}
impl Pdf {
    fn add(&mut self, v: impl Into<Vec<u8>>) -> usize {
        self.list.push(v.into());
        self.list.len()
    }
    fn stream(&mut self, raw: &[u8], meta: &str) -> Result<usize> {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(raw)?;
        let c = z.finish()?;
        let mut bytes = format!(
            "<< /Length {} /Filter /FlateDecode {meta} >>\nstream\n",
            c.len()
        )
        .into_bytes();
        bytes.extend(c);
        bytes.extend(b"\nendstream");
        Ok(self.add(bytes))
    }
    fn finish(self) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xf4\xfe\xf7\xaa\n".to_vec();
        let n = self.list.len() + 1;
        let mut table = format!("xref\n0 {n}\n0000000000 65535 f \n");
        for (i, obj) in self.list.into_iter().enumerate() {
            writeln!(&mut table, "{:010} 00000 n ", out.len()).unwrap();
            writeln!(&mut out, "{} 0 obj", i + 1).unwrap();
            out.extend(obj);
            out.extend(b"\nendobj\n");
        }
        let x = out.len();
        write!(
            &mut out,
            "{table}trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n"
        )
        .unwrap();
        out
    }
}
struct Font {
    face: Face<'static>,
    raw: &'static [u8],
    used: BTreeMap<u16, char>,
    name: &'static str,
}
impl Font {
    fn new(name: &'static str, raw: &'static [u8]) -> Result<Self> {
        Ok(Self {
            face: Face::parse(raw, 0).ok().context("Inter")?,
            raw,
            used: BTreeMap::new(),
            name,
        })
    }
    fn g(&self, c: char) -> ttf_parser::GlyphId {
        self.face
            .glyph_index(c)
            .or_else(|| self.face.glyph_index('?'))
            .unwrap()
    }
    fn width(&self, id: u16) -> f32 {
        self.face
            .glyph_hor_advance(ttf_parser::GlyphId(id))
            .unwrap_or_default() as f32
            / self.face.units_per_em() as f32
    }
    fn measure(&self, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.width(self.g(c).0) * size).sum()
    }
    fn fitted(&self, s: &str, pt: f32, width: f32) -> String {
        let mut actual = s.replace(['\r', '\n', '\t'], " ");
        if self.measure(&actual, pt) > width {
            let max = width - self.measure("…", pt);
            let mut w = 0.;
            let end = actual
                .char_indices()
                .find(|(_, c)| {
                    w += self.width(self.g(*c).0) * pt;
                    w > max
                })
                .map(|(i, _)| i)
                .unwrap_or(actual.len());
            actual.truncate(end);
            actual.push('…')
        }
        actual
    }
    fn wrapped(&self, text: &str, pt: f32, limit: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let space = self.measure(" ", pt);
        let mut width = 0.;
        for word in text.split_whitespace() {
            let word_width = self.measure(word, pt);
            if !line.is_empty() && width + space + word_width > limit {
                lines.push(std::mem::take(&mut line));
                width = 0.;
            }
            if !line.is_empty() {
                line.push(' ');
                width += space;
            }
            if word_width <= limit {
                // A whole word fits on an empty line, so never split its ending.
                line.push_str(word);
                width += word_width;
            } else {
                // Long external identifiers, paths and source references.
                for c in word.chars() {
                    let advance = self.width(self.g(c).0) * pt;
                    if !line.is_empty() && width + advance > limit {
                        lines.push(std::mem::take(&mut line));
                        width = 0.;
                    }
                    width += advance;
                    line.push(c);
                }
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }
    fn encode(&mut self, s: &str) -> String {
        let mut text = String::new();
        for c in s.chars() {
            let id = self.g(c).0;
            self.used.entry(id).or_insert(c);
            write!(text, "{id:04X}").unwrap();
        }
        text
    }
    fn mapping(&self) -> Result<(String, Vec<(u16, u32)>)> {
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /KIONOV-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let mut widths = Vec::new();
        let used = self.used.iter().collect::<Vec<_>>();
        for chunk in used.chunks(90) {
            writeln!(cmap, "{} beginbfchar", chunk.len())?;
            for &(id, c) in chunk {
                widths.push((*id, (self.width(*id) * 1000.).round() as u32));
                write!(cmap, "<{id:04X}> <")?;
                for a in c.encode_utf16(&mut [0u16; 2]) {
                    write!(cmap, "{a:04X}")?
                }
                cmap.push_str(">\n");
            }
            cmap.push_str("endbfchar\n")
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        Ok((cmap, widths))
    }
    fn write(&self, p: &mut Pdf) -> Result<usize> {
        let file = p.stream(self.raw, &format!("/Length1 {}", self.raw.len()))?;
        let name = self.name;
        let unit = 1000. / self.face.units_per_em() as f32;
        let coord = |x: i16| (x as f32 * unit).round() as i32;
        let b = self.face.global_bounding_box();
        let descriptor=p.add(format!("<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /Ascent {} /Descent {} /CapHeight {} /ItalicAngle 0 /StemV 90 /FontFile2 {file} 0 R >>",
   coord(b.x_min),coord(b.y_min),coord(b.x_max),coord(b.y_max),coord(self.face.ascender()),coord(self.face.descender()),coord(self.face.capital_height().unwrap_or(self.face.ascender()))));
        let (cmap, entries) = self.mapping()?;
        let mut widths = String::from("[");
        for (id, width) in entries {
            write!(widths, "{id} [{width}] ")?;
        }
        widths.push(']');
        let mapping = p.stream(cmap.as_bytes(), "")?;
        let descendant=p.add(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /CIDToGIDMap /Identity /W {widths} >>"));
        Ok(p.add(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{descendant} 0 R] /ToUnicode {mapping} 0 R >>")))
    }
}
struct Book {
    fonts: [Font; 2],
    pages: Vec<String>,
    page_sizes: BTreeMap<usize, (f32, f32)>,
    drawing_pages: BTreeMap<String, Vec<usize>>,
    content: String,
    y: f32,
    l: Lang,
    tag: String,
    heading: String,
}
impl Book {
    fn new(l: Lang, tag: String) -> Result<Self> {
        Ok(Self {
            fonts: [
                Font::new("Inter-Regular", REG)?,
                Font::new("Inter-SemiBold", BOLD)?,
            ],
            pages: vec![],
            page_sizes: BTreeMap::new(),
            drawing_pages: BTreeMap::new(),
            content: String::new(),
            y: 0.,
            l,
            tag,
            heading: String::new(),
        })
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: &str) {
        writeln!(
            self.content,
            "{col} rg {x:.2} {:.2} {w:.2} {h:.2} re f",
            H - h - y
        )
        .unwrap()
    }
    fn text(&mut self, x: f32, y: f32, s: &str, pt: f32, b: usize, color: &str, width: f32) {
        let font = &mut self.fonts[b];
        let actual = font.fitted(s, pt, width);
        let buf = font.encode(&actual);
        writeln!(
            self.content,
            "BT /F{b} {pt} Tf {color} rg 1 0 0 1 {x:.2} {:.2} Tm <{buf}> Tj ET",
            H - y
        )
        .unwrap();
    }
    fn right(&mut self, x: f32, y: f32, s: &str, pt: f32, b: usize, col: &str, width: f32) {
        let w = self.fonts[b].measure(s, pt).min(width);
        self.text(x - w, y, s, pt, b, col, width)
    }
    fn page(&mut self, name: &str) {
        if !self.content.is_empty() {
            self.pages.push(std::mem::take(&mut self.content))
        }
        self.heading = name.into();
        let l = self.l;
        self.content
            .push_str("q 82 0 0 18.22 39 793 cm /Logo Do Q\n");
        self.text(121., 46., ".buildingphysics", 12.5, 0, DARK, 134.);
        self.right(
            R,
            45.,
            l.t(
                "ARBEITSBERICHT   /   ENTWICKLUNG",
                "RELAZIONE DI LAVORO   /   SVILUPPO",
            ),
            9.,
            1,
            PET,
            243.,
        );
        self.rect(X, 64., R - X, 0.65, GREY);
        self.rect(X, 786., R - X, 0.65, GREY);
        self.text(
            X,
            805.,
            l.t(
                "Nicht validiert · kein formeller Nachweis",
                "Non validato · non costituisce verifica formale",
            ),
            9.,
            1,
            AMBER,
            360.,
        );
        self.right(
            R,
            805.,
            &format!("v{RELEASE}    /    {:02}", self.pages.len() + 1),
            9.,
            0,
            SLATE,
            144.,
        );
        let tag = self.tag.clone();
        self.text(X, 89., &tag, 9., 1, PET, R - X);
        self.text(X, 118., name, 21., 1, DARK, R - X);
        self.y = 136.;
    }
    fn space(&mut self, h: f32) {
        if self.y + h > 771. {
            let name = self.heading.clone();
            self.page(&name)
        }
    }
    fn sub(&mut self, s: &str) {
        self.space(51.);
        self.y += 19.;
        self.text(X, self.y, s, 12., 1, DARK, R - X);
        self.y += 9.
    }
    fn para(&mut self, text: &str, color: &str) {
        let pt = 9.4;
        for line in self.fonts[0].wrapped(text, pt, R - X - 0.5) {
            self.space(15.);
            self.text(X, self.y + 11., &line, pt, 0, color, R - X);
            self.y += 14.;
        }
        self.y += 4.;
    }
    fn row(&mut self, cells: &[&str], cols: &[f32], header: bool) {
        let h = if header { 22. } else { 19. };
        self.space(h);
        if header {
            self.rect(X, self.y, R - X, h, PALE)
        } else {
            self.rect(X, self.y + h - 0.65, R - X, 0.45, GREY)
        }
        let mut x = X;
        for (i, (s, w)) in cells.iter().zip(cols).enumerate() {
            let color = if header {
                PET
            } else if i == 0 {
                DARK
            } else {
                SLATE
            };
            self.text(
                x + 6.,
                self.y + h * 0.68,
                s,
                if header { 8.8 } else { 9. },
                usize::from(header || i == 0),
                color,
                w - 10.,
            );
            x += w
        }
        self.y += h;
    }
    // Identifiers and adjacent room names must survive the PDF export intact.
    fn wrapped_row(&mut self, head: &[&str], cols: &[f32], cells: &[&str], reserve: f32) {
        self.wrapped_row_spacing(head, cols, cells, reserve, 8.)
    }
    fn wrapped_row_spacing(
        &mut self,
        head: &[&str],
        cols: &[f32],
        cells: &[&str],
        reserve: f32,
        padding: f32,
    ) {
        let lines: Vec<_> = cells
            .iter()
            .zip(cols)
            .enumerate()
            .map(|(i, (v, w))| self.fonts[usize::from(i == 0)].wrapped(v, 9., w - 10.5))
            .collect();
        let rows = lines.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let mut start = 0;
        while start < rows {
            let needed = (rows - start) as f32 * 11. + padding + reserve;
            if self.y + needed > 771. && self.y > 158. {
                let name = self.heading.clone();
                self.page(&name);
                self.row(head, cols, true);
            }
            let count = (rows - start).min(((771. - self.y - padding) / 11.).floor() as usize);
            let mut x = X;
            for (i, (v, w)) in lines.iter().zip(cols).enumerate() {
                for (j, text) in v.iter().skip(start).take(count).enumerate() {
                    self.text(
                        x + 6.,
                        self.y + 9. + 0.5 * padding + j as f32 * 11.,
                        text,
                        9.,
                        usize::from(i == 0),
                        if i == 0 { DARK } else { SLATE },
                        w - 10.,
                    );
                }
                x += w;
            }
            self.y += count as f32 * 11. + padding;
            self.rect(X, self.y - 0.65, R - X, 0.45, GREY);
            start += count;
        }
    }
    fn finish(self) -> Result<Vec<u8>> {
        self.finish_at(W, H)
    }
    fn finish_at(mut self, width: f32, height: f32) -> Result<Vec<u8>> {
        self.pages.push(self.content);
        let mut pdf = Pdf::default();
        pdf.add("<< /Type /Catalog /Pages 2 0 R >>");
        pdf.add("");
        let image = crate::ui::style::png(include_bytes!("../assets/Logo.png"));
        let rgb = image
            .pixels
            .iter()
            .flat_map(|p| {
                let a = 255 - p.a();
                [
                    p.r().saturating_add(a),
                    p.g().saturating_add(a),
                    p.b().saturating_add(a),
                ]
            })
            .collect::<Vec<_>>();
        let logo=pdf.stream(&rgb,&format!("/Type /XObject /Subtype /Image /ColorSpace /DeviceRGB /BitsPerComponent 8 /Width {} /Height {}",image.width(),image.height()))?;
        let font = self.fonts[0].write(&mut pdf)?;
        let semibold = self.fonts[1].write(&mut pdf)?;
        let mut kids = String::new();
        for (index, page) in self.pages.iter().enumerate() {
            let (width, height) = self.page_sizes.get(&index).copied().unwrap_or((width, height));
            let stream = pdf.stream(page.as_bytes(), "")?;
            let id=pdf.add(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /Font << /F0 {font} 0 R /F1 {semibold} 0 R >> /XObject << /Logo {logo} 0 R >> >> /Contents {stream} 0 R >>"));
            write!(kids, "{id} 0 R ")?;
        }
        pdf.list[1] = format!(
            "<< /Type /Pages /Count {} /Kids [{kids}] >>",
            self.pages.len()
        )
        .into_bytes();
        Ok(pdf.finish())
    }
}

pub fn render(study: &Study, l: Lang) -> Result<Vec<u8>> {
    let s = study;
    let p = &s.project;
    let c = s.case();
    let z = &c.model.zones[s.zone];
    let site = &p.site;
    let package = rules::pack(site);
    let mut b = Book::new(
        l,
        format!(
            "{}  /  {}  /  REV. {}  /  {} {}  /  {}  /  {}",
            p.name,
            p.sheet,
            c.model.revision,
            l.t("VARIANTE", "VARIANTE"),
            c.name,
            site.country,
            site.date
        ),
    )?;
    b.page(l.t("Ergebnisse im Vergleich", "Confronto dei risultati"));
    b.para(
        &format!(
            "{} · {} · {} · {} · {} · {}",
            site.city,
            package.name(l),
            rules::kind(l, &site.kind),
            rules::use_case(l, &site.use_case),
            z.name,
            if p.sample {
                l.t(
                    "Muster mit angenommenen Eingaben",
                    "Esempio con dati ipotetici",
                )
            } else {
                l.t("Eigene Eingaben", "Dati di progetto")
            }
        ),
        SLATE,
    );
    let metrics = report::metrics(s, s.selected, l);
    let base = report::metrics(s, 0, l);
    let widths = [203., 82., 76., 82., 74.];
    b.row(
        &[
            l.t("Kennwert", "Grandezza"),
            l.t("Einheit", "Unità"),
            "A",
            &format!("{} {}", l.t("Auswahl", "Scelta"), c.name),
            "Δ",
        ],
        &widths,
        true,
    );
    for (q, m) in metrics.iter().zip(&base) {
        let delta = report::delta(s, s.selected, q, m)
            .map(|x| l.num(x, q.precision))
            .unwrap_or_else(|| "–".into());
        b.row(
            &[&q.name, q.unit, &m.formatted(l), &q.formatted(l), &delta],
            &widths,
            false,
        )
    }
    b.y += 9.;
    b.para(l.t("Der Strich steht für einen fehlenden, veralteten oder nicht anwendbaren Wert. Energie umfasst den Wetterzeitraum. Licht und Schall gelten für den gewählten Raum. Die Oktavbandwerte sind unbewertet.","Il trattino indica un dato assente, superato o non applicabile. L’energia riguarda il periodo meteo. Luce e acustica si riferiscono al locale scelto. Livelli in ottava non ponderati."),SLATE);
    if let (Some(a), Some(z)) = (p.weather.hours.first(), p.weather.hours.last()) {
        b.para(
            &format!(
                "{}  ·  {} h  ·  {} – {} UTC",
                p.weather.source,
                p.weather.hours.len(),
                (a.time - chrono::Duration::hours(1)).format("%d.%m.%Y %H:%M"),
                z.time.format("%d.%m.%Y %H:%M")
            ),
            PET,
        )
    }
    let components = report::component_lines(s, l);
    if !components.is_empty() {
        b.page(l.t("Bauteile und Flächen", "Elementi e superfici"));
        b.para(l.t("Wände sind netto erfasst. H enthält hier nur den Anteil einer Außenfläche. Innenwände und Geschossdecken verbinden Räume, ihre Zeilen tragen nichts zu H der Hülle bei. Angaben zur Herkunft und die genauen Zuordnungen stehen in der Bauteil-CSV.",
        "Le pareti sono al netto delle aperture. H in tabella rappresenta il contributo di ciascuna superficie esterna. Pareti interne e solai interpiano collegano locali e non contribuiscono a H dell’involucro. Fonti e assegnazioni dettagliate si trovano nel CSV degli elementi."),SLATE);
        let widths = [115., 158., 69., 54., 62., 59.];
        let head = [
            l.t("Bauteil", "Elemento"),
            l.t("Lage", "Posizione"),
            l.t("Typ", "Tipo"),
            "A · m²",
            "U · W/m²K",
            "H · W/K",
        ];
        b.row(&head, &widths, true);
        let n = components.len();
        for (i, t) in components.into_iter().enumerate() {
            b.wrapped_row(
                &head,
                &widths,
                &[
                    &t.name,
                    &t.location,
                    &t.product,
                    &l.num(t.area, 2),
                    &t.u.map(|v| l.num(v, 3)).unwrap_or_else(|| "–".into()),
                    &t.h.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into()),
                ],
                if i + 1 == n { 51. } else { 0. },
            );
        }
        if let Some(Output::Heat(h)) = s.output(Method::Heat) {
            let bridges = c.bridge_h()?;
            b.sub(&format!(
                "{} {} W/K   ·   {} {} W/K",
                l.t("Wärmebrücken", "Ponti termici"),
                l.num(bridges, 2),
                l.t("H gesamt", "H totale"),
                l.num(h.h, 2)
            ));
        }
        b.page(l.t("Aufbauten und Quellen", "Tipi e fonti"));
        b.para(l.t("Die Schichten stehen in Einbaureihenfolge. Parallele Materialanteile gelten innerhalb einer Lage. R und Ln sind Oktavwerte für den gesamten Aufbau. Ein Strich steht für einen fehlenden Wert.",
            "Strati elencati nell’ordine di posa. Le quote parallele valgono nello stesso strato. R e Ln sono dati in ottave dell’intero elemento. Un trattino indica un dato mancante."),SLATE);
        for e in c.parts.products.values() {
            let p = &e.part;
            b.space(110.);
            let label = format!(
                "{} · {}",
                p.kind.name(l == Lang::It),
                p.title(l == Lang::It)
            );
            for line in b.fonts[1].wrapped(&label, 12., R - X - 0.5) {
                b.sub(&line);
            }
            let source = if p.source == "Synthetisches Beispiel / Esempio sintetico" {
                l.t("Synthetisches Beispiel", "Esempio sintetico")
            } else {
                &p.source
            };
            b.para(source, SLATE);
            if let Some(w) = &p.window {
                b.para(
                    &format!(
                        "Ug {} · Uf {} W/(m²K) · Ψg {} W/(mK) · {} {} mm · g {} · τv {}",
                        l.num(w.ug, 3),
                        l.num(w.uf, 3),
                        l.num(w.edge_psi, 4),
                        l.t("Rahmen", "Telaio"),
                        l.num(w.frame_mm, 2),
                        l.num(w.g, 3),
                        l.num(w.tau, 3)
                    ),
                    SLATE,
                );
                if let Some(uw) = w.declared_uw {
                    b.para(
                        &format!(
                            "{} {} W/(m²K)",
                            l.t("Uw deklariert", "Uw dichiarato"),
                            l.num(uw, 3)
                        ),
                        SLATE,
                    );
                }
            } else if let Some(ud) = p.ud {
                b.para(&format!("Ud {} W/(m²K)", l.num(ud, 3)), SLATE);
            } else {
                use crate::library::components::Kind;
                let order = match p.kind {
                    Kind::Slab => l.t("Oben nach unten", "Dall’alto in basso"),
                    Kind::Floor => l.t("Erdreich zum Raum", "Dal terreno al locale"),
                    Kind::Partition => l.t("Seite A nach B", "Dal lato A al lato B"),
                    _ => l.t("Außen nach innen", "Dall’esterno all’interno"),
                };
                b.para(
                    &format!(
                        "{} · {} mm · U {} W/(m²K) · Rsi {} · Rse {} m²K/W",
                        order,
                        l.num(p.width(), 2),
                        l.num(e.opaque_u(), 4),
                        l.num(p.rsi, 3),
                        l.num(p.rse, 3)
                    ),
                    PET,
                );
                let mut layers = Vec::new();
                let mat = |id: &str| {
                    let name = &e.materials[id].name;
                    let (de, it) = name.split_once(" / ").unwrap_or((name, name));
                    l.t(de, it).to_owned()
                };
                for layer in &p.layers {
                    let mut line = format!("{} {} mm", mat(&layer.material), l.num(layer.mm, 2));
                    if let Some(x) = &layer.parallel {
                        line.push_str(&format!(
                            " ({} % {})",
                            l.num(x.fraction * 100., 2),
                            mat(&x.material)
                        ));
                    }
                    layers.push(line);
                }
                b.para(&layers.join("  ·  "), SLATE);
            }
            if let Some(source) = &p.acoustic_source {
                let band = |v: Option<[f64; 7]>| v.map_or_else(|| "–".into(), |x| l.num(x[3], 1));
                let mut sound = format!("500 Hz · R {} dB · Ln {} dB", band(p.r_db), band(p.ln_db));
                if source != &p.source {
                    sound.push_str(&format!(" · {source}"));
                }
                b.para(&sound, SLATE);
            }
        }
        b.para(l.t("Die Tabellen Schichten und Schallwerte sowie die Bauteilbibliothek liegen im Berichtsordner.","Le tabelle degli strati e dei dati acustici e la libreria si trovano nella cartella della relazione."),PET);
    }
    b.page(l.t("Eingaben und Rechenverfahren", "Dati e metodi di calcolo"));
    if let Some(key) = &c.section {
        let key = c
            .model
            .inventory()
            .0
            .get(key)
            .map(|t| t.display_id())
            .unwrap_or_default();
        b.para(
            &format!(
                "{} · {key} · {}",
                l.t("Detail", "Dettaglio"),
                c.selected_part()
                    .map(|e| e.part.title(l == Lang::It))
                    .unwrap_or_default()
            ),
            SLATE,
        );
    }
    b.sub(l.t(
        "Wandaufbau von außen nach innen",
        "Strati della parete dall’esterno all’interno",
    ));
    let w = [159., 63., 90., 76., 74., 55.];
    let material_head = [
        l.t("Material", "Materiale"),
        "d · mm",
        "λ · W/(mK)",
        "ρ · kg/m³",
        "c · J/(kgK)",
        "μ",
    ];
    b.row(&material_head, &w, true);
    for (i, d) in c.fabric.layers.iter().enumerate() {
        let mut v = d.name.split(" / ");
        let label = v.next().unwrap_or(&d.name);
        let label = l.t(label, v.next().unwrap_or(label));
        b.wrapped_row(
            &material_head,
            &w,
            &[
                label,
                &l.num(d.mm, 2),
                &l.num(d.conductivity, 5),
                &l.num(d.density, 2),
                &l.num(d.capacity, 2),
                &l.num(d.mu, 2),
            ],
            if c.fabric.strip_at(i).is_some() {
                22.
            } else {
                0.
            },
        );
        if let Some(s) = c.fabric.strip_at(i) {
            b.para(
                &format!(
                    "{} {} % · λ {} W/(mK) · ρ {} kg/m³ · c {} J/(kgK)",
                    l.t("Parallel", "Parallelo"),
                    l.num(s.fraction * 100., 2),
                    l.num(s.conductivity, 5),
                    l.num(s.density, 2),
                    l.num(s.capacity, 2)
                ),
                SLATE,
            );
        }
    }
    let f = &c.fabric;
    let d = &c.detail;
    let u = c.usage_for(z);
    b.y += 7.;
    b.para(
        &format!(
            "Rsi {} m²K/W · Rse {} m²K/W · Ti {} °C · Te {} °C · {} {} W/(m²K)",
            l.num(f.rsi, 3),
            l.num(f.rse, 3),
            l.num(f.inside, 1),
            l.num(f.outside, 1),
            l.t("Uw-Vorgabe", "Uw base"),
            l.num(f.uw, 3)
        ),
        SLATE,
    );
    b.para(
        &format!(
            "{} · {} × {} m · {} {} mm · {} {} mm · N = {}",
            l.t("Anschluss", "Nodo"),
            l.num(d.width, 3),
            l.num(d.height, 3),
            l.t("Fuge", "Giunto"),
            l.num(d.strip_mm, 1),
            l.t("Anker", "Ancoraggio"),
            l.num(if d.three_d { d.anchor_mm } else { 0. }, 1),
            d.resolution
        ),
        SLATE,
    );
    if !p.component {
        b.para(
            &format!(
                "{} · {} m² · {} m³ · {}–{} h · {}–{} °C · {} 1/h · {} {}",
                z.name,
                l.num(z.area, 2),
                l.num(z.volume, 2),
                u.start_hour,
                u.end_hour,
                l.num(u.heat, 1),
                l.num(u.cool, 1),
                l.num(u.air_change, 2),
                l.num(u.occupancy, 1),
                l.t("Personen", "persone")
            ),
            SLATE,
        );
    }
    b.sub(l.t(
        "Aktuelle Läufe der Auswahl",
        "Calcoli aggiornati della selezione",
    ));
    let w = [126., 199., 69., 123.];
    b.row(
        &[
            l.t("Fachbereich", "Ambito"),
            l.t("Ansatz", "Modello"),
            l.t("Dauer", "Durata"),
            "SHA-256 · 16",
        ],
        &w,
        true,
    );
    for m in Method::ALL {
        if !m.applies(p) {
            continue;
        }
        let names = [
            ("Stationäres Schichtmodell", "Modello a strati stazionario"),
            ("Finite Volumen · stationär", "Volumi finiti stazionari"),
            ("Mehrzonenmodell · stündlich", "Modello multizona orario"),
            (
                "Rückwärtige Strahlverfolgung",
                "Tracciamento inverso dei raggi",
            ),
            ("Strahlen und Spiegelquellen", "Raggi e sorgenti immagine"),
            ("Hygro3D · instationär", "Hygro3D · transitorio"),
        ];
        let rec = s.active(m, s.selected, s.zone);
        let dur = rec
            .map(|r| format!("{} ms", r.elapsed_ms))
            .unwrap_or_else(|| "–".into());
        let id = rec
            .map(|r| r.stamp.chars().take(16).collect::<String>())
            .unwrap_or_else(|| "–".into());
        b.row(
            &[
                m.name(l),
                &format!("{} · {}", l.pair(names[m.index()]), m.version()),
                &dur,
                &id,
            ],
            &w,
            false,
        )
    }
    b.y += 6.;
    if let Some(Output::Bridge(v)) = s.output(Method::Bridge) {
        let sh = v.field.shape();
        b.para(
            &format!(
                "{}  {} × {} × {} · fRsi {} · ΔQ {:.3e} {}",
                l.t("Netz", "Griglia"),
                sh[0],
                sh[1],
                sh[2],
                l.num(v.factor, 4),
                (v.field.q_inner - v.field.q_outer).abs(),
                if sh[2] == 1 { "W/m" } else { "W" }
            ),
            SLATE,
        )
    }
    if let Some(Output::Hygro(run)) = s.output(Method::Hygro) {
        b.para(
            &format!(
                "Hygro3D · {} h · Δm {:.3e} kg · ΔQ {:.3e} J · SHA-256 {}",
                run.result.weather_hours,
                run.result.water_balance_kg,
                run.result.heat_balance_j,
                run.digest
            ),
            SLATE,
        )
    }
    if let Some(Output::Light(a)) = s.output(Method::Light) {
        b.para(
            &format!(
                "{} · {} {} · {} {} · {} {} · {} lx / {} lx",
                l.t("Licht", "Luce"),
                a.points,
                l.t("Messpunkte", "punti"),
                a.rays,
                l.t("Strahlen je Punkt", "raggi per punto"),
                a.bounces,
                l.t("Reflexionen", "riflessioni"),
                l.num(c.optics.sky_lux, 0),
                l.num(c.optics.sun_lux, 0)
            ),
            SLATE,
        )
    }
    if let Some(Output::Sound(a)) = s.output(Method::Sound) {
        if !c.parts.is_empty() {
            b.space(216.);
        }
        b.sub(l.t("Schall · Oktavbänder", "Acustica · Bande d’ottava"));
        let w = [56., 63., 65., 74., 80., 89., 70.];
        b.row(
            &[
                "Hz",
                "T₃₀ · s",
                "D · dB",
                "L · dB",
                l.t("Anlage · dB", "Impianto · dB"),
                l.t("Innen · dB", "Interno · dB"),
                "R · dB",
            ],
            &w,
            true,
        );
        for x in &a.bands {
            let n = |q: Option<f64>, i| q.map(|v| l.num(v, i)).unwrap_or_else(|| "–".into());
            b.row(
                &[
                    &x.hz.to_string(),
                    &n(x.rt, 3),
                    &n(x.air, 1),
                    &n(x.impact, 1),
                    &n(x.plant, 1),
                    &n(x.outdoor, 1),
                    &n(x.glass, 1),
                ],
                &w,
                false,
            );
        }
        b.y += 4.;
        b.para(
            &format!("{} · {}", l.t("Datenquelle", "Fonte"), c.sound.provenance),
            SLATE,
        );
    }
    b.page(l.t("Prüfstand und Quellen", "Controlli e fonti"));
    b.para(
        &format!(
            "{} · {} · {} · {} · {} · {}",
            package.name(l),
            if site.region.is_empty() {
                l.t("Region offen", "Regione da definire")
            } else {
                &site.region
            },
            site.city,
            site.date,
            rules::use_case(l, &site.use_case),
            package.edition
        ),
        PET,
    );
    b.para(
        &format!(
            "{} · {} · {}",
            package.level(l, 0),
            package.level(l, 1),
            package.level(l, 2)
        ),
        SLATE,
    );
    let w = [184., 117., 216.];
    b.row(
        &[
            l.t("Thema", "Ambito"),
            l.t("Status", "Stato"),
            l.t("Formelle Freigabe", "Approvazione formale"),
        ],
        &w,
        true,
    );
    let notes = p.notes.get(&site.key());
    for (i, name) in SUBJECTS.iter().enumerate() {
        let selected = notes.and_then(|m| m.get(&i)).filter(|n| n.include);
        b.row(
            &[
                l.pair(*name),
                rules::state(package, site, i, selected).name(l),
                l.t("Gesperrt", "Non disponibile"),
            ],
            &w,
            false,
        );
        if let Some(n) = selected {
            b.y += 3.;
            let words = [
                &n.source,
                &n.edition,
                &n.clause,
                &n.reference,
                &n.contact,
                &n.question,
            ]
            .into_iter()
            .filter(|v| !v.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" · ");
            b.para(&words, SLATE);
        }
    }
    b.sub(l.t("Offene Punkte und Grenzen", "Questioni aperte e limiti"));
    for t in report::checks(s, l) {
        b.para(&t, AMBER)
    }
    b.para(l.t("Die Modellgeometrie des Details ist separat festgelegt. Netz, Materialwerte, Eingabedaten und Modellannahmen sind vor einer Verwendung zu prüfen. Vollständige Eingaben und aktuelle Rechenstände stehen in der zugehörigen JSON-Datei.","La geometria del dettaglio è definita separatamente. Prima dell’uso verificare griglia, materiali, dati e ipotesi di modello. Il file JSON allegato contiene dati e calcoli aggiornati."),SLATE);
    b.sub(l.t("Datenstand · SHA-256", "Impronte dei dati · SHA-256"));
    b.para(
        &format!(
            "{} · {}",
            l.t("Geometrie", "Geometria"),
            crate::store::fingerprint(&c.model)
        ),
        SLATE,
    );
    if !p.weather.digest.is_empty() {
        b.para(
            &format!("{} · {}", l.t("Wetter", "Meteo"), p.weather.digest),
            SLATE,
        )
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_wraps_whole_words_and_keeps_long_ids() -> Result<()> {
        let font = Font::new("Inter-Regular", REG)?;
        let text = "Der Strich steht für einen fehlenden, veralteten oder nicht anwendbaren Wert. Energie umfasst den Wetterzeitraum. Licht und Schall gelten für den gewählten Raum. Die Oktavbandwerte sind unbewertet.";
        let width = R - X - 0.5;
        let lines = font.wrapped(text, 9.4, width);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), text);
        let source = "prova-dati-äöü/".repeat(75);
        let lines = font.wrapped(&source, 9.4, width);
        assert!(lines.iter().all(|l| font.measure(l, 9.4) <= width + 0.05));
        assert_eq!(lines.concat(), source);
        let bold = Font::new("Inter-SemiBold", BOLD)?;
        for lang in [Lang::De, Lang::It] {
            for method in Method::ALL {
                assert!(bold.measure(method.name(lang), 9.) <= 116.);
            }
        }
        Ok(())
    }
}
