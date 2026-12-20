/// Reintegrate the fitted cup data through the production material tables.
/// This checks the fitted intervals, not a held-out experiment or wall test.
pub fn cup_audit() -> anyhow::Result<serde_json::Value> {
    use crate::material::{DELTA_AIR, Properties, saturation};
    use anyhow::ensure;
    use serde_json::json;

    #[derive(serde::Deserialize)]
    struct Cups {
        source: String,
        bounds: [f64; 5],
        #[serde(rename = "T")]
        t: f64,
        #[serde(rename = "CS")]
        cs: [f64; 4],
        #[serde(rename = "WF")]
        wf: [f64; 4],
    }
    let c: Cups = serde_json::from_str(include_str!("../Becher/data.json"))?;
    ensure!(
        c.t == 23.
            && c.bounds[0] > 0.
            && c.bounds[4] <= 1.
            && c.bounds.windows(2).all(|p| p[0] < p[1]),
        "Ungültige Becherintervalle"
    );
    let kelvin = 461500. * (c.t + 273.15);
    let ps = saturation(c.t);
    let vapor_factor = ((273.15 + c.t) / 293.15).powf(0.81);
    let liquid_factor = 10_f64.powf(247.8 * (1. / 153.15 - 1. / (133.15 + c.t)));
    let air = DELTA_AIR * vapor_factor;

    // At fixed T, dp_v/dφ = p_sat and -ds/dφ = ρ R_v T/φ.
    // The cup measures the interval mean permeability, not mean μ.
    // Use midpoint quadrature on the main retention branch, never the
    // rain-uptake curve. Both CS hypotheses share the same WF material.
    const N: usize = 3000;
    let mut max_rel_error = 0_f64;
    let mut checks = Vec::new();
    for (name, data, target) in [
        ("CS-split", include_str!("../Becher/CS-split.json"), c.cs),
        ("CS-vapor", include_str!("../Becher/CS-vapor.json"), c.cs),
        (
            "WF-effective",
            include_str!("../Becher/WF-effective.json"),
            c.wf,
        ),
    ] {
        let m = Properties::new(serde_json::from_str(data)?, false)?;
        ensure!(
            m.spec.name == name[..2]
                && !m.spec.drying.is_empty()
                && !m.spec.redistribution.is_empty(),
            "Fehlende Kennlinien für {name}"
        );
        for (pair, measured) in c.bounds.windows(2).zip(target) {
            let (lo, hi) = (pair[0], pair[1]);
            for (branch, draining) in [("redistribution", false), ("drying", true)] {
                let mut vapor = 0.;
                let mut liquid = 0.;
                for j in 0..N {
                    let rh = lo + (hi - lo) * (j as f64 + 0.5) / N as f64;
                    let w = m.storage(-kelvin * rh.ln());
                    vapor += vapor_factor * m.vapor(w);
                    liquid += liquid_factor * m.branch_k(w, false, draining) * kelvin / (rh * ps);
                }
                let mu = N as f64 * air / (vapor + liquid);
                let rel = (mu / measured - 1.).abs();
                ensure!(
                    mu > 0. && measured > 0. && rel.is_finite(),
                    "Ungültiges μ für {name}"
                );
                max_rel_error = max_rel_error.max(rel);
                checks.push(json!({"material": name, "branch": branch, "bounds": pair,
                    "target": measured, "mu": mu, "liquid_fraction": liquid / (vapor + liquid),
                    "rel_error": rel}));
            }
        }
    }
    Ok(
        json!({"passed": max_rel_error < 0.001, "max_rel_error": max_rel_error,
            "source": c.source, "temperature_C": c.t, "measured_intervals": 8,
            "quadrature_points": N, "checks": checks,
            "summary": format!("Becherabgleich bei 23 °C · 8 Messintervalle · 2 CS-Varianten · beide Rücktransportäste · max. μ-Fehler {:.5} %", 100. * max_rel_error)
        }),
    )
}
