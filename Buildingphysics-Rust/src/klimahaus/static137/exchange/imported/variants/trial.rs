//! Display a local trial separately from the received files and their costs.
//! Every row starts with the import. Subsequent steps are cumulative.
use super::*;
use roundtrip::preview::{Preview, Source, Stage};

impl Comparison {
    pub fn has_trial(&self) -> bool {
        self.sides()
            .iter()
            .any(|(_, s)| s.audit().preview.is_some())
    }

    pub fn trial_intro(l: Lang) -> &'static str {
        l.t(
            "Jeder Schritt ergänzt den vorigen. Vergleich mit dem Original. Pfeile zeigen XLSX → XLSM. Die Dateien bleiben unverändert.",
            "Ogni passo integra il precedente. Confronto con l’originale. Le frecce indicano XLSX → XLSM. I file restano invariati.",
        )
    }

    pub fn trial_head(l: Lang) -> [&'static str; 4] {
        [
            l.t("Rechenschritt", "Passaggio"),
            l.t("Gleich", "Uguali"),
            l.t("Anders", "Diversi"),
            l.t("R45 lokal", "R45 locale"),
        ]
    }
}

fn label(p: &Preview, step: &Stage, l: Lang) -> String {
    let source = step.source;
    let item = p.changes.iter().find(|c| c.source == source);
    let qty = |decimals| {
        item.and_then(|c| c.value.number())
            .map(|x| l.num(x, decimals))
            .unwrap_or_else(|| "–".to_owned())
    };
    let flag = || match item.map(|c| &c.value) {
        Some(Input::Flag(true)) => l.t("Ja", "Sì"),
        Some(Input::Flag(false)) => l.t("Nein", "No"),
        _ => "–",
    };
    match source {
        Source::Transfer => format!(
            "+ {} {} · XLSX",
            step.added,
            l.t("Kostenfelder", "dati di costo")
        ),
        Source::XlsxArea => format!("C19 → J40 · {} {} m²", l.t("PV", "FV"), qty(4)),
        Source::XlsxPublicUse => {
            format!("E42 → J6 · {} · {}", l.t("Öffentlich", "Pubblico"), flag())
        }
        Source::Area => format!("XLSM J40 · {} {} m²", l.t("PV", "FV"), qty(4)),
        Source::PublicUse => format!("XLSM J6 · {} · {}", l.t("Öffentlich", "Pubblico"), flag()),
        Source::RenewableFactor => format!(
            "XLSM K189 · {} {}",
            l.t("Erneuerbar", "Rinnovabile"),
            qty(4)
        ),
        Source::EfficientDistrict => format!(
            "XLSM L191 · {} · {}",
            l.t("Effizient", "Efficiente"),
            flag()
        ),
        Source::MarketRate => {
            let percent = item
                .and_then(|c| c.value.number())
                .map(|x| l.num(x * 100., 3))
                .unwrap_or_else(|| "–".to_owned());
            format!("XLSM D22 · {} {percent} %", l.t("Marktzins", "Tasso"))
        }
    }
}

impl Side {
    pub fn trial_rows(&self, l: Lang) -> Vec<[String; 4]> {
        let a = self.audit();
        let count = a.results.len();
        let step = |mut name: String,
                    equal: usize,
                    different: usize,
                    errors: usize,
                    empty: usize,
                    cost| {
            if errors + empty != 0 {
                name.push_str(&format!(
                    " · {errors} {} · {empty} {}",
                    l.t("gleiche Fehler", "errori uguali"),
                    l.t("beide leer", "entrambi vuoti")
                ));
            }
            [
                name,
                format!("{equal} / {count}"),
                different.to_string(),
                checklist::money(cost, l),
            ]
        };
        // Do not display a template default as an actual cost estimate.
        let cost = Values::cost_row(&a.results, a.costs.as_ref().is_some_and(|c| c.original > 0));
        let initial = cost.and_then(|m| number(&m.received.calculated));
        let mut rows = vec![step(
            l.t("Import ohne Ergänzung", "Importazione iniziale")
                .to_owned(),
            a.equal,
            a.different,
            a.errors,
            a.empty,
            initial,
        )];
        if let Some(p) = &a.preview {
            for s in &p.stages {
                let total = cost
                    .and_then(|r| s.item(&r.id))
                    .and_then(|m| number(&m.value));
                rows.push(step(
                    label(p, s, l),
                    s.equal,
                    s.different,
                    s.errors,
                    s.empty,
                    total,
                ));
            }
        }
        rows
    }

    pub fn trial_note(&self, l: Lang) -> String {
        let a = self.audit();
        let Some(p) = &a.preview else {
            return l
                .t(
                    "Keine belegte Ergänzung verfügbar.",
                    "Nessuna integrazione documentata.",
                )
                .into();
        };
        let added = p.stages.iter().map(|s| s.added).sum::<usize>();
        let remaining = a.changed.saturating_sub(added);
        let mut notes = vec![
            format!("{added} {}", l.t("Eingaben ergänzt", "dati integrati")),
            format!(
                "{remaining} {}",
                l.t("weiterhin abweichend", "ancora diversi")
            ),
        ];
        if let Some(cells) = &a.cells.preview {
            notes.push(format!(
                "{} {}",
                cells.total.differences(),
                l.t(
                    "Abweichungen im Formelvergleich",
                    "differenze nel confronto delle formule"
                )
            ));
        }
        if !p.blocked.is_empty() {
            notes.push(format!(
                "{} {}",
                p.blocked.len(),
                l.t("separat prüfen", "da verificare a parte")
            ));
        }
        notes.join(" · ")
    }
}
