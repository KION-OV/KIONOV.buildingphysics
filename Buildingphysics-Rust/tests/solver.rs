use kionov_buildingphysics::{
    engine::{Cancel, hygro::*},
    model::Project,
    store,
};
use std::path::Path;
#[test]
fn grenze() {
    let mut p = Project::sample();
    let (input, w) = build(&p, &p.cases[0]).unwrap();
    assert_eq!(input["climate"]["mode"], "Csv");
    assert_eq!(input["cells"].as_array().unwrap().len(), 72);
    assert!(!w.is_empty());
    p.cases[0].fabric.layers[0].conductivity = 1.;
    assert!(build(&p, &p.cases[0]).is_err());
}
#[test]
fn prozess() -> anyhow::Result<()> {
    let root = Path::new("Testlaeufe")
        .join("Hygro3D")
        .join(store::unique());
    let solver = Solver::local();
    let mut p = Project::sample();
    let r = run(&root, &solver, &p, &p.cases[0], &Cancel::default())?;
    assert_eq!(r.result.shape(), [12, 6, 1]);
    assert_eq!(r.result.frames.len(), 9);
    let last = root.join(&r.id).join("result.json");
    let initial = store::file_hash(&last)?;
    let stop = Cancel::default();
    let abort = stop.clone();
    let loc = root.clone();
    let t = std::thread::spawn(move || {
        for _ in 0..500 {
            if std::fs::read_dir(&loc).unwrap().flatten().any(|d| {
                d.path().join("stderr.txt").exists()
                    && !d.path().join("result.json").exists()
                    && std::fs::read_to_string(d.path().join("run.json"))
                        .unwrap_or_default()
                        .contains("\"starting\"")
            }) {
                abort.stop();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10))
        }
    });
    p.cases[0].moisture.three_d = true;
    let err = run(&root, &solver, &p, &p.cases[0], &stop).unwrap_err();
    t.join().unwrap();
    assert!(err.to_string().contains("Abgebrochen"));
    let s = run(&root, &solver, &p, &p.cases[0], &Cancel::default())?;
    assert_eq!(s.result.shape(), [12, 6, 4]);
    assert_ne!(r.id, s.id);
    assert_eq!(store::file_hash(&last)?, initial);
    println!(
        "2D {} · 3D {} · {} h · {} steps · {:.6} kg",
        r.id,
        s.id,
        s.result.weather_hours,
        s.result.accepted_steps,
        s.result.frames.last().unwrap().water_kg
    );
    Ok(())
}

// The executable for this comparison is never taken from a project file.
#[test]
#[ignore = "requires the original Windows reference from the validation archive"]
fn compare_reference64() -> anyhow::Result<()> {
    let Some(path) = std::env::var_os("KIONOV_BP_REFERENCE_64") else {
        println!("External comparison not requested");
        return Ok(());
    };
    let reference = Solver {
        path: path.into(),
        digest: REFERENCE_SHA256.into(),
    };
    let worker = Solver::local();
    assert!(worker.integrated());
    let root = Path::new("Testlaeufe").join("Vergleich-Hygro64");
    let mut p = Project::sample();
    for three in [false, true] {
        p.cases[0].moisture.three_d = three;
        let solve = |s: &Solver| run(&root, s, &p, &p.cases[0], &Cancel::default());
        let a = solve(&reference)?;
        let b = solve(&worker)?;
        assert_eq!(a.weather_hash, b.weather_hash);
        assert_eq!(a.result.shape(), b.result.shape());
        assert_eq!(a.result.accepted_steps, b.result.accepted_steps);
        assert_eq!(a.result.frames.len(), b.result.frames.len());
        let mut max = [0f64; 4];
        let mut cells = 0;
        for (r, t) in a.result.frames.iter().zip(&b.result.frames) {
            assert_eq!(r.time, t.time);
            assert_eq!(r.fields.len(), t.fields.len());
            max[3] = max[3].max((r.water_kg - t.water_kg).abs());
            for (u, v) in r.fields.iter().zip(&t.fields) {
                assert_eq!(u.is_some(), v.is_some());
                if let (Some(u), Some(v)) = (u, v) {
                    for (i, d) in [u.t - v.t, u.rh - v.rh, u.water - v.water]
                        .into_iter()
                        .enumerate()
                    {
                        max[i] = max[i].max(d.abs());
                    }
                    cells += 1;
                }
            }
        }
        let dm = (a.result.water_balance_kg - b.result.water_balance_kg).abs();
        let dq = (a.result.heat_balance_j - b.result.heat_balance_j).abs();
        println!(
            "Solver 64 {:?} · {cells} · Δ T/RH/w/M {max:?} · Δm {dm:e} kg · ΔQ {dq:e} J",
            a.result.shape()
        );
        assert!(max.into_iter().all(|d| d < 1e-8) && dm < 1e-9 && dq < 1e-4);
        assert!(
            (a.result.boundary_totals.rain_in - b.result.boundary_totals.rain_in).abs() < 1e-10
        );
    }
    Ok(())
}
#[test]
fn rejects_modified_worker() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(store::unique());
    std::fs::create_dir(&dir)?;
    let path = dir.join("substituted-worker");
    std::fs::write(&path, b"invalid")?;
    let solver = Solver {
        path: path.clone(),
        digest: worker_digest().into(),
    };
    assert!(solver.checked().is_err());
    assert_eq!(std::fs::read(&path)?, b"invalid");
    std::fs::remove_file(path)?;
    std::fs::remove_dir(dir)?;
    Ok(())
}
