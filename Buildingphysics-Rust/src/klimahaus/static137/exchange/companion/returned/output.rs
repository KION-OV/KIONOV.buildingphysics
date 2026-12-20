//! Distinguish the comparison of the two new calculations from the
//! independent check of the stored cells in the imported workbook.
use super::*;
use crate::klimahaus::{csv_text, new_directory};
use imported::checklist;
use matching::output::{as_csv, display, kind};

impl Change {
    pub fn provider(&self, l: Lang) -> &'static str {
        self.provider
            .map(|p| p.label(l))
            .unwrap_or(l.t("Vorlage", "Modello"))
    }
    pub fn values(&self, l: Lang) -> [String; 2] {
        [display(&self.expected, l), display(&self.imported, l)]
    }
}
impl ResultRow {
    pub fn values(&self, l: Lang) -> [String; 2] {
        let r = &self.reading;
        if let Some((a, b)) = checklist::numbers(&r.calculated, &self.imported, r.unit, l) {
            return [a, b];
        }
        let show = |c: &Cell| {
            if let Some(Input::Text(v)) = &c.value
                && let Some(s) = checklist::result_code(&r.id, v, l)
            {
                return s.to_owned();
            }
            display(c, l)
        };
        [show(&r.calculated), show(&self.imported)]
    }
    pub fn cache_values(&self, l: Lang) -> [String; 2] {
        [display(&self.imported, l), display(&self.stored, l)]
    }
    pub fn attention(&self) -> bool {
        self.state == State::Different || self.cache == State::Different
    }
}

impl Review {
    pub fn priorities(&self) -> impl Iterator<Item = &Change> {
        [true, false].into_iter().flat_map(|first| {
            self.fields.iter().filter(move |x| {
                x.state == State::Different && (x.provider == Some(Provider::Companion)) == first
            })
        })
    }
    pub fn status(&self, l: Lang) -> &'static str {
        if !self.within_tolerance {
            l.t(
                "Import und ergänzte XLSX weichen ab",
                "Differenze tra importazione e XLSX integrato",
            )
        } else if !self.stored_within_tolerance {
            l.t(
                "Gespeicherte Importwerte prüfen",
                "Verificare i valori salvati nell’importazione",
            )
        } else {
            l.t(
                "Import und ergänzte XLSX stimmen innerhalb der Toleranz überein",
                "Importazione e XLSX integrato coincidono entro la tolleranza",
            )
        }
    }
    pub fn scope(&self, l: Lang) -> &'static str {
        l.t("Verglichen werden zwei lokale Rechnungen mit der Vorlage 1.3.7 und der importierten Mappe. Das Original wurde nicht gelesen. Die Begleitdatei belegt keine Herkunft. Keine Änderung der Dateien und keine Freigabe zur Einreichung.",
        "Si confrontano due calcoli locali con il modello 1.3.7 e il file importato. L’originale non è stato letto. Il file integrativo non prova la provenienza. Nessuna modifica ai file o autorizzazione alla consegna.")
    }
    pub fn lines(&self, l: Lang) -> [(&'static str, usize, usize, usize); 5] {
        let inputs = &self.inputs;
        let metrics = &self.metrics;
        let cached = &self.cached_metrics;
        let a = &self.formulas.total;
        let b = &self.cached_formulas.total;
        [
            (
                l.t("Eingabefelder", "Campi di input"),
                inputs.total(),
                inputs.different,
                inputs.within_tolerance,
            ),
            (
                l.t("Kennwerte", "Risultati"),
                metrics.total(),
                metrics.different,
                metrics.within_tolerance,
            ),
            (
                l.t("Formelwerte", "Valori delle formule"),
                a.evaluated,
                a.differences(),
                a.rounded,
            ),
            (
                l.t("Gespeicherte Kennwerte", "Risultati salvati"),
                cached.total(),
                cached.different,
                cached.within_tolerance,
            ),
            (
                l.t("Gespeicherte Formelwerte", "Valori salvati delle formule"),
                b.evaluated,
                b.differences(),
                b.rounded,
            ),
        ]
    }
    pub fn coverage(&self, l: Lang) -> String {
        let m = &self.metrics;
        let (values, errors, blank) = (m.exact + m.within_tolerance, m.same_error, m.empty);
        match l {
            Lang::De => format!(
                "Übereinstimmende Kennwerte {values} · gleiche Fehler {errors} · beidseitig leer {blank}"
            ),
            Lang::It => format!(
                "Risultati concordanti {values} · stessi errori {errors} · entrambi vuoti {blank}"
            ),
        }
    }
    pub fn summary(&self, l: Lang) -> String {
        let mut lines = self
            .lines(l)
            .map(|(name, n, d, _)| {
                let (n, d) = (count(n), count(d));
                match l {
                    Lang::De => format!("{name} {n} · abweichend {d}"),
                    Lang::It => format!("{name} {n} · differenze {d}"),
                }
            })
            .to_vec();
        lines.insert(3, self.coverage(l));
        lines.push(
            l.t(
                "Die gespeicherten Werte werden mit der Neuberechnung des Imports verglichen.",
                "I valori salvati sono confrontati con il ricalcolo dell’importazione.",
            )
            .into(),
        );
        lines.join("\n")
    }
    pub fn warnings(&self, l: Lang) -> String {
        let mut notes = self
            .export_errors
            .iter()
            .map(|(k, v)| format!("XLSX · {k} {v}"))
            .collect::<Vec<_>>();
        let (a, b) = (self.expected_height, self.imported_height);
        if a != b || a.issue().is_some() || b.issue().is_some() {
            notes.push(format!("XLSX · {}", a.summary(l)));
            if a != b {
                notes.push(format!("Import · {}", b.summary(l)))
            }
            if [a, b].iter().any(|e| e.issue() == Some("height-repeat")) {
                notes.push(l.t("G18 ist die Differenz zur Bezugshöhe. Möglichen doppelten Ansatz prüfen.",
                 "G18 è il dislivello rispetto alla quota di riferimento. Verificare un possibile doppio conteggio.").into());
            }
        }
        notes.join("\n")
    }
    fn csv(&self, l: Lang, fields: bool) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        if fields {
            w.write_record([
                "XLSM",
                "XLSX",
                l.t("Quelle", "Origine"),
                l.t("XLSX ergänzt", "XLSX integrato"),
                l.t("Import", "Importazione"),
                l.t("Vergleich", "Confronto"),
                l.t("Typ XLSX ergänzt", "Tipo XLSX integrato"),
                l.t("Typ Import", "Tipo importazione"),
            ])?;
            for v in &self.fields {
                w.write_record([
                    csv_text(&v.xlsm),
                    csv_text(v.xlsx.as_deref().unwrap_or_default()),
                    v.provider(l).into(),
                    as_csv(&v.expected),
                    as_csv(&v.imported),
                    v.state.label(l).into(),
                    kind(&v.expected).into(),
                    kind(&v.imported).into(),
                ])?;
            }
        } else {
            w.write_record([
                "ID",
                "XLSM",
                l.t("Kennwert", "Risultato"),
                l.t("Einheit", "Unità"),
                l.t("XLSX ergänzt", "XLSX integrato"),
                l.t("Import neu berechnet", "Importazione ricalcolata"),
                l.t("Import gespeichert", "Importazione salvata"),
                l.t("Δ Import − XLSX ergänzt", "Δ Importazione − XLSX integrato"),
                l.t("Vergleich der Rechnungen", "Confronto dei calcoli"),
                l.t(
                    "Vergleich mit gespeichertem Wert",
                    "Confronto con il valore salvato",
                ),
            ])?;
            for v in &self.results {
                let r = &v.reading;
                w.write_record([
                    csv_text(&r.id),
                    csv_text(&r.xlsm),
                    csv_text(r.label(l)),
                    csv_text(r.unit),
                    as_csv(&r.calculated),
                    as_csv(&v.imported),
                    as_csv(&v.stored),
                    v.delta
                        .map(|v| v.to_string().replace('.', ","))
                        .unwrap_or_default(),
                    v.state.label(l).into(),
                    v.cache.label(l).into(),
                ])?;
            }
        }
        let mut raw = vec![0xef, 0xbb, 0xbf];
        raw.extend(w.into_inner()?);
        Ok(raw)
    }
    pub(super) fn write(&self, out: &Path, l: Lang) -> Result<()> {
        new_directory(out, |dir| {
            cells::write_comparison(
                dir,
                &self.formulas,
                l.t("Δ Import − XLSX ergänzt", "Δ Importazione − XLSX integrato"),
            )?;
            let sub = dir.join("Gespeichert");
            std::fs::create_dir(&sub)?;
            cells::write_comparison(
                &sub,
                &self.cached_formulas,
                l.t(
                    "Δ Import neu berechnet − gespeichert",
                    "Δ Importazione ricalcolata − salvata",
                ),
            )?;
            store::write(&dir.join("Eingabeabweichungen.csv"), &self.csv(l, true)?)?;
            store::write(&dir.join("Kennwerte.csv"), &self.csv(l, false)?)?;
            store::write(
                &dir.join("Importkontrolle.pdf"),
                &crate::pdf::import::companion::returned::render(self, l)?,
            )?;
            store::write(
                &dir.join("Importkontrolle.json"),
                &serde_json::to_vec_pretty(self)?,
            )?;
            Ok(())
        })
    }
}
