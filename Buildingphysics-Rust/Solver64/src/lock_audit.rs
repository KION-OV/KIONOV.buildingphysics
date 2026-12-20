//! Regression checks for conservative, history-dependent pore blocking.
use super::*;
use serde_json::{Value, json};
pub fn lock_audit() -> Result<Value> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.zones.clear();
    p.contacts.clear();
    p.axes = [vec![0., 0.1], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0)];
    p.physics = crate::project::Physics::coupled();
    p.materials = vec![crate::validation::lock_materials()?.remove(0)];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    let d = Domain::new(&p, false)?;
    let l = p.materials[0].pore_lock.as_ref().unwrap();
    let mut error = 0_f64;
    let mut count = 0usize;
    let mut old = 0_f64;
    let qmax = l.fill.last().unwrap()[1];
    let mut good = true;
    // Independent forward operator from imposed primary water u.
    // The production inverse knows only total w and the last accepted q.
    let mut peaks = vec![];
    for pair in [0., 12., 2., 6., 2., 13., 1.75, 4., 1.5, 50., 0.].windows(2) {
        for j in 1..=200 {
            let u = pair[0] + (pair[1] - pair[0]) * (j as f64 / 200.);
            let cap = qmax * ((u - l.empty) / (l.release - l.empty)).clamp(0., 1.);
            let q = old.max(l.filled(u)).min(cap);
            let w = u - l.filled(u) + q;
            let (v, b) = l.partition(w, old, 1800.);
            error = error.max((u - v).abs()).max((q - b).abs());
            good &= b >= 0. && b <= w + 1e-12 && (w - b - u + l.filled(u)).abs() < 1e-11;
            old = q;
            count += 1;
        }
        peaks.push(old);
    }
    good &= old == 0. && peaks[0] == peaks[3] && peaks[5] < peaks[4] && peaks[7] == 0.;
    let mut timed = l.clone();
    timed.activation_h = 10.;
    let (_, a) = timed.partition(12., 0., 18000.);
    let (_, b) = timed.partition(12., a, 18000.);
    error = error.max((b - qmax * (1. - (-1_f64).exp())).abs());
    let mut invalid = p.materials[0].clone();
    invalid.pore_lock.as_mut().unwrap().fill[1][1] = 100.;
    good &= invalid.validate().is_err();
    let mut y = d.initial(20., 50.);
    let start = y.clone();
    y[0] = 2.8250319205372865;
    y[1] = d.state_energy(0, 20., y[0]);
    d.condition_locks(&y, 0.5)?;
    let q = d.delayed[0].get();
    let f = d.fields(&y)[0].1;
    let loads = d.loads(None, 0., 0.);
    let mut budget = Balance::default();
    let mut candidate = y.clone();
    candidate[0] = 25.;
    let _ = d.trial_bound(&candidate, 600.);
    good &= q == d.delayed[0].get() && q > 0. && (f.rh - 50.).abs() < 1e-10;
    let initial = y.clone();
    d.controlled(&mut y, &loads, 3600., &mut budget)?;
    let t = Domain::new(&p, false)?;
    t.transfer_history(&d);
    good &= y == initial && q == t.delayed[0].get() && start[0] < initial[0];
    Ok(
        json!({"passed":good && error<1e-10,"summary":format!("Porenverschluss · {count} Umkehrpunkte und Zwischenwerte · größter Fehler {error:.2e} kg/m³"),"max_inverse_error":error,"initial_bound":q,"history":peaks,"test_states":count}),
    )
}
