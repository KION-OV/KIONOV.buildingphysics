//! Row assignments written by the modeller at the point of allocation.
//! Never match a roof panel to a different panel by equal area alone.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Position {
    pub sheet: String,
    pub row: usize,
    pub label: String,
    pub keys: Vec<String>,
}
impl Position {
    pub(super) fn new(sheet: &str, row: usize, label: &str, key: &str) -> Self {
        Self {
            sheet: sheet.into(),
            row,
            label: label.into(),
            keys: vec![key.into()],
        }
    }
}

pub(super) fn finish(plan: &mut Plan, decks: &BTreeMap<String, String>) -> Result<()> {
    for part in &plan.partitions {
        let key = if part.code.starts_with("TR-") {
            &part.code
        } else {
            decks.get(&part.source).unwrap_or(&part.code)
        };
        plan.positions
            .push(Position::new(FLOOR, part.row, &part.code, key));
    }
    for part in &plan.ground {
        let label = match plan.fields.get(&format!("{}!C{}", ground::TABLE, part.row)) {
            Some(Input::Text(label)) => label.clone(),
            _ => anyhow::bail!("{} · C{}", ground::TABLE, part.row),
        };
        plan.positions.push(Position {
            sheet: ground::TABLE.into(),
            row: part.row,
            label,
            keys: part
                .keys
                .iter()
                .map(|k| decks.get(k).unwrap_or(k).clone())
                .collect(),
        });
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub(super) struct Index {
    pub schema: String,
    pub project: String,
    pub variant: String,
    pub model_sha256: String,
    pub input_sha256: String,
    pub template_sha256: String,
    pub manual: bool,
    pub rows: Vec<Position>,
}
impl Index {
    pub(super) fn write(dir: &Path, r: &ResultSet, plan: &Plan) -> Result<()> {
        let mut rows = plan.positions.clone();
        rows.sort_by(|a, b| (&a.sheet, a.row).cmp(&(&b.sheet, b.row)));
        let index = Self {
            schema: "kionov.klimahaus.positions/1".into(),
            project: r.project.clone(),
            variant: r.variant.clone(),
            model_sha256: r.model_sha256.clone(),
            input_sha256: r.input_sha256.clone(),
            template_sha256: r.template_sha256.clone(),
            manual: plan.manual,
            rows,
        };
        std::fs::write(
            dir.join("Flaechenzuordnung.json"),
            serde_json::to_vec_pretty(&index)?,
        )?;
        Ok(())
    }
    pub(super) fn read(dir: &Path, r: &ResultSet) -> Result<Self> {
        let index: Self =
            serde_json::from_slice(&store::read(&dir.join("Flaechenzuordnung.json"), 32)?)?;
        ensure!(
            index.schema == "kionov.klimahaus.positions/1"
                && index.project == r.project
                && index.variant == r.variant
                && index.model_sha256 == r.model_sha256
                && index.input_sha256 == r.input_sha256
                && index.template_sha256 == r.template_sha256,
            "Flächenbezug / Corrispondenza superfici · {}",
            r.variant
        );
        Ok(index)
    }
}
