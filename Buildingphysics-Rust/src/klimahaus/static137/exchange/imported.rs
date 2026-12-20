//! Independent, read-only exchange check. A returned file is not a trusted
//! calculation reference merely because both files have the same title.
use super::*;
pub(crate) mod checklist;
mod cost_boundary;
pub use cost_boundary::CostBlock;
mod diagnosis;
pub use diagnosis::FileNameCheck;
pub mod reconcile;
pub mod roundtrip;
pub mod variants;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Equal,
    Missing,
    Different,
    Inserted,
    Default,
    Error,
    Formula,
    Unmapped,
}
impl Status {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Equal => l.t("gleich", "uguale"),
            Self::Missing => l.t("fehlt im Projekt", "assente nel progetto"),
            Self::Different => l.t("abweichend", "diverso"),
            Self::Inserted => l.t("im Projekt ergänzt", "aggiunto nel progetto"),
            Self::Default => l.t("Vorgabe der Vorlage", "valore predefinito"),
            Self::Error => l.t("Fehlerwert", "errore"),
            Self::Formula => l.t("Formel im Eingabefeld", "formula in un dato"),
            Self::Unmapped => l.t("ohne Exportzuordnung", "senza associazione"),
        }
    }
    pub fn changed(self) -> bool {
        !matches!(self, Self::Equal | Self::Default | Self::Unmapped)
    }
}
#[derive(Serialize)]
pub struct Item {
    pub xlsx: Option<String>,
    // The label has no separate XLSX field. Keep the one-to-one
    // positions unchanged and show the verified indirect source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_source: Option<String>,
    pub xlsm: String,
    pub status: Status,
    pub sent: Option<Input>,
    pub received: Option<Input>,
    pub error: Option<String>,
}
impl Item {
    pub fn finding(&self, l: Lang) -> String {
        match &self.type_source {
            Some(at) => format!(
                "{} · {at}",
                l.t("Typcode bestätigt", "Codice tipo confermato")
            ),
            None => self.status.label(l).to_owned(),
        }
    }
}
#[derive(Serialize)]
pub struct Report {
    pub layout: Layout,
    pub schema: &'static str,
    pub version: String,
    pub project: String,
    pub template_sha256: String,
    pub export_sha256: String,
    pub import_sha256: String,
    pub structure: structure::Audit,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_structure: Option<structure::Audit>,
    pub errors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_name_check: Option<FileNameCheck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_block: Option<CostBlock>,
    pub rows: Vec<Item>,
    pub equal: usize,
    pub differences: usize,
    pub defaults: usize,
    pub unmapped: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roundtrip: Option<roundtrip::Audit>,
}
fn classify(from: &Value, to: &Value, default: &Value, formula: bool) -> Option<Status> {
    if formula {
        return Some(Status::Formula);
    }
    if matches!(from, Value::Error(_)) || matches!(to, Value::Error(_)) {
        return Some(Status::Error);
    }
    if from.is_empty() && to.is_empty() {
        return None;
    }
    Some(if from.same(to, 1e-8, 1e-10) {
        Status::Equal
    } else if to.is_empty() {
        Status::Missing
    } else if from.is_empty() && to.same(default, 1e-8, 1e-10) {
        Status::Default
    } else if from.is_empty() {
        Status::Inserted
    } else {
        Status::Different
    })
}
impl Report {
    pub fn confirmed_types(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.type_source.is_some())
            .count()
    }
    pub fn unresolved(&self) -> usize {
        self.unmapped.saturating_sub(self.confirmed_types())
    }
    pub fn write(&self, dir: &Path) -> Result<()> {
        self.write_localized(dir, Lang::De)
    }
    pub fn write_localized(&self, dir: &Path, l: Lang) -> Result<()> {
        self.write_detail(dir, l, false)
    }
    fn write_detail(&self, dir: &Path, l: Lang, is_copy: bool) -> Result<()> {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            "XLSX",
            "XLSM",
            "Befund",
            "Esito",
            "Export",
            "Import",
            "Fehler / Errore",
        ])?;
        for item in &self.rows {
            csv.write_record([
                item.xlsx.as_deref().unwrap_or_default(),
                &item.xlsm,
                &item.finding(Lang::De),
                &item.finding(Lang::It),
                &csv_value(&item.sent),
                &csv_value(&item.received),
                item.error.as_deref().unwrap_or_default(),
            ])?;
        }
        let mut out = vec![0xef, 0xbb, 0xbf];
        out.extend(csv.into_inner()?);
        let json = serde_json::to_vec_pretty(self)?;
        // Reports may contain user-entered project data. Never overwrite another run.
        std::fs::create_dir(dir).with_context(|| dir.display().to_string())?;
        store::write(&dir.join("Importvergleich.json"), &json)?;
        store::write(&dir.join("Importvergleich.csv"), &out)?;
        if let Some(full) = &self.roundtrip {
            full.write(dir)?;
            if !is_copy && let Ok(plan) = reconcile::prepare(self) {
                plan.write(dir, l)?;
            }
            let items = checklist::entries(full);
            store::write(
                &dir.join("Eingabekontrolle.csv"),
                &checklist::csv(&items, l)?,
            )?;
            let pdf = crate::pdf::import::render(self, full, &items, l, is_copy)?;
            store::write(&dir.join("Importpruefung.pdf"), &pdf)?;
        }
        Ok(())
    }
}
pub(in crate::klimahaus::static137) fn csv_value(input: &Option<Input>) -> String {
    match input {
        None | Some(Input::Blank) => String::new(),
        Some(Input::Number(n)) => n.to_string().replace('.', ","),
        Some(Input::Text(s)) => crate::klimahaus::csv_text(s),
        Some(v) => v.display(),
    }
}
pub(super) fn load_project(t: &Template, project: &Path, title: &str) -> Result<(Book, String)> {
    ensure!(
        project
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
        "XLSM"
    );
    let bytes = store::read(project, 64)?;
    let import_sha256 = store::hash(&bytes);
    ensure!(import_sha256 != t.sha256, "Projekt / Progetto");
    let received = Book::read(std::io::Cursor::new(bytes))?;
    for (addr, expected) in [("K4", VERSION), ("E13", title)] {
        let k = received.key(GENERAL, addr)?;
        ensure!(
            !received.is_formula(k) && received.stored(k) == Value::from(expected),
            "Projekt und Version prüfen / Verificare progetto e versione · {addr}"
        );
    }
    Ok((received, import_sha256))
}
pub fn compare(t: &Template, source: &Path, project: &Path) -> Result<Report> {
    compare_with(t, None, source, project)
}
pub fn compare_with(
    t: &Template,
    original: Option<&Path>,
    source: &Path,
    project: &Path,
) -> Result<Report> {
    let Export {
        book,
        sha256: export_sha256,
        version,
        project: title,
        layout,
    } = open_xlsx(source)?;
    let mut errors = BTreeMap::new();
    for k in book.cells() {
        if let Value::Error(e) = book.stored(k) {
            errors.insert(book.label(k), e.to_string());
        }
    }
    // Release the original expressions before parsing the returned workbook.
    let mut original_structure = None;
    let mut query_fails = None;
    let before = if let Some(path) = original {
        ensure!(
            path.canonicalize()? != project.canonicalize()?,
            "Verschiedene Projektdateien wählen / Scegliere due file di progetto diversi"
        );
        let (first, sha) = load_project(t, path, &title)?;
        if layout == Layout::Excel {
            query_fails = Some(diagnosis::query_fails(&first));
        }
        original_structure = Some(structure::Audit::compare(t, &first));
        let saved = reference::cells::SavedResults::capture(&first)?;
        let state = roundtrip::Snapshot::read(t, &first, sha, &saved, false)?;
        Some((state, saved))
    } else {
        None
    };
    let (received, import_sha256) = load_project(t, project, &title)?;
    let roundtrip = if let Some((before, saved)) = before {
        ensure!(
            before.sha256 != import_sha256,
            "Identische Projektdateien / File di progetto identici"
        );
        let after = roundtrip::Snapshot::read(t, &received, import_sha256.clone(), &saved, true)?;
        Some(roundtrip::audit(
            t, &book, layout, &received, before, after, &saved,
        )?)
    } else {
        None
    };
    let mut rep = Report {
        schema: "kionov.klimahaus.import/1",
        layout,
        project: title,
        version,
        import_sha256,
        structure: structure::Audit::compare(t, &received),
        original_structure,
        export_sha256,
        template_sha256: t.sha256.clone(),
        rows: vec![],
        file_name_check: diagnosis::examine(layout, &book, query_fails, &received, &t.book),
        cost_block: cost_boundary::examine(layout, &book, &received, roundtrip.as_ref()),
        errors,
        roundtrip,
        equal: 0,
        differences: 0,
        defaults: 0,
        unmapped: 0,
    };
    let mut labels = t.book.calculation();
    let mut used = BTreeSet::new();
    for k in t.book.inputs().filter(|k| t.allowed_input(*k)) {
        let xlsm = t.book.label(k);
        let (page, addr) = xlsm.rsplit_once('!').context("XLSM")?;
        let target = received.key(page, addr)?;
        let value = received.stored(target);
        let old = t.book.stored(k);
        let formula = received.is_formula(target);
        let (xlsx, exported, status) = if let Some((sheet, a)) = layout.destination(&xlsm) {
            let id = book.key(sheet, &a)?;
            let at = book.label(id);
            ensure!(
                used.insert(at.clone()),
                "Doppelte Zuordnung / Duplicato · {at}"
            );
            let from = book.stored(id);
            let Some(status) = classify(&from, &value, &old, formula) else {
                continue;
            };
            (Some(at), from, status)
        } else {
            if !formula && old.same(&value, 1e-8, 1e-10) {
                continue;
            }
            let s = if formula {
                Status::Formula
            } else if matches!(&value, Value::Error(_)) {
                Status::Error
            } else {
                Status::Unmapped
            };
            (None, Value::Empty, s)
        };
        match status {
            Status::Equal => rep.equal += 1,
            Status::Default => rep.defaults += 1,
            Status::Unmapped => rep.unmapped += 1,
            _ => rep.differences += 1,
        }
        let error = match (&exported, &value) {
            (Value::Error(e), _) | (_, Value::Error(e)) => Some(e.to_string()),
            _ => None,
        };
        let type_source = if status == Status::Unmapped
            && addr == "P6"
            && let Some((at, code, description)) = type_label(t, &book, &mut labels, &xlsm)?
            && description == value
            && let Ok(code_cell) = received.key(page, "AG6")
            && !received.is_formula(code_cell)
            && received.stored(code_cell) == code
            && rep.roundtrip.as_ref().is_none_or(|trip| {
                trip.fields.iter().any(|f| {
                    f.xlsm == xlsm
                        && f.state == roundtrip::State::Equal
                        && f.export_status == Some(Status::Equal)
                        && f.type_label.is_some()
                })
            }) {
            Some(at)
        } else {
            None
        };
        rep.rows.push(Item {
            xlsx,
            type_source,
            xlsm,
            status,
            sent: Input::from_value(exported).ok(),
            received: if formula {
                None
            } else {
                Input::from_value(value).ok()
            },
            error,
        });
    }
    rep.rows.sort_by(|a, b| {
        b.status
            .changed()
            .cmp(&a.status.changed())
            .then_with(|| a.xlsm.cmp(&b.xlsm))
    });
    Ok(rep)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_zero_and_state_are_not_interchangeable() {
        use Value::{Bool, Empty, Number};
        assert_eq!(
            classify(&Number(0.), &Empty, &Empty, false),
            Some(Status::Missing)
        );
        assert_eq!(
            classify(&Bool(false), &Number(0.), &Number(0.), false),
            Some(Status::Different)
        );
        assert_eq!(
            classify(&Empty, &Number(2.), &Number(2.), false),
            Some(Status::Default)
        );
        assert_eq!(
            classify(&Empty, &Number(2.), &Number(1.), false),
            Some(Status::Inserted)
        );
        assert_eq!(
            classify(&Empty, &Empty, &Empty, true),
            Some(Status::Formula)
        );
        assert_eq!(csv_value(&Some(Input::Text(" =3".into()))), "' =3");
        assert_eq!(csv_value(&Some(Input::Number(-7.))), "-7");
    }
}
