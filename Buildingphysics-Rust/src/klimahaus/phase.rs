//! Renovation drawings, Annex 8, table 2. A comparison is always explicit.
//! The existing state can be a checked KIONOV.plan snapshot or another
//! case from the same project. Never infer the construction sequence.
use super::*;
use glam::DVec2;
use serde::Deserialize;
use static137::Settings;
mod compare;
mod drawing;
mod model;
mod native;
pub use compare::{Position, Report, Stage};
pub use model::Baseline;
use model::{Floor, Part};
const EPS: f64 = 1e-6;

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Selection {
    /// None selects the frozen state in the checked Plan document.
    pub variant: Option<String>,
    pub sha256: String,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub replace: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub retain: BTreeSet<String>,
}
impl Selection {
    pub fn title(&self, l: Lang) -> String {
        match &self.variant {
            Some(n) => format!("{} {n}", l.t("Variante", "Variante")),
            None => l
                .t("Bestand aus KIONOV.plan", "Stato di fatto da KIONOV.plan")
                .into(),
        }
    }
    fn reference<'a>(&self, p: &'a Project, c: &Case) -> Result<Option<&'a Case>> {
        let Some(name) = &self.variant else {
            return Ok(None);
        };
        let mut cases = p.cases.iter().filter(|v| v.name == *name);
        let source = cases
            .next()
            .context("Bestandsvariante fehlt / Variante esistente assente")?;
        ensure!(
            !name.trim().is_empty()
                && *name != c.name
                && cases.next().is_none()
                && !source.model.stale
                && source.model.gaps.is_empty(),
            "Bestandsvariante prüfen / Verificare variante esistente"
        );
        Ok(Some(source))
    }
    pub fn digest(&self, p: &Project, c: &Case, cfg: &Settings) -> Result<String> {
        let id = "KH-phase-1";
        if let Some(base) = self.reference(p, c)? {
            Ok(store::fingerprint(&(
                id,
                &p.uid,
                &base.name,
                &base.model,
                &base.parts,
            )))
        } else {
            let cad = cad::source(p, c, cfg)?
                .filter(|s| !s.phases.empty())
                .context("Kein Bestand in KIONOV.plan / Stato di fatto assente in KIONOV.plan")?;
            cad.phases.check()?;
            Ok(store::fingerprint(&(id, &p.uid, &cad.sha256, &cad.phases)))
        }
    }
    pub fn bind(&mut self, p: &Project, c: &Case, cfg: &Settings) -> Result<()> {
        let actual = self.digest(p, c, cfg)?;
        ensure!(
            self.sha256.is_empty() || self.sha256 == actual,
            "Bestand geändert. Quelle erneut prüfen. / Stato di fatto modificato. Verificare la fonte."
        );
        self.sha256 = actual;
        Ok(())
    }
    pub fn valid(&self, p: &Project, c: &Case, cfg: &Settings) -> bool {
        self.digest(p, c, cfg).is_ok_and(|v| v == self.sha256)
    }
    pub fn selections(&self, p: &Project, c: &Case, cfg: &Settings) -> Result<Vec<Choice>> {
        let (old, new) = self.states(p, c, cfg)?;
        let mut list = Vec::new();
        for (i, f) in new.0.iter().enumerate() {
            let Some(previous) = old.0.get(i) else {
                continue;
            };
            let before = previous
                .doc
                .items
                .iter()
                .map(|q| (q.id, q))
                .collect::<BTreeMap<_, _>>();
            for part in &f.doc.items {
                let Some(other) = before.get(&part.id).filter(|q| q.kind == part.kind) else {
                    continue;
                };
                let changed = !other.assembly.is_empty()
                    && !part.assembly.is_empty()
                    && other.assembly != part.assembly;
                list.push(Choice {
                    floor: i,
                    key: part.label(),
                    old: other.assembly.clone(),
                    new: part.assembly.clone(),
                    changed,
                });
            }
        }
        Ok(list)
    }
    fn states(&self, p: &Project, c: &Case, cfg: &Settings) -> Result<(Baseline, Baseline)> {
        ensure!(
            self.valid(p, c, cfg),
            "Bestand geändert. Quelle erneut prüfen. / Stato di fatto modificato. Verificare la fonte."
        );
        let old = if let Some(source) = self.reference(p, c)? {
            Baseline::capture(source)?
        } else {
            cad::source(p, c, cfg)?.context("KIONOV.plan")?.phases
        };
        let new = Baseline::capture(c)?;
        ensure!(
            !old.empty() && old.0.iter().any(|f| f.walls().next().is_some()),
            "Bestand leer / Stato di fatto vuoto"
        );
        ensure!(
            self.retain.is_disjoint(&self.replace),
            "Bauphase doppelt / Fase duplicata"
        );
        let labels = |base: &Baseline| {
            base.0
                .iter()
                .flat_map(|f| &f.doc.items)
                .map(Part::label)
                .collect::<BTreeSet<_>>()
        };
        let before = labels(&old);
        let now = labels(&new);
        ensure!(
            self.retain
                .iter()
                .chain(&self.replace)
                .all(|k| before.contains(k) && now.contains(k)),
            "Bestandszuordnung prüfen / Verificare associazione esistente"
        );
        Ok((old, new))
    }
}
pub struct Choice {
    pub floor: usize,
    pub key: String,
    pub changed: bool,
    pub old: String,
    pub new: String,
}
pub fn available(p: &Project, c: &Case, cfg: &Settings) -> bool {
    cad::source(p, c, cfg)
        .ok()
        .flatten()
        .is_some_and(|s| !s.phases.empty())
}
pub fn prepare(p: &Project, c: &Case, cfg: &Settings) -> Result<Option<Report>> {
    let Some(selection) = &cfg.phase else {
        return Ok(None);
    };
    let (old, new) = selection.states(p, c, cfg)?;
    Ok(Some(compare::run(selection, c, &old, &new)?))
}
pub(super) fn sheets(
    p: &Project,
    c: &Case,
    cfg: &Settings,
    inv: &Inventory,
    l: Lang,
) -> Result<Vec<nature::Sheet>> {
    let Some(report) = prepare(p, c, cfg)? else {
        return Ok(Vec::new());
    };
    Ok(drawing::make(&report, inv, l))
}
pub(super) fn attach(
    p: &Project,
    c: &Case,
    cfg: &Settings,
    docs: &BTreeMap<usize, views::native::Drawing>,
    active: Option<usize>,
) -> Result<Option<serde_json::Value>> {
    let Some(selection) = &cfg.phase else {
        return Ok(None);
    };
    let (old, new) = selection.states(p, c, cfg)?;
    Ok(Some(native::attach(selection, &old, &new, docs, active)?))
}
pub(super) fn export(root: &Path, p: &Project, c: &Case) -> Result<()> {
    if let Some(r) = prepare(p, c, &Settings::for_case(p, c))? {
        let out = root.join("Bauphasen");
        fs::create_dir_all(&out)?;
        fs::write(out.join("Bilanz.json"), serde_json::to_vec_pretty(&r)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
