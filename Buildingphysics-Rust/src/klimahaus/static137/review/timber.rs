//! Annex 11 uses above-ground gross area. An energy model alone cannot tell
//! which floors are basements, or certify the area in the construction file.
use super::*;
use crate::klimahaus::Inventory;
pub mod wood;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Above,
    Underground,
}
impl Kind {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Above => l.t("Oberirdisch", "Fuori terra"),
            Self::Underground => l.t("UG oder Keller", "Interrato o cantina"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub kind: Kind,
    pub geometry: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Floor {
    pub floor: usize,
    pub area_m2: f64,
    pub geometry: String,
    pub exterior: bool,
    pub check_boundary: bool,
}
impl Floor {
    pub fn choice(&self, kind: Kind) -> Choice {
        Choice {
            kind,
            geometry: self.geometry.clone(),
        }
    }
    pub fn current(&self, a: &Audit) -> Option<Kind> {
        a.wood_levels
            .get(&self.floor)
            .filter(|v| v.geometry == self.geometry)
            .map(|v| v.kind)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub floor: usize,
    pub area_m2: f64,
    pub kind: Option<Kind>,
    pub outdated: bool,
    pub check_boundary: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub floors: Vec<Row>,
    pub unknown: Vec<usize>,
    pub open: usize,
    pub confirmed: bool,
    pub above_m2: Option<f64>,
    pub entered_m2: Option<f64>,
    pub difference_m2: Option<f64>,
}

pub fn active(s: &Settings) -> bool {
    s.audit.legal.bonus == Bonus::Timber || s.application.code == Some(application::Code::N3H)
}

pub fn levels(inv: &Inventory) -> Vec<Floor> {
    inv.floors
        .iter()
        .map(|(&floor, q)| {
            // Include each physical zone, the measured outline and deductions.
            // Leave out dimensions, names and north labels so a translation or
            // display choice never invalidates an otherwise unchanged assignment.
            let shapes = inv
                .shapes
                .iter()
                .filter(|s| {
                    s.floor == floor
                        && matches!(
                            s.layer,
                            "KH-ZONE"
                                | "KH-COLD"
                                | "KH-OUTER"
                                | "KH-VOID"
                                | "KH-CLEAR"
                                | "KH-ADJ"
                                | "KH-WALL"
                                | "KH-STAIR"
                        )
                })
                .map(|s| (s.layer, &s.key, &s.points))
                .collect::<Vec<_>>();
            let band = inv.exterior.as_ref().and_then(|e| e.bands.get(&floor));
            let exterior = band.is_some();
            let z = band.map(|b| [b.base_m, b.top_m]);
            let geometry = store::fingerprint(&(
                &inv.project,
                &inv.case,
                floor,
                exterior,
                q.contour_m2,
                q.contour_m3,
                z,
                &shapes,
            ));
            let check_boundary = !exterior
                || shapes.iter().any(|(layer, _, _)| {
                    matches!(*layer, "KH-COLD" | "KH-ADJ" | "KH-VOID" | "KH-CLEAR")
                })
                || {
                    let plan = crate::klimahaus::takeoff::Floor::make(inv, floor, false);
                    !plan.equal || !plan.grid_complete || !plan.deductions.is_empty()
                };
            Floor {
                floor,
                area_m2: q.contour_m2,
                geometry,
                exterior,
                check_boundary,
            }
        })
        .collect()
}

pub fn summary(floors: &[Floor], a: &Audit, confirmed: bool) -> Summary {
    let rows: Vec<_> = floors
        .iter()
        .map(|f| {
            let kind = f.current(a);
            Row {
                floor: f.floor,
                area_m2: f.area_m2,
                kind,
                outdated: kind.is_none() && a.wood_levels.contains_key(&f.floor),
                check_boundary: f.check_boundary,
            }
        })
        .collect();
    let unknown: Vec<_> = a
        .wood_levels
        .keys()
        .copied()
        .filter(|i| !floors.iter().any(|f| f.floor == *i))
        .collect();
    let open = rows.iter().filter(|v| v.kind.is_none()).count() + unknown.len();
    let total = rows
        .iter()
        .filter(|v| v.kind == Some(Kind::Above))
        .map(|v| v.area_m2)
        .sum::<f64>();
    let above_m2 = (open == 0 && total > 0. && total.is_finite()).then_some(total);
    let entered_m2 = a.value("wood_area");
    let difference_m2 = entered_m2
        .zip(above_m2)
        .map(|(entered, total)| entered - total);
    let confirmed = confirmed && !rows.is_empty() && floors.iter().all(|f| f.exterior);
    Summary {
        floors: rows,
        unknown,
        open,
        confirmed,
        above_m2,
        entered_m2,
        difference_m2,
    }
}

impl Summary {
    pub fn comparable(&self) -> bool {
        self.above_m2.is_some()
            && self.confirmed
            && !self
                .floors
                .iter()
                .any(|r| r.kind == Some(Kind::Above) && r.check_boundary)
    }
    fn outcome(&self) -> Outcome {
        match self.difference_m2 {
            None => Outcome::Missing,
            Some(d) if self.comparable() && d.abs() <= 0.005 + 1e-9 => Outcome::Met,
            Some(_) => Outcome::Review,
        }
    }
}

pub(super) fn check(a: &mut Assess<'_>, p: &Project, c: &Case, plan: &Plan, s: &Settings) {
    if !active(s) {
        return;
    }
    let report = summary(&plan.wood_levels, a.cfg, s.surfaces_confirmed);
    let prev = a.ref_id;
    a.ref_id = "32026";
    a.test(
        "bonus-levels",
        "Anl. 11 §2",
        "Holzbau · Bezugsfläche und oberirdische Geschosse",
        "Legno · superficie di riferimento e piani fuori terra",
        format!(
            "{} m² − {} m² · Δ {} m²",
            val(report.entered_m2),
            val(report.above_m2),
            val(report.difference_m2)
        ),
        report.outcome(),
    );
    let proposal = wood::Proposal::from_case(p, c, &plan.wood_levels, &report, a.cfg);
    if !a.cfg.wood.is_empty() {
        let status = match (proposal.status, proposal.delta_kg) {
            (wood::Status::Calculated, Some(d)) if d.abs() <= 0.005 + 1e-9 => Outcome::Met,
            (wood::Status::Calculated, Some(_)) | (wood::Status::Partial, _) => Outcome::Review,
            _ => Outcome::Missing,
        };
        a.test(
            "bonus-model-wood",
            "Anl. 11 §2",
            "Holzbau · Mengenabgleich mit CO₂-Tool Wood",
            "Legno · confronto delle quantità con CO₂-Tool Wood",
            format!(
                "{}/{} · {} kg − {} kg · Δ {} kg",
                proposal.selected,
                proposal.entries.len(),
                val(proposal.entered_kg),
                val(proposal.totals.as_ref().map(|t| t.kg)),
                val(proposal.delta_kg)
            ),
            status,
        );
    }
    a.report.wood = Some(proposal);
    a.ref_id = prev;
    a.report.timber = Some(report);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn level(floor: usize, area_m2: f64) -> Floor {
        Floor {
            floor,
            area_m2,
            geometry: format!("{floor:064x}"),
            exterior: true,
            check_boundary: false,
        }
    }
    #[test]
    fn only_confirmed_above_ground_levels_count() {
        let mut a = Audit::default();
        let mut floors = [level(1, 63.), level(2, 55.), level(3, 43.)];
        a.measures.insert("wood_area".into(), 98.);
        a.wood_levels.insert(1, floors[0].choice(Kind::Underground));
        a.wood_levels.insert(2, floors[1].choice(Kind::Above));
        let incomplete = summary(&floors, &a, true);
        assert!(incomplete.above_m2.is_none());
        assert_eq!(incomplete.open, 1);
        assert_eq!(incomplete.outcome(), Outcome::Missing);
        a.wood_levels.insert(3, floors[2].choice(Kind::Above));
        assert_eq!(summary(&floors, &a, true).above_m2, Some(98.));
        assert_eq!(summary(&floors, &a, true).outcome(), Outcome::Met);
        assert_eq!(summary(&floors, &a, false).outcome(), Outcome::Review);
        floors[1].check_boundary = true;
        assert_eq!(summary(&floors, &a, true).outcome(), Outcome::Review);
        floors[1].check_boundary = false;
        a.measures.insert("wood_area".into(), 98.01);
        assert_eq!(summary(&floors, &a, true).outcome(), Outcome::Review);
        floors[1].geometry = "a".repeat(64);
        let stale = summary(&floors, &a, true);
        assert_eq!(stale.open, 1);
        assert!(stale.floors[1].outdated && stale.above_m2.is_none());
        assert_eq!(stale.floors[2].kind, Some(Kind::Above));
        assert_eq!(summary(&floors[1..], &a, true).unknown, vec![1]);
        assert_eq!(a.value("wood_area"), Some(98.01));
    }
    #[test]
    fn no_above_ground_floor_cannot_be_a_divisor() {
        let mut a = Audit::default();
        let f = level(1, 77.);
        a.wood_levels.insert(1, f.choice(Kind::Underground));
        assert!(summary(&[f], &a, true).above_m2.is_none());
    }
}
