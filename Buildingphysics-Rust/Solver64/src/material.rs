use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

#[path="m6.rs"]
mod m6;
pub use m6::audit as m6_audit;
pub use m6::Conductivity;
#[path="hydraulic.rs"]
mod hydraulic;
pub(crate) use hydraulic::darcy::audit as darcy_audit;
#[path="air_gap.rs"]
mod air_gap;
pub use air_gap::{AirGap, vapor_capacity};

pub const KELVIN: f64 = 1000. * 461.5 * 293.15;
pub const DELTA_AIR: f64 = 26.1e-6 / (461.5 * 293.15);
const BASE: &str = "https://github.com/ghorwin/OpenHAM/tree/fd0c49cd5512c82b906ee93c4faa44025e7858c7/data/examples/steady_state/materials";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThermalTable {
    pub w97: f64,
    pub dry: Vec<[f64; 2]>,
    pub wet: Vec<[f64; 2]>,
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct DualPore {
    pub fraction: f64,
    pub knee: f64,
    pub uptake_h: f64,
    pub release_h: f64,
}
impl DualPore {
    pub fn example(m: &Material) -> Self {
        let knee =
            interpolate(&m.retention, (1. - KELVIN * 0.97_f64.ln()).log10()).clamp(0.001, 1000.);
        Self {
            fraction: 0.5,
            knee,
            uptake_h: 24.,
            release_h: 24.,
        }
    }
    pub fn bound(self, u: f64) -> f64 {
        self.fraction * self.knee * u / (self.knee + u)
    }
    pub fn slope(self, u: f64) -> f64 {
        self.fraction * (self.knee / (self.knee + u)).powi(2)
    }
    pub fn mobile_inverse(self, m: f64) -> f64 {
        let d = self.knee * (1. - self.fraction) - m;
        let root = (d * d + 4. * m * self.knee).sqrt();
        if d >= 0. {
            2. * self.knee * m / (d + root)
        } else {
            (root - d) * 0.5
        }
    }
    pub fn bound_inverse(self, b: f64) -> f64 {
        self.knee * b / (self.fraction * self.knee - b)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PoreLock {
    /// Pairs of primary water and filled, retained water, kg/m³.
    pub fill: Vec<[f64; 2]>,
    /// Mobile water below which the largest occupied pool starts to empty.
    pub release: f64,
    /// Primary water when all previously filled pores have emptied again.
    #[serde(default)]
    pub empty: f64,
    /// Optional time for water in already filled pores to become trapped.
    #[serde(default)]
    pub activation_h: f64,
}

impl PoreLock {
    pub fn filled(&self, w: f64) -> f64 {
        interpolate(&self.fill, w)
    }
    // A rate-independent play operator. At given total w, enforce q >= F(w)
    // and q <= max_q * (w-empty)_+/(max_q + release-empty). Then invert u-F(u)=w-q.
    // The upper constraint is the exact inverse of the low-humidity release law.
    pub fn partition(&self, total: f64, previous: f64, dt: f64) -> (f64, f64) {
        let w = total.max(0.);
        let floor = self.filled(w);
        let max = self.fill.last().unwrap()[1];
        let cap = max * ((w - self.empty) / (max + (self.release - self.empty))).clamp(0., 1.);
        // Open pores still follow the primary curve. Filling and closure are
        // distinct. The exact relaxation step holds the end state fixed.
        if self.activation_h > 0. && previous < floor {
            let frac = -(-dt / (3600. * self.activation_h)).exp_m1();
            return (total, previous + (floor - previous) * frac);
        }
        let q = previous.min(cap).max(floor);
        if q <= floor {
            return (total, q);
        }
        let mobile = w - q;
        let j = self.fill.partition_point(|p| p[0] - p[1] < mobile);
        let u = if j == 0 {
            mobile
        } else if j == self.fill.len() {
            mobile + max
        } else {
            let [a, b] = self.fill[j - 1];
            let [c, d] = self.fill[j];
            a + (mobile - (a - b)) * (c - a) / ((c - d) - (a - b))
        };
        (u, q)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub import_notes:Vec<String>,
    #[serde(default,skip_serializing_if="Conductivity::empty")]
    pub lambda_curves:Conductivity,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub air_gap: Option<AirGap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<crate::rpm::Spec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pore_lock: Option<PoreLock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual: Option<DualPore>,
    #[serde(default)]
    pub lambda_by_rh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thermal_table: Option<ThermalTable>,
    #[serde(default)]
    pub slow_fraction: f64,
    #[serde(default)]
    pub relaxation_h: f64,
    pub name: String,
    pub source: String,
    pub density: f64,
    pub heat_capacity: f64,
    pub lambda_dry: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lambda_rh: Vec<[f64; 2]>,
    #[serde(default)]
    pub lambda_slope: f64,
    #[serde(default)]
    pub lambda_temperature_slope: f64,
    #[serde(default = "one")]
    pub mu: f64,
    #[serde(default)]
    pub adsorption: Vec<[f64; 2]>,
    #[serde(default)]
    pub scan_span: f64,
    pub retention: Vec<[f64; 2]>,
    pub liquid: Vec<[f64; 2]>,
    #[serde(default)]
    pub redistribution: Vec<[f64; 2]>,
    #[serde(default)]
    pub drying: Vec<[f64; 2]>,
    #[serde(default)]
    pub adsorption_tau: Vec<[f64; 2]>,
    #[serde(default)]
    pub dynamic_tau: Option<[f64; 2]>,
    #[serde(default = "isotropic")]
    pub liquid_axes: [f64; 3],
    #[serde(default = "isotropic")]
    pub thermal_axes: [f64; 3],
    #[serde(default = "isotropic")]
    pub vapor_axes: [f64; 3],
    pub vapor: Option<Vec<[f64; 2]>>,
}

fn isotropic() -> [f64; 3] {
    [1.; 3]
}
fn one() -> f64 {
    1.
}
pub fn saturation(t: f64) -> f64 {
    let t = t.clamp(-90., 120.);
    610.5 * (17.2694 * t / (237.29 + t)).exp()
}

pub fn interpolate(curve: &[[f64; 2]], x: f64) -> f64 {
    let i = curve.partition_point(|p| p[0] < x);
    match i {
        0 => curve[0][1],
        n if n == curve.len() => curve[n - 1][1],
        // Return a tabulated ordinate exactly, including zero at saturation.
        // Extrapolating the last ulp from a steep segment can otherwise give
        // an unphysical negative log10(1+s), e.g. for an AAC endpoint.
        _ if curve[i][0] == x => curve[i][1],
        _ => {
            let [x0, y0] = curve[i - 1];
            let [x1, y1] = curve[i];
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        }
    }
}

fn curve_ok(curve: &[[f64; 2]]) -> bool {
    curve.len() >= 2
        && curve.iter().flatten().all(|v| v.is_finite())
        && curve.windows(2).all(|p| p[0][0] < p[1][0])
}

impl Material {
    pub fn has_pools(&self) -> bool {
        self.dual.is_some() || self.pore_lock.is_some()
    }
    pub fn lambda_at(&self, t: f64, w: f64, rh: f64) -> f64 {
        if !self.lambda_rh.is_empty() {
            return interpolate(&self.lambda_rh, rh);
        }
        if self.lambda_by_rh
            && let Some(tab) = &self.thermal_table
        {
            let dry = interpolate(&tab.dry, t);
            return (dry + (interpolate(&tab.wet, t) - dry) * rh.clamp(0., 1.) / 0.97).max(0.005);
        }
        self.conductivity(t, w)
    }
    pub fn conductivity(&self, t: f64, w: f64) -> f64 {
        if !self.lambda_curves.empty(){return self.lambda_curves.at(self.lambda_dry,t,w);}
        if let Some(tab) = &self.thermal_table {
            let a = interpolate(&tab.dry, t);
            let b = interpolate(&tab.wet, t);
            return (a
                + (b - a) * (w / tab.w97).clamp(0., 1.)
                + self.lambda_slope * (w - tab.w97).max(0.))
            .max(0.005);
        }
        (self.lambda_dry + self.lambda_slope * w + self.lambda_temperature_slope * (t - 20.))
            .max(0.005)
    }
    pub fn validate(&self) -> Result<()> {
        self.lambda_curves.check(self)?;
        ensure!(
            (0. ..=0.95).contains(&self.slow_fraction)
                && (0. ..=1e6).contains(&self.relaxation_h)
                && (self.slow_fraction == 0. || self.relaxation_h > 0.),
            "Zeitkonstante bei verzögerter Sorption muss positiv sein"
        );
        if let Some(tab) = &self.thermal_table {
            ensure!(
                tab.w97 > 0.
                    && tab.w97 <= 1000.
                    && [&tab.dry, &tab.wet]
                        .iter()
                        .all(|c| curve_ok(c) && c.iter().all(|v| v[1] > 0.)),
                "Ungültige Wärmeleitfähigkeitstabelle"
            );
        }
        ensure!(
            !self.name.trim().is_empty() && !self.source.trim().is_empty(),
            "Materialname und Quelle fehlen."
        );
        ensure!(
            [self.density, self.heat_capacity, self.lambda_dry, self.mu]
                .iter()
                .all(|v| v.is_finite() && *v > 0.),
            "{}: unzulässige Grundkennwerte.",
            self.name
        );
        ensure!(
            self.lambda_rh.is_empty()
                || (curve_ok(&self.lambda_rh)
                    && self.thermal_table.is_none()
                    && self
                        .lambda_rh
                        .iter()
                        .all(|v| (0. ..=1.).contains(&v[0]) && v[1] > 0.)),
            "Ungültige Wärmeleitfähigkeit über relativer Feuchte"
        );
        ensure!(
            self.lambda_slope.is_finite()
                && self.lambda_slope >= 0.
                && self.lambda_temperature_slope.is_finite(),
            "Ungültiger λ-Zuschlag."
        );
        if let Some(gap)=self.air_gap {return self.check_gap(gap);}
        ensure!(
            curve_ok(&self.retention)
                && self.retention[0][0] == 0.
                && self.retention[0][1] <= 1000.
                && self.retention.last().unwrap()[0] >= 8.
                && self.retention.last().unwrap()[0] <= 30.
                && self.retention.last().unwrap()[1] >= 0.
                && self.retention.windows(2).all(|p| p[0][1] > p[1][1]),
            "{}: Retention braucht pC=0 bis mindestens pC=8 und streng fallendes w.",
            self.name
        );
        ensure!(
            curve_ok(&self.liquid) && self.liquid.iter().all(|p| (-60. ..=-2.).contains(&p[1])),
            "{}: ungültige Flüssigleitfähigkeit.",
            self.name
        );
        for curve in [&self.drying, &self.redistribution] {
            ensure!(
                curve.is_empty()
                    || (curve_ok(curve) && curve.iter().all(|v| (-60. ..=-2.).contains(&v[1]))),
                "Ungültige Transportkennlinie"
            );
        }
        ensure!(
            self.liquid_axes
                .iter()
                .chain(self.thermal_axes.iter())
                .chain(self.vapor_axes.iter())
                .all(|a| (0.00001..=100000.).contains(a)),
            "Ungültige Richtungsfaktoren"
        );
        ensure!(
            self.adsorption_tau.is_empty()
                || (curve_ok(&self.adsorption_tau)
                    && self
                        .adsorption_tau
                        .iter()
                        .all(|v| (0. ..=18.).contains(&v[1]))
                    && self.slow_fraction == 0.),
            "Ungültige Zeitfunktion für die Adsorption"
        );
        if let Some([a, b]) = self.dynamic_tau {
            ensure!(
                (0. ..=18.).contains(&a) && (0. ..=0.25).contains(&b) && self.slow_fraction == 0.,
                "Dynamische Retention und verzögerter Speicher sind Alternativen. Parameterbereich prüfen."
            );
        }
        ensure!(
            !self.lambda_by_rh || self.thermal_table.is_some(),
            "Für λ(T,φ) werden beide Messreihen benötigt."
        );
        if let Some(l) = &self.pore_lock {
            ensure!(
                self.dual.is_none()
                    && self.slow_fraction == 0.
                    && self.dynamic_tau.is_none()
                    && self.adsorption_tau.is_empty()
                    && self.adsorption.is_empty(),
                "Porenverschluss benötigt eine einzelne Primärkurve ohne weitere Speichermodelle."
            );
            ensure!(
                curve_ok(&l.fill)
                    && self.retention.last().unwrap()[1] == 0.
                    && l.release.is_finite()
                    && (0. ..=1e6).contains(&l.activation_h)
                    && l.empty >= 0.
                    && l.release > l.empty
                    && l.release <= l.fill[0][0]
                    && l.fill[0][1] == 0.
                    && l.fill.last().unwrap()[1] > 0.
                    && l.fill.last().unwrap()[0] <= self.retention[0][1]
                    && l.fill
                        .windows(2)
                        .all(|p| p[1][1] >= p[0][1] && p[1][0] - p[1][1] > p[0][0] - p[0][1]),
                "Porenverschluss braucht einen trockenen Nullpunkt, positive Freigabeschwelle und eine Füllkurve ab q=0 mit 0 ≤ Steigung < 1."
            );
        }
        if let Some(d) = self.dual {
            ensure!(
                self.slow_fraction == 0.
                    && self.dynamic_tau.is_none()
                    && self.adsorption_tau.is_empty(),
                "Zweiporenmodell darf nicht mit verzögerter Sorption oder dynamischem Druck kombiniert werden"
            );
            ensure!(
                (0.001..=0.95).contains(&d.fraction)
                    && (0.001..=1000.).contains(&d.knee)
                    && [d.uptake_h, d.release_h]
                        .iter()
                        .all(|v| (0.001..=1e6).contains(v)),
                "Ungültige Parameter des Zweiporenmodells"
            );
        }
        if let Some(spec) = &self.rpm {
            ensure!(
                self.adsorption.is_empty()
                    && !self.has_pools()
                    && self.slow_fraction == 0.
                    && self.dynamic_tau.is_none()
                    && self.adsorption_tau.is_empty(),
                "Umkehrmodell mit zusätzlichem Speicher nicht unterstützt"
            );
            spec.validate(&self.retention)?;
        }
        if !self.adsorption.is_empty() {
            let a = &self.adsorption;
            ensure!(
                self.scan_span > 0.
                    && self.scan_span.is_finite()
                    && curve_ok(a)
                    && a.first() == self.retention.first()
                    && a.last() == self.retention.last()
                    && a.windows(2).all(|p| p[0][1] > p[1][1])
                    && a.iter()
                        .chain(&self.retention)
                        .all(|v| interpolate(a, v[0]) <= interpolate(&self.retention, v[0]) + 1e-9),
                "Adsorption muss unter Desorption liegen, streng fallen und gleiche Endpunkte haben. Scanweite > 0 erforderlich."
            );
        }
        if let Some(curve) = &self.vapor {
            ensure!(
                curve_ok(curve) && curve.iter().all(|p| (-60. ..=-6.).contains(&p[1])),
                "{}: ungültige Dampfpermeabilität.",
                self.name
            );
        }
        Ok(())
    }

    pub fn from_m6(input: &str, source: String) -> Result<Self> {
        let lines: Vec<_> = input.trim_start_matches('\u{feff}').lines().collect();
        ensure!(
            lines.first().is_some_and(|s| s.starts_with("D6MARLZ!")),
            "Keine DELPHIN-6-Materialdatei."
        );
        m6::units(&lines)?;
        let mut import_notes=Vec::new();
        let find = |name: &str| {
            lines.iter().find_map(|line| {
                let (left, right) = line.split_once('=')?;
                (left.trim() == name).then_some(right.trim())
            })
        };
        let value = |name: &str| -> Result<f64> {
            Ok(find(name)
                .with_context(|| format!("{name} fehlt"))?
                .split_whitespace()
                .next()
                .context("Leerer Kennwert")?
                .parse()?)
        };
        let curve = |name: &str| -> Result<Option<Vec<[f64; 2]>>> {
            let Some(i) = lines.iter().position(|line| {
                line.split_once('=')
                    .is_some_and(|(key, value)| key.trim() == "FUNCTION" && value.trim() == name)
            }) else {
                return Ok(None);
            };
            let parse = |idx| -> Result<Vec<f64>> {
                let line: &&str = lines.get(idx).context("Kennlinie unvollständig")?;
                Ok(line
                    .split_whitespace()
                    .map(str::parse)
                    .collect::<std::result::Result<_, _>>()?)
            };
            let x = parse(i + 1)?;
            let y = parse(i + 2)?;
            ensure!(x.len() == y.len(), "Kennlinie unvollständig.");
            Ok(Some(x.into_iter().zip(y).map(|(x, y)| [x, y]).collect()))
        };
        ensure!(
            find("FLAGS")
                .unwrap_or("")
                .split_whitespace()
                .all(|f| matches!(f,"AIR_TIGHT" | "WOOD" | "WOOD_BASED")),
            "Spezielle M6-Materialflags werden nicht unterstützt."
        );
        let lambda_curves=Conductivity {
            water:curve("lambda(Theta_l)")?.unwrap_or_default().into_iter()
                    .map(|[v,k]|[1000.*v,k]).collect(),
            temperature:curve("lambda(T)")?.unwrap_or_default(),
        };
        let mut repeat=0;
        let mut reversal=0.0_f64;
        let mut pressure=None;
        let mut retention = Vec::new();
        for (i, [p, w]) in curve("Theta_l(pC)_de")?
            .context("Desorptionskurve fehlt")?
            .into_iter()
            .enumerate()
        {
            ensure!(p.is_finite() && (0. ..=1.).contains(&w) &&
                pressure.is_none_or(|last|last<p),"Ungültige Koordinaten der M6-Retention.");
            pressure=Some(p);
            if let Some(last)=retention.last() {
                let last:&[f64;2]=last;
                if w*1000.>=last[1] {
                    repeat+=1;
                    reversal=reversal.max(w*1000.-last[1]);
                    ensure!(reversal<=0.01,"Anstieg der M6-Retention um {reversal:.6} kg/m³ ist nicht eindeutig invertierbar.");
                }
            }
            if retention
                .last()
                .is_none_or(|last: &[f64; 2]| w * 1000. < last[1])
            {
                retention.push([
                    if i == 0 {
                        0.
                    } else {
                        (1. + 10_f64.powf(p)).log10()
                    },
                    w * 1000.,
                ]);
            }
        }
        if repeat>0{import_notes.push(format!("Retention · {repeat} gleiche oder geringfügig ansteigende Werte übersprungen. Maximaler Anstieg {reversal:.6} kg/m³."));}
        let liquid = m6::permeability(curve("lgKl(Theta_l)")?.context("Flüssigleitfähigkeit fehlt")?,"lgKl",&mut import_notes)?;
        let vapor = curve("lgKv(Theta_l)")?.map(|v|m6::permeability(v,"lgKv",&mut import_notes)).transpose()?;
        let mu=if find("MEW").is_some(){value("MEW")?}else{
            ensure!(vapor.is_some(),"Weder MEW noch Dampfpermeabilitätskurve vorhanden.");
            import_notes.push("μ fehlt. Die Dampfpermeabilität wird vollständig aus der Tabelle bestimmt.".into());
            1.
        };
        let name = find("NAME")
            .context("Materialname fehlt")?
            .split('|')
            .next()
            .unwrap()
            .trim()
            .trim_start_matches("DE: ")
            .to_owned();
        let m = Self {
            name,
            source,
            lambda_curves,
            import_notes,
            air_gap: None,
            density: value("RHO")?,
            heat_capacity: value("CE")?,
            thermal_table: None,
            pore_lock: None,
            dual: None,
            rpm: None,
            lambda_by_rh: false,
            lambda_rh: vec![],
            slow_fraction: 0.,
            relaxation_h: 0.,
            lambda_dry: value("LAMBDA")?,
            lambda_slope: 0.00056,
            lambda_temperature_slope: 0.,
            mu,
            adsorption: vec![],
            scan_span: 0.,
            retention,
            liquid,
            redistribution: vec![],
            drying: vec![],
            adsorption_tau: vec![],
            dynamic_tau: None,
            liquid_axes: [1.; 3],
            thermal_axes: [1.; 3],
            vapor_axes: [1.; 3],
            vapor,
        };
        m.validate()?;
        Ok(m)
    }
}

pub fn library() -> Result<Vec<Material>> {
    [
        (
            "CeramicBrick_513.m6",
            include_bytes!("../materials/CeramicBrick_513.m6").as_slice(),
        ),
        (
            "CalsithermCalciumsilikatHamstad_571.m6",
            include_bytes!("../materials/CalsithermCalciumsilikatHamstad_571.m6").as_slice(),
        ),
        (
            "TrassMineralInsulationPlaster_251.m6",
            include_bytes!("../materials/TrassMineralInsulationPlaster_251.m6").as_slice(),
        ),
    ]
    .into_iter()
    .map(|(name, data)| Material::from_m6(&String::from_utf8_lossy(data), format!("{BASE}/{name}")))
    .collect()
}

#[derive(Clone)]
pub struct Properties {
    pub rpm: Option<crate::rpm::Curve>,
    pub spec: Material,
    pub wet: f64,
    pub dry: f64,
    ads_inverse: Vec<[f64; 2]>,
    reverse: Vec<[f64; 2]>,
    surface: Vec<[f64; 2]>,
    integral: Vec<[f64; 2]>,
    hydraulic_nodes: Vec<[f64; 2]>,
    primitive: Option<hydraulic::Curve>,
    pub reference: bool,
    pub exchange_capacity: f64,
}
impl Properties {
    pub fn new(spec: Material, reference: bool) -> Result<Self> {
        spec.validate()?;
        let reverse = spec.retention.iter().rev().map(|[p, w]| [*w, *p]).collect();
        let mut props = Self {
            rpm: spec.rpm.as_ref().map(crate::rpm::Curve::new),
            wet: spec.retention.first().map_or(1000.,|p|p[1]),
            dry: spec.retention.last().map_or(0.,|p|p[1]),
            spec: spec.clone(),
            ads_inverse: spec
                .adsorption
                .iter()
                .rev()
                .map(|[p, w]| [*w, *p])
                .collect(),
            reverse,
            surface: Vec::new(),
            integral: Vec::new(),
            hydraulic_nodes: Vec::new(),
            primitive: None,
            reference,
            exchange_capacity: 0.,
        };
        if spec.air_gap.is_some() {
            ensure!(!reference,"Luftspalt im analytischen Referenzmaterial nicht definiert.");
            return Ok(props);
        }
        if let Some(d) = props.spec.dual {
            let a = -KELVIN * 0.33_f64.ln();
            let b = -KELVIN * 0.75_f64.ln();
            props.exchange_capacity = (d.bound(props.storage(b) - props.dry)
                - d.bound(props.storage(a) - props.dry))
                / (a - b);
            ensure!(
                props.exchange_capacity > 0. && props.exchange_capacity.is_finite(),
                "Retention für den Austausch zwischen den Poren unbrauchbar"
            );
        }
        if !reference && props.rpm.is_none() && !props.multiple() && spec.adsorption.is_empty() {
            props.primitive=Some(hydraulic::Curve::compile(&props)?);
        }
        let end = props.spec.retention.last().unwrap()[0];
        let mut axis = (0..=3400)
            .map(|i| end * i as f64 / 3400.)
            .collect::<Vec<_>>();
        axis.extend(props.spec.retention.iter().map(|p| p[0]));
        // Resolve steep conductivity changes, including both sides of storage
        // slope breaks when Kl is converted from a diffusivity D(w).
        if !reference {
            axis.extend(
                spec.liquid
                    .iter()
                    .map(|v| interpolate(&props.reverse, v[0])),
            );
        }
        axis.sort_by(f64::total_cmp);
        axis.dedup();
        let mut last_p = 0.;
        let mut last_k = props.liquid(props.wet);
        let mut integral = 0.;
        for l in axis {
            let p = (l * std::f64::consts::LN_10).exp_m1();
            let k = props.liquid(props.storage(p));
            integral += 0.5 * (last_k + k) * (p - last_p);
            props.integral.push([l, integral]);
            props.hydraulic_nodes.push([p, k]);
            props.surface.push([(-p / KELVIN).exp(), integral]);
            last_p = p;
            last_k = k;
        }
        Ok(props)
    }

    // Zero-storage boundary node: P(s) is the integrated liquid conductivity.
    // Invert P(s) - c*RH(s) on the same suction table by monotone interpolation.
    pub fn face_rh(&self, c: f64, rhs: f64) -> f64 {
        let at = |v: &[f64; 2]| v[1] - c * v[0];
        let i = self.surface.partition_point(|v| at(v) < rhs);
        if i == 0 {
            return 1.;
        }
        if i == self.surface.len() {
            return 0.;
        }
        let a = &self.surface[i - 1];
        let b = &self.surface[i];
        a[0] + (b[0] - a[0]) * (rhs - at(a)) / (at(b) - at(a))
    }
    pub fn storage(&self, suction: f64) -> f64 {
        // Reference-temperature lookup only (e.g. the refinement indicator).
        // Initial conditions and state reconstruction use the actual temperature.
        if self.spec.air_gap.is_some() {return (-suction/KELVIN).exp()*vapor_capacity(20.);}
        if self.reference {
            return 146. / (1. + (8e-8 * suction).powf(1.6)).powf(0.375);
        }
        interpolate(
            &self.spec.retention,
            suction.ln_1p() / std::f64::consts::LN_10,
        )
    }
    // weight 0 = main drying curve, 1 = main wetting curve.
    pub fn scan(&self, w: f64, old: [f64; 2]) -> [f64; 2] {
        let change = w - old[0];
        let goal = if change > 0. { 1. } else { 0. };
        [
            w,
            goal + (old[1] - goal) * (-change.abs() / self.spec.scan_span).exp(),
        ]
    }
    pub fn scanning_pressure(&self, w: f64, old: [f64; 2]) -> f64 {
        let mix = self.scan(w, old)[1];
        let dry = interpolate(&self.reverse, w);
        let wet = interpolate(&self.ads_inverse, w);
        ((dry + (wet - dry) * mix) * std::f64::consts::LN_10).exp_m1()
    }
    pub fn suction(&self, water: f64) -> f64 {
        if self.spec.air_gap.is_some() {return -KELVIN*(water/vapor_capacity(20.)).clamp(1e-30,1.).ln();}
        if self.reference {
            return ((146. / water.clamp(0.01, 146.)).powf(1. / 0.375) - 1.).powf(1. / 1.6) / 8e-8;
        }
        (interpolate(&self.reverse, water) * std::f64::consts::LN_10).exp_m1()
    }
    // A common scanning weight splits a single measured retention into two
    // monotone pore curves. Slopes are for local Newton iteration only.
    pub fn pore_suction(&self, u: f64, mix: f64) -> (f64, f64) {
        let w = (u + self.dry).clamp(self.dry, self.wet);
        let point = |curve: &[[f64; 2]]| {
            let j = curve
                .partition_point(|p| p[0] < w)
                .clamp(1, curve.len() - 1);
            let [x, y] = curve[j - 1];
            let [x1, y1] = curve[j];
            let slope = (y1 - y) / (x1 - x);
            (y + slope * (w - x), slope)
        };
        let (mut y, mut d) = point(&self.reverse);
        if !self.ads_inverse.is_empty() && mix != 0. {
            let (a, b) = point(&self.ads_inverse);
            y += (a - y) * mix;
            d += (b - d) * mix;
        }
        let p = (y * std::f64::consts::LN_10).exp_m1();
        (p, (p + 1.) * std::f64::consts::LN_10 * d)
    }
    pub fn multiple(&self) -> bool {
        self.spec.has_pools()
            || !self.spec.redistribution.is_empty()
            || !self.spec.drying.is_empty()
            || self.spec.dynamic_tau.is_some()
            || !self.spec.adsorption_tau.is_empty()
    }
    pub fn branch_k(&self, w: f64, feed: bool, draining: bool) -> f64 {
        if self.spec.air_gap.is_some() {return 0.;}
        let c = if !feed && draining && !self.spec.drying.is_empty() {
            &self.spec.drying
        } else if !feed && !self.spec.redistribution.is_empty() {
            &self.spec.redistribution
        } else {
            &self.spec.liquid
        };
        10f64.powf(interpolate(c, w))
    }
    // Bianchi Janetti & Janssen 2020, Eq. 11. Positive suction convention.
    // For adsorption, the optional separate table contains log10(tau in Pa s).
    pub fn rate_pressure(&self, w: f64, previous: f64, dt: f64) -> f64 {
        if dt <= 0. {
            return 0.;
        }
        if w >= previous {
            // Frozen at the last accepted state to keep the implicit pressure monotone.
            let curve = &self.spec.adsorption_tau;
            let Some(last) = curve.last() else { return 0. };
            let taper = (1. - (previous - last[0]) / 0.7).clamp(0., 1.);
            return taper * 10f64.powf(interpolate(curve, previous)) * (previous - w)
                / (self.wet * dt);
        }
        let Some([a, b]) = self.spec.dynamic_tau else {
            return 0.;
        };
        let sat = (w / self.wet).clamp(0.01, 1.);
        let log_tau = a * (1. / sat - 1.).powf(b);
        10f64.powf(log_tau) * (previous - w) / (self.wet * dt)
    }
    pub fn liquid(&self, w: f64) -> f64 {
        if self.spec.air_gap.is_some() {return 0.;}
        10_f64.powf(interpolate(&self.spec.liquid, w))
    }
    pub fn vapor(&self, w: f64) -> f64 {
        if self.spec.air_gap.is_some() {return DELTA_AIR;}
        let air = (1. - w / self.wet).clamp(0., 1.);
        if self.reference {
            return DELTA_AIR / 200. * air / (0.503 * air * air + 0.497);
        }
        match &self.spec.vapor {
            Some(curve) => 10_f64.powf(interpolate(curve, w)),
            None => DELTA_AIR / self.spec.mu * air,
        }
    }
    pub(crate) fn tabulated_potential(&mut self) {
        self.primitive=None;
    }
    pub(crate) fn exact_primitive(&self)->bool { self.primitive.is_some() }
    // A mixed-pressure Jacobian has to stay on the graph branch of the
    // current iterate. Crossing a retention knot can give a secant with
    // the wrong slope even well below the saturation pressure.
    pub(crate) fn retention_increment(&self, x: f64, h: f64) -> f64 {
        if x > self.wet || self.reverse.len() < 2 {
            return h;
        }
        let j = self.reverse.partition_point(|p| p[0] <= x);
        if j == 0 {
            return if x+h < self.dry { h } else { -h };
        }
        let hi = self.reverse.get(j).map_or(0., |p| p[0]-x);
        if hi >= h {
            return h;
        }
        let lo = x-self.reverse[j-1][0];
        let delta = if lo > hi { -h.min(lo) } else { h.min(hi) };
        // The saturation knot belongs to the storage branch. Use the
        // last true water interval even if it is narrower than h.
        if x == self.wet {
            return (x-h).max(self.reverse[j-2][0])-x;
        }
        let actual = (x+delta)-x;
        if actual != 0. { actual } else { h }
    }
    pub(crate) fn vertical_transfer(&self,a:f64,b:f64,head:f64)->(f64,f64) {
        self.primitive.as_ref().expect("Vertikaler Fluss erfordert eine eindeutige Kennlinie").darcy(a,b,head)
    }

    // Strongly decaying conductivities may lose ALL significant digits
    // when subtracting two prefix integrals on the dry tail of the curve.
    #[inline]
    pub(crate) fn potential_jump(&self,a:f64,b:f64,pa:f64,pb:f64)->f64 {
        let q=pb-pa;
        if let Some(curve)=&self.primitive
            && q.abs()<=1e-5*pa.abs().max(pb.abs()) {
            if a==b {return 0.;}
            return curve.mean(a,b)*(b-a);
        }
        q
    }
    // Return the slope of exactly the interpolant used in the balance.
    pub fn potential_derivative(&self, p: f64) -> (f64, f64) {
        if let Some(curve)=&self.primitive {return curve.evaluate(p);}
        if self.spec.air_gap.is_some() {return (0.,0.);}
        let x = p.ln_1p() / std::f64::consts::LN_10;
        let i = self.integral.partition_point(|a| a[0] < x).max(1);
        if i >= self.integral.len() {
            return (self.integral.last().unwrap()[1], 0.);
        }
        let [a, b] = self.integral[i - 1];
        let [c, d] = self.integral[i];
        let slope = (d - b) / (c - a);
        (
            b + slope * (x - a),
            slope / ((1. + p) * std::f64::consts::LN_10),
        )
    }
    /// Mean conductivity for a vertical face. The usual quotient of two
    /// Kirchhoff potentials loses significant digits in a nearly uniform
    /// column. A tiny pressure difference near zero times a finite gravity
    /// head must still yield the local conductivity. Integrate the same
    /// trapezoids over the two partial intervals without subtracting nearly
    /// equal antiderivatives. There is no division by the pressure difference
    /// on a single segment. In particular the hydrostatic null is preserved.
    pub fn hydraulic_mean(&self, a: f64, b: f64) -> f64 {
        if let Some(curve)=&self.primitive {return curve.mean(a,b);}
        if self.spec.air_gap.is_some() {return 0.;}
        let lo = a.min(b).max(0.);
        let hi = a.max(b).max(0.);
        let tab = &self.hydraulic_nodes;
        if !a.is_finite() || !b.is_finite() {
            return f64::NAN;
        }
        let last = tab.len() - 1;
        if lo >= tab[last][0] {
            return tab[last][1];
        }
        let i = tab.partition_point(|v| v[0] <= lo);
        let at = |j: usize, s: f64| {
            let [x, k] = tab[j - 1];
            let [y, l] = tab[j];
            k + (l - k) * ((s - x) / (y - x))
        };
        if hi <= tab[i][0] {
            return at(i, lo + (hi - lo) * 0.5);
        }
        let j = tab.partition_point(|v| v[0] < hi);
        let mut area = 0.5 * (at(i, lo) + tab[i][1]) * (tab[i][0] - lo);
        let end = j - 1;
        let tail = if j > last { tab[last][1] } else { at(j, hi) };
        area += 0.5 * (tab[end][1] + tail) * (hi - tab[end][0]);
        if end > i {
            let middle = self.integral[end][1] - self.integral[i][1];
            if end - i <= 3 || middle < 1e-8 * self.integral[end][1] {
                for interval in tab[i..=end].windows(2) {
                    let [x, k] = interval[0];
                    let [y, l] = interval[1];
                    area += 0.5 * (k + l) * (y - x);
                }
            } else {
                area += middle;
            }
        }
        area / (hi - lo)
    }

    pub fn potential(&self, p: f64) -> f64 {
        if let Some(curve)=&self.primitive {return curve.evaluate(p).0;}
        if self.spec.air_gap.is_some() {return 0.;}
        interpolate(&self.integral, p.ln_1p() / std::f64::consts::LN_10)
    }
}

#[test]
fn vertical_mobility_continuous_across_near_equal_suctions() -> Result<()> {
    let mut m = crate::project::Project::demo()?.materials[0].clone();
    m.retention = vec![[0., 160.], [4., 80.], [8., 40.], [12., 0.]];
    m.liquid = vec![[0., -15.], [78., -15.], [80., -9.], [160., -9.]];
    let props = Properties::new(m, false)?;
    let a = 1.0e6;
    for relative in [0., 1e-14, 1e-11, 1e-10, 1.1e-10, 1e-9, 1e-5, 0.01, 0.1] {
        let b = a * (1. + relative);
        let k = props.hydraulic_mean(a, b);
        assert_eq!(k, props.hydraulic_mean(b, a));
        assert!((k / 1e-15 - 1.).abs() < 1e-8, "{k:e}");
    }
    let a = 2001.;
    let b = 2.3e6;
    let c = 9317.;
    let q = |x, y| props.hydraulic_mean(x, y) * (y - x);
    assert!((q(a, c) + q(c, b) - q(a, b)).abs() < 1e-15);
    assert_eq!(q(a, b), -q(b, a));
    Ok(())
}
pub fn read_material(path: &std::path::Path, source: &str) -> Result<Material> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let data = std::fs::read(path)?;
    match extension.as_str() {
        "m6" => Material::from_m6(&String::from_utf8_lossy(&data), source.to_owned()),
        "json" => {
            let mut m: Material =
                serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data))?;
            if !source.trim().is_empty() {
                m.source = source.to_owned();
            }
            m.validate()?;
            Ok(m)
        }
        _ => bail!("Erwartet wird M6 oder Material-JSON."),
    }
}
