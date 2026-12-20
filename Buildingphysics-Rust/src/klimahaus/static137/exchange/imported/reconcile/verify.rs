//! A matching saved file is data evidence only. Excel provenance is recorded
//! only for a file freshly produced by this invocation of the Windows bridge.
use super::*;

#[derive(Clone, Debug)]
pub struct Files {
    pub original: PathBuf,
    pub export: PathBuf,
    pub imported: PathBuf,
}
impl Files {
    pub(super) fn check(&self, t: &Template, p: &Plan) -> Result<()> {
        self.check_sources(
            t,
            &p.original_sha256,
            &p.export_sha256,
            &p.import_sha256,
            &p.template_sha256,
        )
    }
    pub(in super::super) fn check_sources(
        &self,
        t: &Template,
        original: &str,
        export: &str,
        import: &str,
        template: &str,
    ) -> Result<()> {
        for (file, pin) in [
            (&self.original, original),
            (&self.export, export),
            (&self.imported, import),
            (&t.path, template),
        ] {
            ensure!(
                file.is_file()
                    && file.metadata()?.len() <= 64 * 1024 * 1024
                    && store::file_hash(file)? == pin,
                "Datei geändert · erneut vergleichen / File modificato · ripetere il confronto · {}",
                file.file_name().unwrap_or_default().to_string_lossy()
            );
        }
        ensure!(template == t.sha256, "Vorlage / Modello");
        Ok(())
    }
}

// Compare opaque parts by SHA-256 only. No macro source or signature
// material is decoded, saved or evaluated as evidence of publisher trust.
fn binary_changes(input: &[u8], output: &[u8]) -> Result<(bool, usize)> {
    use sha2::{Digest, Sha256};
    use std::io::{Cursor, Read};
    let mut before = zip::ZipArchive::new(Cursor::new(input))?;
    let mut after = zip::ZipArchive::new(Cursor::new(output))?;
    fn digest(z: &mut zip::ZipArchive<Cursor<&[u8]>>, key: &str) -> Result<[u8; 32]> {
        let f = z.by_name(key)?;
        let mut h = Sha256::new();
        let size = std::io::copy(&mut f.take(32 * 1024 * 1024 + 1), &mut h)?;
        ensure!(size > 0 && size <= 32 * 1024 * 1024, "XLSM · {key}");
        Ok(h.finalize().into())
    }
    let mut differs =
        |k: &str| -> Result<bool> { Ok(digest(&mut before, k)? != digest(&mut after, k)?) };
    let changed = differs("xl/vbaProject.bin")?;
    let mut signatures = 0;
    for key in [
        "xl/vbaProjectSignature.bin",
        "xl/vbaProjectSignatureAgile.bin",
        "xl/vbaProjectSignatureV3.bin",
    ] {
        signatures += usize::from(differs(key)?);
    }
    Ok((changed, signatures))
}

/// One observation obtained from a separate Excel process. Only the
/// addresses, never the expected formula results, are sent to that process.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExcelReading {
    pub xlsm: String,
    pub value: Input,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reopened {
    pub inputs: usize,
    pub vba_signed: bool,
    pub results: Vec<ExcelReading>,
}
impl ExcelReading {
    pub(super) fn agrees(&self, cell: &Cell) -> bool {
        if let Some(message) = &self.error {
            return self.value == Input::Blank
                && cell.value.is_none()
                && cell.error.as_ref() == Some(message);
        }
        cell.error.is_none()
            && cell.value.as_ref().is_some_and(|v| match (v, &self.value) {
                (Input::Number(a), Input::Number(b)) => {
                    a.is_finite()
                        && b.is_finite()
                        && (*a - *b).abs() <= 1e-8_f64.max(a.abs().max(b.abs()) * 1e-10)
                }
                _ => v == &self.value,
            })
    }
}
impl Reopened {
    fn check(&self, plan: &Plan, a: &roundtrip::Audit) -> Result<()> {
        ensure!(
            self.inputs == plan.entries.len()
                && self.results.len() == plan.results.len()
                && a.results.len() == self.results.len(),
            "Excel · Anzahl / Quantità"
        );
        for ((entry, addr), r) in self.results.iter().zip(&plan.results).zip(&a.results) {
            ensure!(
                entry.xlsm == *addr
                    && r.xlsm == *addr
                    && entry.agrees(&r.original.stored)
                    && entry.agrees(&r.received.stored),
                "Nach dem Öffnen abweichend / Diverso alla riapertura · {addr}"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Proof {
    pub schema: &'static str,
    pub project: String,
    pub version: String,
    pub layout: Layout,
    pub export_version: String,
    pub template_sha256: String,
    pub original_sha256: String,
    pub export_sha256: String,
    pub import_sha256: String,
    pub copy_sha256: String,
    pub plan_sha256: String,
    pub excel_build: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reopened: Option<Reopened>,
    pub vba_bytes_changed: bool,
    pub signature_parts_changed: usize,
    pub signature_verified: bool,
    pub fields_before: usize,
    pub fields_after: usize,
    pub results_before: usize,
    pub results_after: usize,
    pub usable_results: usize,
    pub identical_errors: usize,
    pub empty_results: usize,
    pub cells_evaluated: usize,
    pub cells_before: usize,
    pub cells_after: usize,
    pub export_differences: usize,
    pub export_errors: usize,
    pub approved: bool,
    pub registered: bool,
}
impl Proof {
    pub fn summary(&self, l: Lang) -> String {
        format!(
            "{}   {} → {}     ·     {}   {} → {}     ·     {}   {} → {}",
            l.t("Eingaben", "Dati"),
            self.fields_before,
            self.fields_after,
            l.t("Kennwerte", "Risultati"),
            self.results_before,
            self.results_after,
            l.t("Formelwerte", "Valori delle formule"),
            self.cells_before,
            self.cells_after
        )
    }
    pub fn excel_note(&self, l: Lang) -> Option<String> {
        self.reopened.as_ref().map(|data| {
            let sign=if data.vba_signed{l.t("Excel meldet eine VBA-Signatur.","Excel rileva una firma VBA.")}
                else{l.t("Excel meldet keine VBA-Signatur.","Excel non rileva una firma VBA.")};
            let n=data.results.len();
            l.t(&format!("Excel hat die Kopie erneut geöffnet und neu berechnet. {n} Positionen einschließlich Fehlern und Leerwerten geprüft. {sign}"),
                &format!("Excel ha riaperto e ricalcolato la copia. {n} voci verificate, inclusi errori e celle vuote. {sign}")).into()
        })
    }
    pub fn binary_note(&self, l: Lang) -> String {
        let status = if self.vba_bytes_changed {
            l.t("VBA-Datei geändert", "File VBA diverso")
        } else {
            l.t("VBA-Datei bytegleich", "File VBA identico")
        };
        format!(
            "{status} · {} {}/3. {}",
            l.t("Geänderte Signaturdateien", "File di firma diversi"),
            self.signature_parts_changed,
            l.t(
                "Signaturgültigkeit ungeprüft. Makros in der Prüfkopie deaktiviert lassen.",
                "Validità della firma non verificata. Lasciare disattivate le macro nella copia."
            )
        )
    }
    pub fn note(&self, l: Lang) -> String {
        let prefix = match self.excel_build.as_deref() {
            Some(build) => format!("Excel {build} · {}", self.excel_note(l).unwrap_or_default()),
            None => l
                .t(
                    "Gewählte Kopie geprüft. Die Herkunft der Kopie ist nicht belegt.",
                    "Copia selezionata verificata. La provenienza non è documentata.",
                )
                .into(),
        };
        format!(
            "{prefix} {} · {} {} · {} {} · {} {} · {} {} · {} {}. {} {}",
            self.summary(l),
            self.cells_evaluated,
            l.t("geprüfte Formelwerte", "valori delle formule verificati"),
            self.usable_results,
            l.t("übereinstimmende Ergebnisse", "risultati coincidenti"),
            self.identical_errors,
            l.t("übereinstimmende Fehler", "errori coincidenti"),
            self.empty_results,
            l.t("leere Positionen", "voci vuote"),
            self.export_errors,
            l.t(
                "Fehler in der XLSX",
                if self.export_errors == 1 {
                    "errore nel file XLSX"
                } else {
                    "errori nel file XLSX"
                }
            ),
            self.binary_note(l),
            l.t(
                "Die XLSX bleibt unverändert. Keine Freigabe und keine Registrierung im Launcher.",
                "Il file XLSX rimane invariato. Nessuna approvazione o registrazione nel Launcher."
            )
        )
    }
}
fn check_binding(p: &Plan, copy: &str) -> Result<()> {
    ensure!(
        copy.len() == 64
            && copy.bytes().all(|c| c.is_ascii_hexdigit())
            && [
                &p.original_sha256,
                &p.import_sha256,
                &p.template_sha256,
                &p.export_sha256
            ]
            .into_iter()
            .all(|x| !x.eq_ignore_ascii_case(copy)),
        "Eigene Prüfkopie wählen / Scegliere una copia di verifica separata"
    );
    Ok(())
}
fn check_fields(p: &Plan, fields: &[Field]) -> Result<()> {
    for entry in &p.entries {
        let r = fields.iter().find(|f| f.xlsm == entry.xlsm);
        // Where both values and the XLSX slot are empty, the normal audit
        // omits the row. A remaining error or a literal zero is never empty.
        let ok = if let Some(row) = r {
            row.received.error.is_none()
                && row
                    .received
                    .value
                    .as_ref()
                    .is_some_and(|v| v.value().same(&entry.value.value(), 1e-8, 1e-10))
        } else {
            entry.action.clears() && entry.value == Input::Blank
        };
        ensure!(ok, "Prüfkopie / Copia · {}", entry.xlsm);
    }
    Ok(())
}
pub(super) fn read_back(
    t: &Template,
    files: &Files,
    p: &Plan,
    copy: &Path,
    dir: &Path,
    excel: Option<(String, Reopened)>,
    l: Lang,
) -> Result<Proof> {
    files.check(t, p)?;
    let copy_bytes = store::read(copy, 64)?;
    let pin = store::hash(&copy_bytes);
    check_binding(p, &pin)?;
    let imported_bytes = store::read(&files.imported, 64)?;
    ensure!(
        store::hash(&imported_bytes) == p.import_sha256,
        "XLSM · SHA-256"
    );
    let (vba_bytes_changed, signature_parts_changed) =
        binary_changes(&imported_bytes, &copy_bytes)?;
    drop((imported_bytes, copy_bytes));
    let r = compare_with(t, Some(&files.original), &files.export, copy)?;
    ensure!(
        r.import_sha256 == pin
            && r.export_sha256 == p.export_sha256
            && r.template_sha256 == p.template_sha256
            && r.project == p.project
            && r.version == p.export_version
            && r.layout == p.layout
            && r.roundtrip
                .as_ref()
                .is_some_and(|a| a.original_sha256 == p.original_sha256),
        "Projekt oder Quelle geändert / Progetto o fonte modificati"
    );
    files.check(t, p)?;
    ensure!(
        store::file_hash(copy)? == pin,
        "Prüfkopie geändert / Copia modificata"
    );
    let detail = dir.join("Abgleich");
    r.write_detail(&detail, l, true)?;
    let a = audited(&r)?;
    check_fields(p, &a.fields)?;
    ensure!(
        a.changed == 0
            && a.different == 0
            && a.cells.received.matches()
            && a.cells.received.total.evaluated == a.cells.original.total.evaluated,
        "Prüfkopie weicht ab / Copia diversa · {} / {} / {} · {}",
        a.changed,
        a.different,
        a.cells.received.total.differences(),
        detail.display()
    );
    let (excel_build, reopened) = match excel {
        Some((version, check)) => {
            check.check(p, a)?;
            (Some(version), Some(check))
        }
        None => (None, None),
    };
    let proof = Proof {
        schema: "kionov.klimahaus.return-copy/1",
        project: p.project.clone(),
        version: p.version.clone(),
        layout: p.layout,
        export_version: p.export_version.clone(),
        template_sha256: p.template_sha256.clone(),
        original_sha256: p.original_sha256.clone(),
        export_sha256: p.export_sha256.clone(),
        import_sha256: p.import_sha256.clone(),
        copy_sha256: pin,
        plan_sha256: store::hash(&serde_json::to_vec_pretty(p)?),
        excel_build,
        reopened,
        vba_bytes_changed,
        signature_parts_changed,
        signature_verified: false,
        fields_before: p.entries.len(),
        fields_after: a.changed,
        results_before: p.changed_results,
        results_after: a.different,
        usable_results: a.equal,
        identical_errors: a.errors,
        empty_results: a.empty,
        cells_evaluated: a.cells.received.total.evaluated,
        cells_before: p.changed_formulas,
        cells_after: a.cells.received.total.differences(),
        export_differences: a.export_differences,
        export_errors: r.errors.len(),
        approved: false,
        registered: false,
    };
    store::write(
        &dir.join("Pruefkopie.pdf"),
        &crate::pdf::import::return_copy(&proof, p, l)?,
    )?;
    store::write(
        &dir.join("Pruefkopie.txt"),
        format!(
            "{}\n\n{}\n\nSHA-256 · {}\n",
            proof.project,
            proof.note(l),
            proof.copy_sha256
        )
        .as_bytes(),
    )?;
    store::write(
        &dir.join("Pruefkopie.json"),
        &serde_json::to_vec_pretty(&proof)?,
    )?;
    Ok(proof)
}

pub fn verify_copy(
    t: &Template,
    files: &Files,
    p: &Plan,
    copy: &Path,
    dir: &Path,
    l: Lang,
) -> Result<Proof> {
    files.check(t, p)?;
    check_binding(p, &store::hash(&store::read(copy, 64)?))?;
    std::fs::create_dir(dir).with_context(|| dir.display().to_string())?;
    p.write(dir, l)?;
    read_back(t, files, p, copy, dir, None, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recheck_preserves_errors_empty_strings_and_cell_types() {
        let mut sample = ExcelReading {
            xlsm: "S!A1".into(),
            value: Input::Flag(false),
            error: None,
        };
        assert!(sample.agrees(&Cell::new(Value::Bool(false))));
        assert!(!sample.agrees(&Cell::new(Value::Number(0.))));
        assert!(!sample.agrees(&Cell::new(Value::Empty)));
        sample.value = Input::from("");
        assert!(sample.agrees(&Cell::new(Value::from(""))));
        assert!(!sample.agrees(&Cell::new(Value::Empty)));
        sample.value = Input::Number(14.);
        assert!(sample.agrees(&Cell::new(Value::Number(14. + 1e-9))));
        assert!(!sample.agrees(&Cell::new(Value::Number(14.1))));
        let cell = Cell {
            value: None,
            error: Some("#N/A".into()),
        };
        assert!(!sample.agrees(&cell));
        sample.error = Some("#N/A".into());
        assert!(!sample.agrees(&cell));
        sample.value = Input::Blank;
        assert!(sample.agrees(&cell));
        sample.error = Some("#VALUE!".into());
        assert!(!sample.agrees(&cell));
    }
}
