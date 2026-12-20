//! Environmental declarations belong to a component revision and material,
//! never to the current sort order of the construction worksheets.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Layer,
    Glass,
    Frame,
    Spacer,
    Door,
    BufferWindow,
}
impl Part {
    pub fn unit(self) -> &'static str {
        match self {
            Part::Layer => "kg",
            Part::Spacer => "m",
            _ => "m²",
        }
    }
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Layer => l.t("Baustoff", "Materiale"),
            Self::Glass => l.t("Glas", "Vetro"),
            Self::Frame => l.t("Rahmen", "Telaio"),
            Self::Spacer => l.t("Abstandhalter", "Distanziatore"),
            Self::Door => l.t("Tür", "Porta"),
            Self::BufferWindow => l.t(
                "Pufferraumfenster, gesamt",
                "Finestra verso vano non riscaldato, completa",
            ),
        }
    }
    fn columns(self) -> [&'static str; 5] {
        match self {
            Part::Layer => ["P", "Q", "R", "S", "T"],
            Part::Door | Part::BufferWindow => ["K", "M", "N", "O", "L"],
            _ => ["N", "O", "P", "Q", "R"],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub source: String,
    pub years: f64,
    pub gwp: f64,
    pub gwp_process: f64,
    pub ap: f64,
    pub penrt: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moisture: Option<f64>,
}
impl Declaration {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.source.trim().is_empty()
                && self.source.len() <= 1024
                && !self.source.chars().any(|c| c.is_control()),
            "Produkt und Quelle / Prodotto e fonte"
        );
        ensure!(
            (0.01..=1000.).contains(&self.years),
            "Nutzungsdauer / Vita utile"
        );
        ensure!(
            self.values()
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 1e10),
            "Ökobilanz / Bilancio ambientale"
        );
        if let Some(v) = self.moisture {
            ensure!(
                (0.0..=100.).contains(&v),
                "Wassergehalt / Contenuto d’acqua"
            );
        }
        Ok(())
    }
    pub fn values(&self) -> [f64; 5] {
        [self.years, self.gwp, self.gwp_process, self.ap, self.penrt]
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Slot {
    pub product: String,
    pub key: String,
    pub part: Part,
    pub name: String,
    pub(super) sheet: String,
    pub(super) row: usize,
}
impl Slot {
    /// Opaque material, uniquely identified in its construction revision.
    pub(super) fn layer(id: &str, mat: &str, name: &str, sheet: &str, row: usize) -> Self {
        Self {
            product: id.into(),
            key: format!("{id}/material/{mat}"),
            part: Part::Layer,
            name: name.into(),
            sheet: sheet.into(),
            row,
        }
    }
    pub(super) fn opening(id: &str, part: Part, row: usize) -> Self {
        let suffix = match part {
            Part::Door => "door",
            Part::BufferWindow => "buffer_window",
            Part::Glass => "glass",
            Part::Spacer => "spacer",
            Part::Frame => "frame",
            _ => unreachable!(),
        };
        Self {
            product: id.into(),
            key: format!("{id}/{suffix}"),
            part,
            name: String::new(),
            sheet: if matches!(part, Part::Door | Part::BufferWindow) {
                DOORS
            } else {
                WINDOWS
            }
            .into(),
            row,
        }
    }
    pub fn label(&self, l: Lang) -> String {
        let name = if self.name.is_empty() {
            self.part.title(l)
        } else {
            self.name.as_str()
        };
        format!("{} · {name}", self.product)
    }
    pub fn labels(&self) -> [String; 5] {
        self.part
            .columns()
            .map(|col| format!("{}!{col}{}", self.sheet, self.row))
    }
    pub fn moisture(&self) -> Option<String> {
        (self.part == Part::Layer).then(|| format!("{}!O{}", self.sheet, self.row))
    }
    pub fn filled(&self, fields: &Fields) -> bool {
        self.labels().iter().enumerate().all(|(i, k)| {
            fields
                .get(k)
                .and_then(Input::number)
                .is_some_and(|v| i != 0 || v > 0.)
        })
    }
    pub fn clear(&self, settings: &mut Settings) {
        settings.environment.remove(&self.key);
        for k in self.labels().into_iter().chain(self.moisture()) {
            settings.fields.remove(&k);
        }
    }
}
pub(super) fn derive(out: &mut Plan, s: &Settings) -> Result<()> {
    let mut used = BTreeSet::new();
    for slot in &out.products {
        if let Some(data) = s.environment.get(&slot.key) {
            used.insert(&slot.key);
            data.validate()?;
            let moisture = slot.moisture().zip(data.moisture);
            ensure!(
                data.moisture.is_none() || moisture.is_some(),
                "Feuchte nur bei Baustoffen / Umidità solo per materiali"
            );
            for (key, n) in slot.labels().into_iter().zip(data.values()).chain(moisture) {
                out.origins.insert(key.clone(), "environment".to_owned());
                out.fields.insert(key, Input::Number(n));
            }
        }
    }
    if used.len() != s.environment.len() {
        out.issue("orphan-epd");
    }
    Ok(())
}
// Only contributions to the thermal envelope count towards Nature.
// A construction revision can have both internal and external assignments.
pub fn required(slot: &Slot, fields: &Fields) -> bool {
    if slot.part != Part::Layer {
        return true;
    }
    !matches!(
        fields
            .get(&format!("{}!AG6", slot.sheet))
            .and_then(Input::number),
        Some(29. | 30.)
    )
}
pub(super) fn check(out: &mut Plan, s: &Settings) {
    let target = s.audit.target == review::Target::Nature
        || s.audit.legal.bonus == review::Bonus::Nature
        || out
            .fields
            .get(&format!("{OBJECT}!J8"))
            .and_then(Input::number)
            == Some(6.);
    if target
        && (!out.products.iter().any(|v| required(v, &out.fields))
            || out
                .products
                .iter()
                .any(|v| required(v, &out.fields) && !v.filled(&out.fields)))
    {
        out.issue("missing-epd");
    }
}
pub(super) fn export(dir: &Path, plan: &Plan, settings: &Settings, l: Lang) -> Result<()> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Umweltdaten.csv"))?;
    writer.write_record([
        "ID",
        l.t("Material", "Materiale"),
        l.t("Basis", "Base"),
        l.t("Jahre", "Anni"),
        "GWP",
        "GWP process",
        "AP",
        "PENRT",
        "kg/kg",
        l.t("Quelle", "Fonte"),
        l.t("Felder", "Campi"),
    ])?;
    for slot in &plan.products {
        let mut row = vec![slot.key.clone(), slot.label(l), slot.part.unit().into()];
        let number = |k: &str| {
            plan.fields
                .get(k)
                .and_then(Input::number)
                .map(|v| v.to_string().replace('.', ","))
                .unwrap_or_default()
        };
        row.extend(slot.labels().map(|k| number(&k)));
        row.push(slot.moisture().map(|k| number(&k)).unwrap_or_default());
        row.push(
            settings
                .environment
                .get(&slot.key)
                .map(|d| d.source.clone())
                .unwrap_or_default(),
        );
        row.push(slot.labels().join(" · "));
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_different_units_and_order() {
        let a = Slot::layer("AA@2", "T", "T", "8", 17);
        let b = Slot::opening("DD@1", Part::Door, 7);
        let c = Slot::opening("WW@2", Part::Spacer, 39);
        assert_eq!(a.labels()[1], "8!Q17");
        assert_eq!(a.moisture().as_deref(), Some("8!O17"));
        assert_eq!(b.labels()[4], format!("{DOORS}!L7"));
        assert_eq!(b.labels()[1], format!("{DOORS}!M7"));
        assert_eq!(c.part.unit(), "m");
        let mut f = Fields::default();
        for k in a.labels() {
            f.insert(k, 0.0.into());
        }
        assert!(!a.filled(&f));
        f.insert("8!P17".into(), 35.0.into());
        assert!(a.filled(&f));
        assert_ne!(a.key, Slot::layer("AA@1", "T", "T", "8", 17).key);
    }
}
