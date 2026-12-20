use crate::{
    material::Material,
    project::{Boundary, Kind, Project, WeatherMode, coordinates, uniform},
    solver::{self, Balance, Domain},
    weather::{Hour, Weather},
};
use anyhow::{Result, ensure};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::path::Path;

#[path = "bridges.rs"]
pub mod bridges;

fn slab(axes: [Vec<f64>; 3], three: bool) -> Result<Project> {
    let mut p = Project::demo()?;
    p.axes = axes;
    p.is_3d = three;
    p.cells = vec![Some(0); p.shape().iter().product()];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.materials.truncate(1);
    Ok(p)
}

fn en_reference() -> Material {
    let dry = (0..=2600)
        .map(|i| {
            let p = 13. * i as f64 / 2600.;
            let s = 10_f64.powf(p) - 1.;
            [p, 146. / (1. + (8e-8 * s).powf(1.6)).powf(0.375)]
        })
        .collect();
    let liquid = (0..=2000)
        .map(|i| {
            let w = 146. * i as f64 / 2000.;
            let z = w - 73.;
            let k = -39.2619
                + z * (0.0704
                    + z * (-1.742e-4 + z * (-2.7953e-6 + z * (-1.1566e-7 + z * 2.5969e-9))));
            [w, k / std::f64::consts::LN_10]
        })
        .collect();
    Material {
        import_notes:vec![],lambda_curves:Default::default(),
        air_gap:None,
        name: "EN 15026 · Referenzmaterial".into(),
        source: "https://wufi.de/en/benchmark-test-of-en-15026/".into(),
        density: 1824.,
        heat_capacity: 1000.,
        thermal_table: None,
        pore_lock: None,
        dual: None,
        rpm: None,
        lambda_by_rh: false,
        lambda_rh: vec![],
        redistribution: vec![],
        drying: vec![],
        adsorption_tau: vec![],
        dynamic_tau: None,
        liquid_axes: [1.; 3],
        thermal_axes: [1.; 3],
        vapor_axes: [1.; 3],
        slow_fraction: 0.,
        relaxation_h: 0.,
        lambda_dry: 1.5,
        lambda_slope: 0.0158,
        lambda_temperature_slope: 0.,
        mu: 200.,
        adsorption: vec![],
        scan_span: 0.,
        retention: dry,
        liquid,
        vapor: Some(
            (0..=2000)
                .map(|i| {
                    let a = 1. - i as f64 / 2000.;
                    [
                        146. * (1. - a),
                        (crate::material::DELTA_AIR / 200. * a / (0.503 * a * a + 0.497))
                            .max(1e-30)
                            .log10(),
                    ]
                })
                .collect(),
        ),
    }
}
fn reference_moisture(content: &str) -> Vec<Vec<f64>> {
    content
        .lines()
        .filter_map(|line| {
            let vals = line
                .split_whitespace()
                .map(str::parse)
                .collect::<std::result::Result<Vec<f64>, _>>()
                .ok()?;
            (vals.len() == 9 && [7., 30., 365.].contains(&vals[0])).then(|| vals[1..].to_vec())
        })
        .collect()
}
fn en15026(exact: bool) -> Result<Value> {
    en_variant(exact, "reference")
}

pub fn en_compare() -> Result<Value> {
    let mut runs = json!({});
    for mode in ["reference", "ibp_20m", "d6p_fixed", "d6p_exchange"] {
        runs[mode] = en_variant(true, mode)?;
    }
    Ok(json!({"solver":"Hygro3D", "case":"EN 15026:2007 A", "foreign_runs":0, "runs":runs}))
}

fn en_variant(exact: bool, mode: &str) -> Result<Value> {
    let mut x = vec![0.];
    for step in std::iter::repeat_n(0.00055, 200)
        .chain((1..=46).map(|i| 0.00055 * 1.12_f64.powi(i)))
        .chain(std::iter::repeat_n(0.10, 275))
    {
        x.push(x.last().unwrap() + step);
    }
    if mode == "ibp_20m" {
        x.truncate(1);
        for (len, count, factor) in [(0.15, 50, 1.05_f64), (0.85, 35, 1.06), (19., 15, 1.40)] {
            let dx = len * (factor - 1.) / (factor.powi(count) - 1.);
            for i in 0..count {
                x.push(x.last().unwrap() + dx * factor.powi(i));
            }
        }
    } else if mode.starts_with("d6p_") {
        // DIN EN 15026 - 2007.d6p, XSteps as printed in the distributed example.
        x.truncate(1);
        let dx = [
            0.0005, 0.0006, 0.00072, 0.000864, 0.0010368, 0.00124416, 0.00149299, 0.00179159,
            0.00214991, 0.00257989, 0.00309587, 0.00371504, 0.00445805, 0.00534966, 0.00641959,
            0.00770351, 0.00924421, 0.0110931, 0.0133117, 0.015974, 0.0191688, 0.0230026,
            0.0276031, 0.0331237, 0.0397484, 0.0476981, 0.0572377, 0.0686853, 0.0824223,
        ];
        for width in dx.into_iter().chain([0.084661; 6]).chain([0.1; 490]) {
            x.push(x.last().unwrap() + width);
        }
    }
    let centers = x.windows(2).map(|c| (c[0] + c[1]) / 2.).collect::<Vec<_>>();
    let mut p = slab([x, vec![0., 1.], vec![0., 1.]], false)?;
    p.physics = Default::default();
    p.materials[0] = en_reference();
    p.boundaries[0] = Boundary::new(Kind::Fixed);
    p.boundaries[0].t = 30.;
    p.boundaries[0].rh = 95.;
    let exchange = mode == "d6p_exchange";
    if exchange {
        p.boundaries[0].kind = Kind::Indoor;
        p.boundaries[0].beta = 3e-8;
    }
    let mut domain = Domain::new(&p, exact)?;
    if exchange {
        domain.en_surface_temperature()?;
    }
    let mut state = domain.initial(20., 50.);
    let loads = domain.loads(None, 0., 0.);
    let en_low = reference_moisture(include_str!("../fixtures/MoistField_min2.out"));
    let en_high = reference_moisture(include_str!("../fixtures/MoistField_max2.out"));
    let temp_low = [
        [26.4, 23.6, 21.7, 20.6, 20.0, 19.8, 19.8, 19.8],
        [28.1, 26.5, 25.0, 23.7, 22.7, 21.8, 20.7, 20.1],
        [29.2, 28.8, 28.3, 27.8, 27.4, 26.9, 26.0, 25.2],
    ];
    let temp_high = [
        [26.9, 24.1, 22.2, 21.1, 20.5, 20.4, 20.3, 20.3],
        [28.6, 27.0, 25.5, 24.3, 23.2, 22.3, 21.2, 20.6],
        [29.8, 29.3, 28.8, 28.4, 27.9, 27.4, 26.6, 25.7],
    ];
    let depths = [0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.10];
    let thermal_depths = [0.5, 1., 1.5, 2., 2.5, 3., 4., 5.];
    let (mut t, mut passed, mut records) = (0_f64, 0, Vec::new());
    let mut budget = Balance::default();
    for (i, d) in [7, 30, 365].iter().enumerate() {
        let end = 86400. * (*d as f64);
        while t < end {
            let dt = if mode == "ibp_20m" {
                3600_f64.min(end - t)
            } else {
                (0.018 * t).clamp(0.4, 36000.).min(end - t)
            };
            domain.advance(&mut state, &loads, dt, &mut budget)?;
            t += dt;
        }
        let fields = domain.fields(&state);
        let sample = |length: f64, moisture: bool| {
            let k = centers.partition_point(|v| *v < length);
            let f = |i: usize| {
                if moisture {
                    fields[i].1.water
                } else {
                    fields[i].1.t
                }
            };
            f(k - 1) + (f(k) - f(k - 1)) * (length - centers[k - 1]) / (centers[k] - centers[k - 1])
        };
        let w = depths.map(|x| sample(x, true));
        let temp = thermal_depths.map(|x| sample(x, false));
        for j in 0..8 {
            passed += usize::from((en_low[i][j]..=en_high[i][j]).contains(&w[j]));
            passed += usize::from((temp_low[i][j]..=temp_high[i][j]).contains(&temp[j]));
        }
        records.push(json!({"day":d,"water_kg_m3":w,"temperature_c":temp,"water_low":en_low[i],"water_high":en_high[i],
             "temp_low":temp_low[i],"temp_high":temp_high[i]}));
    }
    let mut out = json!({"passed":passed==48,"summary":format!("{passed}/48 Temperatur- und Feuchtewerte im Referenzband"),
        "water_depths_m":depths,"thermal_depths_m":thermal_depths,"samples":records});
    if mode != "reference" {
        out["cell_edges_m"] = json!(p.axes[0]);
        out["temperature_surface_c"] = json!(30.);
        out["vapor_beta_s_m"] = if exchange { json!(3e-8) } else { Value::Null };
    }
    Ok(out)
}

fn analytical(three: bool) -> Result<Value> {
    let mut heat = Vec::new();
    let mut moisture = Vec::new();
    let duration = 21600.;
    for multiplier in [1, 2, 3] {
        let n = [
            5 * multiplier,
            4 * multiplier,
            if three { 3 * multiplier } else { 1 },
        ];
        let lengths = [0.6, 0.4, if three { 0.5 } else { 1. }];
        let mut p = slab(std::array::from_fn(|i| uniform(lengths[i], n[i])), three)?;
        p.materials[0].lambda_slope = 0.;
        p.materials[0].vapor = Some(vec![[0., -55.], [500., -55.]]);
        p.materials[0].liquid = vec![[0., -55.], [500., -55.]];
        let mut domain = Domain::new(&p, false)?;
        let wave = (0..p.cells.len())
            .map(|i| {
                let pos = coordinates(n, i);
                (0..if three { 3 } else { 2 })
                    .map(|a| (std::f64::consts::PI * (pos[a] as f64 + 0.5) / n[a] as f64).cos())
                    .product::<f64>()
            })
            .collect::<Vec<_>>();
        let scalar = (0..if three { 3 } else { 2 })
            .map(|a| (std::f64::consts::PI / lengths[a]).powi(2))
            .sum::<f64>();
        let mut heat_state = domain.initial(20., 65.);
        let rhs = domain.loads(None, 0., 0.);
        for (i, mode) in wave.iter().enumerate() {
            heat_state[2 * i + 1] = domain.state_energy(i, 20. + 5. * mode, heat_state[2 * i]);
        }
        let alpha = p.materials[0].lambda_dry / domain.state_capacity(0, heat_state[0]);
        let mut budget = Balance::default();
        for _ in 0..120 {
            domain.advance(&mut heat_state, &rhs, duration / 120., &mut budget)?;
        }
        let h = domain
            .fields(&heat_state)
            .iter()
            .zip(&wave)
            .map(|((_, v), w)| (v.t - (20. + 5. * w * (-alpha * scalar * duration).exp())).abs())
            .fold(0., f64::max);
        heat.push(h);
        let d = 2e-7;
        domain.set_exact_diffusion(d);
        let mut state = domain.initial(0., 65.);
        for (i, &w) in wave.iter().enumerate() {
            state[2 * i] = 50. + 10. * w;
        }
        for _ in 0..120 {
            domain.advance(&mut state, &rhs, duration / 120., &mut budget)?;
        }
        let e = state
            .chunks_exact(2)
            .zip(&wave)
            .map(|(v, w)| (v[0] - (50. + 10. * w * (-d * scalar * duration).exp())).abs())
            .fold(0., f64::max);
        moisture.push(e);
    }
    Ok(
        json!({"passed":heat[2]<0.025 && moisture[2]<0.05 && heat[0]>heat[1] && heat[1]>heat[2]
        && moisture[0]>moisture[1]&&moisture[1]>moisture[2],
        "summary":format!("Feinste Auflösung: {:.4} K, {:.4} kg/m³",heat[2],moisture[2]),
        "temperature_max_k":heat,"moisture_max_kg_m3":moisture}),
    )
}
fn layered() -> Result<Value> {
    let mut model = Project::demo()?;
    model.rebuild_layers(0.5, 3, 0.3, 2)?;
    for m in &mut model.materials {
        m.lambda_slope = 0.;
        m.vapor = Some(vec![[0., -55.], [1000., -55.]]);
        m.liquid = vec![[0., -55.], [1000., -55.]];
    }
    model.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    model.boundaries[0] = Boundary::new(Kind::Fixed);
    model.boundaries[0].t = 4.;
    model.boundaries[1] = Boundary::new(Kind::Fixed);
    model.boundaries[1].t = 24.;
    let domain = Domain::new(&model, false)?;
    let mut state = domain.initial(20., 50.);
    let loads = domain.loads(None, 0., 0.);
    let mut budget = Balance::default();
    for _ in 0..180 {
        domain.advance(&mut state, &loads, 14400., &mut budget)?;
    }
    let approx = domain.fields(&state);
    let resistances = model
        .layers
        .iter()
        .map(|l| l.mm / 1000. / model.materials[l.material].lambda_dry)
        .collect::<Vec<_>>();
    let nx = model.shape()[0];
    let reference = |x: f64| {
        4. + 20.
            * (if x <= 0.3 {
                x / model.materials[0].lambda_dry
            } else {
                resistances[0] + (x - 0.3) / model.materials[1].lambda_dry
            })
            / resistances.iter().sum::<f64>()
    };
    let error = approx
        .iter()
        .map(|(idx, v)| {
            let i = idx % nx;
            (v.t - reference((model.axes[0][i] + model.axes[0][i + 1]) / 2.)).abs()
        })
        .fold(0., f64::max);
    Ok(
        json!({"passed":error<0.015,"summary":format!("Zweischichtiger 3D-Körper, max. Abweichung {:.5} K",error),
        "max_error_k":error,"u_w_m2k":1./resistances.iter().sum::<f64>()}),
    )
}
fn rain() -> Result<Value> {
    let mut p = Project::demo()?;
    p.climate.mode = WeatherMode::Constant;
    let start = "2022-01-01T00:00:00Z".parse::<DateTime<Utc>>()?;
    let hours = (1..=4)
        .map(|i| Hour {
            end: start + chrono::Duration::hours(i),
            t: 10.,
            rh: 75.,
            rain_mm: if i % 2 == 0 { 8. } else { 0. },
            wind_ms: 5.,
            wind_from_deg: if i == 4 { 90. } else { 270. },
            ghi_wm2: None,
            dni_wm2: None,
            dhi_wm2: None,
            wdr_mm: None,
            facade_shortwave_wm2: None,
            facade_longwave_loss_wm2: None, sky_longwave_wm2:None, ground_shortwave_wm2:None,
        })
        .collect();
    let out = solver::run(
        p,
        Weather {
            hours,
            source: "Regenimpuls".into(),
            lat: 46.5,
            lon: 11.35,
        },
        &|_, _| Ok(()),
    )?;
    let rain = out.boundary_totals.rain_incident / out.outdoor_area_m2;
    let uptake = out.boundary_totals.rain_in / out.outdoor_area_m2;
    Ok(
        json!({"passed":(rain-4.).abs()<1e-10&&uptake>0.&&uptake<=2.80001
        &&out.water_balance_kg.abs()<2e-7 &&out.heat_balance_j.abs()<0.5,
        "summary":format!("{rain:.3} kg/m² Westlast · {uptake:.3} kg/m² aufgenommen"),
        "water_balance_kg":out.water_balance_kg,"heat_balance_j":out.heat_balance_j}),
    )
}

fn contacts() -> Result<Value> {
    use crate::project::Contact;
    let mut p = slab([uniform(0.2, 2), uniform(1., 1), uniform(1., 1)], false)?;
    p.physics = Default::default();
    let m = &mut p.materials[0];
    m.lambda_dry = 1.;
    m.lambda_slope = 0.;
    m.vapor = Some(vec![[0., -11.], [500., -11.]]);
    m.liquid = vec![[0., -15.], [500., -15.]];
    p.materials.push(p.materials[0].clone());
    p.cells[1] = Some(1);
    let sample = |p: &Project| -> Result<[f64; 2]> {
        let d = Domain::new(p, false)?;
        let mut state = d.initial(25., 70.);
        state[2..].copy_from_slice(&d.initial(18., 50.)[2..]);
        let (r, _) = d.rates(&state, &d.loads(None, 0., 0.));
        ensure!(
            (r[0] + r[2]).abs() < 1e-12 && (r[1] + r[3]).abs() < 1e-12,
            "Kontaktbilanz"
        );
        Ok([r[0], r[1]])
    };
    let base = sample(&p)?;
    p.contacts.push(Contact {
        pair: [1, 0],
        thermal: 0.1,
        vapor: 1e10,
        liquid: 1e14,
    });
    let test = sample(&p)?;
    let ratio = [test[0] / base[0], test[1] / base[1]];
    let passed = ratio.iter().all(|x| (x - 0.5).abs() < 1e-9);
    Ok(
        json!({"passed":passed,"ratios":ratio,"summary":format!("Doppelter Gesamtwiderstand · Masse {:.5} · Energie {:.5}",ratio[0],ratio[1])}),
    )
}
fn scanning() -> Result<Value> {
    let m = crate::material::Properties::new(
        serde_json::from_str(include_str!("../Fokus/CS.json"))?,
        false,
    )?;
    let mut last = [3., 0.];
    let mut path = vec![];
    for w in [3., 5., 8., 5., 3.] {
        let p = m.scanning_pressure(w, last);
        last = m.scan(w, last);
        ensure!(
            (p - m.scanning_pressure(w, last)).abs() < 1e-7,
            "Unstetiger Umkehrpunkt"
        );
        path.push(100. * (-p / crate::material::KELVIN).exp());
    }
    Ok(
        json!({"passed":path[1]>path[3] && path[0]<path[1] && path[1]<path[2] && path[2]>path[3] && path[3]>path[4],"cycle_rh":path,"summary":format!("Calciumsilikat bei 5 kg/m³ · {:.2} / {:.2} % r. F.",path[1],path[3])}),
    )
}

fn field_mesh() -> Result<Value> {
    let p = slab([uniform(0.1, 4), uniform(0.1, 4), uniform(0.1, 4)], true)?;
    let fields = (0..64)
        .map(|i| {
            let [x, y, z] = coordinates([4; 3], i);
            Some(solver::Field {
                t: if x >= 2 { 23. } else { 18. },
                rh: if y >= 2 || z >= 2 { 81. } else { 55. },
                water: 1.,
                bound: 0.,
            })
        })
        .collect();
    let frame = solver::Frame {moving_leaves:vec![],
        local: vec![],
        fields,
        time: "2026-01-01T00:00:00Z".parse()?,
        water_kg: 0.001,
    };
    let coarse = p.all_axes(1., 25., true, None, 5., 2.)?;
    let fine = p.all_axes(1., 25., true, Some(&[frame]), 5., 2.)?;
    let passed = (0..3).all(|a| {
        fine.shape()[a] > coarse.shape()[a]
            && fine.axes[a].iter().any(|v| (*v - 0.049).abs() < 1e-10)
    });
    Ok(
        json!({"passed":passed,"before":coarse.shape(),"after":fine.shape(),"summary":format!("Feldsprünge in X/Y/Z · {} auf {} Zellen",coarse.cells.len(),fine.cells.len())}),
    )
}
fn local_check(three: bool) -> Result<Value> {
    let mut p = slab(
        [
            uniform(0.3, 6),
            uniform(0.2, 4),
            if three {
                uniform(0.15, 3)
            } else {
                uniform(1., 1)
            },
        ],
        three,
    )?;
    for i in 0..2 {
        p.boundaries[i] = Boundary::new(Kind::Indoor);
        p.boundaries[i].t = 19. + i as f64;
        p.boundaries[i].h = 7.7;
    }
    p.zones.push(crate::tree::Zone {
        lo: [0., 0.063, 0.05],
        hi: [0.035, 0.096, 0.09],
        depth: 3,
    });
    let mesh = crate::tree::Mesh::build(&p)?;
    let l = &mesh.leaves;
    let volume = l.iter().map(|v| v.volume()).sum::<f64>();
    let jump = mesh
        .neighbors
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .flatten()
                .map(|&j| l[i].level.abs_diff(l[j].level))
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap();
    let d = Domain::new(&p, false)?;
    let (t, _) = d.steady_dry()?;
    let film = p.materials[0].lambda_dry / 7.7;
    let err = l
        .iter()
        .zip(t)
        .map(|(v, t)| (19. + (film + (v.lo[0] + v.hi[0]) * 0.5) / (0.3 + 2. * film) - t).abs())
        .fold(0., f64::max);
    let mut state = d.initial(18., 65.);
    let init = d.totals(&state);
    let forcing = d.loads(None, 0., 0.);
    let mut budget = Balance::default();
    for _ in 0..5 {
        d.advance(&mut state, &forcing, 60., &mut budget)?;
    }
    let end = d.totals(&state);
    let dm = end[0] - init[0] - budget.mass;
    let de = (end[1] - init[1] - budget.heat_mj) * 1e6;
    Ok(
        json!({"passed":jump==1 && l.len()>p.cells.len() && l.len()<p.cells.len()*64 && (volume-0.06*if three{0.15}else{1.}).abs()<1e-12 && err<0.05 && dm.abs()<1e-8 && de.abs()<0.1,"volume":volume,"cells":l.len(),"max_level_jump":jump,"max_error_K":err,"mass_error_kg":dm,"heat_error_J":de}),
    )
}
pub fn dynamic_materials() -> Result<Vec<Material>> {
    [
        include_str!("../Dynamik/CS.json"),
        include_str!("../Dynamik/MW.json"),
        include_str!("../Dynamik/WF.json"),
    ]
    .iter()
    .map(|s| {
        let m: Material = serde_json::from_str(s)?;
        m.validate()?;
        Ok(m)
    })
    .collect()
}
pub fn pore_materials() -> Result<Vec<Material>> {
    [
        include_str!("../Poren/CS.json"),
        include_str!("../Poren/MW.json"),
        include_str!("../Poren/WF.json"),
    ]
    .iter()
    .map(|s| {
        let m: Material = serde_json::from_str(s)?;
        m.validate()?;
        Ok(m)
    })
    .collect()
}
// Koronthalyova et al., Thermophysics 2011, Table 2. Integrate the
// difference of the mean capacities from 53% up to the reversal RH.
// 79.5% and 98% are held out. No wall measurements enter the law.
fn trap_knots() -> [(f64, f64); 2] {
    let a85 = 10.7 * 0.22 + 46.5 * 0.10;
    let a94 = a85 + 100.8 * 0.09;
    let b85 = a85 - (7.1 * 0.22 + 21.6 * 0.10);
    let b94 = a94 - (7.3 * 0.22 + 19.0 * 0.10 + 80.0 * 0.09);
    [(a85, b85), (a94, b94)]
}
// Eq. (1) interpreted as a real-valued van Genuchten form using positive suction.
fn vg(rh: f64, a: f64, n: f64) -> f64 {
    588. * (1. + (-a * rh.ln()).powf(n)).powf((1. - n) / n)
}
// Increment between the two 53% plateaus around the first pulse only.
// Re-evaluated in speicher-evidence.py. Approximate digitized data.
fn pulse_ratio() -> f64 {
    let mass_g = 0.695;
    mass_g / (0.293 * 0.19 * 0.0391 * 1000.) / (vg(0.81, 1900., 1.7) - vg(0.53, 1900., 1.7))
}
fn trap_curve(at: impl Fn(f64) -> f64, mode: usize) -> crate::material::PoreLock {
    use crate::material::PoreLock;
    let [(a, b), (c, d)] = trap_knots();
    let (u, v, z) = (at(0.53), at(0.85), at(0.94));
    let fill = if matches!(mode, 61 | 63 | 64) {
        let h = at(0.81);
        let inc = vg(0.81, 1900., 1.7) - vg(0.53, 1900., 1.7);
        let s = pulse_ratio();
        vec![
            [u, 0.],
            [h, (h - u) * s],
            [z, (h - u) * s + (z - h) * (d - s * inc) / (c - inc)],
        ]
    } else if mode == 59 {
        // Alternative fit, Tab. 3 near 79.5%, Tab. 2 near 94%.
        let gap = vg(0.53, 8000., 1.567) - vg(0.53, 1900., 1.7);
        let inc = vg(0.795, 1900., 1.7) - vg(0.53, 1900., 1.7);
        let h = at(0.795);
        let q = (h - u) * gap / inc;
        vec![[u, 0.], [h, q], [z, q + (z - h) * (d - gap) / (c - inc)]]
    } else {
        let (q, r) = if mode == 54 {
            (b, d)
        } else {
            let q = (v - u) * b / a;
            (q, q + (z - v) * (d - b) / (c - a))
        };
        vec![[u, 0.], [v, q], [z, r]]
    };
    PoreLock {
        fill,
        activation_h: if matches!(mode, 60 | 62) {
            -24. / (1. - pulse_ratio() * a / b).ln()
        } else {
            0.
        },
        empty: if mode >= 55 { at(0.30) } else { 0. },
        release: at(if mode >= 55 {
            0.40
        } else if mode == 53 {
            0.33
        } else {
            0.113
        }),
    }
}
pub fn cycle_test() -> Result<Value> {
    use crate::material::KELVIN;
    let raw: Value = serde_json::from_str(include_str!("../Speicher/Zyklus.json"))?;
    let rows = raw["rows"].as_array().unwrap();
    let mut runs = Vec::new();
    for (mode, n, steps) in [
        (49, 30, 4),
        (55, 30, 4),
        (59, 30, 4),
        (55, 60, 8),
        (59, 60, 8),
        (60, 30, 4),
        (60, 60, 8),
        (61, 30, 4),
        (61, 60, 8),
    ] {
        let mut p = slab([uniform(0.0391, n), vec![0., 0.293], vec![0., 0.19]], true)?;
        p.layers.clear();
        p.physics = crate::project::Physics::coupled();
        p.gravity = false;
        let mut m = pore_materials()?.remove(0);
        m.dual = None;
        m.density = 280.;
        m.adsorption.clear();
        m.redistribution.clear();
        m.drying.clear();
        m.liquid = vec![[0., -55.], [600., -55.]];
        m.retention = (1..=1000)
            .rev()
            .map(|j| {
                let rh = j as f64 / 1000.;
                [
                    (1. - 461500. * 296.15 * rh.ln()).log10(),
                    vg(rh, 1900., 1.7),
                ]
            })
            .collect();
        m.retention.push([10., 0.]);
        let at = |rh: f64| vg(rh, 1900., 1.7);
        m.vapor = Some(
            (1..=1000)
                .map(|j| {
                    let rh = j as f64 / 1000.;
                    [
                        at(rh),
                        (26.1e-6 * 1000. / KELVIN * (0.22 + 0.00047 * (8.5 * rh).exp())).log10(),
                    ]
                })
                .collect(),
        );
        if mode != 49 {
            m.pore_lock = Some(trap_curve(at, mode));
        }
        m.mu = 4.5;
        p.materials = vec![m];
        for i in [0, 1] {
            p.boundaries[i] = Boundary {
                t: 23.,
                rh: 53.,
                h: 7.35e-8 / 6.6963e-9,
                beta: 7.35e-8,
                ..Boundary::new(Kind::Indoor)
            };
        }
        let d = Domain::new(&p, false)?;
        let mut y = d.initial(23., 53.);
        let initial = d.totals(&y);
        let mut budget = Balance::default();
        let mut g = vec![];
        for row in rows {
            let mut forcing = d.loads(None, 0., 0.);
            for load in forcing.iter_mut().take(2) {
                load.t = row[1].as_f64().unwrap();
                load.rh = row[2].as_f64().unwrap() / 100.;
            }
            for _ in 0..steps {
                d.advance(&mut y, &forcing, 3600. / steps as f64, &mut budget)?;
            }
            g.push(d.totals(&y)[0] * 1000.);
        }
        let end = d.totals(&y);
        runs.push(json!({"mode":mode,"cells":n,"substeps":steps,"g":g,"mass_residual":end[0]-initial[0]-budget.mass,"energy_residual_J":(end[1]-initial[1]-budget.heat_mj)*1e6}));
    }
    Ok(json!({"source":raw["source"],"runs":runs}))
}
fn locked_cs(m: &mut Material, mode: usize) {
    use crate::material::{KELVIN, interpolate};
    m.dual = None;
    m.retention = std::mem::take(&mut m.adsorption);
    let at = |rh: f64| interpolate(&m.retention, (1. - KELVIN * rh.ln()).log10());
    if mode != 49 {
        m.pore_lock = Some(trap_curve(at, mode));
    }
    if matches!(mode, 60..=64) {
        m.source
            .push_str(" | first pulse reconstructed from Figs. 1 + 3");
    }
    if mode == 59 {
        m.source.push_str(" | low branch from Table 3");
    }
    if mode >= 55 {
        m.source.push_str(
            " | release window sensitivity based on cement paste, doi:10.1617/s11527-018-1285-x",
        );
    }
    m.source.push_str(if mode == 49 {
        " | primary adsorption only"
    } else if mode == 54 {
        " | experimental pore blocking, absolute transfer, Koronthalyova et al. 2011, Tab. 2"
    } else {
        " | experimental pore blocking, normalized transfer, Koronthalyova et al. 2011, Tab. 2"
    });
}
pub fn lock_materials() -> Result<Vec<Material>> {
    let mut ms = pore_materials()?;
    for m in &mut ms {
        if m.name == "CS" {
            locked_cs(m, 61);
        }
        m.validate()?;
    }
    Ok(ms)
}
pub fn cup_materials(mode: usize) -> Result<Vec<Material>> {
    let mut ms = lock_materials()?;
    for m in &mut ms {
        let contents = match m.name.as_str() {
            "CS" if !matches!(mode, 69 | 70) => Some(match mode {
                66 | 75..=78 => include_str!("../Becher/CS-vapor.json"),
                67 => include_str!("../Becher/CS-early.json"),
                _ => include_str!("../Becher/CS-split.json"),
            }),
            "WF" if !matches!(mode, 68 | 70) => Some(include_str!("../Becher/WF-effective.json")),
            _ => None,
        };
        if let Some(s) = contents {
            *m = serde_json::from_str(s)?;
        }
        if m.name == "MW" && matches!(mode, 73 | 76) {
            m.mu = 1.2;
            for k in m.vapor.as_mut().unwrap() {
                k[1] -= 1.2_f64.log10();
            }
        }
        m.validate()?;
    }
    Ok(ms)
}
const CUP_SD: f64 = 37.52430654660913;
fn foil_beta() -> f64 {
    26.1e-6 / (461.5 * 293.15) / CUP_SD
}
fn lab_curves() -> Result<Vec<Material>> {
    [
        include_str!("../Kapillar/CS.json"),
        include_str!("../Kapillar/MW.json"),
        include_str!("../Kapillar/WF.json"),
    ]
    .iter()
    .map(|s| {
        let m: Material = serde_json::from_str(s)?;
        m.validate()?;
        Ok(m)
    })
    .collect()
}
// Semi-infinite isothermal uptake, Boltzmann similarity variable x/sqrt(t).
// q''(w) = -D(w)/(2q), q(w_initial)=0, q'(w_cap)=0. A=2q(w_cap).
fn uptake(increments: &[f64], dw: f64) -> Result<f64> {
    let n = increments.len();
    let mut q = vec![(increments.iter().sum::<f64>() * dw * n as f64).sqrt(); n];
    let mut prefix = vec![0.; n];
    for _ in 0..200 {
        let mut suffix = 0.;
        for i in (0..n).rev() {
            suffix += increments[i] / (2. * q[i]);
            prefix[i] = suffix;
        }
        let mut integral = 0.;
        let mut err = 0_f64;
        for i in 0..n {
            let mid = integral + 0.5 * dw * prefix[i];
            integral += dw * prefix[i];
            err = err.max((mid / q[i] - 1.).abs());
            q[i] = (q[i] + mid) * 0.5;
        }
        if err < 1e-9 {
            return Ok(2. * integral);
        }
    }
    anyhow::bail!("Kapillare Selbstähnlichkeitslösung konvergiert nicht")
}
fn capillary() -> Result<Value> {
    let exact = 2. / std::f64::consts::PI.sqrt();
    let constant = uptake(&vec![1. / 4096.; 4096], 1. / 4096.)?;
    let mut result =
        json!({"constant":constant,"analytic":exact,"passed":(constant-exact).abs()<0.001});
    for mut m in dynamic_materials()? {
        if !m.adsorption.is_empty() {
            m.retention = std::mem::take(&mut m.adsorption);
        }
        let (cap, measured) = match m.name.as_str() {
            "WF" => (55.31613110626644, 0.01865929265263353),
            "CS" => (864.9208861209032, 1.0438084590659795),
            _ => continue,
        };
        let p = crate::material::Properties::new(m, false)?;
        let solve = |n: usize| -> Result<f64> {
            let dw = cap / n as f64;
            let mut last = p.potential(p.suction(0.));
            let mut diffs = vec![];
            for i in 1..=n {
                let v = p.potential(p.suction(i as f64 * dw));
                ensure!(v <= last, "Negative Flüssigdiffusivität");
                diffs.push(last - v);
                last = v;
            }
            uptake(&diffs, dw)
        };
        let coarse = solve(2048)?;
        let fine = solve(8192)?;
        result[&p.spec.name] = json!({"Aw_measured":measured,"Aw_model":fine,"Aw_coarse":coarse,"relative_error":fine/measured-1.});
        if (coarse / fine - 1.).abs() > 0.01 || !fine.is_finite() || fine <= 0. {
            result["passed"] = json!(false);
        }
    }
    result["summary"] = json!(format!(
        "Numerik der Saugprüfung · A berechnet / gemessen in kg/(m²√s) · CS {:.4} / 1,0438 · WF {:.4} / 0,01866",
        result["CS"]["Aw_model"].as_f64().unwrap(),
        result["WF"]["Aw_model"].as_f64().unwrap()
    ));
    Ok(result)
}
include!("hamstad.rs");
include!("cupcheck.rs");
include!("replay.rs");
include!("weigh.rs");
include!("inverse.rs");
include!("chambers.rs");
include!("frame.rs");
include!("finland.rs");

pub fn cup_chamber(case: usize) -> Result<Value> {
    let mut base = trial(20, 2, case, false, 75)?;
    let mut refined = cup_grid(case, 40, 4, "graded")?;
    refined.as_object_mut().unwrap().remove("hourly");
    base["graded40"] = refined;
    if matches!(case, 2 | 3) {
        base["replay"] = replay_case(case, &base)?;
    }
    for (key, n, steps, mode) in [
        ("prior", 20, 2, 61),
        ("film", 20, 2, 71),
        ("ideal_foil", 20, 2, 66),
        ("mw_sensitivity", 20, 2, 76),
        ("controlled", 20, 2, 78),
        ("half_step", 20, 4, 75),
        ("half_step_and_cell", 40, 4, 75),
    ] {
        let mut v = trial(n, steps, case, false, mode)?;
        if mode != 61 && (mode != 71 || case != 4) {
            v.as_object_mut().unwrap().remove("hourly");
        }
        base[key] = v;
    }
    if case == 4 {
        let mut v = trial(20, 2, case, false, 77)?;
        v.as_object_mut().unwrap().remove("hourly");
        base["thermal_gap"] = v;
    }
    let mut delta = json!({});
    for (key, v) in base["metrics"].as_object().unwrap() {
        let rmse = |a: &Value| a["rmse"].as_f64().unwrap();
        let mid = rmse(&base["half_step"]["metrics"][key]);
        delta[key] = json!({"time_change":mid-rmse(v),"mesh_change":rmse(&base["half_step_and_cell"]["metrics"][key])-mid});
    }
    base["rmse_deltas"] = delta;
    Ok(base)
}

pub fn suite() -> Result<Value> {
    Ok(
        json!({"Lokales Transportnetz":solver::transport_audit(None)?,"Luftstrom und Eisbildung":solver::climate_audit()?,"3D-Rahmen und Entnahme":frame_audit()?,"Bindungswärme und Schichtstart":solver::binding_audit()?,"Umkehrpunkte und Anfangswasser":solver::rpm_audit()?,"Entnahme · Speicher und Bilanz":scale_audit()?,"Becher · Kennlinienrekonstruktion":cup_audit()?,"Porenverschluss":solver::lock_audit()?,"Zweiporenmodell":solver::dual_audit()?,"CS · Regen und Trocknung":solver::wet_cycle()?,"Thermische Masse und Randflüsse":solver::thermal_audit()?,"Dynamische Retention":solver::retention_audit()?,"Verzögerte Sorption":solver::kinetic_audit()?,"Solver · Jacobi und Zeitschritt":solver::solver_audit()?,"Physik · Flächenbilanz":solver::exchange_audit()?,"Kapillartransport · Numerik":capillary()?,"EN 15026 · Formel":en15026(true)?,"EN 15026 · Materialtabellen":en15026(false)?,"Quadtree":local_check(false)?,"Octree":local_check(true)?,"2D analytisch":analytical(false)?,"3D analytisch":analytical(true)?,
      "Schlagregen · Oberflächenspeicher":solver::film_audit()?,"Stufenwechsel · Querfluss":solver::subface_audit()?, "Adaptive Feldverfeinerung":field_mesh()?,"Hysterese · Zyklus":scanning()?,"Kontaktwiderstand":contacts()?,"Mehrschichtiger Aufbau":layered()?,"Schlagregen und Bilanz":rain()?}),
    )
}

pub fn write(path: &Path, data: &Value) -> Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(data)? + "\n")?;
    Ok(())
}
pub fn check(report: &Value) -> Result<()> {
    ensure!(
        report
            .as_object()
            .is_some_and(|o| o.values().all(|v| v["passed"] == true)),
        "Mindestens eine numerische Prüfung außerhalb der Toleranz."
    );
    Ok(())
}

// Chamber assembly WA1. Inputs are extracted from the two CC BY 4.0 Zenodo workbooks.
#[derive(serde::Deserialize)]
struct Wa1 {
    source: String,
    materials: Vec<Material>,
    climate: Vec<[f64; 4]>,
    coefficients: [[f64; 4]; 2],
    measurements: Vec<[Option<f64>; 11]>,
    #[serde(default)]
    foil: Vec<[Option<f64>; 2]>,
}

fn conductivity_table(m: &Material) -> crate::material::ThermalTable {
    let (dry, wet) = match m.name.as_str() {
        "CS" => (
            [0.074204, 0.076723, 0.078980],
            vec![0.077234816, 0.080654231, 0.084126875],
        ),
        "MW" => (
            [0.033090, 0.034402, 0.036697],
            vec![0.037926895, 0.040714829, 0.043792117],
        ),
        "WF" => (
            [0.035813, 0.037356, 0.038852],
            vec![0.039380960, 0.040626934],
        ),
        _ => unreachable!(),
    };
    let pairs = |v: &[f64]| {
        v.iter()
            .enumerate()
            .map(|(i, x)| [9.93 + 10. * i as f64, *x])
            .collect()
    };
    crate::material::ThermalTable {
        w97: crate::material::interpolate(
            &m.retention,
            (1. - crate::material::KELVIN * 0.97_f64.ln()).log10(),
        ),
        dry: pairs(&dry),
        wet: pairs(&wet),
    }
}
pub fn trial(n: usize, steps: usize, case: usize, hysteresis: bool, mode: usize) -> Result<Value> {
    trial_grid(n, steps, case, hysteresis, mode, false)
}

pub fn cup_grid(case: usize, n: usize, steps: usize, kind: &str) -> Result<Value> {
    ensure!(
        (4..=512).contains(&n) && (1..=60).contains(&steps),
        "4–512 Zellen je Schicht, 1–60 Teilschritte"
    );
    let (mode, graded) = match kind {
        "graded" => (75, true),
        "uniform" => (75, false),
        "prior" => (61, true),
        "film" => (71, true),
        _ => anyhow::bail!("graded, uniform, prior oder film"),
    };
    trial_grid(n, steps, case, false, mode, graded)
}

fn trial_grid(
    n: usize,
    steps: usize,
    case: usize,
    hysteresis: bool,
    mode: usize,
    graded: bool,
) -> Result<Value> {
    grid_with_start(n, steps, case, hysteresis, mode, graded, None, None)
}
pub fn conditioning(case: usize, n: usize, steps: usize, path: &Path) -> Result<Value> {
    ensure!(
        (4..=256).contains(&n) && (1..=16).contains(&steps),
        "Ungültige Auflösung"
    );
    let ms: Vec<Material> = serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(
        ms.len() == 3
            && ["CS", "MW", "WF"]
                .iter()
                .all(|k| ms.iter().any(|m| m.name == *k)),
        "CS, MW und WF jeweils einmal angeben"
    );
    for m in &ms {
        m.validate()?;
        ensure!(
            m.pore_lock.is_none() && m.dual.is_none() && m.adsorption.is_empty(),
            "Nicht unterstütztes Speichermodell für diesen Versuch"
        );
    }
    grid_with_start(n, steps, case, false, 82, true, Some(ms), None)
}
fn grid_with_start(
    n: usize,
    steps: usize,
    case: usize,
    hysteresis: bool,
    mode: usize,
    graded: bool,
    conditioning: Option<Vec<Material>>,
    surround: Option<FrameSpec>,
) -> Result<Value> {
    wall_grid(
        n,
        steps,
        case,
        hysteresis,
        mode,
        graded,
        conditioning,
        surround,
        false,
        None,
    )
}
pub fn wall_ledger(case: usize, n: usize, steps: usize) -> Result<Value> {
    ensure!(
        (4..=256).contains(&n) && (1..=16).contains(&steps),
        "Netz oder Zeitauflösung außerhalb des zulässigen Bereichs"
    );
    wall_grid(n, steps, case, false, 82, true, None, None, true, None)
}
fn wall_grid(
    n: usize,
    steps: usize,
    case: usize,
    hysteresis: bool,
    mode: usize,
    graded: bool,
    conditioning: Option<Vec<Material>>,
    surround: Option<FrameSpec>,
    hourly_balance: bool,
    inverse: Option<&InverseRun>,
) -> Result<Value> {
    use crate::{
        material::{Properties, saturation},
        weather::Load,
    };
    let second = case != 1;
    let mut d: Wa1 = serde_json::from_str(match case {
        1 => include_str!("../fixtures/wa1-ku-leuven.json"),
        2 => include_str!("../fixtures/wa2-ku-leuven.json"),
        3 => include_str!("../fixtures/wa3-ku-leuven.json"),
        4 => include_str!("../fixtures/wa4-ku-leuven.json"),
        _ => anyhow::bail!("WA1-WA4"),
    })?;
    let trial = inverse.and_then(|r| r.trial);
    if let Some(request) = inverse {
        // Never feed measured trajectories into forward simulations, including
        // validation. Only the three fixed start weights initialize the state.
        d.climate.truncate(request.hours);
        d.measurements.truncate(request.hours);
        d.measurements[1..].fill([None; 11]);
        d.foil.clear();
        if let Some(c) = trial {
            c.climate(&mut d.climate)?;
        }
        for row in &mut d.climate {
            for (v, delta) in row.iter_mut().zip(request.chamber_delta) {
                *v += delta;
            }
            ensure!(
                (0. ..=100.).contains(&row[2]) && (0. ..=100.).contains(&row[3]),
                "Kammerfeuchte außerhalb des physikalischen Bereichs"
            );
        }
    }
    // A mirror-symmetric grid resolves both exposed faces and every contact.
    // Use actual widths for integration, not the number of cells per layer.
    let axis = if graded {
        let a = 2_f64;
        (0..=3 * n)
            .map(|j| {
                let x = (j % n) as f64 / n as f64;
                0.1 * ((j / n) as f64 + 0.5 * (1. + (a * (2. * x - 1.)).tanh() / a.tanh()))
            })
            .collect()
    } else {
        uniform(0.3, 3 * n)
    };
    let width: Vec<f64> = axis.windows(2).map(|ab| ab[1] - ab[0]).collect();
    let contact_dx = if graded {
        0.5 * width[0]
    } else {
        0.05 / n as f64
    };
    let mut p = slab([axis, vec![0., 1.], vec![0., 1.]], false)?;
    p.materials = d.materials;
    if mode < 22 || mode == 25 {
        if hysteresis {
            for m in &mut p.materials {
                match m.name.as_str() {
                    "CS" => *m = serde_json::from_str(include_str!("../Fokus/CS.json"))?,
                    "WF" => *m = serde_json::from_str(include_str!("../Fokus/WF.json"))?,
                    _ => {}
                }
            }
        }
        if mode > 0 {
            let mw = p.materials.iter_mut().find(|m| m.name == "MW").unwrap();
            let delta = crate::material::DELTA_AIR.log10();
            mw.vapor = Some(vec![[0., delta], [1000., delta]]);
            // Preserve the measured hygroscopic branch, permit condensate storage
            // close to saturation in the void volume of non-capillary insulation.
            mw.retention[0][1] = 1000. * (1. - mw.density / 2700.);
            mw.retention.insert(
                1,
                [
                    (1. + crate::material::KELVIN * 0.99999_f64.ln().abs()).log10(),
                    0.55,
                ],
            );
        }
        if mode >= 3 {
            for m in &mut p.materials {
                if m.name == "MW" {
                    continue;
                }
                if mode == 4 {
                    m.liquid = vec![[0., -55.], [1000., -55.]];
                    continue;
                }
                let dry = m.vapor.as_ref().unwrap()[0][1];
                if mode == 5 && m.name == "CS" {
                    let base = Properties::new(m.clone(), false)?;
                    let k = |w: f64| {
                        let rh = (-base.suction(w) / crate::material::KELVIN).exp();
                        ((base.vapor(w) - 10f64.powf(dry)) * saturation(15.) * rh
                            / crate::material::KELVIN)
                            .max(1e-25)
                            .log10()
                    };
                    let mut curve = (0..=95)
                        .map(|i| {
                            let w = i as f64 / 10.;
                            [w, k(w)]
                        })
                        .collect::<Vec<_>>();
                    curve.extend(m.liquid.iter().filter(|v| v[0] > 20.).copied());
                    m.liquid = curve;
                }
                m.vapor = Some(vec![[0., dry], [1000., dry]]);
            }
        }
        if mode >= 7 && mode != 12 {
            let models = lab_curves()?;
            for m in &mut p.materials {
                if m.name == "MW" || (mode != 8 && (mode != 9 || m.name == "CS")) {
                    let old = m.clone();
                    *m = models.iter().find(|x| x.name == m.name).unwrap().clone();
                    if hysteresis && !old.adsorption.is_empty() {
                        m.retention = old.retention;
                        m.adsorption = old.adsorption;
                        m.scan_span = old.scan_span;
                    }
                }
            }
        }
    }
    if mode >= 22 {
        let models = dynamic_materials()?;
        let pores = if mode >= 34 {
            pore_materials()?
        } else {
            vec![]
        };
        for m in &mut p.materials {
            if mode == 25 && m.name != "CS" {
                m.thermal_table = Some(conductivity_table(m));
                continue;
            }
            *m = models
                .iter()
                .find(|x| x.name == m.name)
                .ok_or_else(|| anyhow::anyhow!("Material fehlt"))?
                .clone();
            if mode >= 34 {
                let mut pore = pores.iter().find(|x| x.name == m.name).unwrap().clone();
                // 35 and 36 isolate CS storage and MW independently with the old lambda.
                if mode == 35 && m.name != "CS" || mode == 36 && m.name != "MW" || mode == 37 {
                    if mode == 37 {
                        m.lambda_by_rh = true;
                    }
                    m.validate()?;
                    continue;
                }
                if mode == 35 || mode == 36 || mode == 45 {
                    pore.lambda_by_rh = false;
                }
                if m.name == "CS" {
                    let d = pore.dual.as_mut().unwrap();
                    match mode {
                        38 => d.release_h = 168.,
                        39 => {
                            d.release_h = 0.01;
                            d.uptake_h = 0.01;
                        }
                        43 => {
                            d.fraction = 0.24;
                            d.release_h = 62.;
                        }
                        44 => {
                            d.fraction = 0.17;
                            d.release_h = 86.;
                        }
                        46 => d.fraction = 0.25,
                        47 => d.fraction = 0.75,
                        _ => {}
                    }
                }
                if m.name == "MW" && matches!(mode, 40 | 41) {
                    let w80 = if mode == 40 { 0.25_f64 } else { 0.51 };
                    for row in &mut pore.retention[2..] {
                        row[1] *= w80 / 0.38;
                    }
                    pore.retention[1][1] = (w80 / 0.8).max(0.55);
                }
                if m.name == "CS" && matches!(mode, 48 | 49 | 51..=64) {
                    locked_cs(&mut pore, mode);
                }
                if m.name == "MW" && matches!(mode, 50 | 51 | 56 | 64) {
                    pore.mu = 1.2;
                    for p in pore.vapor.as_mut().unwrap() {
                        p[1] -= 1.2_f64.log10();
                    }
                    pore.source
                        .push_str(" | mu=1.2, independent sensitivity only");
                }
                *m = pore;
            }
            if mode == 23 || mode == 24 {
                m.dynamic_tau = None;
            }
            if mode == 24 {
                m.redistribution.clear();
                m.drying.clear();
            }
            if mode == 26 && m.name == "MW" {
                let tab = m.thermal_table.as_mut().unwrap();
                tab.wet = tab.dry.clone();
                m.lambda_slope = 0.;
            }
            if mode == 29 && m.name == "CS" {
                m.source.push_str(" | adsorption sensitivity from Fig. 9b (Janssen et al. 2016, DOI 10.1016/j.ijheatmasstransfer.2016.03.031)");
                let fig: Value = serde_json::from_str(include_str!("../Dynamik/Fig9b.json"))?;
                m.adsorption_tau = serde_json::from_value(fig["log10_tau_medians"].clone())?;
            }
            if (mode == 31 && m.name == "CS") || (mode == 32 && m.name == "WF") {
                for curve in [&mut m.liquid, &mut m.redistribution, &mut m.drying] {
                    *curve = vec![[0., -55.], [1000., -55.]];
                }
            }
            if mode == 30 && !m.adsorption.is_empty() {
                m.retention = std::mem::take(&mut m.adsorption);
            }
            m.validate()?;
        }
    }
    let weighing = matches!(mode, 80..=89);
    if (65..=78).contains(&mode) || weighing {
        let models = match mode {
            80 | 88 => cup_materials(75)?,
            81..=89 => scale_materials()?,
            _ => cup_materials(mode)?,
        };
        for m in &mut p.materials {
            *m = models.iter().find(|f| f.name == m.name).unwrap().clone();
        }
    }
    if let Some(models) = &conditioning {
        for m in &mut p.materials {
            *m = models.iter().find(|f| f.name == m.name).unwrap().clone();
        }
    }
    if let Some(request) = inverse {
        request.parameters.apply(&mut p.materials)?;
    }
    let use_foil = weighing || matches!(mode, 70..=78);
    let coupled = mode >= 13;
    let radiation = matches!(mode, 13 | 18 | 19 | 20 | 21) || (mode >= 22 && mode != 27);
    p.physics = crate::project::Physics {
        faces: coupled,
        thermal: coupled && mode != 14,
        kelvin: coupled && mode != 14 && mode != 15,
    };
    if matches!(mode, 13 | 17 | 18 | 19 | 20 | 21) {
        for m in &mut p.materials {
            m.thermal_table = Some(conductivity_table(m));
        }
    }
    let lag_h = match mode {
        20 => 24.,
        21 => 168.,
        _ => 0.,
    };
    if lag_h > 0. {
        for m in &mut p.materials {
            if m.name != "MW" {
                m.slow_fraction = 0.25;
                m.relaxation_h = lag_h;
            }
        }
    }
    p.cells = (0..3 * n).map(|i| Some(i / n)).collect();
    p.boundaries[0] = Boundary::new(Kind::Outdoor);
    p.boundaries[1] = Boundary::new(Kind::Indoor);
    if radiation {
        p.boundaries[0].emissivity = if case == 3 { 0.05 } else { 0.9 };
        p.boundaries[1].emissivity = 0.9;
    }
    let mut domains = Vec::new();
    let foil_r = if case == 4 && matches!(mode, 19 | 28 | 57 | 72 | 77) {
        0.06
    } else {
        0.
    };
    if case == 4 {
        p.contacts.push(crate::project::Contact {
            pair: [0, 1],
            thermal: foil_r,
            vapor: if use_foil { 1. / foil_beta() } else { 1e18 },
            liquid: 1e30,
        });
    }
    if let Some(frame) = surround {
        frame.add(&mut p, n)?;
    }
    let mut coeffs = d.coefficients;
    if mode == 6 || mode == 10 {
        for pair in &mut coeffs {
            pair[0] += 4.8;
            pair[1] += 4.8;
        }
    }
    // Linearised enclosure exchange. Radiation temperature is assumed equal
    // to chamber air temperature, without changing the vapour film.
    if mode == 11 || mode == 12 {
        let hr = 4. * 5.670374419e-8 * 288.15_f64.powi(3);
        for pair in &mut coeffs {
            pair[0] += hr * if case == 3 { 0.05 } else { 0.9 };
            pair[1] += hr * 0.9;
        }
    }
    for (period, mut coeff) in coeffs.into_iter().enumerate() {
        let mut p = p.clone();
        if let Some(c) = trial {
            for (side, b) in c.oriented(period == 1).into_iter().enumerate() {
                coeff[side] *= b.transfer;
                coeff[side + 2] *= b.transfer;
                p.boundaries[side].radiant_offset = b.radiant_k;
            }
        }
        p.boundaries[0].h = coeff[0];
        p.boundaries[1].h = coeff[1];
        p.boundaries[0].beta = if case == 3 {
            if use_foil {
                1. / (1. / foil_beta() + 1. / (coeff[2] * 1e-8))
            } else {
                1e-14
            }
        } else {
            coeff[2] * 1e-8
        };
        p.boundaries[1].beta = coeff[3] * 1e-8;
        let mut built = Domain::new(&p, false)?;
        if let Some(request) = inverse {
            built.variant = request.variant;
            built.metered = trial.is_some();
        }
        if weighing && surround.is_none() {
            built.track_chamber_planes(n)?;
        }
        domains.push(built);
    }
    let materials = p
        .materials
        .iter()
        .map(|m| Properties::new(m.clone(), false))
        .collect::<Result<Vec<_>>>()?;
    let mut state = domains[0].initial(20., 50.);
    if conditioning.is_none() {
        for (i, key) in p.cells.iter().enumerate() {
            let layer = key.unwrap();
            if layer >= 3 {
                continue;
            }
            state[2 * i] = d.measurements[0][8 + layer].unwrap() / 0.1;
            state[2 * i + 1] = domains[0].state_energy(i, 20., state[2 * i]);
        }
        domains[0].reset_history(&state);
        if mode >= 48 {
            domains[0].condition_locks(&state, 0.50)?;
        }
    }
    let frame_initial = surround.map(|_| panel_masses(&p, &domains[0], &state));
    let mut images = vec![];
    if surround.is_some() {
        ensure!(
            domains[0]
                .leaves
                .iter()
                .enumerate()
                .all(|(i, c)| i == c.root),
            "Knotenreihenfolge"
        );
        images.push(frame_view(&domains[0], &state, 0));
    }
    let mut section = vec![];
    let first_mass: [f64; 3] =
        std::array::from_fn(|j| (j * n..(j + 1) * n).map(|k| width[k] * state[2 * k]).sum());
    let make = |t, rh| Load {
        t,
        rh,
        incident: 0.,
        available: 0.,
        radiation: 0.,
        measured_lw: false,wind_ms:0.,absorbed_solar:0.,
    };
    let mut budget = Balance::default();
    ensure!(
        d.measurements.len() == d.climate.len(),
        "Zeitachsen ungleich"
    );
    let initial = domains[0].totals(&state);
    let mut samples = Vec::new();
    let ic = p.materials.iter().position(|m| m.name == "CS").unwrap() * n;
    let pools = |f: &[(usize, solver::Field)], hour: usize| {
        let bound = if graded {
            (ic..ic + n).map(|j| f[j].1.bound * width[j]).sum::<f64>()
        } else {
            f[ic..ic + n].iter().map(|(_, v)| v.bound).sum::<f64>() * 0.1 / n as f64
        };
        let water = if graded {
            (ic..ic + n).map(|j| f[j].1.water * width[j]).sum::<f64>()
        } else {
            f[ic..ic + n].iter().map(|(_, v)| v.water).sum::<f64>() * 0.1 / n as f64
        };
        json!({"hour":hour,"bound":bound,"mobile":water-bound,"total":water})
    };
    let mut history = vec![pools(&domains[0].fields(&state), 0)];
    let mut accepted_steps = 0usize;
    let mut overshoot = 0_f64;
    let mut peak = [0_f64; 2];
    let mut active = [0usize; 3];
    let mut detached = Vec::new();
    let mut cuts = Vec::new();
    let mut masses = Vec::new();
    let mut energies = Vec::new();
    let mut layers = Vec::new();
    let totals_per_layer = |state: &[f64]| -> [[f64; 2]; 3] {
        std::array::from_fn(|k| {
            std::array::from_fn(|j| {
                (k * n..k * n + n)
                    .map(|i| width[i] * state[2 * i + j])
                    .sum()
            })
        })
    };
    let initial_layers = totals_per_layer(&state);
    let switch = trial.map_or(if mode == 18 { 746 } else { 747 }, ChamberTrial::change);
    let mut metering = Vec::new();
    for (i, &weather) in d.climate.iter().enumerate() {
        let period = usize::from(i >= switch);
        if i == switch {
            domains[1].transfer_history(&domains[0]);
        }
        let domain = &domains[period];
        let last = d.climate[i.saturating_sub(1)];
        let duration = if i == 0 { 1800. } else { 3600. };
        let mut skip = 0_f64;
        if protocol(mode).0 > 0 && OPENINGS.iter().any(|&(_, h)| i == h) {
            skip = protocol(mode).0 as f64;
        }
        let fraction_scale = if i == switch { 0. } else { 1. };
        for s in 0..steps {
            let blend = if i == switch {
                1.
            } else {
                ((s as f64 + 0.5) / steps as f64) * fraction_scale
            };
            let [tl, tr, rl, rr] =
                std::array::from_fn(|j| last[j] + (weather[j] - last[j]) * blend);
            let mut forcing = domain.loads(None, 0., 0.);
            forcing[0] = make(tl, rl / 100.);
            forcing[1] = make(tr, rr / 100.);
            let advance = if matches!(mode, 33 | 42 | 52 | 58 | 62 | 63 | 74 | 78) {
                Domain::controlled
            } else {
                Domain::advance
            };
            let nominal = duration / steps as f64;
            let lost = skip.min(nominal);
            skip -= lost;
            if lost >= nominal {
                continue;
            }
            if lost > 0. && i != switch {
                let b = blend + 0.5 * lost / duration;
                let [tl, tr, rl, rr] =
                    std::array::from_fn(|j| last[j] + (weather[j] - last[j]) * b);
                forcing[0] = make(tl, rl / 100.);
                forcing[1] = make(tr, rr / 100.);
            }
            accepted_steps += advance(domain, &mut state, &forcing, nominal - lost, &mut budget)
                .map_err(|e| anyhow::anyhow!("WA{case} mode {mode} h{}: {e}", i + 1))?;
        }
        domain.kinetic_stats(&mut peak, &mut active);
        overshoot = overshoot.max(domain.bounds(&state));
        let f = domain.fields(&state);
        if (i + 1) % 24 == 0 || i == switch || (i > 0 && d.measurements[i][8].is_some()) {
            history.push(pools(&f, i + 1));
        }
        let lambda = |j: usize| {
            let m = &p.materials[j / n];
            m.lambda_at(f[j].1.t, f[j].1.water, f[j].1.rh / 100.)
        };
        let face = |j: usize, air: f64, k: f64| {
            (air * k + f[j].1.t * lambda(j) / (0.05 / n as f64))
                / (k + lambda(j) / (0.05 / n as f64))
        };
        let [left, right, _, _] = weather;
        let t1 = face(3 * n - 1, right, coeffs[period][1]);
        let t4 = face(0, left, coeffs[period][0]);
        let edge = |j: usize| {
            let (a, b) = (f[j - 1].1, f[j].1);
            let t = (a.t * lambda(j - 1) + b.t * lambda(j)) / (lambda(j - 1) + lambda(j));
            let (k, l) = (
                materials[(j - 1) / n].vapor(a.water),
                materials[j / n].vapor(b.water),
            );
            let pv =
                (k * a.rh / 100. * saturation(a.t) + l * b.rh / 100. * saturation(b.t)) / (k + l);
            (t, pv / saturation(t) * 100.)
        };
        let (t2, r2) = edge(2 * n);
        let (t3, r3) = edge(n);
        let r3 = if case == 4 {
            f[n].1.rh * saturation(f[n].1.t) / saturation(t3)
        } else {
            r3
        };
        let integrated = surround.map(|_| panel_masses(&p, domain, &state));
        if let Some(m) = integrated {
            section.push(m);
            if (i + 1) % 120 == 0
                || i == switch
                || OPENINGS.iter().any(|&(a, b)| i + 1 == a || i + 1 == b)
            {
                images.push(frame_view(domain, &state, i + 1));
            }
        }
        let mass = |k: usize| {
            if let Some(m) = integrated {
                return m[k];
            }
            if graded {
                return (k * n..(k + 1) * n)
                    .map(|j| f[j].1.water * width[j])
                    .sum::<f64>();
            }
            f[k * n..(k + 1) * n]
                .iter()
                .map(|(_, v)| v.water * 0.1 / n as f64)
                .sum::<f64>()
        };
        // Conductive component in W/m2, positive from left to right.
        let q = |j: usize| {
            (f[j - 1].1.t - f[j].1.t) * n as f64 / (0.05 / lambda(j - 1) + 0.05 / lambda(j))
        };
        let mut hf2 = q(2 * n);
        let mut hf3 = q(n);
        let (mut t1, mut t2, mut t3, mut t4, mut r2, mut r3) = (t1, t2, t3, t4, r2, r3);
        let mut tf = t4;
        let mut rf = f[0].1.rh * saturation(f[0].1.t) / saturation(t4);
        if coupled {
            let [l, a, b, r] = domain.chamber_nodes(
                &state,
                [
                    make(left, weather[2] / 100.),
                    make(right, weather[3] / 100.),
                ],
                n,
            );
            t1 = r.0;
            t4 = l.0;
            t2 = b.0;
            r2 = b.1;
            tf = l.0;
            rf = l.1;
            let dx = contact_dx;
            if case != 4 {
                t3 = a.0;
                r3 = a.1;
            } else {
                hf3 = (f[n - 1].1.t - f[n].1.t) / (dx / lambda(n - 1) + foil_r + dx / lambda(n));
                t3 = f[n].1.t + hf3 * dx / lambda(n);
                r3 = f[n].1.rh * saturation(f[n].1.t) / saturation(t3);
            }
            // HF sensor on MW face and on CS or WF side as documented.
            hf2 = if case == 1 {
                (f[2 * n - 1].1.t - t2) * lambda(2 * n - 1) / dx
            } else {
                (t2 - f[2 * n].1.t) * lambda(2 * n) / dx
            };
            if case != 4 {
                hf3 = (f[n - 1].1.t - t3) * lambda(n - 1) / dx;
            }
        }
        if case == 4 && use_foil {
            // Vapour flux through the actual two half cells and the foil.
            let [pa, pb] = domain.foil_pressures(&state, n);
            tf = t3 + hf3 * foil_r;
            rf = 100. * pa / saturation(tf);
            r3 = 100. * pb / saturation(t3);
        } else if case == 4 {
            tf = t3 + hf3 * foil_r;
            rf = f[n - 1].1.rh * saturation(f[n - 1].1.t) / saturation(tf);
        }
        ensure!(
            [t1, t2, t3, t4, r2, r3, hf2, hf3, tf, rf]
                .iter()
                .all(|x| x.is_finite()),
            "Invalid sensor reconstruction WA{case} h{}",
            i + 1
        );
        samples.push([
            t1,
            t2,
            t3,
            t4,
            r2,
            r3,
            mass(0),
            mass(1),
            mass(2),
            hf2,
            hf3,
            tf,
            rf,
        ]);
        if let Some(c) = trial
            && (c.trace
                || OPENINGS.iter().any(|&(_, h)| i + 1 == h)
                || matches!(i + 1, 745..=749 | 1006 | 1007)
                || i + 1 == switch)
        {
            metering.push(
                json!({"hour":i+1,"period":period,"film":budget.film,"planes":budget.planes}),
            );
        }
        if hourly_balance && inverse.is_none() {
            masses.push(budget.planes.map(|p| p[0]));
            energies.push(budget.planes.map(|p| p[1]));
            layers.push(totals_per_layer(&state));
        }
        if weighing && let Some(&stamp) = OPENINGS.iter().find(|&&(_, h)| i + 1 == h) {
            let test = if surround.is_some() {
                framed_opening(&p, case, domain, &state, n, stamp)
            } else {
                scale_at_opening(&p, case, domain, &state, n, stamp, mode, inverse.is_some())
            }
            .map_err(|e| anyhow::anyhow!("WA{case} Entnahme h{}: {e}", stamp.1))?;
            if surround.is_none() {
                cuts.push(json!({"hour":stamp.1, "nominal":stamp.0, "planes":budget.planes,
                    "before":totals_per_layer(&state), "after":totals_per_layer(&test.reassembled)}));
            }
            detached.push(test.observations);
            if protocol(mode).0 > 0 && stamp.0 != 1440 {
                state = test.reassembled;
                budget.mass += test.balances.mass;
                budget.heat_mj += test.balances.heat_mj;
                budget.condensate_out += test.balances.condensate_out;
                accepted_steps += test.count;
            }
        }
    }
    let end = domains[1].totals(&state);
    if let Some(request) = inverse {
        let dm = end[0] - initial[0] - budget.mass;
        let dh = (end[1] - initial[1] - budget.heat_mj) * 1e6;
        ensure!(
            dm.abs() < 1e-6 && dh.abs() < 0.5 && overshoot < 1e-6,
            "Bilanz der Wandrechnung WA{case} außerhalb der Grenzen: {dm} kg, {dh} J, {overshoot} kg/m³"
        );
        let mut out = json!({"case":case,"cells_per_layer":n,"substeps":steps,"mode":mode,"hours":samples.len(),
            "variant":request.variant,"initial_mass_excluded":true,"parameters":request.parameters,"chamber_delta":request.chamber_delta,
            "hourly":samples,"accepted_steps":accepted_steps,"mass_error_kg":dm,"heat_error_j":dh,"curve_overshoot_kg_m3":overshoot,
            "ledger":{"initial":initial_layers,"openings":cuts,"positive":"left to right","units":["kg/m2","MJ/m2"],"foil_beta":foil_beta()}});
        if let Some(c) = trial {
            out["chambers"] = json!({"config":c,"second_phase_from":switch+1,
            "coordinates":"left, right in specimen coordinates. Energy into specimen. All quantities cumulative per square metre. No detached time.",
            "columns":["vapor_in_kg","vapor_out_kg","drain_kg","convection_J","radiation_J","carried_J","seconds","air_pressure_Pa_s","surface_pressure_Pa_s","surface_temperature_C_s"],
            "records":metering});
        }
        return Ok(out);
    }
    let mut metrics = serde_json::Map::new();
    let mut keys = [
        "T1_C", "T2_C", "T3_C", "T4_C", "RH2_pct", "RH3_pct", "MM_CS", "MM_MW", "MM_WF", "HF2",
        "HF3", "T4_C", "RH4_pct",
    ];
    if second {
        keys[6..9].rotate_right(1);
        if case >= 3 {
            keys[3] = "T5_C";
        }
    }
    let mut targets = 0;
    let mut mass_pairs = json!({});
    let mut primary = 0;
    let total = if case >= 3 { 13 } else { 11 };
    ensure!(
        case < 3 || d.foil.len() == samples.len(),
        "Foil data missing"
    );
    for (i, key) in keys[..total].iter().enumerate() {
        let measured = |k: usize| match i {
            0..=5 => d.measurements[k][i],
            6..=8 => d.measurements[k][i + 2],
            9..=10 => d.measurements[k][i - 3],
            _ => d.foil[k][i - 11],
        };
        let first = usize::from(key.starts_with("MM_"));
        let points = (first..samples.len())
            .filter_map(|k| measured(k).map(|m| [m, samples[k][i]]))
            .collect::<Vec<_>>();
        ensure!(points.len() > 1, "Missing measurements {key}");
        if key.starts_with("MM_") {
            mass_pairs[*key] = json!(
                (0..samples.len())
                    .filter_map(|k| measured(k)
                        .map(|m| json!({"hour":if k==0{0}else{k+1},"observed":m,"model":if k==0{if conditioning.is_some(){first_mass[i-6]}else{m}}else{samples[k][i]}})))
                    .collect::<Vec<_>>()
            );
        }
        let count = points.len() as f64;
        let mean = |j: usize| points.iter().map(|p| p[j]).sum::<f64>() / count;
        let [x, y] = [mean(0), mean(1)];
        let spread = points
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max)
            - points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let [sxx, syy, sxy, sse] = points.iter().fold([0.; 4], |[a, b, c, d], &[m, s]| {
            [
                a + (m - x).powi(2),
                b + (s - y).powi(2),
                c + (m - x) * (s - y),
                d + (m - s).powi(2),
            ]
        });
        let r = sxy / (sxx * syy).sqrt();
        let rmse = (sse / count).sqrt();
        let ok = rmse / spread < 0.1 && r > 0.5;
        targets += usize::from(ok);
        primary += usize::from(ok && i < 9);
        let phase = |range: std::ops::Range<usize>| {
            let errors = range
                .filter(|&k| k >= first)
                .filter_map(|k| measured(k).map(|m| samples[k][i] - m))
                .collect::<Vec<_>>();
            if errors.is_empty() {
                return json!({"count":0});
            }
            let len = errors.len() as f64;
            json!({"count":errors.len(),"bias":errors.iter().sum::<f64>()/len,"rmse":(errors.iter().map(|x|x*x).sum::<f64>()/len).sqrt()})
        };
        metrics.insert((*key).into(),json!({"bias":y-x,"phase1":phase(0..switch),"phase2":phase(switch..samples.len()),"without_initial":phase(1..samples.len()),"n":count as usize,"rmse":rmse,"nrmse":rmse/spread,"r":r,"within_study_targets":ok}));
    }
    let mut result = json!({"weighing":detached,"reinserted":protocol(mode).0>0,"duration_s":protocol(mode).0,"room_rh_pct":protocol(mode).1,"graded":graded,"layer_widths_m":&width[..n],"hourly": if mode==34 || mode==61 || mode>=65 {Some(&samples)} else {None},"mode":mode,"pore_lock":p.materials[ic/n].pore_lock,"mu_MW":p.materials.iter().find(|m|m.name=="MW").unwrap().mu,"pools_CS":history,"dual":p.materials[ic/n].dual,"lambda_by_rh":p.materials[ic/n].lambda_by_rh,"mw_w80":materials.iter().find(|m|m.spec.name=="MW").unwrap().storage(-crate::material::KELVIN*0.8_f64.ln()),"accepted_steps":accepted_steps,"hourly_raw_delta_pressure_Pa":peak,"hourly_branch_counts":active,"physics":p.physics,"switch_hour":switch+1,"thermal_contact":foil_r,"initial_mass_excluded":true,"CS_WF_lag_h":lag_h,"condensate_out_kg":budget.condensate_out,"passed":targets==total,"mass_series_kg_m2":mass_pairs,"original_nine_pass":primary,"cells_per_layer":n,"substeps":steps,"mass_error_kg":end[0]-initial[0]-budget.mass,"heat_error_j":(end[1]-initial[1]-budget.heat_mj)*1e6,"source":d.source,"case":if second {format!("WA{case} · Holzfaser / Calciumsilikat / Mineralwolle")}else{"WA1 · Calciumsilikat / Mineralwolle / Holzfaser".to_string()},
        "summary":format!("{targets}/{total} Messreihen im Zielbereich der Studie"),"metrics":metrics,
        "curve_overshoot_kg_m3":overshoot,"material_sources":p.materials.iter().map(|m|m.source.clone()).collect::<Vec<_>>(),"assumptions":[match case {3 if use_foil=>"Exterior foil sd=37.5243 m plus film",4 if use_foil=>"WF/CS foil sd=37.5243 m",3=>"Exterior foil beta=1e-14",4=>"WF/CS foil, RH3 on CS side",_=>"Ideal contact"},if mode==0 {"Legacy MW"}else if matches!(mode,50|51|56|64|73|76) {"MW mu=1.2 sensitivity"} else {"MW mu=1; estimated near-saturation pore storage, solid density 2700 kg/m3"},if mode>=34 {"See parameter files, pore_lock and mu_MW for active components."}else if mode>=22 && mode!=25 {"Independent material data, CS dry cup plus liquid, WF effective cup values"}else if mode>=7 && mode!=12 {"MW anchored at 50% RH, dry cup plus liquid transport"}else if mode==3||mode==6{"Dry cup plus liquid transport"}else{"Sensitivity scenario"},
        "Estimated wood fibre liquid conductivity on basis of measured uptake",if conditioning.is_some(){"Conditioned at 20 °C, 50% RH. No mass observations as initial conditions."}else{"Prescribed initial masses, uniform 20 °C"},
        match mode {_ if radiation=>"Stefan-Boltzmann, Tr=air, eps 0.9 or 0.05 for exposed foil",6|10=>"Constant radiative addition 4.8 W/m2K",11|12=>"Linearised enclosure radiation at 15 C, eps=0.9, exposed foil 0.05",_=>"Convective coefficients, no explicit enclosure radiation"},"Conductive sensor side heat flux. WA4 RH4 via adjacent vapor pressure. No foil storage."]});
    if hourly_balance {
        result["flux_hourly"] = json!(masses);
        result["heat_hourly"] = json!(energies);
        result["layer_hourly"] = json!(layers);
        result["ledger_convention"] = json!(
            "Cumulative transfers while installed, left to right, kg/m² and MJ/m². Hourly stocks precede any removal."
        );
    }
    if !cuts.is_empty() {
        result["ledger"] = json!({"initial":initial_layers,"openings":cuts,"units":["kg/m2","MJ/m2"],"positive":"left to right","foil_beta":foil_beta()});
    }
    if let Some(config) = surround {
        let mut project = p.clone();
        project.name = format!("WA{case} · 3D-Viertel · Laborzeit · 60 Tage");
        project.climate.mode = WeatherMode::Constant;
        project.climate.hours = 1440;
        project.initial_t = 20.;
        project.initial_rh = 50.;
        project.output_hours = 120;
        project.step_minutes = 60. / steps as f64;
        for i in 0..2 {
            project.boundaries[i].t = d.climate[0][i];
            project.boundaries[i].rh = d.climate[0][i + 2];
            project.boundaries[i].h = coeffs[0][i];
            let beta = coeffs[0][i + 2] * 1e-8;
            project.boundaries[i].beta = if case == 3 && i == 0 {
                1. / (1. / beta + 1. / foil_beta())
            } else {
                beta
            };
        }
        project.validate()?;
        result["frame"] = json!({"variant":format!("{:?}",config.kind),"width_m":config.side(),"shape":p.shape(),
          "transverse":config.transverse,"primary_area_m2":QUARTER,"cube_order":p.materials.iter().map(|m|&m.name).collect::<Vec<_>>(),
          "initial":frame_initial,"stored":section,"pools_location":"central x-line",
          "basis":"kg water per m² of specimen, even for the separate XPS rings. Quarter symmetry. Extra mass is frame minus its initial water."});
        result["cube"]=serde_json::to_value(solver::Outcome{movement:None,radiation_coverage:None,warmup:None,iterations:Default::default(),readings:vec![],adaptation:vec![],weather_hours:1440,frames:images,leaves:vec![],project,accepted_steps,
           outdoor_area_m2:domains[0].outdoor_area,curve_overshoot_kg_m3:overshoot,boundary_totals:budget,
           water_balance_kg:end[0]-initial[0]-budget.mass,heat_balance_j:(end[1]-initial[1]-budget.heat_mj)*1e6,
           weather_source:"Leuven · 3D-Viertel · Messklima und Entnahmen nur über --frame-case · Zeit ab 01.01.1970".into()})?;
    }
    if conditioning.is_some() {
        result["initial_kg_m2"] = json!(first_mass);
        result["end_inventory"] = domains[1].water_inventory(&state, 1.);
    }
    Ok(result)
}

// Transfer experiment, Scheffler 2008 Fig 7.17-18. Nominal chamber
// conditions and an estimated initial profile; no parameter fitted to WA.
pub fn drying() -> Result<Value> {
    drying_cases(&["previous", "dual", "slow", "sample"])
}
pub fn drying_memory() -> Result<Value> {
    drying_cases(&[
        "dual",
        "lock",
        "primary",
        "absolute",
        "early",
        "cavitation",
        "vg",
        "timed",
        "weak",
    ])
}
fn drying_cases(series_set: &[&str]) -> Result<Value> {
    let mut runs = Vec::new();
    for &series in series_set {
        for h in [4., 8., 12.] {
            let n = 20;
            let mut p = slab([uniform(0.1, n), vec![0., 0.05], vec![0., 0.10]], true)?;
            p.layers.clear();
            p.gravity = false;
            let mut m = if series == "previous" {
                dynamic_materials()?.remove(0)
            } else {
                pore_materials()?.remove(0)
            };
            match series {
                "timed" => locked_cs(&mut m, 60),
                "weak" => locked_cs(&mut m, 61),
                "vg" => locked_cs(&mut m, 59),
                "cavitation" => locked_cs(&mut m, 55),
                "lock" => locked_cs(&mut m, 48),
                "primary" => locked_cs(&mut m, 49),
                "absolute" => locked_cs(&mut m, 54),
                "early" => locked_cs(&mut m, 53),
                _ => {}
            }
            if series == "sample" {
                let d = m.dual.as_mut().unwrap();
                d.release_h = 62.;
                d.fraction = 0.24;
            }
            if series == "slow" {
                m.dual.as_mut().unwrap().release_h = 168.;
            }
            // Retain KU curves to test transfer, with identical thermal treatment.
            m.lambda_by_rh = true;
            p.materials = vec![m];
            p.boundaries[0] = Boundary {
                t: 20.,
                rh: 32.9,
                h,
                beta: h * 6.6963e-9,
                ..Boundary::new(Kind::Indoor)
            };
            let d = Domain::new(&p, false)?;
            let mut y = d.initial(20., 97.);
            for i in 0..n {
                let w = [16.343, 10.794, 6.565, 7.137, 9.031][i * 5 / n];
                y[2 * i] = w;
                y[2 * i + 1] = d.state_energy(i, 20., w);
            }
            d.reset_history(&y);
            let start = d.totals(&y);
            let mut budget = Balance::default();
            let loads = d.loads(None, 0., 0.);
            let mut g = vec![start[0] * 1000.];
            for _ in 0..672 {
                for _ in 0..4 {
                    d.advance(&mut y, &loads, 900., &mut budget)?;
                }
                g.push(d.totals(&y)[0] * 1000.);
            }
            let end = d.totals(&y);
            runs.push(json!({"series":series,"h":h,"g":g,"mass_residual":end[0]-start[0]-budget.mass,"energy_residual_J":(end[1]-start[1]-budget.heat_mj)*1e6}));
        }
    }
    Ok(
        json!({"runs":runs,"source":"Scheffler 2008, Fig 7.17 and 7.18, digitised initial water profile. Nominal RH and KU material functions."}),
    )
}
pub fn compare_models(second: bool) -> Result<Value> {
    let mut out = json!({});
    for mode in [3, 4, 5] {
        out[mode.to_string()] = trial(20, 2, if second { 2 } else { 1 }, false, mode)?;
    }
    Ok(out)
}
pub fn chamber(case: usize) -> Result<Value> {
    let mut base = trial(20, 2, case, false, 34)?;
    let time = trial(20, 4, case, false, 34)?;
    let fine = trial(40, 4, case, false, 34)?;
    let mut delta = json!({});
    for (key, value) in base["metrics"].as_object().unwrap() {
        let err = |v: &Value| v["rmse"].as_f64().unwrap();
        let mid = err(&time["metrics"][key]);
        delta[key] =
            json!({"time_change":mid-err(value),"mesh_change":err(&fine["metrics"][key])-mid});
    }
    for (name, mode) in [
        ("legacy", 22),
        ("cs_only", 35),
        ("mw_only", 36),
        ("lambda_only", 37),
        ("slow", 38),
        ("fast", 39),
        ("mw_low", 40),
        ("mw_high", 41),
        ("controlled", 42),
        ("sample", 43),
        ("sample_free", 44),
        ("lambda_water", 45),
        ("fraction_low", 46),
        ("fraction_high", 47),
    ] {
        base[name] = trial(20, 2, case, false, mode)?;
    }
    base["rmse_deltas"] = delta;
    base["half_step"] = time;
    base["half_step_and_cell"] = fine;
    Ok(base)
}
pub fn memory_chamber(case: usize) -> Result<Value> {
    let mut base = trial(20, 2, case, false, 61)?;
    let time = trial(20, 4, case, false, 61)?;
    let fine = trial(40, 4, case, false, 61)?;
    let mut delta = json!({});
    for (key, value) in base["metrics"].as_object().unwrap() {
        let err = |v: &Value| v["rmse"].as_f64().unwrap();
        let mid = err(&time["metrics"][key]);
        delta[key] =
            json!({"time_change":mid-err(value),"mesh_change":err(&fine["metrics"][key])-mid});
    }
    for (key, mode) in [
        ("dual_model", 34),
        ("legacy", 22),
        ("primary", 49),
        ("low_release", 48),
        ("absolute", 54),
        ("table", 55),
        ("fit", 59),
        ("timed", 60),
        ("mw_only_new", 50),
        ("mw_joint", 64),
        ("controlled", 63),
    ] {
        base[key] = trial(20, 2, case, false, mode)?;
    }
    base["rmse_deltas"] = delta;
    base["half_step"] = time;
    base["half_step_and_cell"] = fine;
    Ok(base)
}
#[cfg(feature="desktop")]
pub fn cad_roundtrip(root: &Path, ifc: &Path) -> Result<Value> {
    use acadrust::{
        CadDocument, DwgWriter, DxfWriter,
        entities::{EntityType, LwPolyline},
        types::Vector2,
    };
    let mut doc = CadDocument::new();
    doc.header.insertion_units = 4;
    for [lo, hi] in [[0., 300.], [300., 400.]] {
        let mut poly = LwPolyline::from_points(vec![
            Vector2::new(lo, 0.),
            Vector2::new(hi, 0.),
            Vector2::new(hi, 600.),
            Vector2::new(lo, 600.),
        ]);
        poly.is_closed = true;
        doc.add_entity(EntityType::LwPolyline(poly))?;
    }
    let mut reports = serde_json::Map::new();
    for ext in ["dxf", "dwg"] {
        let path = root.join(format!("Schichtprofile.{ext}"));
        if ext == "dxf" {
            DxfWriter::new(&doc).write_to_file(&path)?;
        } else {
            DwgWriter::write_to_file(&path, &doc)?;
        }
        let import = crate::geometry::read(&path, 0., true)?;
        let mut p = Project::demo()?;
        let cells = crate::geometry::voxelize(
            &mut p,
            &import,
            &[Some(0), Some(1)],
            [8, 6, 3],
            0.5,
            true,
            0.5,
        )?;
        ensure!(
            cells == 144 && p.cells.iter().filter(|v| **v == Some(1)).count() == 36,
            "{ext} Materialverteilung"
        );
        ensure!(
            (p.axes[0][8] - 0.4).abs() < 1e-9
                && (p.axes[1][6] - 0.6).abs() < 1e-9
                && (p.axes[2][3] - 0.5).abs() < 1e-9,
            "{ext} Einheiten oder Extrusion"
        );
        reports.insert(ext.into(),json!({"passed":true,"active_cells":cells,"size_m":[0.4,0.6,0.5],"second_material_cells":36}));
    }
    let data = crate::geometry::read(ifc, 0., true)?;
    let idx = data
        .parts
        .iter()
        .position(|p| p.name.contains("Wall for Test Example"))
        .ok_or_else(|| anyhow::anyhow!("IFC-Referenzwand fehlt"))?;
    let mut p = Project::demo()?;
    let mut mapping = vec![None; data.parts.len()];
    mapping[idx] = Some(0);
    let active = crate::geometry::voxelize(&mut p, &data, &mapping, [12, 8, 2], 0.3, true, 0.5)?;
    let bounds = crate::geometry::bounds(data.parts[idx].points()).unwrap();
    let length = std::array::from_fn::<f64, 3, _>(|i| bounds[1][i] - bounds[0][i]);
    ensure!(
        length
            .iter()
            .zip([3., 2., 0.3])
            .all(|(a, b)| (a - b).abs() < 1e-5),
        "IFC-Achsen oder Einheiten"
    );
    ensure!(
        active == 160,
        "IFC-Öffnung: 160 von 192 aktiven Zellen erwartet, gefunden: {active}"
    );
    ensure!(
        data.parts[idx]
            .layers
            .iter()
            .any(|(_, t)| (*t - 0.3).abs() < 1e-6),
        "IFC-Schichtdicke 300 mm erwartet."
    );
    use crate::geometry::{Region, region_mesh};
    let mut cropped = Region {
        fractions: [[1. / 6., 0.125, 1. / 6.], [0.5, 0.625, 5. / 6.]],
        ..Default::default()
    };
    let c = region_mesh(&mut p, &data, &mapping, [8, 8, 2], 0.3, true, cropped)?;
    ensure!(
        c == 80 && p.boundaries.iter().all(|b| b.kind == Kind::Sealed),
        "3D-Ausschnitt {c}"
    );
    p.validate()?;
    p.overrides.insert(0, Boundary::new(Kind::Outdoor));
    let refined = p.refined(0, 1., 25.)?;
    let mut graded = p.clone();
    for a in 0..3 {
        graded = graded.adapt(a, 1., 100., true, None, 5., 2.)?;
    }
    ensure!(
        graded.cells.len() > 16000 && graded.overrides.len() > 1,
        "Adaptive Verfeinerung fehlt"
    );
    let gd = Domain::new(&graded, false)?;
    let st = gd.initial(18., 60.);
    let mut flux = Balance::default();
    let mut after = st.clone();
    gd.advance(&mut after, &gd.loads(None, 0., 0.), 60., &mut flux)?;
    let err = gd.totals(&after)[0] - gd.totals(&st)[0] - flux.mass;
    ensure!(err.abs() < 1e-7, "Adaptive Massenbilanz");
    graded.save(&root.join("Laibung.hygro.json"))?;
    reports.insert("adaptive".into(),json!({"passed":true,"cells":graded.cells.len(),"shape":graded.shape(),"active":graded.cells.iter().flatten().count(),"residual_kg":err,"overrides":graded.overrides.len()}));
    ensure!(
        refined.overrides.len() == 1 && refined.cells.iter().any(Option::is_none),
        "Randverfeinerung"
    );
    let volume = |q: &Project| {
        q.cells
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_some())
            .map(|(i, _)| {
                let pos = coordinates(q.shape(), i);
                (0..3)
                    .map(|j| q.axes[j][pos[j] + 1] - q.axes[j][pos[j]])
                    .product::<f64>()
            })
            .sum::<f64>()
    };
    ensure!(
        (volume(&p) - volume(&refined)).abs() < 1e-10
            && (volume(&p) - volume(&graded)).abs() < 1e-9,
        "Volumenänderung"
    );
    reports.insert("ifc_crop".into(),json!({"passed":true,"active":c,"void":128-c,"volume":volume(&p),"refined_volume":volume(&refined)}));
    for (plane, normal, shape, expected) in [
        ("XY", 2, [12, 8, 1], 80),
        ("ZY", 0, [2, 8, 1], 8),
        ("XZ", 1, [12, 2, 1], 16),
    ] {
        cropped = Region {
            normal,
            ..Default::default()
        };
        let n = region_mesh(&mut p, &data, &mapping, shape, 0.3, false, cropped)?;
        ensure!(n == expected, "Schnitt {plane} hat {n} aktive Zellen");
        reports.insert(
            plane.into(),
            json!({"passed":true,"active":n,"expected":expected}),
        );
    }
    reports.insert(
        "ifc".into(),
        json!({"passed":true,"imported_size_m":length,"active_cells":active,
        "void_cells":192-active,"layers":data.parts[idx].layers}),
    );
    Ok(Value::Object(reports))
}

// EN ISO 10211:2017 A.4 case 4. Two mirror planes reduce the computed domain to one quarter.
pub fn bridge() -> Result<Value> {
    use crate::project::cell_index;
    fn segmented(segments: &[(f64, usize)]) -> Vec<f64> {
        let mut axis = vec![0.];
        for &(end, n) in segments {
            let start = *axis.last().unwrap();
            axis.extend((1..=n).map(|i| start + (end - start) * i as f64 / n as f64));
        }
        axis
    }
    let mut samples = Vec::new();
    for quality in [0, 1, 2] {
        let ns = [(2, 2, 4, 3, 3), (3, 3, 6, 5, 4), (4, 5, 6, 6, 5)][quality];
        let x = segmented(&[
            (0.045, ns.0),
            (0.05, ns.1),
            (0.07, ns.1),
            (0.19, ns.3),
            (0.5, ns.2),
        ]);
        let y = segmented(&[
            (0.022, ns.0),
            (0.025, ns.1),
            (0.043, ns.1),
            (0.16, ns.3),
            (0.5, ns.2),
        ]);
        let z = segmented(&[(0.01, ns.4), (0.06, ns.4), (0.20, ns.3), (0.6, ns.2)]);
        let axes = [x, y, z];
        let mut p = slab(axes, true)?;
        let dimensions = p.shape();
        let source = "https://doc.comsol.com/6.4/doc/com.comsol.help.models.heat.thermal_bridge_3d_iron_bar/thermal_bridge_3d_iron_bar.html";
        let base = p.materials[0].clone();
        p.materials = [("Dämmung", 0.1), ("Eisen", 50.)]
            .into_iter()
            .map(|(name, lambda)| Material {
                name: name.into(),
                source: source.into(),
                lambda_dry: lambda,
                lambda_slope: 0.,
                ..base.clone()
            })
            .collect();
        let hot = Boundary {
            t: 1.,
            h: 10.,
            weather: false,
            ..Boundary::new(Kind::Indoor)
        };
        let cold = Boundary {
            t: 0.,
            h: 10.,
            weather: false,
            ..Boundary::new(Kind::Outdoor)
        };
        p.boundaries[4] = cold;
        p.boundaries[5] = hot.clone();
        let center = |a: usize, i: usize| (p.axes[a][i] + p.axes[a][i + 1]) / 2.;
        for i in 0..p.cells.len() {
            let [x, y, z] = coordinates(dimensions, i);
            let iron = center(0, x) < 0.05 && center(1, y) < 0.025;
            p.cells[i] = if iron {
                Some(1)
            } else if center(2, z) < 0.2 {
                Some(0)
            } else {
                None
            };
        }
        for i in 0..p.cells.len() {
            let [x, y, z] = coordinates(dimensions, i);
            if p.cells[i].is_none() {
                continue;
            }
            if z + 1 < dimensions[2] && p.cells[cell_index(dimensions, [x, y, z + 1])].is_none() {
                p.overrides.insert(i * 6 + 5, hot.clone());
            }
            if center(2, z) > 0.2 && p.cells[i] == Some(1) {
                for f in [1, 3] {
                    if p.free(i, f) {
                        p.overrides.insert(i * 6 + f, hot.clone());
                    }
                }
            }
        }
        let domain = Domain::new(&p, false)?;
        let (_, faces) = domain.steady_dry()?;
        let max = faces
            .iter()
            .filter(|(id, _, _)| *id == 4)
            .map(|(_, t, _)| *t)
            .fold(f64::NEG_INFINITY, f64::max);
        let flux = -4.
            * faces
                .iter()
                .filter(|(id, _, _)| *id == 4)
                .map(|(_, _, q)| *q)
                .sum::<f64>();
        samples.push(json!({"active_cells_quarter":p.cells.iter().flatten().count(),"exterior_max_c":max,"heat_flow_w":flux,
            "passed":(max-0.805).abs()<=0.005 && (flux-0.540).abs()<=0.0054}));
    }
    let last = samples.last().unwrap();
    Ok(
        json!({"passed":last["passed"],"reference_c":0.805,"reference_w":0.540,
        "max_delta_c":0.005,"max_relative_delta_w":0.01,"meshes":samples}),
    )
}
