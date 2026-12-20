//! Anlage 8 A.10. A window facing a cold room stays a window in the model.
//! Only the energy calculation treats the entire opening as one U-value
//! in the internal door table. Both host tables deduct the openings.
use super::*;
use crate::{library::components::Spec, model::Opening};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Link {
    pub key: String,
    pub product: String,
    pub wall: String,
    pub room: usize,
    pub row: usize,
    pub buffer: bool,
    pub window: bool,
    pub declared: bool,
    pub width: f64,
    pub height: f64,
    pub u: f64,
    pub glass: Option<f64>,
}
impl Link {
    pub fn new(
        o: &Opening,
        wall: &str,
        room: usize,
        row: usize,
        buffer: bool,
        spec: &Spec,
    ) -> Result<Self> {
        let window = o.window();
        let (u, glass, declared) = if window {
            let g = spec.part.window.as_ref().context("Fenster / Finestra")?;
            let p = g.pane(o.width(), o.height).map_err(anyhow::Error::msg)?;
            (p.uw, Some(p.clear), g.declared_uw.is_some())
        } else {
            (spec.part.ud.context("Ud")?, None, false)
        };
        ensure!(u.is_finite() && u > 0., "U · {}", o.id);
        Ok(Self {
            key: format!("{}-{}", if window { "F" } else { "T" }, o.id),
            product: spec.part.key(),
            wall: wall.into(),
            room: room + 1,
            row,
            buffer,
            window,
            declared,
            width: o.width(),
            height: o.height,
            u,
            glass,
        })
    }
    pub fn sheet(&self) -> &'static str {
        if self.window && !self.buffer {
            WINDOWS
        } else {
            DOORS
        }
    }
    pub fn source(&self, l: Lang) -> &'static str {
        if !self.window {
            "Ud"
        } else if self.declared {
            l.t("Uw laut Leistungserklärung", "Uw da DoP")
        } else {
            l.t(
                "Uw aus Glas, Rahmen und Randverbund",
                "Uw da vetro, telaio e bordo",
            )
        }
    }
    pub fn area(&self) -> f64 {
        self.width * self.height
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reading {
    pub link: Link,
    pub area: Option<f64>,
    pub glass: Option<f64>,
    pub u: Option<f64>,
    pub transmission: Option<f64>,
    pub wall_row: Option<usize>,
    pub gross: Option<f64>,
    pub deducted: f64,
    pub opaque: Option<f64>,
    pub wall_u: Option<f64>,
    pub factor: Option<f64>,
    pub wall_transmission: Option<f64>,
    pub matched: bool,
}
impl Reading {
    fn host(&self) -> &'static str {
        if self.link.buffer { FLOOR } else { OUTSIDE }
    }
    fn panes(&self) -> bool {
        self.link.sheet() == WINDOWS
    }
    fn check(&self) -> Option<bool> {
        let l = &self.link;
        let a = l.area();
        let opaque = self.gross? - self.deducted;
        let fi = self.factor?;
        Some(
            fi >= 0.
                && self.wall_u? > 0.
                && opaque >= -1e-7
                && same(self.opaque?, opaque)
                && same(self.wall_transmission?, opaque * self.wall_u? * fi)
                && same(self.area?, a)
                && same(self.u?, l.u)
                && (!self.panes() || same(self.glass?, l.glass?))
                && same(self.transmission?, a * l.u * fi),
        )
    }
    pub fn cells(&self, include_wall: bool) -> Vec<(String, &'static str, String, Option<f64>)> {
        let mut list = Vec::new();
        let l = &self.link;
        for (name, col, value) in if self.panes() {
            vec![
                ("area", "L", self.area),
                ("glass", "M", self.glass),
                ("u", "N", self.u),
                ("h", "O", self.transmission),
            ]
        } else {
            vec![("area", "H", self.area), ("h", "I", self.transmission)]
        } {
            list.push((
                format!("opening-{}-{name}", l.key),
                l.sheet(),
                format!("{col}{}", l.row),
                value,
            ))
        }
        if include_wall && let Some(n) = self.wall_row {
            for ((what, v), col) in [
                ("area", self.opaque),
                ("u", self.wall_u),
                ("factor", self.factor),
                ("h", self.wall_transmission),
            ]
            .into_iter()
            .zip(if l.buffer {
                ["L", "M", "N", "O"]
            } else {
                ["M", "N", "O", "P"]
            }) {
                list.push((
                    format!("opening-host-{}-{what}", l.wall),
                    self.host(),
                    format!("{col}{n}"),
                    v,
                ));
            }
        }
        list
    }
}
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-7 + 1e-9 * a.abs().max(b.abs())
}

pub(super) fn read(t: &Template, plan: &Plan, calc: &mut Calculation<'_>) -> Vec<Reading> {
    let mut value = |sheet: &str, col: &str, n: usize| {
        t.book
            .key(sheet, &format!("{col}{n}"))
            .ok()
            .and_then(|k| calc.value(k).number())
            .filter(|v| v.is_finite())
    };
    let field = |sheet: &str, col: &str, n: usize| plan.fields.get(&format!("{sheet}!{col}{n}"));
    let mut totals = BTreeMap::<&str, f64>::new();
    for q in &plan.transfers {
        *totals.entry(&q.wall).or_default() += q.area();
    }
    plan.transfers
        .iter()
        .map(|q| {
            let host = if q.buffer { FLOOR } else { OUTSIDE };
            let sheet = q.sheet();
            let n = q.row;
            let pane = sheet == WINDOWS;
            let wall_row = (8..=if q.buffer { 38 } else { 107 })
                .find(|i| matches!(field(host,"C",*i),Some(Input::Text(v)) if v==&q.wall));
            let gross = wall_row.and_then(|r| field(host, "E", r)?.number());
            let mut entry = Reading {
                link: q.clone(),
                area: value(sheet, if pane { "L" } else { "H" }, n),
                glass: if pane { value(sheet, "M", n) } else { None },
                u: if pane {
                    value(sheet, "N", n)
                } else {
                    field(sheet, "D", n)
                        .and_then(|id| id.display().strip_prefix('T')?.parse::<usize>().ok())
                        .filter(|i| (1..=6).contains(i))
                        .and_then(|i| {
                            field(sheet, "I", if q.buffer { 53 + i } else { 6 + i })?.number()
                        })
                },
                transmission: value(sheet, if pane { "O" } else { "I" }, n),
                wall_row,
                gross,
                deducted: totals[q.wall.as_str()],
                opaque: wall_row.and_then(|r| value(host, if q.buffer { "L" } else { "M" }, r)),
                wall_u: wall_row.and_then(|r| value(host, if q.buffer { "M" } else { "N" }, r)),
                factor: wall_row.and_then(|r| value(host, if q.buffer { "N" } else { "O" }, r)),
                wall_transmission: wall_row
                    .and_then(|r| value(host, if q.buffer { "O" } else { "P" }, r)),
                matched: false,
            };
            entry.matched = entry.check() == Some(true);
            entry
        })
        .collect()
}

pub(super) fn write(dir: &Path, data: &[Reading], l: Lang) -> Result<()> {
    if data.is_empty() {
        return Ok(());
    }
    let mut file = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Oeffnungsbilanz.csv"))?;
    file.write_record([
        "ID",
        l.t("Bauteil", "Elemento"),
        l.t("Raum", "Vano"),
        l.t("Wand", "Parete"),
        l.t("Pufferraum", "Vano non riscaldato"),
        l.t("Tabelle", "Foglio"),
        l.t("Zeile", "Riga"),
        l.t("Grundlage", "Origine"),
        "B / L m",
        "H m",
        "A m²",
        l.t("Glas Modell m²", "Vetro modello m²"),
        "U W/(m²K)",
        "fi",
        "H W/K",
        l.t("Wand brutto m²", "Parete lorda m²"),
        l.t(
            "Alle Öffnungen der Wand m²",
            "Tutte le aperture della parete m²",
        ),
        l.t("Wand netto m²", "Parete netta m²"),
        l.t(
            "Flächen und Wärmefluss geprüft",
            "Superfici e flusso verificati",
        ),
    ])?;
    for r in data {
        let q = &r.link;
        let f = |v: Option<f64>| v.map(|n| l.num(n, 9)).unwrap_or_default();
        file.write_record([
            q.key.clone(),
            q.product.clone(),
            format!("R{}", q.room),
            q.wall.clone(),
            u8::from(q.buffer).to_string(),
            q.sheet().into(),
            q.row.to_string(),
            q.source(l).into(),
            f(Some(q.width)),
            f(Some(q.height)),
            f(r.area),
            f(q.glass),
            f(r.u),
            f(r.factor),
            f(r.transmission),
            f(r.gross),
            f(Some(r.deducted)),
            f(r.opaque),
            u8::from(r.matched).to_string(),
        ])?;
    }
    file.flush()?;
    Ok(())
}
