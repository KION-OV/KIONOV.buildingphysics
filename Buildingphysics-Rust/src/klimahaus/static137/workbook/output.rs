//! Detached audit output, distinct from a project assignment or a submission.
use super::*;

fn raw(v: Option<&Cell>) -> String {
    match v {
        Some(q) if q.error.is_some() => q.error.clone().unwrap_or_default(),
        Some(q) => exchange::imported::csv_value(&q.value),
        None => String::new(),
    }
}
impl Report {
    fn csv(&self, l: Lang) -> Result<Vec<u8>> {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            "ID",
            l.t("Monat", "Mese"),
            l.t("Kennwert", "Indicatore"),
            l.t("Einheit", "Unità"),
            l.t("Quelle", "Origine"),
            "KIONOV",
            l.t("In XLSM gespeichert", "Salvato in XLSM"),
            l.t("Vergleich", "Confronto"),
            "Status",
            "SHA-256 XLSM",
        ])?;
        for r in &self.readings {
            let key = serde_json::to_value(r.status)?;
            csv.write_record([
                r.id.as_str(),
                &r.month.map(|m| m.to_string()).unwrap_or_default(),
                l.t(r.de, r.it),
                r.unit,
                &crate::klimahaus::csv_text(&r.cell),
                &raw(Some(&r.local)),
                &raw(r.saved.as_ref()),
                r.status.label(l),
                key.as_str().context("Status")?,
                &self.source_sha256,
            ])?;
        }
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(csv.into_inner()?);
        Ok(bytes)
    }
    pub fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        use std::fs;
        ensure!(!dir.try_exists()?, "Neuer Ordner / Nuova cartella");
        let parent = dir
            .parent()
            .context("Zielordner / Cartella di destinazione")?;
        let csv = self.csv(l)?;
        let json = serde_json::to_vec_pretty(self)?;
        let pdf = crate::pdf::workbook::render(self, l)?;
        fs::create_dir_all(parent)?;
        let tmp = parent.join(format!(".kh-xlsm-{}", store::unique()));
        fs::create_dir(&tmp)?;
        let work = (|| -> Result<()> {
            store::write(&tmp.join("Nachrechnung.json"), &json)?;
            store::write(&tmp.join("Kennwerte.csv"), &csv)?;
            cells::write(&tmp, &self.cells)?;
            store::write(&tmp.join("Nachrechnung.pdf"), &pdf)?;
            ensure!(!dir.try_exists()?, "Neuer Ordner / Nuova cartella");
            fs::rename(&tmp, dir)?;
            Ok(())
        })();
        if work.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        work
    }
}
