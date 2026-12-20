//! Compact warnings shared by the standalone file check, the two-return
//! comparison and their printed reports. Only the two saved projects count.
//! In-memory trials and repaired copies do not clear a warning.
use super::*;
use roundtrip::{CostImpact, ResultRow, State};

#[derive(Default, Debug, Serialize)]
pub struct Impact {
    pub pv_changed: bool,
    pub energy_results: usize,
    pub cost_results: usize,
    pub missing_costs: usize,
    pub cost_inputs_changed: bool,
    pub cost_export_warning: bool,
    pub other_results: usize,
    pub unchecked: usize,
    pub empty: usize,
    pub errors: usize,
}

impl Impact {
    pub(super) fn inspect(rows: &[ResultRow], costs: Option<&CostImpact>) -> Self {
        let mut out = Self::default();
        if let Some(c) = costs {
            out.missing_costs = c.missing_in_import;
            out.cost_inputs_changed = c.added_in_import + c.changed_in_import != 0;
            out.cost_export_warning = c.exported_different + c.original_unmapped != 0;
        }
        for r in rows {
            if r.original.cache_matches != Some(true) || r.received.cache_matches != Some(true) {
                out.unchecked += 1;
            }
            match r.state {
                State::Equal => {}
                State::Empty => out.empty += 1,
                State::Error => out.errors += 1,
                State::Different if r.id == "pv_verification" && r.month.is_none() => {
                    out.pv_changed = true
                }
                State::Different if matches!(r.unit, "€" | "€/a") => out.cost_results += 1,
                State::Different if r.unit.starts_with("kWh") => out.energy_results += 1,
                State::Different => out.other_results += 1,
            }
        }
        out
    }

    pub fn costs_changed(&self) -> bool {
        self.missing_costs != 0 || self.cost_inputs_changed || self.cost_results > 0
    }

    pub fn headline(&self, l: Lang) -> String {
        let mut parts = vec![];
        if self.pv_changed {
            parts.push(
                l.t("PV-Prüfung geändert", "Verifica FV cambiata")
                    .to_owned(),
            );
        }
        if self.energy_results > 0 {
            parts.push(
                l.t("Energiewerte geändert", "Dati energetici diversi")
                    .to_owned(),
            );
        }
        if self.missing_costs > 0 {
            let count = self.missing_costs;
            parts.push(match (l, count) {
                (Lang::De, 1) => "Ein Kostenfeld fehlt".into(),
                (Lang::It, 1) => "Manca un dato di costo".into(),
                (Lang::De, _) => format!("{count} Kostenfelder fehlen"),
                (Lang::It, _) => format!("Mancano {count} dati di costo"),
            });
        } else if self.costs_changed() {
            parts.push(l.t("Kosten geändert", "Costi cambiati").into());
        } else if self.cost_export_warning {
            parts.push(
                l.t("Kosten im Export prüfen", "Verificare i costi esportati")
                    .into(),
            );
        }
        if self.other_results > 0 && parts.is_empty() {
            parts.push(l.t("Kennwerte geändert", "Risultati diversi").into());
        }
        if self.unchecked > 0 {
            parts.push(
                l.t("Excel-Werte prüfen", "Verificare i valori Excel")
                    .into(),
            );
        } else if self.errors + self.empty > 0 && parts.is_empty() {
            parts.push(
                l.t("Ergebnisse unvollständig", "Risultati incompleti")
                    .into(),
            );
        }
        parts.join("   ·   ")
    }
}

impl roundtrip::Audit {
    pub fn impact(&self) -> Impact {
        Impact::inspect(&self.results, self.costs.as_ref())
    }
}
