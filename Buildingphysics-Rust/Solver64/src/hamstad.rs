// Standalone HAMSTAD harness. Input tables stay external to the executable.
// See dev/hamstad/README.md for scope, independent references and provenance.
mod hb {
    use super::*;
    use anyhow::Context;
    fn base() -> std::path::PathBuf {
        std::env::var_os("HYGRO3D_HAMSTAD")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new("dev/hamstad/HamstadBenchmarks").into())
    }
    // Parser restricted to the legacy [MATERIAL] format of these nine fixtures.
    fn mat(id: &str) -> Result<Material> {
        let path = base()
            .join("materials")
            .join(format!("HamstadBenchmark{id}.m6"));
        let data = std::fs::read_to_string(&path).with_context(|| {
            format!(
                "HAMSTAD-Datei {} fehlt. Siehe dev/hamstad/README.md.",
                path.display()
            )
        })?;
        let lines: Vec<_> = data.lines().collect();
        ensure!(
            lines.first().is_some_and(|s| s.trim() == "[MATERIAL]"),
            "Unerwartetes Materialformat"
        );
        let value = |key: &str| -> Result<f64> {
            let v = lines
                .iter()
                .filter_map(|s| s.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .context("Kennwert fehlt")?
                .1;
            Ok(v.split_whitespace()
                .next()
                .context("Leerer Wert")?
                .parse()?)
        };
        let curve = |name: &str| -> Result<Vec<[f64; 2]>> {
            let i = lines
                .iter()
                .position(|s| {
                    s.split_once('=')
                        .is_some_and(|(k, v)| k.trim() == "FUNCTION" && v.trim() == name)
                })
                .with_context(|| format!("{name} fehlt"))?;
            let parse = |i: usize| -> Result<Vec<f64>> {
                Ok(lines
                    .get(i)
                    .context("Kennlinie fehlt")?
                    .split_whitespace()
                    .map(str::parse)
                    .collect::<std::result::Result<_, _>>()?)
            };
            let (x, y) = (parse(i + 1)?, parse(i + 2)?);
            ensure!(
                x.len() >= 2 && x.len() == y.len() && x.windows(2).all(|a| a[0] < a[1]),
                "Ungültige Kennlinie {name}"
            );
            Ok(x.into_iter().zip(y).map(|(x, y)| [x * 1000., y]).collect())
        };
        let mut m = en_reference();
        m.name = id.to_string();
        m.source = path.to_string_lossy().to_string();
        m.density = value("RHO")?;
        m.heat_capacity = value("CE")?;
        m.mu = value("MEW")?;
        let lam = curve("lambda(Ol)")?;
        ensure!(lam.len() == 2 && lam[0][0] == 0., "λ nicht linear");
        m.lambda_dry = lam[0][1];
        m.lambda_slope = (lam[1][1] - lam[0][1]) / lam[1][0];
        m.retention.clear();
        for [p, w] in curve("Ol(pC)")? {
            let w = w * 1000.;
            if m.retention.last().is_none_or(|a| a[1] > w) {
                m.retention.push([
                    if p == 0. {
                        0.
                    } else {
                        (1. + 10f64.powf(p / 1000.)).log10()
                    },
                    w,
                ]);
            }
        }
        m.liquid = if id.starts_with("1Insulation") {
            vec![[0., -60.], [900., -60.]]
        } else {
            curve("lgKl(Ol)")?
        };
        m.vapor = Some(curve("lgKv(Ol)")?);
        m.validate()?;
        Ok(m)
    }
    fn climate(key: &str, n: usize) -> Result<Vec<f64>> {
        let text = std::fs::read_to_string(base().join("climates").join(format!("{key}.ccd")))?;
        let mut out = Vec::new();
        for s in text.lines().skip(4).filter(|s| !s.trim().is_empty()) {
            let f: Vec<_> = s.split_whitespace().collect();
            ensure!(
                f.len() == 3
                    && f[0].parse::<usize>()? * 24
                        + f[1].split(':').next().unwrap().parse::<usize>()?
                        == out.len(),
                "Fehlende Stunde in {key}"
            );
            let v: f64 = f[2].parse()?;
            ensure!(v.is_finite(), "Fehlwert");
            out.push(v);
        }
        ensure!(out.len() == n, "Länge von {key}");
        Ok(out)
    }
    fn side(t: f64, rh: f64, h: f64, beta: f64) -> Boundary {
        let mut b = Boundary::new(Kind::Indoor);
        b.t = t;
        b.rh = rh;
        b.h = h;
        b.beta = beta;
        b
    }
    fn exact(x: f64, h: usize) -> f64 {
        let w = |phi: f64| 116. / (1. - phi.ln() / 0.118).powf(0.869);
        let (l, r, i) = (w(0.65), w(0.45), w(0.95));
        let z = x / 0.2;
        let mut a = l + (r - l) * z;
        for n in 1..=64 {
            let k = n as f64 * std::f64::consts::PI;
            a += 2. / k
                * ((i - l) - if n % 2 == 0 { i - r } else { r - i })
                * (k * z).sin()
                * (-6e-10 * 3600. * h as f64 * (k / 0.2).powi(2)).exp();
        }
        a
    }
    fn hb1_load(
        l: &mut [crate::weather::Load],
        te: &[f64],
        pi: &[f64],
        pe: &[f64],
        h: usize,
        f: f64,
    ) {
        let val = |a: &[f64]| a[h % 8760] * (1. - f) + a[(h + 1) % 8760] * f;
        l[0].t = val(te);
        l[0].rh = val(pe) / crate::material::saturation(l[0].t);
        l[1].rh = val(pi) / crate::material::saturation(20.);
    }
    const PILOT_H: usize = 14 * 24;
    const FLOOR_M: f64 = 1e-5;

    // Absolute half-cell pressure losses prevent flux reversals cancelling
    // out. HB1 is vapor-only at the contact, with no thermal multiplier on δ.
    struct Monitor {
        dx: [f64; 2],
        mats: [crate::material::Properties; 2],
        drop_sum: [f64; 2],
        throughput: f64,
        samples: usize,
        split: usize,
    }
    impl Monitor {
        fn new(p: &Project, split: usize) -> Result<Self> {
            let x = &p.axes[0];
            ensure!(
                !p.physics.thermal
                    && p.contacts.len() == 1
                    && p.contacts[0].vapor == 0.
                    && p.contacts[0].liquid >= 1e30,
                "Ungültiger HB1-Kontakt"
            );
            Ok(Self {
                dx: [x[split] - x[split - 1], x[split + 1] - x[split]],
                mats: [
                    crate::material::Properties::new(p.materials[0].clone(), false)?,
                    crate::material::Properties::new(p.materials[1].clone(), false)?,
                ],
                drop_sum: [0.; 2],
                throughput: 0.,
                samples: 0,
                split,
            })
        }
        fn observe(&mut self, fields: &[(usize, solver::Field)]) -> Result<()> {
            let at = [fields[self.split - 1].1, fields[self.split].1];
            let z: [f64; 2] = std::array::from_fn(|i| {
                self.dx[i] * 0.5 / self.mats[i].vapor(at[i].water).max(1e-60)
            });
            let pv = at.map(|f| f.rh * 0.01 * crate::material::saturation(f.t));
            let g = (pv[0] - pv[1]).abs() / (z[0] + z[1]);
            ensure!(
                g.is_finite() && z.iter().all(|r| r.is_finite() && *r > 0.),
                "Nicht endlicher HB1-Indikator"
            );
            self.throughput += g;
            self.samples += 1;
            for (s, r) in self.drop_sum.iter_mut().zip(z) {
                *s += g * r;
            }
            Ok(())
        }
        fn report(&self) -> Value {
            json!({"dx_m":self.dx,"samples":self.samples,
                "mean_abs_flux_kg_m2s":self.throughput/self.samples as f64,
                "mean_abs_drop_Pa":self.drop_sum.map(|s|s/self.samples as f64),
                "left_fraction":(self.drop_sum[0]+self.drop_sum[1]>0.).then(||self.drop_sum[0]/(self.drop_sum[0]+self.drop_sum[1]))})
        }
    }

    fn target_widths(dx: [f64; 2], drops: [f64; 2]) -> [f64; 2] {
        let mut target = dx;
        let j = usize::from(drops[1] > drops[0]);
        if drops[j] > 2. * drops[1 - j] {
            target[j] = (dx[j] * drops[1 - j] / drops[j]).max(FLOOR_M).min(dx[j]);
        }
        target
    }

    // Redistribute the existing cell budget. The maximum width is the
    // smallest compatible with the target width and a 2:1 ratio inside
    // each material. The conductivity jump occurs at the interface itself.
    fn remesh(x: &mut [f64], split: usize, target: [f64; 2]) -> Result<()> {
        for (side, h) in target.into_iter().enumerate() {
            let contact = x[split];
            let n = if side == 0 {
                split
            } else {
                x.len() - 1 - split
            };
            let length = if side == 0 {
                contact - x[0]
            } else {
                x[x.len() - 1] - contact
            };
            let original = if side == 0 {
                contact - x[split - 1]
            } else {
                x[split + 1] - contact
            };
            if h >= original {
                continue;
            }
            let edge = h.max(length / (2f64.powi(n as i32) - 1.));
            let (mut lo, mut hi) = (0., length);
            for _ in 0..60 {
                let cap = 0.5 * (lo + hi);
                let covered: f64 = (0..n).map(|i| (edge * 2f64.powi(i as i32)).min(cap)).sum();
                if covered < length {
                    lo = cap;
                } else {
                    hi = cap;
                }
            }
            let mut s = 0.;
            for i in 1..n {
                s += (edge * 2f64.powi((i - 1) as i32)).min(hi);
                if side == 0 {
                    x[split - i] = contact - s;
                } else {
                    x[split + i] = contact + s;
                }
            }
        }
        ensure!(
            x.windows(2).all(|a| a[1] - a[0] >= FLOOR_M - 1e-12),
            "HB1-Netz unter Mindestbreite"
        );
        Ok(())
    }
    fn hb1_start(d: &Domain, y: &mut [f64], ti: f64, split: usize) {
        for (i, pair) in y.chunks_exact_mut(2).enumerate() {
            pair[0] = if i < split { 145. } else { 0.065 };
            pair[1] = d.state_energy(i, ti, pair[0]);
        }
    }

    // Reconstruct HB2 independently of the rounded M6 transport table,
    // from the specified w(phi) and constant total D at 20 C. For a Kelvin
    // potential s=-K ln(phi), K_l=(D*phi*dw/dphi-K_v*p_sat*phi)/K.
    fn hb2_functions(m: &mut Material) -> Result<()> {
        use crate::material::{KELVIN, saturation};
        let count = 8192;
        let w = |s: f64| 116. / (1. + s / (KELVIN * 0.118)).powf(0.869);
        let kv = 1e-15;
        m.retention = (0..=count)
            .map(|i| {
                let x = 12. * i as f64 / count as f64;
                [x, w(10f64.powf(x) - 1.)]
            })
            .collect();
        m.vapor = Some(vec![[0., -15.], [116., -15.]]);
        m.liquid = (0..=count)
            .map(|i| {
                let u = 116. * i as f64 / count as f64;
                let f = (u / 116.).powf(1. / 0.869);
                let phi = if u == 0. {
                    0.
                } else {
                    (0.118 * (1. - 1. / f)).exp()
                };
                let kl = (6e-10 * 0.869 / 0.118 * u * f - kv * saturation(20.) * phi) / KELVIN;
                [u, kl.max(1e-60).log10()]
            })
            .collect();
        m.source =
            "HAMSTAD HB2 · analytische Retention und Leitfähigkeit aus D = 6e-10 m²/s".into();
        m.validate()
    }
    pub(super) fn run(case: usize, level: usize, adaptive: bool) -> Result<Value> {
        ensure!(level <= 3, "HAMSTAD Verfeinerungsstufe 0–3");
        let k = 1usize << level;
        study(case, Some(level), adaptive, k, k, "base")
    }
    pub(super) fn study(
        case: usize,
        level: Option<usize>,
        adaptive: bool,
        k: usize,
        temporal: usize,
        law: &str,
    ) -> Result<Value> {
        ensure!(
            (1..=16).contains(&k) && (1..=64).contains(&temporal),
            "Multiplikatoren für Raum (1–16) und Zeit (1–64) prüfen"
        );
        ensure!(
            matches!(law, "base" | "hydraulic")
                || case == 2 && matches!(law, "formula" | "robin")
                || case == 3 && matches!(law, "volume" | "kg"),
            "Unbekannte HAMSTAD-Variante"
        );
        ensure!(!adaptive || case == 1, "Adaptive Kontaktstudie nur für HB1");
        ensure!((1..=5).contains(&case), "HAMSTAD Fall 1–5");
        let graded =
            !adaptive && case == 1 && std::env::var("HYGRO3D_HB1_UNIFORM").as_deref() != Ok("1");
        // x=0 on the room side for cases 2 and 3, outdoors for 1, 4 and 5.
        let (layers, bc, hours, sub, ti, rhi) = match case {
            1 => (
                vec![
                    ("1Loadbearingmaterial_16777217", 100, 20),
                    ("1InsulationMaterial_16777218", 50, 10),
                ],
                [side(0., 50., 25., 1e-14), side(20., 50., 7., 2e-8)],
                43800,
                1,
                10.,
                50.,
            ),
            2 => (
                vec![("2MaterialA_16777217", 200, 80)],
                [side(20., 65., 25., 1e-3), side(20., 45., 25., 1e-3)],
                1000,
                2,
                20.,
                95.,
            ),
            3 => (
                vec![("3LeightWeightWall_16777217", 200, 40)],
                [side(20., 70., 10., 2e-7), side(2., 80., 10., 7.38e-12)],
                2400,
                1,
                20.,
                95.,
            ),
            4 => (
                vec![
                    ("4Loadbearingmaterial_16777217", 100, 100),
                    ("4Finishingmaterialatinside_16777218", 20, 20),
                ],
                [side(10., 50., 25., 2e-7), side(20., 50., 8., 3e-8)],
                120,
                12,
                20.,
                100. * (-120739000. / crate::material::KELVIN).exp(),
            ),
            _ => (
                vec![
                    ("5Brick_16777217", 365, 73),
                    ("5Mortar_16777219", 15, 3),
                    ("5Insideinsulation_16777218", 40, 8),
                ],
                [side(0., 80., 25., 1.8382e-7), side(20., 60., 8., 5.8823e-8)],
                1440,
                1,
                20.,
                60.,
            ),
        };
        let mut x = vec![0.];
        let mut cells = Vec::new();
        let mut mats = Vec::new();
        for (j, &(id, mm, n)) in layers.iter().enumerate() {
            mats.push(mat(id)?);
            let start = *x.last().unwrap();
            for i in 1..=n * k {
                let width = 0.001 * mm as f64;
                let offset = if graded && j == 0 {
                    let z = i as f64 / (n * k) as f64;
                    // The near-saturated load-bearing material has a much lower
                    // vapor permeability than the insulation. Resolve this jump
                    // at the contact, preserving the solver's 10 µm cell floor.
                    let floor = 0.00001;
                    floor * i as f64 + (width - floor * (n * k) as f64) * (1. - (1. - z).powi(3))
                } else {
                    if graded {
                        width * (i as f64 / (n * k) as f64)
                    } else {
                        width * i as f64 / (n * k) as f64
                    }
                };
                x.push(start + offset);
                cells.push(Some(j));
            }
        }
        let mut centers = x.windows(2).map(|a| (a[0] + a[1]) / 2.).collect::<Vec<_>>();
        let mut p = slab([x.clone(), vec![0., 1.], vec![0., 1.]], false)?;
        p.physics = crate::project::Physics {
            faces: true,
            kelvin: true,
            thermal: false,
        };
        p.gravity = false;
        p.hydraulic_newton = law == "hydraulic";
        p.cells = cells;
        p.materials = mats;
        p.boundaries[..2].clone_from_slice(&bc);
        if case == 1 {
            // The insulation is noncapillary (Kl=0). This excludes liquid exchange
            // but leaves the vapour and heat paths fully open across the contact.
            p.contacts.push(crate::project::Contact {
                pair: [0, 1],
                thermal: 0.,
                vapor: 0.,
                liquid: 1e60,
            });
        }
        if case == 2 && law == "formula" {
            hb2_functions(&mut p.materials[0])?;
        }
        if case == 2 && law == "robin" {
            // Constant vapor pressures and finite transfer, as in the
            // distributed D6P example. This is a separate coupled problem.
            for (j, pv) in [1521., 1053.].into_iter().enumerate() {
                p.boundaries[j].rh = 100. * pv / crate::material::saturation(20.);
            }
        } else if case == 2 {
            // Analytical isothermal limit: imposed surface humidity on both sides.
            p.boundaries[0].kind = Kind::Fixed;
            p.boundaries[1].kind = Kind::Fixed;
        }
        let mut d = Domain::new(&p, false)?;
        if case == 4 {
            d.resolve_saturation(true);
        }
        let mut y = d.initial(ti, rhi);
        let split = layers[0].2 * k;
        if case == 1 {
            hb1_start(&d, &mut y, ti, split);
        }
        if case == 2 {
            for (i, pair) in y.chunks_exact_mut(2).enumerate() {
                pair[0] = 84.7687;
                pair[1] = d.state_energy(i, ti, pair[0]);
            }
        }
        let mut l = d.loads(None, 0., 0.);
        let (te, pi, pe, rain) = match case {
            1 => (
                climate("HB1_Teq_e", 8760)?,
                climate("HB1_pa_i", 8760)?,
                climate("HB1_pa_e", 8760)?,
                vec![],
            ),
            4 => (
                climate("HB4_Teq_e", 120)?,
                climate("HB4_pa_i", 120)?,
                vec![],
                climate("HB4_rain", 120)?,
            ),
            _ => Default::default(),
        };
        let mut adapt_info = None;
        let mut check = None;
        if adaptive {
            let mut monitor = Monitor::new(&p, split)?;
            let mut budget = Balance::default();
            let start = d.totals(&y);
            let mut count = 0;
            for h in 0..PILOT_H {
                for j in 0..k {
                    hb1_load(&mut l, &te, &pi, &pe, h, (j as f64 + 0.5) / k as f64);
                    count += d
                        .advance(&mut y, &l, 3600. / k as f64, &mut budget)
                        .with_context(|| format!("HB1-Vorlauf bei {h} h, Schritt {j}"))?;
                }
                monitor.observe(&d.fields(&y))?;
            }
            let end = d.totals(&y);
            let residual = [
                end[0] - start[0] - budget.mass,
                end[1] - start[1] - budget.heat_mj,
            ];
            ensure!(
                residual.iter().all(|x| x.abs() < 1e-6),
                "Bilanz im HB1-Vorlauf"
            );
            let requested = target_widths(monitor.dx, monitor.drop_sum);
            remesh(&mut x, split, requested)?;
            centers = x.windows(2).map(|a| (a[0] + a[1]) * 0.5).collect();
            p.axes[0] = x.clone();
            // Always restart the time series, preserving exactly the initial
            // layer state. No interpolation of accumulated water or heat.
            d = Domain::new(&p, false)?;
            y = d.initial(ti, rhi);
            hb1_start(&d, &mut y, ti, split);
            l = d.loads(None, 0., 0.);
            let fresh = d.totals(&y);
            ensure!(
                (fresh[0] - start[0]).abs() < 1e-10 && (fresh[1] - start[1]).abs() < 1e-10,
                "HB1-Start nicht erhalten"
            );
            check = Some(Monitor::new(&p, split)?);
            adapt_info = Some(
                json!({"pilot":monitor.report(),"pilot_hours":PILOT_H,"pilot_steps":count,
                "pilot_residual_kg_m2_MJ_m2":residual,"requested_m":requested,"widths_m":x.windows(2).map(|ab|ab[1]-ab[0]).collect::<Vec<_>>(),
                "split":split,"minimum_m":FLOOR_M,"restart":true}),
            );
        }
        let init = d.totals(&y);
        let mut b = Balance::default();
        let mut steps = 0;
        let mut hourly = Vec::<Vec<f64>>::new();
        let mut profiles = Vec::new();
        let mut max_err = 0_f64;
        let mut max_t = 0_f64;
        let sub = sub * temporal;
        let mut surfaces = Vec::<[[f64; 3]; 2]>::new();
        let mut max_bulk_t = 0f64;
        for h in 0..hours {
            for j in 0..sub {
                let f = (j as f64 + 0.5) / sub as f64;
                let sat = crate::material::saturation;
                if case == 1 {
                    hb1_load(&mut l, &te, &pi, &pe, h, f);
                } else if case == 3 {
                    let dp = 30. - 60. * ((h as f64 + f - 480.) / 24.).clamp(0., 1.);
                    match law {
                        "volume" => d.set_volume_air_flux(3e-5 * dp)?,
                        "kg" => d.set_dry_air_flux(7.46269e-6 * dp / 0.2)?,
                        _ => d.set_dry_air_flux(1.243 * 3e-5 * dp)?,
                    }
                } else if case == 4 {
                    l[0].t = 10.;
                    l[0].radiation = 25. * (te[h] - 10.);
                    l[0].rh = 1150. / sat(10.);
                    l[0].incident = rain[h];
                    l[0].available = rain[h];
                    l[1].rh = pi[h] / sat(20.);
                }
                steps += d
                    .advance(&mut y, &l, 3600. / sub as f64, &mut b)
                    .with_context(|| format!("HAMSTAD {case} bei {h} h, Schritt {j}"))?;
            }
            if matches!(case, 1 | 2 | 4) {
                surfaces.push([
                    d.benchmark_surface(&y, &l, 0)?,
                    d.benchmark_surface(&y, &l, 1)?,
                ]);
            }
            if case == 2 {
                for (_, v) in d.fields(&y) {
                    max_bulk_t = max_bulk_t.max((v.t - 20.).abs());
                }
            }
            if case == 1 {
                let mut m = [0., 0.];
                for (i, c) in p.cells.iter().enumerate() {
                    m[c.unwrap()] += y[2 * i] * (x[i + 1] - x[i]);
                }
                let u = d.fields(&y);
                if let Some(c) = &mut check {
                    c.observe(&u)?;
                    if h + 1 == PILOT_H {
                        adapt_info.as_mut().unwrap()["replay"] = c.report();
                    }
                }
                let a = u.last().unwrap().1;
                let q = (20. - a.t)
                    / (1. / 7.
                        + (x[x.len() - 1] - x[x.len() - 2]) * 0.5 / (0.033 + 0.00059 * a.water));
                hourly.push(vec![m[0], m[1], q]);
            }
            if case == 3 {
                let u = d.fields(&y);
                let mut row = Vec::new();
                for xx in [0.05, 0.10, 0.15, 0.17, 0.19] {
                    let i = centers.partition_point(|v| *v < xx);
                    let a = u[i - 1].1;
                    let b = u[i].1;
                    row.extend([(a.water + b.water) * 0.5, (a.t + b.t) * 0.5]);
                }
                hourly.push(row);
            }
            if (case == 2 && [100, 300, 1000].contains(&(h + 1)))
                || case == 4
                || (case == 5 && h + 1 == hours)
            {
                let u = d.fields(&y);
                let mut prof = Vec::new();
                for (i, (_, a)) in u.iter().enumerate() {
                    if case == 2 {
                        max_err = max_err.max((a.water - exact(centers[i], h + 1)).abs());
                        max_t = max_t.max((a.t - 20.).abs());
                    }
                    prof.push([a.water, a.t, a.rh]);
                }
                profiles.push(json!({"h":h+1,"values":prof}));
            }
        }
        let end = d.totals(&y);
        let residual = [end[0] - init[0] - b.mass, end[1] - init[1] - b.heat_mj];
        ensure!(
            residual.iter().all(|v| v.is_finite()),
            "Nicht endliche Bilanz"
        );
        let air = if case != 3 {
            None
        } else {
            Some(match law {
                "volume" => "3e-5 * dp m³/(m² s), vapor density, latent heat only for vapor",
                "kg" => "dry air from tabulated kg = 7.46269e-6 s, humidity ratio, upwind",
                _ => "dry air 1.243 * 3e-5 * dp, humidity ratio, upwind",
            })
        };
        let mut result = json!({"case":case,"level":level,"grid_multiplier":k,"time_multiplier":temporal,
            "iterations":d.solve_statistics(),"surface_w_T_RH":surfaces,"law":law,"max_bulk_temperature_change_K":(case==2).then_some(max_bulk_t),"hours":hours,"cells":centers.len(),"centers_m":centers,
            "max_step_s":3600./sub as f64,"steps":steps,"initial":[ti,rhi],"initial_totals":init,"end_totals":end,
            "balance":b,"residual_kg_m2_MJ_m2":residual,"air":air,
            "fourier_max_error_kg_m3":(case==2).then_some(max_err),"isothermal_max_K":(case==2).then_some(max_t),
            "hourly":hourly,"profiles":profiles,"graded":graded||adaptive,"scope":"Hygro3D research comparison, see dev/hamstad/README.md"});
        if let (Some(mut info), Some(c)) = (adapt_info, check) {
            info["full"] = c.report();
            result["adaptive"] = info;
        }
        Ok(result)
    }

    #[cfg(test)]
    mod contact_tests {
        use super::*;

        #[test]
        fn monitor_follows_the_solver_when_materials_and_flow_reverse() -> Result<()> {
            // Two sealed 5 mm cells with a 10:1 vapour resistance contrast.
            // Net mass rate in either cell equals the signed contact flux.
            let mut p = slab([vec![0., 0.005, 0.01], vec![0., 1.], vec![0., 1.]], false)?;
            p.physics.thermal = false;
            p.physics.faces = true;
            p.cells[1] = Some(1);
            p.contacts = vec![crate::project::Contact {
                pair: [0, 1],
                thermal: 0.,
                vapor: 0.,
                liquid: 1e60,
            }];
            for dominant in 0..=1 {
                p.materials = (0..=1)
                    .map(|side| {
                        let mut m = en_reference();
                        let log_delta = if side == dominant { -11. } else { -10. };
                        m.vapor = Some(vec![[0., log_delta], [146., log_delta]]);
                        m
                    })
                    .collect();
                let d = Domain::new(&p, false)?;
                let mut monitor = Monitor::new(&p, 1)?;
                let mut state = d.initial(20., 50.);
                let wet = d.initial(20., 90.);
                state[..2].copy_from_slice(&wet[..2]);
                let mut expected = 0.;
                for sign in [1., -1.] {
                    let (rates, _) = d.rates(&state, &d.loads(None, 0., 0.));
                    assert!(rates[2] * sign > 0.);
                    expected += rates[2].abs() * 0.005;
                    monitor.observe(&d.fields(&state))?;
                    state.rotate_left(2);
                }
                assert!((monitor.throughput / expected - 1.).abs() < 1e-10);
                let target = target_widths(monitor.dx, monitor.drop_sum);
                assert!((target[dominant] - 0.0005).abs() < 1e-12);
                assert_eq!(target[1 - dominant], monitor.dx[1 - dominant]);
            }
            Ok(())
        }

        #[test]
        fn no_remesh_for_zero_or_balanced_losses() {
            let dx = [0.005, 0.0025];
            for loss in [[0., 0.], [1., 1.], [1., 2.], [2., 1.]] {
                assert_eq!(target_widths(dx, loss), dx);
            }
        }

        #[test]
        fn contact_stays_fixed_and_small_layers_respect_grading() -> Result<()> {
            for n in [3, 10, 20, 40] {
                for loss in [[1., 0.], [0., 1.]] {
                    let mut x = (0..=2 * n).map(|i| i as f64 * 0.005).collect::<Vec<_>>();
                    let old = x.clone();
                    remesh(&mut x, n, target_widths([0.005; 2], loss))?;
                    for j in [0, n, 2 * n] {
                        assert_eq!(x[j], old[j]);
                    }
                    for (i, layer) in [&x[..=n], &x[n..]].into_iter().enumerate() {
                        let dx = layer.windows(2).map(|a| a[1] - a[0]).collect::<Vec<_>>();
                        let min = dx.iter().copied().fold(f64::INFINITY, f64::min);
                        assert!(min >= FLOOR_M - 1e-12);
                        assert_eq!(min < 0.00499, loss[i] > 0.);
                        for pair in dx.windows(2) {
                            assert!(pair[0].max(pair[1]) <= 2. * pair[0].min(pair[1]) + 1e-12);
                        }
                    }
                }
            }
            Ok(())
        }
    }
}
pub fn hamstad(case: usize, level: usize) -> Result<Value> {
    hb::run(case, level, false)
}

pub fn hamstad_study(case: usize, k: usize, time: usize, law: &str) -> Result<Value> {
    hb::study(case, None, false, k, time, law)
}

pub fn hamstad_adaptive(level: usize) -> Result<Value> {
    hb::run(1, level, true)
}
