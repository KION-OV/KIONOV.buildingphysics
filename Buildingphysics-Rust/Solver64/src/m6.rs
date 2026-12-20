//! Supported subset of the DELPHIN 6 material file specification.
//! Explicit SI unit and collision checks. Direction-specific tables must not
//! silently become isotropic. Source metadata remain separate from the model.
use super::{Material, Properties, curve_ok, interpolate};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Conductivity {
    /// kg/m³ in the solver (original M6 abscissa in m³/m³).
    #[serde(default)]
    pub water: Vec<[f64; 2]>,
    #[serde(default)]
    pub temperature: Vec<[f64; 2]>,
}
impl Conductivity {
    pub fn empty(&self) -> bool {
        self.water.is_empty() && self.temperature.is_empty()
    }
    pub(super) fn check(&self, m: &Material) -> Result<()> {
        if self.empty() {
            return Ok(());
        }
        ensure!(
            m.thermal_table.is_none()
                && m.air_gap.is_none()
                && m.lambda_rh.is_empty()
                && !m.lambda_by_rh,
            "Tabellen für λ(w) oder λ(T) nicht mit weiteren Wärmeleitfähigkeitsmodellen kombinieren."
        );
        for c in [&self.water, &self.temperature] {
            ensure!(
                c.is_empty() || (curve_ok(c) && c.iter().all(|q| q[1] > 0.)),
                "λ-Kennlinien benötigen steigende Koordinaten und positive Werte."
            );
        }
        ensure!(
            self.water.iter().all(|z| (0. ..=1000.).contains(&z[0])),
            "Wassergehalt der λ-Tabelle außerhalb 0 bis 1.000 kg/m³."
        );
        if !self.water.is_empty() && !self.temperature.is_empty() {
            ensure!(
                self.water[0][0] == 0.
                    && self.temperature[0][0] <= 20.
                    && self.temperature.last().unwrap()[0] >= 20.
                    && (interpolate(&self.water, 0.) - 1.).abs() < 1e-6
                    && (interpolate(&self.temperature, 20.) - 1.).abs() < 1e-6,
                "Mit zwei λ-Tabellen müssen die Faktoren bei 0 kg/m³ und 20 °C jeweils 1 sein."
            );
        }
        Ok(())
    }
    pub(super) fn at(&self, dry: f64, t: f64, w: f64) -> f64 {
        match (self.water.is_empty(), self.temperature.is_empty()) {
            (true, true) => dry,
            (false, true) => interpolate(&self.water, w),
            (true, false) => interpolate(&self.temperature, t),
            (false, false) => dry * interpolate(&self.temperature, t) * interpolate(&self.water, w),
        }
    }
}

pub(super) fn permeability(
    raw: Vec<[f64; 2]>,
    name: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<[f64; 2]>> {
    ensure!(
        raw.len() >= 2
            && raw.iter().all(|q| (0. ..=1.).contains(&q[0])
                && q[1].is_finite()
                && (-60. ..=if name == "lgKv" { -6. } else { -2. }).contains(&q[1]))
            && raw.windows(2).all(|p| p[1][0] >= p[0][0]),
        "{name} enthält unzulässige oder fallende Stützstellen."
    );
    let mut out = vec![];
    let mut pos = 0;
    let mut spread = 0_f64;
    let mut groups = 0;
    while pos < raw.len() {
        let x = raw[pos][0];
        let mut j = pos + 1;
        let mut total = raw[pos][1];
        let mut low = total;
        let mut high = total;
        while j < raw.len() && raw[j][0] == x {
            total += raw[j][1];
            low = low.min(raw[j][1]);
            high = high.max(raw[j][1]);
            j += 1;
        }
        if j - pos > 1 {
            groups += 1;
            spread = spread.max(high - low);
        }
        out.push([x * 1000., total / (j - pos) as f64]);
        pos = j;
    }
    if groups > 0 {
        notes.push(format!("{name} · {} wiederholte Einträge in {groups} Gruppen logarithmisch gemittelt. Größte Spanne {spread:.5} Dekaden.",raw.len()-out.len()));
    }
    Ok(out)
}

pub(super) fn units(lines: &[&str]) -> Result<()> {
    for s in lines {
        let text = s.trim();
        if text.starts_with('#') {
            continue;
        }
        if text.starts_with('[') && text.ends_with(']') {
            let section = text[1..text.len() - 1].trim();
            ensure!(
                !["_U", "_V", "_W"].iter().any(|e| section.ends_with(e)),
                "Richtungsabhängige M6-Abschnitte müssen als getrennte Kennlinien ausgewertet werden ({section})."
            );
        }
        let Some((key, value)) = s.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if let Some((base, "U" | "V" | "W")) = key.rsplit_once('_')
            && matches!(base, "LAMBDA" | "AW" | "MEW" | "KLEFF")
        {
            bail!("Richtungsabhängiger M6-Kennwert {key} kann nicht isotrop importiert werden.");
        }
        let expected = match key {
            "RHO" => "kg/m3",
            "CE" => "J/kgK",
            "LAMBDA" => "W/mK",
            "MEW" => "-",
            _ => continue,
        };
        let mut parts = value.split_whitespace();
        let x: f64 = parts.next().context("Leerer M6-Kennwert")?.parse()?;
        ensure!(x.is_finite() && x > 0., "{key} muss positiv sein.");
        let unit = parts.next().unwrap_or("");
        ensure!(
            unit == expected,
            "Einheit für {key} ist „{unit}“. Erwartet wird „{expected}“."
        );
    }
    Ok(())
}

pub fn audit(file: &std::path::Path, source: &str) -> Result<Value> {
    let mat = super::read_material(file, source)?;
    ensure!(
        mat.air_gap.is_none() && mat.rpm.is_none() && !mat.has_pools() && mat.adsorption.is_empty(),
        "Einwertige Materialkennlinie erforderlich."
    );
    let m = Properties::new(mat.clone(), false)?;
    ensure!(
        m.exact_primitive(),
        "Einwertige Kennlinie für die Leitfähigkeitsprüfung erforderlich."
    );
    let end = mat.retention.last().unwrap()[0];
    let mut rows = Vec::new();
    for i in 0..=512 {
        let l = end * i as f64 / 512.;
        let s = (l * std::f64::consts::LN_10).exp_m1();
        let b = (s + (1. + s) * 0.07).min((end * std::f64::consts::LN_10).exp_m1());
        let w = m.storage(s);
        let (f, df) = m.potential_derivative(s);
        let g = m.potential(b);
        rows.push(json!([
            s,
            w,
            df,
            f,
            b,
            m.hydraulic_mean(s, b),
            m.potential_jump(s, b, f, g),
            m.vapor(w),
            mat.conductivity(20., w)
        ]));
    }
    Ok(
        json!({"material":mat,"columns":["s_Pa","w_kg_m3","K_s","primitive","s2_Pa","mean_K_s","jump","delta","lambda_20"],"samples":rows}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file() -> String {
        String::from_utf8_lossy(include_bytes!("../materials/CeramicBrick_513.m6")).to_string()
    }
    fn parse(a: &str) -> Result<Material> {
        Material::from_m6(a, "Referenz".into())
    }
    #[test]
    fn rejects_non_si_directional_and_unknown_flags() {
        assert!(parse(&file().replace("kg/m3", "g/cm3")).is_err());
        assert!(parse(&file().replace("AIR_TIGHT", "AIR_TIGHT WATER_TIGHT")).is_err());
        assert!(parse(&(file() + "\n[ MOISTURE_TRANSPORT_V ]\n")).is_err());
        assert!(parse(&(file() + "\nMEW_V = 200 -\n")).is_err());
    }
    #[test]
    fn duplicated_transport_abscissae() {
        let mut notes = Vec::new();
        let c = permeability(
            vec![
                [0., -20.],
                [0.2, -14.],
                [0.2, -13.],
                [0.2, -12.],
                [0.3, -9.],
            ],
            "lgKl",
            &mut notes,
        )
        .unwrap();
        assert_eq!(c, vec![[0., -20.], [200., -13.], [300., -9.]]);
        assert_eq!(notes.len(), 1);
        assert!(permeability(vec![[0.1, -10.], [0.09, -11.]], "lgKl", &mut notes).is_err());
        assert!(permeability(vec![[0., -10.], [0., 0.], [0.1, -11.]], "lgKl", &mut notes).is_err());
    }
    #[test]
    fn conductivity_including_normalised_product() -> Result<()> {
        let a = file().replace("AIR_TIGHT", "AIR_TIGHT WOOD_BASED");
        let u = parse(&(a.clone() + "\nFUNCTION = lambda(Theta_l)\n0 0.1 0.2\n0.1 0.2 0.4\n"))?;
        assert!((u.conductivity(20., 150.) - 0.3).abs() < 1e-12);
        let b = a.clone() + "\nFUNCTION = lambda(T)\n0 20 40\n0.8 1 1.5\n";
        let v = parse(&b)?;
        assert!((v.conductivity(30., 150.) - 1.25).abs() < 1e-12);
        let c = b + "\nFUNCTION = lambda(Theta_l)\n0 0.1 0.2\n1 1.5 2\n";
        let m = parse(&c)?;
        assert!((m.conductivity(30., 100.) / m.lambda_dry - 1.875).abs() < 1e-12);
        assert!(parse(&c.replace("1 1.5 2", "0.8 1.5 2")).is_err());
        Ok(())
    }
}
