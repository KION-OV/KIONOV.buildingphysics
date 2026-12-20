//! Source checks for the two sets. Recheck all six files after the last
//! calculation, and again before publishing a report to the local disk.
use super::reconcile::Files;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Variants,
    SameOriginal,
    SameExport,
}

impl Kind {
    pub(super) fn check_titles(self, a: &str, b: &str) -> Result<()> {
        let normalize = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        ensure!(
            !a.trim().is_empty() && !b.trim().is_empty(),
            "ProCasaClima · E13"
        );
        if self == Self::Variants {
            ensure!(
                normalize(a) != normalize(b),
                "Die Originale haben dieselbe Projektbezeichnung. E13 prüfen oder dasselbe Original für beide Importe wählen. / I due originali hanno lo stesso titolo. Controllare E13 o usare lo stesso originale per entrambe le importazioni."
            );
        } else {
            ensure!(a == b, "ProCasaClima · E13");
        }
        Ok(())
    }
}

#[derive(Serialize, PartialEq, Eq, Debug)]
pub(super) struct Sources {
    pub original_sha256: String,
    pub export_sha256: String,
    pub import_sha256: String,
}

impl Sources {
    pub(super) fn new(original: &str, export: &str, imported: &str) -> Self {
        Self {
            original_sha256: original.into(),
            export_sha256: export.into(),
            import_sha256: imported.into(),
        }
    }

    pub(super) fn read(f: &Files) -> Result<Self> {
        fn pin(p: &Path, extension: &str) -> Result<String> {
            let path = p.to_string_lossy();
            ensure!(
                !path.starts_with("//")
                    && !path.starts_with(r"\\")
                    && !path.contains("://")
                    && p.extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case(extension)),
                "Lokale Datei / File locale · .{extension}"
            );
            Ok(store::hash(&store::read(p, 64)?))
        }
        Ok(Self {
            original_sha256: pin(&f.original, "xlsm")?,
            export_sha256: pin(&f.export, "xlsx")?,
            import_sha256: pin(&f.imported, "xlsm")?,
        })
    }

    pub(super) fn pair(&self, b: &Self) -> Result<Kind> {
        let originals = [&self.original_sha256, &b.original_sha256];
        let imports = [&self.import_sha256, &b.import_sha256];
        ensure!(
            imports[0] != imports[1],
            "Zwei verschiedene Importe wählen / Scegliere due importazioni diverse"
        );
        ensure!(
            !imports.iter().any(|id| originals.contains(id)),
            "Original und Import sind identisch / Originale e importazione identici"
        );
        let same_original = originals[0] == originals[1];
        match (same_original, self.export_sha256 == b.export_sha256) {
            (false, true) => bail!(
                "Dieselbe XLSX gehört zu zwei unterschiedlichen Originalen. Auswahl prüfen. / Lo stesso XLSX è associato a due originali diversi. Verificare la selezione."
            ),
            (true, true) => Ok(Kind::SameExport),
            (true, false) => Ok(Kind::SameOriginal),
            (false, false) => Ok(Kind::Variants),
        }
    }
}
