use super::*;

/// A row may combine multiple face segments. Split when the opposite zone
/// has its own temperature assignment, keeping apertures on the same host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Link {
    pub code: String,
    pub source: String,
    pub room: Option<usize>,
    pub row: usize,
    pub area: f64,
    pub requested: Option<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reading {
    pub link: Link,
    pub deducted: f64,
    pub net: Option<f64>,
    pub u: Option<f64>,
    pub factor: Option<f64>,
    pub watts: Option<f64>,
    pub verified: bool,
}
impl Reading {
    fn check(&self) -> Option<bool> {
        let f = self.factor?;
        let a = self.net?;
        let u = self.u?;
        let same = |x: f64, y: f64| (x - y).abs() <= 1e-7 + 1e-8 * y.abs();
        Some(
            a >= -1e-8
                && u > 0.
                && f >= 0.
                && self.link.requested.is_none_or(|q| same(q, f))
                && same(a, self.link.area - self.deducted)
                && same(self.watts?, a * u * f),
        )
    }
    pub fn cells(&self) -> impl Iterator<Item = (String, String, Option<f64>)> {
        let r = self.link.row;
        [
            ("area", "L", self.net),
            ("u", "M", self.u),
            ("factor", "N", self.factor),
            ("h", "O", self.watts),
        ]
        .into_iter()
        .map(move |(name, col, value)| {
            (format!("partition-{r}-{name}"), format!("{col}{r}"), value)
        })
    }
}
pub(in crate::klimahaus::static137) fn feed(
    out: &mut Plan,
    c: &Case,
    cfg: &Settings,
    key: &str,
    label: &str,
    row: usize,
    area: f64,
    other: Option<usize>,
) -> Result<()> {
    let requested = other
        .and_then(|i| cfg.adjacent.get(&c.model.zones[i].id))
        .map(Choice::factor)
        .transpose()?
        .flatten();
    if let Some(value) = requested {
        out.add(FLOOR, &format!("F{row}"), value, "model");
    }
    out.partitions.push(Link {
        code: label.into(),
        source: key.into(),
        area,
        row,
        requested,
        room: other.map(|n| n + 1),
    });
    Ok(())
}
pub(in crate::klimahaus::static137) fn read(
    t: &Template,
    plan: &Plan,
    calc: &mut Calculation<'_>,
) -> Vec<Reading> {
    plan.partitions
        .iter()
        .map(|q| {
            let mut get = |col: &str| {
                t.book
                    .key(FLOOR, &format!("{col}{}", q.row))
                    .ok()
                    .and_then(|k| calc.value(k).number())
                    .filter(|v| v.is_finite())
            };
            let deducted = plan
                .transfers
                .iter()
                .filter(|l| l.buffer && l.wall == q.code)
                .map(transfer::Link::area)
                .sum();
            let mut r = Reading {
                link: q.clone(),
                deducted,
                net: get("L"),
                u: get("M"),
                factor: get("N"),
                watts: get("O"),
                verified: false,
            };
            r.verified = r.check() == Some(true);
            r
        })
        .collect()
}
fn safe(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.into()
    }
}
pub fn write(dir: &Path, report: &review::Review, l: Lang) -> Result<()> {
    if !report.partitions.is_empty() {
        let mut t = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("Temperaturfaktoren.csv"))?;
        t.write_record([
            l.t("Bauteil", "Elemento"),
            "ID",
            "T-diff",
            l.t("Nebenraum", "Locale adiacente"),
            l.t("Brutto m²", "Lorda m²"),
            l.t("Öffnungen m²", "Fori m²"),
            l.t("Netto m²", "Netta m²"),
            "U W/(m²K)",
            l.t("Vorgabe fi", "Richiesta fi"),
            "fi",
            "H W/K",
            l.t("Geprüft", "Verificato"),
        ])?;
        let val = |v: Option<f64>| v.map(|n| l.num(n, 9)).unwrap_or_default();
        for r in &report.partitions {
            let q = &r.link;
            t.write_record([
                safe(&q.source),
                q.code.clone(),
                format!("F{}", q.row),
                q.room.map(|i| format!("R{i}")).unwrap_or_default(),
                l.num(q.area, 9),
                l.num(r.deducted, 9),
                val(r.net),
                val(r.u),
                val(q.requested),
                val(r.factor),
                val(r.watts),
                u8::from(r.verified).to_string(),
            ])?;
        }
        t.flush()?;
    }
    if report.adjacent.is_empty() {
        return Ok(());
    }
    let mut t = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Nebenraeume.csv"))?;
    t.write_record([
        "ID",
        l.t("Raum", "Vano"),
        l.t("Geschoss", "Piano"),
        l.t("Abschnitt", "Paragrafo"),
        l.t("Ansatz", "Metodo"),
        "fi",
        "Ti °C",
        "Te °C",
        l.t("VB innen m³", "VB interno m³"),
        l.t("BGF-Abzug m²", "Riduzione lorda m²"),
        l.t("Netto m²", "Netta m²"),
        l.t("Netto m³", "Netto m³"),
        l.t("Beleg", "Riferimento"),
    ])?;
    for r in &report.adjacent {
        let q = &r.choice;
        let val = |v: Option<f64>| v.map(|n| l.num(n, 9)).unwrap_or_default();
        let own = |t: Option<f64>| {
            if q.kind == Kind::Individual {
                val(t)
            } else {
                String::new()
            }
        };
        t.write_record([
            format!("R{}", r.room),
            safe(&r.name),
            r.floor.to_string(),
            q.kind.section().into(),
            q.kind.label(l).into(),
            val(r.factor),
            own(q.temperature),
            own(q.outside),
            l.num(r.gross_m3, 9),
            l.num(r.excluded_gross_m2, 9),
            l.num(r.net_m2, 9),
            l.num(r.net_m3, 9),
            safe(&q.reference),
        ])?;
    }
    t.flush()?;
    Ok(())
}
