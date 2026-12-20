//! Write a comparison and the two independent source reports in one new
//! directory. No paths, modified XLSM projects or calculated trials are used
//! as source evidence.
use super::*;
use crate::klimahaus::{csv_text, new_directory};
use roundtrip::{Cell, ResultRow};

fn summary(side: &Side) -> serde_json::Value {
    let a = side.audit();
    let r = &side.report;
    let mut summary = serde_json::json!({
        "project": r.project, "export_layout":r.layout, "export_version": r.version,
        "original_sha256": a.original_sha256, "export_sha256": r.export_sha256,
        "import_sha256": r.import_sha256, "xlsx_errors":r.errors,
        "formula_and_cache_match": side.checked(), "impact": a.impact(),
        "totals": side.totals, "costs":a.costs, "changed":a.changed, "input_changes":a.input_changes,
        "export_differences":a.export_differences, "equal":a.equal, "different":a.different,
        "empty":a.empty, "errors":a.errors, "cache_differences":a.cache_differences,
        "cache_missing":a.cache_missing, "pv_area_missing_from_export": a.pv_area_missing_from_export,
    });
    if let Some(w) = &a.weather {
        summary["weather"] = serde_json::json!(w);
    }
    summary
}

fn raw(cell: &Cell) -> String {
    cell.error
        .as_deref()
        .map(csv_text)
        .unwrap_or_else(|| csv_value(&cell.value))
}

fn fields(row: &ResultRow, l: Lang) -> [String; 6] {
    [
        raw(&row.original.stored),
        raw(&row.received.stored),
        raw(&row.original.calculated),
        raw(&row.received.calculated),
        row.state.label(l).into(),
        (row.original.cache_matches == Some(true) && row.received.cache_matches == Some(true))
            .to_string(),
    ]
}

impl Comparison {
    fn json(&self) -> Result<Vec<u8>> {
        let data = serde_json::json!({
            "schema": "kionov.klimahaus.roundtrip-pair/1",
            "approved": false, "kind": self.kind, "template_sha256": self.a.report.template_sha256,
            "version": VERSION, "a": summary(&self.a),"b":summary(&self.b), "cost":self.cost,
            "return_changes": self.returns,
            "basis": {
                "original_same":self.basis.original_same(),"imported_same":self.basis.imported_same(),
                "retained":self.basis.retained(), "parameters": self.basis.parameters,
            },
        });
        Ok(serde_json::to_vec_pretty(&data)?)
    }

    fn results_csv(&self, l: Lang) -> Result<Vec<u8>> {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(vec![0xef, 0xbb, 0xbf]);
        let mut head = [
            "ID",
            l.t("Monat", "Mese"),
            "XLSM",
            l.t("Kennwert", "Indicatore"),
            l.t("Einheit", "Unità"),
        ]
        .map(str::to_owned)
        .to_vec();
        for (tag, _) in self.sides() {
            for s in [
                l.t("Original gespeichert", "Originale salvato"),
                l.t("Import gespeichert", "Importazione salvata"),
                l.t("Original lokal", "Originale locale"),
                l.t("Import lokal", "Importazione locale"),
                l.t("Befund", "Esito"),
                l.t("Excel-Werte bestätigt", "Valori Excel confermati"),
            ] {
                head.push(format!("{tag} · {s}"));
            }
        }
        csv.write_record(head)?;
        let a = &self.a.audit().results;
        let b = &self.b.audit().results;
        ensure!(a.len() == b.len() && !a.is_empty(), "Kennwerte / Risultati");
        for (left, right) in a.iter().zip(b) {
            ensure!(
                left.id == right.id
                    && left.month == right.month
                    && left.xlsm == right.xlsm
                    && left.unit == right.unit,
                "Kennwerte / Risultati · {}",
                left.id
            );
            let mut cells = vec![
                csv_text(&left.id),
                left.month.map(|m| m.to_string()).unwrap_or_default(),
                csv_text(&left.xlsm),
                csv_text(l.t(left.de, left.it)),
                left.unit.into(),
            ];
            cells.extend(fields(left, l));
            cells.extend(fields(right, l));
            csv.write_record(cells)?;
        }
        Ok(csv.into_inner()?)
    }

    fn costs_csv(&self, l: Lang) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(vec![0xef, 0xbb, 0xbf]);
        w.write_record([
            l.t("Vergleich", "Confronto"),
            l.t("Projekt", "Progetto"),
            l.t("Original €", "Originale €"),
            l.t("Import €", "Importazione €"),
            l.t("Änderung €", "Variazione €"),
            l.t("Kostenfelder im Original", "Dati di costo originali"),
            l.t("Fehlen im Import", "Assenti dopo l’importazione"),
            l.t("Davon korrekt in XLSX", "Di cui corretti nello XLSX"),
            l.t(
                "Kostenansätze gleich und erhalten",
                "Ipotesi di costo uguali e conservate",
            ),
        ])?;
        let num = |v: Option<f64>| {
            v.map(|v| v.to_string().replace('.', ","))
                .unwrap_or_default()
        };
        let gap = |v: Option<&Gap>| num(v.map(|n| n.euros));
        let same = self.complete_basis().to_string();
        for (tag, s) in self.sides() {
            let c = s.audit().costs.as_ref();
            let count = |f: fn(&roundtrip::CostImpact) -> usize| {
                c.map(|n| f(n).to_string()).unwrap_or_default()
            };
            w.write_record([
                tag,
                &csv_text(&s.report.project),
                &num(s.totals.original),
                &num(s.totals.imported),
                &gap(s.totals.difference().as_ref()),
                &count(|c| c.original),
                &count(|c| c.missing_in_import),
                &count(|c| c.missing_after_export),
                &same,
            ])?;
        }
        if let Effect::Variants(m) = &self.cost {
            w.write_record([
                "B − A",
                "",
                &gap(m.original.as_ref()),
                &gap(m.imported.as_ref()),
                "",
                "",
                "",
                "",
                &same,
            ])?;
        }
        Ok(w.into_inner()?)
    }

    pub fn write(&self, t: &Template, dir: &Path, l: Lang) -> Result<()> {
        self.check(t)?;
        new_directory(dir, |out| {
            for (tag, s) in self.sides() {
                s.report.write_localized(&out.join(tag), l).context(tag)?;
            }
            store::write(&out.join("Rueckimporte.csv"), &self.results_csv(l)?)?;
            store::write(&out.join("Kostenvergleich.csv"), &self.costs_csv(l)?)?;
            store::write(&out.join("Rueckimporte.json"), &self.json()?)?;
            store::write(
                &out.join("Rueckimporte.pdf"),
                &crate::pdf::import::variants::render(self, l)?,
            )?;
            self.check(t)
        })
    }
}
