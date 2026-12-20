// Installed mass and mass on the balance are separate observations.
// Hour labels of the original weighing and last intact hourly interval.
const OPENINGS: [(usize, usize); 6] = [
    (166, 164),
    (406, 405),
    (748, 744),
    (1006, 1004),
    (1244, 1244),
    (1440, 1440),
];

fn wool_material() -> Result<Material> {
    let mut m: Material = serde_json::from_str(include_str!("../Speicher/MW.json"))?;
    // Only Dataset 1, sheet "2-sorption isotherm", adsorption N6, N7 and N11.
    // 0.14831 at 50 % after interpolation agrees within the rounding of the
    // initial water specified by KU. Preserve the near-saturation branch.
    let w50 = 0.15 * 0.22451920710460307 + 0.85 * 0.13486089519622024;
    let w97 = 0.508968570375098_f64;
    let exponent = (w97 / w50).ln() / (0.97_f64 / 0.5).ln();
    for row in &mut m.retention {
        let rh = (-(10_f64.powf(row[0]) - 1.) / crate::material::KELVIN).exp();
        if rh <= 0.971 {
            row[1] = w50 * (rh / 0.5).powf(exponent);
        }
    }
    m.source = format!(
        "KU Leuven · Dang, Janssen & Roels, https://doi.org/10.5281/zenodo.10998834 CC BY 4.0 | experimental MW w50={w50:.6}, w97={w97:.6}, exponent {exponent:.5}, no wall fit. Near saturation estimated. mu=1"
    );
    m.validate()?;
    Ok(m)
}

pub fn scale_materials() -> Result<Vec<Material>> {
    let mut ms = cup_materials(75)?;
    *ms.iter_mut().find(|m| m.name == "MW").unwrap() = wool_material()?;
    Ok(ms)
}
// Set a common protocol for all four walls. The time outside replaces
// the same amount of chamber time. It is not added to the 60-day record.
fn protocol(mode: usize) -> (usize, usize) {
    match mode {
        82 | 88 | 89 => (900, 50),
        84 => (300, 50),
        85 => (1800, 50),
        86 => (900, 35),
        87 => (900, 65),
        _ => (0, 50),
    }
}
pub const SCALE_OPTIONS: [(&str, &str); 7] = [
    ("reinsert", "15 min · 50 % r. F."),
    ("short", "5 min · 50 % r. F."),
    ("long", "30 min · 50 % r. F."),
    ("dry", "15 min · 35 % r. F."),
    ("humid", "15 min · 65 % r. F."),
    ("original", "15 min · 50 % · bisherige MW"),
    ("anchor", "Ohne Wiedereinbau · nur Diagnose"),
];
pub fn scale_case(case: usize, n: usize, steps: usize, kind: &str) -> Result<Value> {
    ensure!(
        (4..=256).contains(&n) && (1..=16).contains(&steps),
        "4–256 Zellen je Schicht und 1–16 Teilschritte"
    );
    let mode = match kind {
        "reference" => 80,
        "anchor" => 81,
        "reinsert" => 82,
        "control" => 83,
        "short" => 84,
        "long" => 85,
        "dry" => 86,
        "humid" => 87,
        "original" => 88,
        "half" => 89,
        _ => anyhow::bail!(
            "reference, anchor, reinsert, control, short, long, dry, humid, original oder half"
        ),
    };
    trial_grid(n, steps, case, false, mode, true)
}

struct ScaleResult {
    observations: Value,
    reassembled: Vec<f64>,
    balances: Balance,
    count: usize,
}

fn scale_at_opening(
    p: &Project,
    case: usize,
    domain: &Domain,
    state: &[f64],
    n: usize,
    stamp: (usize, usize),
    mode: usize,
    only_protocol:bool,
) -> Result<ScaleResult> {
    let mut records = Vec::new();
    let mut reassembled = state.to_vec();
    let mut balances = Balance::default();
    let mut count = 0;
    let (seconds, humidity) = protocol(mode);
    let reopen = seconds > 0 && stamp.0 != 1440;
    // The selected branch runs last so re-insertion cannot alter the
    // starting conditions of any sensitivity run.
    for layer in 0..3 {
        let mut cut = p.clone();
        let k = layer * n;
        cut.axes[0] = p.axes[0][k..=k + n]
            .iter()
            .map(|x| x - p.axes[0][k])
            .collect();
        cut.cells = vec![Some(layer); n];
        cut.contacts.clear();
        let mat = &p.materials[layer].name;
        let mut b = Boundary::new(Kind::Indoor);
        b.h = 3.;
        b.beta = 2.31e-8;
        b.emissivity = 0.9;
        cut.boundaries[0] = b.clone();
        cut.boundaries[1] = b;
        // Assume the film stays on the left face of WF (WA3) or CS (WA4).
        if (case == 3 && layer == 0) || (case == 4 && layer == 1) {
            let face = &mut cut.boundaries[0];
            face.beta = 1. / (1. / face.beta + 1. / foil_beta());
            face.emissivity = 0.05;
        }
        let mut piece = Domain::new(&cut, false)?;
        piece.variant=domain.variant;
        let ini = state[k * 2..(k + n) * 2].to_vec();
        let start = piece.totals(&ini);
        let mut traces = Vec::new();
        let mut levels = [35., 65., 50.];
        levels.sort_by_key(|r| *r == humidity as f64);
        for rh in levels {
            if only_protocol && rh != humidity as f64 {continue;}
            piece.copy_layer_history(0, domain, k, n)?;
            let mut y = ini.clone();
            let mut loads = piece.loads(None, 0., 0.);
            for l in &mut loads[..2] {
                l.t = 20.;
                l.rh = rh / 100.;
            }
            let mut budget = Balance::default();
            let mut series = Vec::new();
            let mut t = 0usize;
            let mut accepted = 0;
            for end in [60, 300, 900, 1800] {
                if only_protocol && end>seconds {break;}
                while t < end {
                    let dt = (end - t).min(if matches!(mode, 83 | 89) { 15 } else { 30 });
                    accepted += piece.advance(&mut y, &loads, dt as f64, &mut budget)?;
                    t += dt;
                }
                let a = piece.totals(&y);
                let dm = a[0] - start[0] - budget.mass;
                let de = (a[1] - start[1] - budget.heat_mj) * 1e6;
                ensure!(
                    dm.abs() < 1e-6 && de.abs() < 0.5 && piece.bounds(&y) < 1e-6,
                    "Entnahmebilanz außerhalb der Toleranz"
                );
                series.push(json!({"seconds":t,"stored":a[0],"drained":budget.condensate_out,"mass_error":dm,"heat_error_j":de}));
                if t == seconds && rh == humidity as f64 && reopen {
                    reassembled[k * 2..(k + n) * 2].copy_from_slice(&y);
                    domain.copy_layer_history(k, &piece, 0, n)?;
                    balances.mass += budget.mass;
                    balances.heat_mj += budget.heat_mj;
                    balances.condensate_out += budget.condensate_out;
                    count += accepted;
                }
            }
            traces.push(json!({"rh_pct":rh,"samples":series}));
        }
        traces.sort_by_key(|r| match r["rh_pct"].as_f64().unwrap() as usize {
            35 => 0,
            65 => 1,
            _ => 2,
        });
        records.push(json!({"material":mat,"before":start[0],"traces":traces}));
    }
    Ok(ScaleResult {
        observations: json!({"nominal_hour":stamp.0,"cut_hour":stamp.1,"layers":records}),
        reassembled,
        balances,
        count,
    })
}
pub fn scale_audit() -> Result<Value> {
    let m = crate::material::Properties::new(wool_material()?, false)?;
    let w = |rh: f64| m.storage(-crate::material::KELVIN * rh.ln());
    let mut p = slab([uniform(0.3, 12), vec![0., 1.], vec![0., 1.]], false)?;
    p.physics = crate::project::Physics::coupled();
    p.materials = scale_materials()?;
    p.cells = (0..12).map(|i| Some(i / 4)).collect();
    let dom = Domain::new(&p, false)?;
    let state = dom.initial(20., 50.);
    let start = dom.totals(&state);
    let r = scale_at_opening(&p, 1, &dom, &state, 4, OPENINGS[0], 82,false)?;
    let end = dom.totals(&r.reassembled);
    let err = (end[0] - start[0] - r.balances.mass).abs();
    let change = state
        .iter()
        .zip(&r.reassembled)
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max);
    Ok(
        json!({"passed":err<1e-8 && change<1e-6 && (w(0.5)-0.148309642).abs()<1e-6 && (w(0.97)-0.50896857).abs()<1e-6,
        "max_change":change,"mass_error":err,"mw_w50":w(0.5),"mw_w97":w(0.97),
        "summary":"Entnahme bei unverändertem Klima, Massenbilanz und zwei Laborstützpunkte"}),
    )
}
