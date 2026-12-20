//! Cell checks for the original workbook, the import and each complete trial.
//! This is additional evidence. The 154 selected metrics retain their own
//! field-level comparison and independent Excel cache status.
use super::*;
use crate::klimahaus::static137::reference::cells;

#[derive(Serialize)]
pub struct Coverage {
    pub schema: &'static str,
    /// Recomputed original compared with its saved values.
    pub original: cells::Audit,
    /// Recomputed import compared with its own saved values.
    pub import_cache: cells::Audit,
    /// The following stages all use exactly the same saved original.
    pub received: cells::Audit,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<cells::Audit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<cells::Audit>,
}

fn calculate<'a>(
    book: &Book,
    saved: &cells::SavedResults,
    inputs: impl IntoIterator<Item = (&'a str, &'a Input)>,
) -> Result<cells::Audit> {
    // Start from the imported workbook for every trial. Never carry changes
    // or calculated values from the narrower probe into the full replay.
    let mut calc = book.calculation();
    for (address, value) in inputs {
        let (sheet, cell) = address.rsplit_once('!').context("XLSM")?;
        let key = book.key(sheet, cell)?;
        ensure!(
            book.editable(key) && !book.is_formula(key),
            "XLSM · {address}"
        );
        calc.set(key, value.value())?;
    }
    let (result, _) = saved.compare(book, calc, false)?;
    Ok(result)
}

impl Coverage {
    pub(super) fn check(
        book: &Book,
        saved: &cells::SavedResults,
        original: cells::Audit,
        received: cells::Audit,
        cache: Option<cells::Audit>,
        fields: &[Field],
        probe: Option<&preview::Preview>,
        control: Option<&replay::Replay>,
    ) -> Result<Self> {
        let preview = match probe {
            Some(p) if !p.stages.is_empty() => {
                let active = p
                    .changes
                    .iter()
                    .filter(|c| p.stages.iter().any(|s| s.source == c.source))
                    .map(|c| (c.xlsm.as_str(), &c.value))
                    .collect::<Vec<_>>();
                ensure!(
                    active.len() == p.stages.iter().map(|s| s.added).sum::<usize>(),
                    "Probe / Prova"
                );
                Some(calculate(book, saved, active)?)
            }
            _ => None,
        };
        let replay = match control {
            Some(r) if r.blocked.is_empty() && !r.readings.is_empty() => {
                let changes = r
                    .adjustments
                    .iter()
                    .map(|a| {
                        let f = a.field(fields).context("Projektfeld / Dato")?;
                        let v = f.original.value.as_ref().context("Original / Originale")?;
                        Ok((a.xlsm.as_str(), v))
                    })
                    .collect::<Result<Vec<_>>>()?;
                Some(calculate(book, saved, changes)?)
            }
            _ => None,
        };
        Ok(Self {
            schema: "kionov.klimahaus.import-cells/1",
            original,
            received,
            import_cache: cache.context("Gespeicherte Werte / Valori salvati")?,
            preview,
            replay,
        })
    }

    pub(super) fn write(&self, dir: &Path) -> Result<()> {
        for (name, stage) in [
            ("Original", Some(&self.original)),
            ("Import-Excel", Some(&self.import_cache)),
            ("Import", Some(&self.received)),
            ("Probe", self.preview.as_ref()),
            ("Kontrolle", self.replay.as_ref()),
        ] {
            let Some(audit) = stage else { continue };
            let dest = dir.join("Zellen").join(name);
            std::fs::create_dir_all(&dest)?;
            cells::write(&dest, audit)?;
        }
        Ok(())
    }
}
