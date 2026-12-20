// Forward operator for inverse studies of the four chambers.
// Absolute permeability tables are logarithmic. A multiplier must change
// the active curve, including drying and redistribution, not only metadata.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointParameters {
    cs_vapor: f64,
    wf_vapor: f64,
    cs_liquid: f64,
    mw_mu: f64,
    cs_lock: f64,
    lambda_cs: f64,
    lambda_wf: f64,
    lambda_mw: f64,
}
impl JointParameters {
    fn apply(&self, models: &mut [Material]) -> Result<()> {
        for (f, l, h) in [
            (self.cs_vapor, 0.8, 1.2),
            (self.wf_vapor, 0.8, 1.2),
            (self.cs_liquid, 0.5, 2.),
            (self.mw_mu, 1., 1.20),
            (self.cs_lock, 0.75, 1.25),
            (self.lambda_cs, 0.94, 1.06),
            (self.lambda_wf, 0.94, 1.06),
            (self.lambda_mw, 0.94, 1.06),
        ] {
            ensure!((l..=h).contains(&f), "Kennwert {f} außerhalb [{l}, {h}]");
        }
        for m in models {
            let (d, k) = match m.name.as_str() {
                "WF" => (self.wf_vapor, self.lambda_wf),
                "CS" => {
                    let lock = m
                        .pore_lock
                        .as_mut()
                        .ok_or_else(|| anyhow::anyhow!("CS-Speicher fehlt"))?;
                    for pt in &mut lock.fill {
                        pt[1] *= self.cs_lock;
                    }
                    for curve in [&mut m.liquid, &mut m.redistribution, &mut m.drying] {
                        for pt in curve {
                            pt[1] += self.cs_liquid.log10();
                        }
                    }
                    (self.cs_vapor, self.lambda_cs)
                }
                "MW" => (1. / self.mw_mu, self.lambda_mw),
                _ => anyhow::bail!("Unerwartetes Material im Wandversuch"),
            };
            for pt in m
                .vapor
                .as_mut()
                .ok_or_else(|| anyhow::anyhow!("Dampfkurve fehlt"))?
            {
                pt[1] += d.log10();
            }
            m.mu /= d;
            let table = m
                .thermal_table
                .as_mut()
                .ok_or_else(|| anyhow::anyhow!("Wärmeleitfähigkeit fehlt"))?;
            for pt in table.dry.iter_mut().chain(&mut table.wet) {
                pt[1] *= k;
            }
            m.lambda_dry *= k;
            m.lambda_slope *= k;
            m.lambda_temperature_slope *= k;
            m.validate()?;
        }
        Ok(())
    }
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InverseRun {
    case: usize,
    cells: usize,
    steps: usize,
    hours: usize,
    parameters: JointParameters,
    #[serde(default)]
    chamber_delta: [f64; 4],
    #[serde(default)]
    variant: crate::solver::Variant,
    #[serde(skip)]
    trial: Option<ChamberTrial>,
}
pub fn inverse_case(path: &Path) -> Result<Value> {
    let s: InverseRun = serde_json::from_slice(&std::fs::read(path)?)?;
    run_inverse(s)
}
fn run_inverse(s: InverseRun) -> Result<Value> {
    // Allow convergence studies on the bounded, single-wall chamber path.
    // The cost limit for automatic inverse identification remains unchanged.
    let max_cells = if s.trial.is_some() { 1_280 } else { 256 };
    ensure!(
        (4..=max_cells).contains(&s.cells)
            && (1..=16).contains(&s.steps)
            && matches!(s.hours, 744 | 1440)
            && s.chamber_delta
                .iter()
                .zip([0.2, 0.2, 3.5, 3.5])
                .all(|(x, lim)| x.abs() <= lim),
        "Ungültige Versuchsparameter"
    );
    wall_grid(
        s.cells,
        s.steps,
        s.case,
        false,
        82,
        true,
        None,
        None,
        true,
        Some(&s),
    )
}
