use super::*;
use crate::klimahaus::{csv_text, new_directory};
use imported::csv_value;

impl State {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Exact => l.t("gleich", "uguale"),
            Self::Different => l.t("abweichend", "diverso"),
            Self::WithinTolerance => l.t("innerhalb der Toleranz", "entro la tolleranza"),
            Self::Empty => l.t("beide leer", "entrambi vuoti"),
            Self::SameError => l.t("gleicher Fehler", "stesso errore"),
        }
    }
}

pub(in crate::klimahaus::static137::exchange::companion) fn kind(c: &Cell) -> &'static str {
    match &c.value {
        Some(Input::Number(_)) => "number",
        Some(Input::Text(_)) => "text",
        Some(Input::Flag(_)) => "boolean",
        Some(Input::Blank) => "blank",
        None => "error",
    }
}

pub(in crate::klimahaus::static137::exchange::companion) fn display(c: &Cell, l: Lang) -> String {
    match &c.value {
        Some(Input::Number(n)) => n.to_string().replace('.', ","),
        Some(Input::Text(t)) if t.is_empty() => l.t("leerer Text", "testo vuoto").into(),
        Some(Input::Text(t)) => format!("„{t}“"),
        Some(Input::Flag(true)) => l.t("Ja", "Sì").into(),
        Some(Input::Flag(false)) => l.t("Nein", "No").into(),
        Some(Input::Blank) => l.t("leer", "vuoto").into(),
        None => c.error.clone().unwrap_or_default(),
    }
}

impl Row {
    pub fn label(&self, l: Lang) -> &str {
        l.t(&self.de, &self.it)
    }
    pub fn values(&self, l: Lang) -> [String; 2] {
        [display(&self.study, l), display(&self.paired, l)]
    }
}

pub(in crate::klimahaus::static137::exchange::companion) fn as_csv(c: &Cell) -> String {
    c.error
        .as_deref()
        .map(csv_text)
        .unwrap_or_else(|| csv_value(&c.value))
}
fn csv(rows: &[Row], l: Lang) -> Result<Vec<u8>> {
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    w.write_record([
        "XLSM",
        "XLSX",
        "ID",
        l.t("Bezeichnung", "Descrizione"),
        l.t("Einheit", "Unità"),
        l.t("Studie", "Studio"),
        l.t("Typ Studie", "Tipo studio"),
        l.t("XLSX mit Begleitdatei", "XLSX con file integrativo"),
        l.t("Typ XLSX", "Tipo XLSX"),
        l.t("Δ XLSX − Studie", "Δ XLSX − studio"),
        l.t("Quelle Studie", "Origine studio"),
        l.t("Quelle XLSX", "Origine XLSX"),
        l.t("Vergleich", "Confronto"),
    ])?;
    for row in rows {
        let default = l.t("Vorlage", "Modello");
        let (a, b) = if row.result_id.is_some() {
            ("", "")
        } else {
            (
                row.study_origin.as_deref().unwrap_or(default),
                row.paired_origin.map(|x| x.label(l)).unwrap_or(default),
            )
        };
        w.write_record([
            csv_text(&row.xlsm),
            csv_text(row.xlsx.as_deref().unwrap_or_default()),
            csv_text(row.result_id.as_deref().unwrap_or_default()),
            csv_text(row.label(l)),
            csv_text(row.unit),
            as_csv(&row.study),
            kind(&row.study).into(),
            as_csv(&row.paired),
            kind(&row.paired).into(),
            row.delta
                .map(|n| n.to_string().replace('.', ","))
                .unwrap_or_default(),
            csv_text(a),
            csv_text(b),
            row.state.label(l).into(),
        ])?;
    }
    let mut raw = vec![0xef, 0xbb, 0xbf];
    raw.extend(w.into_inner()?);
    Ok(raw)
}

impl Review {
    pub fn status(&self, l: Lang) -> &'static str {
        if !self.within_tolerance {
            l.t("Studie und XLSX weichen ab", "Differenze tra studio e XLSX")
        } else if self.inputs.within_tolerance > 0
            || self.metrics.within_tolerance > 0
            || self.formulas.total.rounded > 0
        {
            l.t(
                "Studie und XLSX stimmen innerhalb der Toleranz überein",
                "Studio e XLSX coincidono entro la tolleranza",
            )
        } else {
            l.t(
                "Studie und XLSX stimmen überein",
                "Studio e XLSX coincidono",
            )
        }
    }
    pub fn warning(&self) -> bool {
        !self.within_tolerance
            || !self.study_annual_complete
            || self.metrics.empty > 0
            || self.metrics.same_error > 0
            || self.study_elevation.issue().is_some()
            || self.paired_elevation.issue().is_some()
    }
    pub fn scope(&self, l: Lang) -> &'static str {
        l.t("Verglichen wurden die gespeicherte Studie und die XLSX mit Begleitdatei. Verknüpfte Pläne wurden nicht aktualisiert. Der Vergleich ändert keine Projektdaten und ist kein Einreichnachweis.",
            "Confronto tra lo studio salvato e il file XLSX integrato. Le tavole collegate non sono state aggiornate. Il confronto non modifica i dati del progetto e non costituisce un attestato.")
    }
    pub fn lines(&self, l: Lang) -> [(&'static str, usize, usize, usize); 3] {
        let a = &self.formulas.total;
        [
            (
                l.t("Eingaben", "Dati"),
                self.fields.len(),
                self.inputs.different,
                self.inputs.within_tolerance,
            ),
            (
                l.t("Kennwerte", "Risultati"),
                self.results.len(),
                self.metrics.different,
                self.metrics.within_tolerance,
            ),
            (
                l.t("Formelwerte", "Formule"),
                a.evaluated,
                a.differences(),
                a.rounded,
            ),
        ]
    }
    pub fn coverage(&self, l: Lang) -> String {
        let metrics = &self.metrics;
        let (same, errors, blank) = (
            metrics.exact + metrics.within_tolerance,
            metrics.same_error,
            metrics.empty,
        );
        let annual = if self.study_annual_complete {
            l.t("vollständig", "completo")
        } else {
            l.t("unvollständig", "incompleto")
        };
        match l {
            Lang::De => format!(
                "Jahresrechnung der Studie {annual} · übereinstimmende Kennwerte {same} · gleiche Fehler {errors} · beide leer {blank}"
            ),
            Lang::It => format!(
                "Calcolo annuale dello studio {annual} · risultati concordanti {same} · stessi errori {errors} · entrambi vuoti {blank}"
            ),
        }
    }
    pub fn summary(&self, l: Lang) -> String {
        let mut lines: Vec<String> = self
            .lines(l)
            .map(|(name, n, d, r)| {
                let n = count(n);
                let d = count(d);
                let r = count(r);
                match l {
                    Lang::De => format!(
                        "{n} {name} · {d} abweichend · {r} nur innerhalb der Toleranz gleich"
                    ),
                    Lang::It => {
                        format!("{name} {n} · differenze {d} · entro la tolleranza {r}")
                    }
                }
            })
            .into();
        lines.push(self.coverage(l));
        if let Some(notice) = self.elevation_notice(l) {
            lines.push(notice);
        }
        lines.extend(self.controls.iter().map(|trial| trial.summary(l)));
        lines.join("\n")
    }
    pub fn elevation_notice(&self, l: Lang) -> Option<String> {
        let a = self.study_elevation;
        let b = self.paired_elevation;
        if a == b && a.issue().is_none() {
            return None;
        }
        let mut lines = vec![format!("{} · {}", l.t("Studie", "Studio"), a.summary(l))];
        if a != b {
            lines.push(format!("XLSX · {}", b.summary(l)));
        }
        if a.issue() == Some("height-repeat") || b.issue() == Some("height-repeat") {
            lines.push(l.t("G18 ist die Differenz zur Bezugshöhe. Möglichen doppelten Ansatz prüfen.",
                "G18 è la differenza rispetto alla quota di riferimento. Verificare un possibile doppio conteggio.").to_owned());
        }
        Some(lines.join("\n"))
    }
    pub fn notices(&self) -> String {
        self.export_errors
            .iter()
            .map(|(k, v)| format!("XLSX · {k} {v}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn height_control(&self) -> Option<&control::Trial> {
        self.controls
            .iter()
            .find(|t| t.kind == control::Kind::Height)
    }
    pub fn changes(&self) -> impl Iterator<Item = &Row> {
        [State::Different, State::WithinTolerance]
            .into_iter()
            .flat_map(|state| {
                self.fields
                    .iter()
                    .chain(&self.results)
                    .filter(move |r| r.state == state)
            })
    }
    pub(super) fn write(&self, out: &Path, l: Lang) -> Result<()> {
        new_directory(out, |dir| {
            cells::write_comparison(
                dir,
                &self.formulas,
                l.t(
                    "Δ XLSX mit Begleitdatei − Studie",
                    "Δ XLSX con file integrativo − studio",
                ),
            )?;
            store::write(&dir.join("Eingaben.csv"), &csv(&self.fields, l)?)?;
            store::write(&dir.join("Kennwerte.csv"), &csv(&self.results, l)?)?;
            store::write(
                &dir.join("Studienvergleich.pdf"),
                &crate::pdf::import::companion::matching::render(self, l)?,
            )?;
            store::write(
                &dir.join("Studienvergleich.json"),
                &serde_json::to_vec_pretty(self)?,
            )?;
            Ok(())
        })
    }
}
