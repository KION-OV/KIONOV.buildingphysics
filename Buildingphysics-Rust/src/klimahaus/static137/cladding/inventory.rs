//! Separate full, thermally active and supplemental layers for each position.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub key: String,
    pub name: String,
    pub field: String,
    pub thickness: String,
    pub mm: f64,
    pub kg_m2: f64,
    pub excluded: bool,
    pub extra: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub key: String,
    pub product: String,
    pub sheet: String,
    pub code: u8,
    pub layers: Vec<Layer>,
    pub resistance: Option<Resistance>,
    pub program: Option<f64>,
    pub manual: bool,
    pub contiguous: bool,
    pub equal: bool,
}
impl Row {
    pub fn active(&self) -> bool {
        ventilated(self.code) || self.layers.iter().any(|q| q.excluded) || self.manual
    }
    pub fn weight(&self) -> f64 {
        self.layers.iter().map(|q| q.kg_m2).sum()
    }
    pub fn outside(&self) -> usize {
        self.layers.iter().filter(|q| q.excluded).count()
    }
    pub fn outside_mass(&self) -> f64 {
        self.layers
            .iter()
            .filter(|q| q.excluded)
            .map(|q| q.kg_m2)
            .sum()
    }
    pub fn full_mm(&self) -> f64 {
        self.layers.iter().map(|q| q.mm).sum()
    }
    pub fn thermal_mm(&self) -> f64 {
        self.layers
            .iter()
            .filter(|q| !q.excluded)
            .map(|q| q.mm)
            .sum()
    }
    pub fn check(&self) -> bool {
        self.equal
            && !self.manual
            && self.contiguous
            && (self.outside() == 0 || ventilated(self.code))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub rows: Vec<Row>,
    pub problems: Vec<String>,
}
impl Summary {
    pub fn verified(&self) -> bool {
        self.problems.is_empty() && !self.rows.is_empty() && self.rows.iter().all(Row::check)
    }
    pub fn active(&self) -> bool {
        !self.problems.is_empty() || self.rows.iter().any(Row::active)
    }
    pub fn count(&self) -> usize {
        self.rows.iter().filter(|q| q.equal).count()
    }
}
fn collect(
    link: &Link,
    plan: &Plan,
    s: &Settings,
    c: &Case,
    opaque: &review::opaque::Summary,
) -> Option<Row> {
    let program = opaque
        .assemblies
        .iter()
        .find(|q| q.sheet.to_string() == link.sheet)
        .and_then(|q| q.u);
    let base = c.parts.products.get(&link.id)?;
    let spec = for_sheet(base, plan, s, &link.sheet).ok()?;
    let count = spec.part.layers.len();
    let mut list = Vec::new();
    let mut manual = false;
    for (i, q) in spec.part.layers.iter().enumerate() {
        let j = count - i - 1;
        let field = format!("{}!BA{}", link.sheet, j + 15);
        let excluded = matches!(
            plan.fields.get(&field),
            Some(Input::Flag(true) | Input::Number(1.))
        );
        if excluded && plan.origins.get(&field).is_none_or(|v| v != "cladding") {
            manual = true;
        }
        let m = spec.materials.get(&q.material)?;
        let mut name = m.name.clone();
        let mut density = m.rho;
        if let Some(other) = &q.parallel {
            let alt = spec.materials.get(&other.material)?;
            density = m.rho * (1. - other.fraction) + alt.rho * other.fraction;
            name.push_str(" + ");
            name.push_str(&alt.name);
        }
        let thickness = format!("{}!{}43", link.sheet, (b'E' + j as u8) as char);
        list.push(Layer {
            key: format!("{}/material/{}", link.id, q.material),
            name,
            field,
            thickness,
            mm: q.mm,
            kg_m2: q.mm / 1000. * density,
            excluded,
            extra: i < count - base.part.layers.len(),
        });
    }
    let contiguous = list.iter().skip_while(|q| q.excluded).all(|q| !q.excluded)
        && list.iter().any(|q| !q.excluded);
    let resistance = thermal(&spec, link.code, |i| list[i].excluded)
        .ok()
        .map(|q| Resistance::from(&q));
    let equal = resistance
        .zip(program)
        .is_some_and(|(r, u)| ((r.u * 1000.).round() / 1000. - u).abs() < 1e-8);
    Some(Row {
        key: link.key.clone(),
        product: link.id.clone(),
        sheet: link.sheet.clone(),
        code: link.code,
        layers: list,
        resistance,
        program,
        manual,
        contiguous,
        equal,
    })
}
pub(in crate::klimahaus::static137) fn assess(
    c: &Case,
    s: &Settings,
    plan: &Plan,
    a: &review::opaque::Summary,
) -> Option<Summary> {
    if plan.manual || plan.cladding.is_empty() {
        return None;
    }
    let mut problems = plan
        .issues
        .iter()
        .filter(|v| v.starts_with("cladding-"))
        .cloned()
        .collect::<Vec<_>>();
    let mut rows = Vec::new();
    for link in &plan.cladding {
        if let Some(row) = collect(link, plan, s, c, a) {
            rows.push(row);
        } else {
            problems.push(format!("{} · {}", link.key, link.sheet));
        }
    }
    Some(Summary { rows, problems })
}

pub(in crate::klimahaus::static137) fn export(
    dir: &Path,
    s: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Schichtgrenzen.csv"))?;
    w.write_record([
        "ID",
        l.t("Typ", "Tipo"),
        l.t("Blatt", "Foglio"),
        l.t("Schicht außen nach innen", "Strato da esterno a interno"),
        l.t("Dicke", "Spessore"),
        l.t("Kästchen", "Casella"),
        l.t("Material", "Materiale"),
        "mm",
        "kg/m²",
        l.t("Außerhalb", "Oltre la ventilazione"),
        l.t("Ergänzt", "Aggiunto"),
        l.t("Nettodicke Energie mm", "Spessore termico mm"),
        "Rsi",
        "Rse",
        "R′",
        "R″",
        "U",
        "ProCasaClima",
        "ΔU",
        "%",
        "ID Nature",
    ])?;
    let n = |x: f64| x.to_string().replace('.', ",");
    let num = |x: Option<f64>| x.map(n).unwrap_or_default();
    for row in &s.rows {
        let r = row.resistance;
        for (i, q) in row.layers.iter().enumerate() {
            w.write_record([
                row.key.clone(),
                row.code.to_string(),
                row.sheet.clone(),
                (i + 1).to_string(),
                q.thickness.clone(),
                q.field.clone(),
                q.name.clone(),
                n(q.mm),
                n(q.kg_m2),
                usize::from(q.excluded).to_string(),
                usize::from(q.extra).to_string(),
                n(row.thermal_mm()),
                num(r.map(|r| r.rsi)),
                num(r.map(|r| r.rse)),
                num(r.map(|r| r.upper)),
                num(r.map(|r| r.lower)),
                num(r.map(|r| r.u)),
                num(row.program),
                num(r.zip(row.program).map(|(r, v)| r.u - v)),
                num(r.map(|r| r.error_percent)),
                q.key.clone(),
            ])?;
        }
    }
    w.flush()?;
    Ok(())
}
