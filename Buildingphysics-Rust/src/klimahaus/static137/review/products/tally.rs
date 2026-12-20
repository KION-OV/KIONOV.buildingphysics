//! Cross-check Nature's two credits with individual opaque and window areas.
//! This is an independent inventory of the marked uses, never a correction
//! to the program result. In 1.3.7 a secondary material in a parallel path
//! contributes mass but does not add another full surface to the bonus.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Use {
    pub key: String,
    pub field: String,
    pub regional: bool,
    pub count: usize,
    pub area: f64,
    pub secondary: usize,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Credit {
    pub count: usize,
    pub area: f64,
    pub points: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tally {
    pub uses: Vec<Use>,
    pub envelope: f64,
    pub certified: Credit,
    pub regional: Credit,
    pub total: f64,
    pub equal: bool,
}
impl Tally {
    pub fn secondary(&self) -> usize {
        self.uses.iter().filter(|v| v.secondary > 0).count()
    }
    pub(super) fn takeoff(
        plan: &Plan,
        b: &materials::Balance,
        summary: &mut Summary,
    ) -> Option<Self> {
        if !b.problems.is_empty() || !summary.unmapped.is_empty() {
            return None;
        }
        let envelope = b.envelope.filter(|x| *x > 0.)?;
        let mut uses = Vec::new();
        for p in &mut summary.positions {
            for (regional, fields) in [(false, &p.certificate), (true, &p.regional)] {
                for field in fields {
                    let slot = plan.products.iter().find(|q| {
                        q.key == p.key
                            && bonus_fields(q).is_some_and(|v| &v[usize::from(regional)] == field)
                    })?;
                    let first = &slot.labels()[0];
                    let mut line = Use {
                        key: p.key.clone(),
                        field: field.clone(),
                        regional,
                        count: 0,
                        area: 0.,
                        secondary: 0,
                    };
                    let mut found = false;
                    for item in b
                        .entries
                        .iter()
                        .filter(|q| q.key == slot.key && &q.fields[0] == first)
                    {
                        found = true;
                        match item.part {
                            Part::Layer => {
                                let assembly =
                                    plan.fields.get(&format!("{}!B6", slot.sheet))?.display();
                                for row in b.surfaces.iter().filter(|v| v.assembly == assembly) {
                                    if item.parallel {
                                        line.secondary += 1;
                                    } else {
                                        line.count += 1;
                                        line.area += row.net;
                                    }
                                }
                            }
                            Part::Frame | Part::Glass => {
                                line.count += 1;
                                line.area += item.quantity;
                            }
                            _ => return None,
                        }
                    }
                    if !found || (line.count == 0 && line.secondary == 0) {
                        return None;
                    }
                    if line.secondary > 0 {
                        p.issues.insert("secondary".into(), Outcome::Review);
                    }
                    uses.push(line);
                }
            }
        }
        let sum = |regional| {
            let mut s = Credit::default();
            for item in uses.iter().filter(|i| i.regional == regional) {
                s.count += item.count;
                s.area += item.area;
            }
            s.points = (-100. * s.area / envelope).max(-100.);
            s
        };
        let certified = sum(false);
        let regional = sum(true);
        let total = (certified.points + regional.points).max(-100.);
        let equal = [
            ("K41", certified.count as f64),
            ("K43", certified.points),
            ("K45", regional.count as f64),
            ("K47", regional.points),
            ("K49", total),
        ]
        .into_iter()
        .all(|(k, y)| summary.score(k).is_some_and(|v| (v - y).abs() < 1e-6));
        Some(Self {
            uses,
            envelope,
            certified,
            regional,
            total,
            equal,
        })
    }
}
pub(super) fn write(dir: &Path, s: &Summary, l: Lang) -> Result<()> {
    let Some(t) = &s.tally else { return Ok(()) };
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Nature-Bonusflaechen.csv"))?;
    out.write_record([
        "ID",
        l.t("Feld", "Cella"),
        l.t("Bonus", "Bonus"),
        l.t("Einsätze", "Utilizzi"),
        l.t("Fläche m²", "Area m²"),
        l.t("Nebenpfade", "Percorsi secondari"),
        l.t("Hülle m²", "Involucro m²"),
        l.t("Vor Begrenzung", "Prima del limite"),
    ])?;
    let n = |q: f64| q.to_string().replace('.', ",");
    for q in &t.uses {
        out.write_record([
            q.key.as_str(),
            q.field.as_str(),
            if q.regional {
                l.t("Regional", "Regionale")
            } else {
                l.t("Zertifiziert", "Certificato")
            },
            &q.count.to_string(),
            &n(q.area),
            &q.secondary.to_string(),
            &n(t.envelope),
            &n(-100. * q.area / t.envelope),
        ])?;
    }
    out.flush()?;
    Ok(())
}
