//! Draw all layers, with an explicit edge for the thermal calculation.
//! A product used below grade must not inherit another wall's cladding.
#[cfg(test)]
mod tests;
use super::*;
use static137::{
    cladding::{self, Placements},
    review::joint,
};

#[derive(Serialize)]
pub struct Limit {
    pub arm: String,
    pub key: String,
    pub code: u8,
    pub added_mm: f64,
    pub outside_mm: f64,
    pub thermal_mm: f64,
    pub u: f64,
}
#[derive(Serialize)]
pub struct Reference {
    pub ids: Vec<String>,
    pub by_place: bool,
    pub proof: joint::Proof,
}
impl Reference {
    pub fn lines(&self, l: Lang) -> (String, String) {
        let q = &self.proof;
        let mut title = format!("{}   /   {}", q.method.label(l), q.work.label(l));
        if let Some(t) = q.surface {
            title.push_str(&format!(
                "   /   {} {} °C",
                l.t("Oberfläche", "Superficie"),
                l.num(t, 2)
            ));
        }
        let source = if q.reference.trim().is_empty() {
            l.t("Fundstelle offen", "Riferimento mancante")
        } else {
            q.reference.trim()
        };
        (title, format!("{}   /   {source}", self.ids.join(", ")))
    }
}
impl Section {
    pub(super) fn reference(&mut self, data: &joint::Survey, token: &str, place: &str, id: &str) {
        let by_place = data.places.contains_key(place);
        if let Some(proof) = data.places.get(place).or_else(|| data.types.get(token)) {
            if let Some(q) = self
                .references
                .iter_mut()
                .find(|q| q.by_place == by_place && q.proof == *proof)
            {
                q.ids.push(id.into());
            } else {
                self.references.push(Reference {
                    ids: vec![id.into()],
                    by_place,
                    proof: proof.clone(),
                });
            }
        }
    }
    pub(super) fn arm_with_limit(
        &mut self,
        c: &Case,
        key: &str,
        prefix: &str,
        l: Lang,
        placed: &Placements<'_>,
    ) -> Option<Vec<Band>> {
        let selected = placed.get(key)?;
        let base = c.parts.get(key)?;
        let empty = cladding::Selection::default();
        let choice = selected.choice.unwrap_or(&empty);
        let full = match choice.whole(base, &selected.key) {
            Ok(q) => q,
            Err(_) => {
                self.warning(l.t(
                    "Hinterlüftung nicht darstellbar. Zuordnung prüfen.",
                    "Strato ventilato non rappresentabile. Verificare l’assegnazione.",
                ));
                return None;
            }
        };
        let added = choice.extra.len();
        let outer = choice.count();
        let layers = &full.part.layers;
        let added_mm = layers.iter().take(added).map(|p| p.mm).sum();
        let outside_mm = layers.iter().take(outer).map(|p| p.mm).sum();
        let thermal_mm = layers.iter().skip(outer).map(|p| p.mm).sum();
        let active = cladding::active_part(&full, selected.code, outer).ok()?;
        let u = cladding::Resistance::from(&active).u;
        self.limits.push(Limit {
            arm: prefix.into(),
            key: selected.key.clone(),
            code: selected.code,
            added_mm,
            outside_mm,
            thermal_mm,
            u,
        });
        if added > 0 {
            self.warning(l.t("Äußere Ergänzung im Schnitt. Abmessungen und Abschluss im Ausführungsplan prüfen.","Integrazione esterna in sezione. Verificare dimensioni e finitura nel progetto esecutivo."));
        }
        let mut bands = Vec::new();
        for (i, p) in layers.iter().enumerate() {
            let m = full.materials.get(&p.material)?;
            let parallel = p.parallel.as_ref().and_then(|b| {
                full.materials
                    .get(&b.material)
                    .map(|a| (a.name.clone(), b.fraction, a.lambda))
            });
            bands.push(Band {
                id: format!("{prefix}{}", i + 1),
                source: base.part.key(),
                name: m.name.clone(),
                mm: p.mm,
                conductivity: Some(m.lambda),
                parallel,
                extra: i < added,
                excluded: i < outer,
                limit: (i == outer).then(|| selected.key.clone()),
                material: Some(format!("{}/material/{}", base.part.key(), p.material)),
            });
        }
        Some(bands)
    }
    pub(super) fn return_edge(&mut self, a: Pt, b: Pt) {
        if !self.limits.is_empty() && a.v().distance(b.v()) > 1e-8 {
            let key = self.code.clone();
            self.poly("KH-RETURN", vec![a, b], false, "", &key);
        }
    }
    pub(super) fn edge(&mut self, outline: Vec<Pt>, key: &str) {
        // Tapering the same polygon to zero thickness provides its outer
        // polyline, even for mitres, gables and a cut across the ridge.
        let mut edge = Vec::<Pt>::new();
        for p in outline {
            if edge.iter().all(|q| q.v().distance(p.v()) > 1e-8) {
                edge.push(p)
            }
        }
        self.poly("KH-THERMAL", edge, false, "", key);
    }
}
pub(super) fn added(bands: &[Band]) -> f64 {
    bands.iter().filter(|v| v.extra).map(|v| v.mm).sum::<f64>() / 1000.
}
pub(super) fn outside(bands: &[Band]) -> f64 {
    bands
        .iter()
        .filter(|v| v.excluded)
        .map(|v| v.mm)
        .sum::<f64>()
        / 1000.
}
pub(super) fn write(sub: &Path, s: &Schedule, l: Lang) -> Result<()> {
    if s.details.iter().any(|q| !q.limits.is_empty()) {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(sub.join("Schichtanschluesse.csv"))?;
        w.write_record([
            "Detail",
            l.t("Schenkel", "Lato"),
            l.t("Aufbau", "Stratigrafia"),
            l.t("Typ", "Tipo"),
            l.t("Ergänzt mm", "Integrazione mm"),
            l.t("Außerhalb mm", "Esterno mm"),
            l.t("Thermisch mm", "Termico mm"),
            "U W/(m²K)",
        ])?;
        for d in &s.details {
            for q in &d.limits {
                w.write_record([
                    &d.code,
                    &q.arm,
                    &q.key,
                    &q.code.to_string(),
                    &l.num(q.added_mm, 3),
                    &l.num(q.outside_mm, 3),
                    &l.num(q.thermal_mm, 3),
                    &l.num(q.u, 7),
                ])?;
            }
        }
        w.flush()?;
    }
    if s.details.iter().any(|q| !q.references.is_empty()) {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(sub.join("Anschlussreferenzen.csv"))?;
        w.write_record([
            "Detail",
            "ID",
            l.t("Zuordnung", "Assegnazione"),
            l.t("Eingriff", "Intervento"),
            l.t("Verfahren", "Metodo"),
            l.t("Fundstelle", "Riferimento"),
            l.t("Oberfläche °C", "Superficie °C"),
        ])?;
        for d in &s.details {
            for q in &d.references {
                let p = &q.proof;
                let origin = if q.by_place {
                    l.t("Stelle", "Posizione")
                } else {
                    l.t("Typ", "Tipo")
                };
                for id in &q.ids {
                    w.write_record([
                        d.code.as_str(),
                        id,
                        origin,
                        p.work.label(l),
                        p.method.label(l),
                        &p.reference,
                        &p.surface.map(|t| l.num(t, 4)).unwrap_or_default(),
                    ])?;
                }
            }
        }
        w.flush()?;
    }
    Ok(())
}
impl Band {
    pub fn caption(&self, l: Lang) -> String {
        let material = self
            .name
            .split_once(" / ")
            .map(|(de, it)| l.t(de, it))
            .unwrap_or(&self.name);
        let scope = if self.extra {
            l.t("ergänzt", "aggiunto")
        } else if self.excluded {
            l.t("außen", "esterno")
        } else {
            ""
        };
        if scope.is_empty() {
            format!("{} · {material}", self.id)
        } else {
            format!("{} · {scope} · {material}", self.id)
        }
    }
}
