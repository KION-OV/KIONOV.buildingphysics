//! Presentation shared by the desktop view and its PDF.
use super::*;
use roundtrip::{Cell, ResultRow, State};

use checklist::money;

impl Gap {
    fn display(gap: Option<&Self>, l: Lang) -> String {
        let Some(gap) = gap else {
            return "–".to_owned();
        };
        let sign = if gap.cents > 0 { "+" } else { "" };
        format!("{sign}{}", money(Some(gap.cents as f64 / 100.), l))
    }
}

impl Values {
    pub fn difference(&self) -> Option<Gap> {
        Gap::between(self.original?, self.imported?)
    }
}

impl Comparison {
    pub fn title(&self, l: Lang) -> &'static str {
        match self.kind {
            Kind::Variants => l.t(
                "Rückimport der Varianten A und B",
                "Reimportazione delle varianti A e B",
            ),
            Kind::SameOriginal => l.t(
                "Zwei Exporte desselben Originals",
                "Due esportazioni dello stesso originale",
            ),
            Kind::SameExport => l.t(
                "Zwei Importe derselben XLSX",
                "Due importazioni dello stesso XLSX",
            ),
        }
    }

    fn weather_changed(&self) -> bool {
        self.sides().iter().any(|(_, s)| s.audit().weather_changed())
    }

    pub fn headline(&self, l: Lang) -> &'static str {
        if self.weather_changed() {
            return l.t(
                "Das Stundenklima weicht vom Original ab",
                "I dati climatici orari differiscono dall’originale",
            );
        }
        match &self.cost {
            Effect::Returns { .. } if self.kind == Kind::SameExport => {
                if self
                    .returns
                    .as_ref()
                    .is_some_and(|r| !r.cells.is_empty() || !r.inputs.is_empty())
                {
                    return l.t(
                        "Gleiche XLSX, unterschiedliche Rückimporte",
                        "Stesso XLSX, risultati di reimportazione diversi",
                    );
                }
            }
            Effect::Returns { .. } => {}
            Effect::Variants(m) => match m.order {
                Order::Reversed => {
                    return l.t(
                        "Die Kostenrangfolge kehrt sich beim Import um",
                        "L’ordine dei costi si inverte dopo l’importazione",
                    );
                }
                Order::TieChanged => {
                    return l.t(
                        "Der Import verändert den Gleichstand bei den Kosten",
                        "L’importazione cambia la parità dei costi",
                    );
                }
                _ => {}
            },
        }
        if self
            .sides()
            .iter()
            .any(|(_, s)| s.audit().impact().costs_changed())
        {
            return l.t(
                "Beim Import haben sich die Kostenangaben geändert",
                "I dati sui costi sono cambiati dopo l’importazione",
            );
        }
        if self
            .sides()
            .iter()
            .any(|(_, s)| s.audit().impact().pv_changed)
        {
            return l.t(
                "Die PV-Prüfung hat sich geändert",
                "La verifica FV è cambiata",
            );
        }
        if self.sides().iter().any(|(_, s)| s.audit().different > 0) {
            return l.t(
                "Kennwerte weichen vom Original ab",
                "I risultati differiscono dall’originale",
            );
        }
        if self.sides().iter().any(|(_, s)| !s.checked()) {
            return l.t(
                "Formeln und gespeicherte Werte prüfen",
                "Verificare le formule e i valori salvati",
            );
        }
        if self
            .sides()
            .iter()
            .any(|(_, s)| s.audit().errors + s.audit().empty != 0)
        {
            return l.t(
                "Einige Kennwerte sind leer oder fehlerhaft",
                "Alcuni risultati sono vuoti o errati",
            );
        }
        if self
            .sides()
            .iter()
            .any(|(_, s)| s.audit().changed > 0 || s.audit().export_differences > 0)
        {
            return l.t(
                "Abweichende Eingaben prüfen",
                "Verificare le differenze nei dati",
            );
        }
        if !self.complete_basis() {
            return l.t(
                "Kostenbasis fehlt oder ist unterschiedlich",
                "Ipotesi di costo mancanti o diverse",
            );
        }
        l.t(
            "Die geprüften Kennwerte stimmen mit den Originalen überein",
            "I risultati verificati coincidono con gli originali",
        )
    }

    pub fn complete_basis(&self) -> bool {
        self.basis.original_same() && self.basis.imported_same() && self.basis.retained()
    }

    pub fn caution(&self) -> bool {
        !self.complete_basis()
            || self.weather_changed()
            || self.sides().into_iter().any(|(_, s)| {
                let a = s.audit();
                !s.checked()
                    || !s.report.errors.is_empty()
                    || a.changed + a.export_differences + a.different + a.errors + a.empty > 0
                    || s.totals.original.is_none()
                    || s.totals.imported.is_none()
            })
    }

    pub fn next_step(&self, l: Lang) -> &'static str {
        if self.weather_changed() {
            return l.t(
                "In ProCasaClima die Station und den Höhenversatz prüfen. Die Klimadaten neu laden, das Projekt neu berechnen und den Vergleich wiederholen.",
                "Verificare la stazione e il dislivello in ProCasaClima. Ricaricare i dati climatici, ricalcolare il progetto e ripetere il confronto.",
            );
        }
        if self
            .sides()
            .iter()
            .any(|(_, s)| s.audit().impact().costs_changed() && !s.checked())
        {
            return l.t("Für die Kostenentscheidung die Originale verwenden. In Excel neu berechnen, speichern und die Übertragung mit ESPORTA und IMPORTA prüfen.",
                "Per valutare i costi usare gli originali. Ricalcolare in Excel, salvare e verificare il trasferimento con ESPORTA e IMPORTA.");
        }
        if self.sides().iter().any(|(_, s)| !s.checked()) {
            return l.t("Die XLSM mit der Vorlage vergleichen. Excel neu berechnen lassen, speichern und erneut prüfen.",
                "Confrontare i file XLSM con il modello. Ricalcolare in Excel, salvare e ripetere la verifica.");
        }
        if self
            .sides()
            .into_iter()
            .any(|(_, s)| s.audit().impact().costs_changed())
        {
            return l.t("Für die Kostenentscheidung die Originale verwenden. In ProCasaClima mit ESPORTA und IMPORTA erneut übertragen und die Kostenfelder prüfen.",
                "Per valutare i costi usare gli originali. Ripetere il trasferimento con ESPORTA e IMPORTA in ProCasaClima e verificare i dati sui costi.");
        }
        if self
            .sides()
            .into_iter()
            .any(|(_, s)| s.totals.original.is_none() || s.totals.imported.is_none())
        {
            return l.t("Kein Kostenvergleich möglich. Kosteneingaben und gespeicherte Gesamtkosten in R45 prüfen.",
                "Confronto dei costi non disponibile. Verificare i dati di costo e i totali salvati in R45.");
        }
        if !self.complete_basis() {
            return l.t("Zeitraum, Zinssätze, Tarife und Preisentwicklung prüfen. Die Beträge erlauben keine gemeinsame Bewertung.",
                "Verificare periodo, tassi, tariffe e variazioni dei prezzi. Gli importi non consentono una valutazione comune.");
        }
        if self.caution() {
            return l.t("Mit den Originalen weiterarbeiten. Markierte Abweichungen und XLSX-Fehler in den Einzelberichten prüfen.",
                "Proseguire con gli originali. Verificare le differenze segnalate e gli errori XLSX nelle singole relazioni.");
        }
        l.t(
            "Die Originale für die weitere Bearbeitung aufbewahren.",
            "Conservare gli originali per il lavoro successivo.",
        )
    }

    pub fn cost_rows(&self, l: Lang) -> Vec<[String; 4]> {
        let mut rows = Vec::new();
        for (tag, s) in self.sides() {
            let v = &s.totals;
            rows.push([
                tag.into(),
                money(v.original, l),
                money(v.imported, l),
                Gap::display(v.difference().as_ref(), l),
            ]);
        }
        if let Effect::Variants(m) = &self.cost {
            rows.push([
                "B − A".into(),
                Gap::display(m.original.as_ref(), l),
                Gap::display(m.imported.as_ref(), l),
                String::new(),
            ]);
        }
        rows
    }
}

impl Side {
    pub fn checked(&self) -> bool {
        let a = self.audit();
        self.report.structure.matches()
            && self
                .report
                .original_structure
                .as_ref()
                .is_some_and(structure::Audit::matches)
            && a.cache_missing + a.cache_differences == 0
            && a.cells.original.matches()
            && a.cells.import_cache.matches()
    }

    fn findings(&self, l: Lang) -> Vec<String> {
        let a = self.audit();
        let change = a.impact();
        let mut notes = Vec::new();
        if change.pv_changed
            && let Some(pv) = a
                .results
                .iter()
                .find(|r| r.id == "pv_verification" && r.month.is_none())
        {
            let (before, after) = reading(pv, l);
            notes.push(format!(
                "{}   ·   {before} → {after}",
                l.t("PV-Prüfung", "Verifica FV")
            ));
        }
        if let Some(area) = a.pv_area_missing_from_export {
            let size = l.num(area, 4);
            notes.push(match l {
                Lang::De => {
                    format!("Die bebaute Fläche von {size} m² fehlt im Export. J40 prüfen.")
                }
                Lang::It => {
                    format!("La superficie coperta di {size} m² manca nello XLSX. Verificare J40.")
                }
            });
        }
        if change.energy_results > 0 {
            notes.push(format!(
                "{} {}",
                change.energy_results,
                l.t("geänderte Energiewerte", "risultati energetici diversi")
            ));
        }
        if let Some(c) = &a.costs {
            let n = c.missing_in_import;
            let ok = c.missing_after_export;
            if n > 0 {
                notes.push(match (l,n,ok==n) {
                    (Lang::De,1,true)=>"Ein korrekt exportiertes Kostenfeld fehlt im Import.".into(),
                    (Lang::De,1,false)=>"Ein Kostenfeld fehlt im Import. Den Export prüfen.".into(),
                    (Lang::It,1,true)=>"Un dato di costo esportato correttamente manca dopo l’importazione.".into(),
                    (Lang::It,1,false)=>"Manca un dato di costo. Verificare l’esportazione.".into(),
                    (Lang::De,_,true)=>format!("{n} korrekt exportierte Kostenfelder fehlen im Import."),
                    (Lang::It,_,true)=>format!("Mancano {n} dati di costo esportati correttamente."),
                    (Lang::De,_,false)=>format!("{n} Kostenfelder fehlen im Import. Davon waren {ok} in der XLSX korrekt."),
                    (Lang::It,_,false)=>format!("Mancano {n} dati di costo dopo l’importazione, di cui {ok} corretti nello XLSX."),
                });
            } else if change.costs_changed() {
                notes.push(
                    l.t(
                        "Kosten geändert. Eingaben und Gesamtkosten prüfen.",
                        "Costi cambiati. Verificare dati e costi globali.",
                    )
                    .into(),
                );
            } else if change.cost_export_warning {
                notes.push(
                    l.t("Kosten im Export prüfen.", "Verificare i costi esportati.")
                        .into(),
                );
            }
            if c.market_rate_unmapped {
                notes.push(
                    l.t(
                        "Für den Marktzins D22 fehlt die XLSX-Zuordnung.",
                        "Il tasso di mercato D22 non ha un campo XLSX associato.",
                    )
                    .into(),
                );
            }
        } else {
            notes.push(l.t("Keine Kostenangaben.", "Nessun dato di costo.").into());
        }
        if !self.report.structure.matches()
            || self
                .report
                .original_structure
                .as_ref()
                .is_none_or(|s| !s.matches())
        {
            notes.push(
                l.t(
                    "Formeln und Bezüge mit der Vorlage vergleichen.",
                    "Confrontare formule e riferimenti con il modello.",
                )
                .into(),
            );
        }
        if change.unchecked > 0 {
            let mut cells = Vec::new();
            for r in &a.results {
                for (title, v) in [
                    (l.t("Original", "Originale"), &r.original),
                    (l.t("Import", "Importazione"), &r.received),
                ] {
                    if v.cache_matches != Some(true) && cells.len() < 3 {
                        let addr = r.xlsm.rsplit('!').next().unwrap_or(&r.xlsm);
                        let contents =
                            v.stored
                                .error
                                .as_deref()
                                .unwrap_or(if v.cache_matches.is_none() {
                                    l.t("leer", "vuoto")
                                } else {
                                    l.t("abweichend", "diverso")
                                });
                        cells.push(format!("{title} {addr} {contents}"));
                    }
                }
            }
            if change.unchecked > 3 {
                cells.push("…".into());
            }
            notes.push(format!(
                "{}   ·   {}",
                l.t("Excel-Werte prüfen", "Verificare i valori Excel"),
                cells.join("   ·   ")
            ));
        } else if !a.cells.original.matches() || !a.cells.import_cache.matches() {
            notes.push(
                l.t(
                    "Gespeicherte Formelwerte im Einzelbericht prüfen.",
                    "Verificare i risultati salvati nella relazione individuale.",
                )
                .into(),
            );
        }
        if !self.report.errors.is_empty() {
            let mut cells = self
                .report
                .errors
                .iter()
                .take(3)
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>();
            if self.report.errors.len() > 3 {
                cells.push("…".into())
            }
            notes.push(format!("XLSX   ·   {}", cells.join("   ·   ")));
        }
        notes
    }

    pub fn counts(&self, l: Lang) -> String {
        let a = self.audit();
        let mut line = match l {
            Lang::De => format!(
                "{} Eingaben geändert   ·   Lokal {} von {} Kennwerten gleich   ·   {} abweichend",
                a.changed,
                a.equal,
                a.results.len(),
                a.different
            ),
            Lang::It => format!(
                "{} dati modificati   ·   In locale {} di {} risultati uguali   ·   {} diversi",
                a.changed,
                a.equal,
                a.results.len(),
                a.different
            ),
        };
        if a.errors + a.empty > 0 {
            line.push_str(&format!(
                "   ·   {} {}   ·   {} {}",
                a.errors,
                l.t("Fehler", "errori"),
                a.empty,
                l.t("leer", "vuoti")
            ));
        }
        if let Some(w) = &a.weather {
            line.push_str("   ·   ");
            line.push_str(&w.detail(l));
        }
        line
    }
}

impl Comparison {
    pub fn notices(&self, l: Lang) -> Vec<(&'static str, Vec<String>)> {
        let mut first = self.a.findings(l);
        let mut second = self.b.findings(l);
        let common: Vec<_> = first
            .iter()
            .filter(|s| second.contains(s))
            .cloned()
            .collect();
        first.retain(|v| !common.contains(v));
        second.retain(|v| !common.contains(v));
        [
            (
                l.t("In beiden Vergleichen", "In entrambi i confronti"),
                common,
            ),
            ("A", first),
            ("B", second),
        ]
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .collect()
    }
}

pub fn reading(row: &ResultRow, l: Lang) -> (String, String) {
    let first = &row.original.calculated;
    let last = &row.received.calculated;
    let text = |c: &Cell| {
        if c.error.is_none()
            && let Some(Input::Text(v)) = &c.value
            && let Some(code) = checklist::result_code(&row.id, v, l)
        {
            return code.to_owned();
        }
        checklist::show(Some(c), l)
    };
    let (a, b) =
        checklist::numbers(first, last, row.unit, l).unwrap_or_else(|| (text(first), text(last)));
    let flagged = |display: String, result: &roundtrip::Reading| {
        if result.cache_matches == Some(true) {
            display
        } else {
            format!(
                "{} · Excel {}",
                display,
                checklist::show(Some(&result.stored), l)
            )
        }
    };
    (flagged(a, &row.original), flagged(b, &row.received))
}

pub fn priority(row: &ResultRow) -> (bool, bool, u8) {
    let rank = match row.id.as_str() {
        "pv_verification" => 0,
        "global_cost" => 1,
        "primary" | "global_primary" | "renewable" => 2,
        _ => 3,
    };
    (!row.attention(), row.state != State::Different, rank)
}
impl Basis {
    pub fn rows(&self, l: Lang) -> Vec<[String; 5]> {
        let form = services::forms(services::BUDGET, l).into_iter().next();
        self.parameters
            .iter()
            .map(|p| {
                let at = p.xlsm.rsplit('!').next().unwrap_or(&p.xlsm);
                let field = form
                    .as_ref()
                    .and_then(|f| f.items.iter().find(|i| i.cell == at));
                let label = field
                    .map(|i| format!("{at} · {} ({})", i.name, i.unit))
                    .unwrap_or_else(|| p.xlsm.clone());
                let number = |value: Option<f64>| {
                    let Some(v) = value else {
                        return "–".to_owned();
                    };
                    let raw = field
                        .map(|f| f.value(&Input::Number(v)))
                        .unwrap_or_else(|| v.to_string());
                    let fmt = raw
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                        .filter(|x| {
                            (x - (x * 1e8).round() / 1e8).abs() <= 4. * f64::EPSILON * x.abs()
                        })
                        .map(|x| {
                            format!("{x:.8}")
                                .trim_end_matches('0')
                                .trim_end_matches('.')
                                .to_string()
                        });
                    fmt.unwrap_or(raw).replace('.', ",")
                };
                [
                    label,
                    number(p.a.original),
                    number(p.a.imported),
                    number(p.b.original),
                    number(p.b.imported),
                ]
            })
            .collect()
    }
}
