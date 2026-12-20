//! Source-backed district heating inputs, optional alongside manual entry.
//! Qualification, the renewable conversion factor and full coverage of
//! specific services are separate statements.
use super::*;
use review::Outcome;
pub mod catalogue;
pub use catalogue::{Catalogue, Record};
mod report;
pub use report::{Balance, Summary};
pub(super) use report::{read, write};
#[cfg(test)]
mod tests;

pub const CARRIER: &str = "Energieträger";
pub const CELLS: [&str; 7] = ["L186", "L187", "J188", "J189", "K189", "J190", "L191"];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub network: Record,
    pub kw: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<bool>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reference: String,
}
impl Selection {
    pub fn validate(&self) -> Result<()> {
        self.network.verify()?;
        ensure!(
            self.kw > 0.
                && self.kw <= 1e7
                && self.reference.chars().count() <= 350
                && !self
                    .reference
                    .trim_start()
                    .starts_with(['=', '+', '-', '@'])
                && !self.reference.chars().any(|c| c.is_control()),
            "Fernwärme · Teleriscaldamento · kW / Beleg / Documento"
        );
        Ok(())
    }
    pub fn verified(&self) -> Result<bool> {
        self.validate()?;
        let Some(list) = Catalogue::local()? else {
            return Ok(false);
        };
        ensure!(
            list.get(self.network.row, self.network.code)? == &self.network,
            "Abweichung von der Netzliste / Differenza dall’elenco delle reti · {}",
            self.network.location()
        );
        Ok(true)
    }
    fn inputs(&self) -> [Input; 7] {
        let r = &self.network;
        [
            true.into(),
            (r.fuel as usize).into(),
            self.kw.into(),
            r.nren.into(),
            r.ren.into(),
            r.co2.into(),
            r.efficient.into(),
        ]
    }
    pub fn check_manual(&self, s: &Settings) -> Result<()> {
        for (addr, v) in CELLS.into_iter().zip(self.inputs()) {
            let key = format!("{HEAT}!{addr}");
            // Do not conceal a user-entered manual value behind an assignment.
            if let Some(other) = s.fields.get(&key) {
                ensure!(
                    matches!(other, Input::Blank) || v.value().same(&other.value(), 1e-10, 1e-10),
                    "Netzliste und Eingabe prüfen / Verificare rete e valore manuale · {key}"
                );
            }
        }
        Ok(())
    }
}
pub(super) fn feed(out: &mut Plan, s: &Settings) -> Result<()> {
    if let Some(q) = &s.district {
        if !q.verified()? {
            out.issue("district-source");
        }
        q.check_manual(s)?;
        for (addr, v) in CELLS.into_iter().zip(q.inputs()) {
            out.add(HEAT, addr, v, "district");
        }
    }
    Ok(())
}
pub fn select(s: &mut Study, name: &str, path: &Path, row: u16, code: u16, kw: f64) -> Result<()> {
    let mut cases = s
        .project
        .cases
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == name);
    let Some((index, c)) = cases.next() else {
        bail!("Variante · {name}")
    };
    ensure!(cases.next().is_none(), "Variante · {name}");
    let mut cfg = Settings::for_case(&s.project, c);
    let list = Catalogue::register(path)?;
    let network = list.get(row, code)?.clone();
    let selected = Selection {
        network,
        kw,
        connected: None,
        reference: String::new(),
    };
    selected.validate()?;
    // A previous connection confirmation never carries over to another network.
    selected.check_manual(&cfg)?;
    cfg.district = Some(selected);
    s.project.cases[index].kh_static = Some(cfg);
    Ok(())
}
