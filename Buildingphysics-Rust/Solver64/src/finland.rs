// Independent inputs from Tampere. No measured interior time series in this format.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Chamber {
    case: String,
    stack: Vec<Material>, // physical layers without the C11 film, then beam and shell
    thickness: Vec<f64>,
    insulation: usize,
    film: [f64; 3], // m, W/(m K), kg/(m s Pa)
    initial: [f64; 2],
    storage: Vec<[f64; 2]>,
    frame_initial: [f64; 2],
    probes: Vec<[f64; 3]>,
    air: Vec<[f64; 5]>,
}

fn chamber_axis(c: &Chamber, refine: usize) -> Result<(Vec<f64>, Vec<usize>, [usize; 2])> {
    let mut x = vec![0.];
    let mut ids = Vec::new();
    let mut sensor = [0; 2];
    let mut begin = 0.;
    for (i, &d) in c.thickness.iter().enumerate() {
        let mut segment = |lo: f64, hi: f64, n: usize| {
            for j in 1..=n {
                x.push(begin + lo + (hi - lo) * j as f64 / n as f64);
                ids.push(i);
            }
        };
        if i == c.insulation {
            let u = c.probes[0][0] - c.film[0] - begin;
            let v = c.probes[1][0] - c.film[0] - begin;
            let a = 2. * u;
            let b = 2. * v - d;
            ensure!(0. < a && a < b && b < d, "Fühler außerhalb der Dämmung");
            let mid = ((b - a) / 0.010).ceil() as usize * refine;
            segment(0., a, refine);
            segment(a, b, mid);
            segment(b, d, refine);
            sensor = [
                ids.len() - mid - 2 * refine + refine / 2,
                ids.len() - refine + refine / 2,
            ];
        } else {
            segment(0., d, (d / 0.006).ceil() as usize * refine);
        }
        begin += d;
    }
    Ok((x, ids, sensor))
}

pub fn chamber_run(input: &Path, variant: &str, hours: f64) -> Result<Value> {
    use crate::project::Contact;
    if matches!(variant, "span" | "span-fine" | "span-storage" | "span-half") {
        return span_run(input, variant, hours);
    }
    let c: Chamber = serde_json::from_slice(&std::fs::read(input)?)?;
    let n = c.thickness.len();
    let valid = |[t, r]: [f64; 2]| (-65. ..=85.).contains(&t) && r > 0. && r <= 1.;
    ensure!(
        n >= 3
            && n <= 20
            && c.insulation > 0
            && c.insulation < n - 1
            && c.stack.len() == n + 2
            && c.storage.len() == n + 2
            && c.thickness.iter().all(|d| *d >= 0.001 && *d <= 1.)
            && c.film.iter().all(|v| *v > 0.)
            && valid(c.initial)
            && valid(c.frame_initial)
            && c.storage.iter().all(|&s| valid(s))
            && c.probes.len() >= 2
            && c.probes[..2].iter().all(|s| s[1] == 0. && s[2] == 0.)
            && c.air.len() >= 2
            && c.air[0][0] == 0.
            && c.air.windows(2).all(|s| s[1][0] > s[0][0])
            && c.air
                .iter()
                .all(|r| valid([r[1], r[2]]) && valid([r[3], r[4]]))
            && hours.is_finite()
            && hours >= 0.,
        "Ungültige Klimakammerdaten"
    );
    let dim = match variant {
        "base" | "storage" | "fine" | "half" | "film" => 1,
        "2d" | "2d-fine" => 2,
        "3d" | "control" => 3,
        _ => anyhow::bail!(
            "Variante base, storage, fine, half, film, 2d, 2d-fine, 3d oder control wählen"
        ),
    };
    let frame = dim > 1 && variant != "control";
    let lower = c.case.ends_with('b');
    if dim > 1 {
        ensure!(
            matches!(c.case.as_str(), "1a" | "1b" | "2a" | "2b")
                && c.insulation == 1
                && c.probes.len() == 3
                && c.probes[2] == [c.probes[1][0], 0., -0.246],
            "Nur Prüfkörper 1 mit definiertem Rand"
        );
    }
    let refine = if matches!(variant, "fine" | "2d-fine") {
        3
    } else {
        1
    };
    let (x, ids, sensors) = chamber_axis(&c, refine)?;
    // Local section between the centre and the lower edge. At the shared stile / rail
    // use its mid-plane as a symmetry boundary. At the box bottom seal the outer shell.
    let mut y = if dim > 1 {
        vec![
            0.,
            0.055,
            0.135,
            0.200,
            0.226,
            0.238,
            0.254,
            0.265,
            0.271,
            0.280,
            if lower { 0.298 } else { 0.2945 },
        ]
    } else {
        vec![0., 1.]
    };
    if variant == "2d-fine" {
        y = y
            .windows(2)
            .flat_map(|w| [w[0], (w[0] * 2. + w[1]) / 3., (w[0] + w[1] * 2.) / 3.])
            .chain(std::iter::once(*y.last().unwrap()))
            .collect();
    }
    let z = if dim == 3 {
        vec![0., 0.080, 0.175, 0.232, 0.261, 0.271, 0.280, 0.295]
    } else {
        vec![0., 1.]
    };
    let edge = y
        .windows(2)
        .position(|w| w[0] <= 0.246 && w[1] > 0.246)
        .unwrap();
    let mut p = slab([x, y, z], dim == 3)?;
    p.physics = crate::project::Physics::coupled();
    p.gravity = false;
    p.materials = c.stack;
    let shape = p.shape();
    for (i, cell) in p.cells.iter_mut().enumerate() {
        let [a, b, d] = coordinates(shape, i);
        *cell = Some(if frame && ids[a] == c.insulation {
            if p.axes[1][b] >= 0.271 {
                n + usize::from(lower)
            } else if p.axes[2][d] >= 0.271 {
                n
            } else {
                ids[a]
            }
        } else {
            ids[a]
        });
    }
    let [thick, lambda, delta] = c.film;
    for j in [1, n, n + 1] {
        p.contacts.push(Contact {
            pair: [0, j],
            thermal: thick / lambda,
            vapor: thick / delta,
            liquid: 1e30,
        });
    }
    for i in 0..2 {
        let mut bc = Boundary::new(Kind::Indoor);
        if i == 1 {
            (bc.h, bc.beta) = if variant == "film" {
                (5.4, 2.5e-8)
            } else {
                (8., 2.5e-8)
            };
        }
        p.boundaries[i] = bc;
    }
    let dom = Domain::new(&p, false)?;
    let mut state = dom.initial(c.initial[0], 100. * c.initial[1]);
    let roots: Vec<_> = dom.fields(&state).into_iter().map(|(id, _)| id).collect();
    ensure!(roots.len() == p.cells.len(), "Unerwartete Netzverfeinerung");
    let mut starts = Vec::new();
    for i in 0..p.materials.len() {
        let [t, r] = if variant == "storage" {
            c.storage[i]
        } else if i >= n {
            c.frame_initial
        } else {
            c.initial
        };
        starts.push((t,r));
    }
    for (i,&id) in roots.iter().enumerate(){
        let (t,r)=starts[p.cells[id].unwrap()];
        ensure!(t<=40. || p.materials[p.cells[id].unwrap()].rpm.as_ref().is_none_or(|v|v.binding.is_none()),"Anfangstemperatur über 40 °C");
        let w=dom.initial_water(i,t,r);
        state[2 * i] = w;
        state[2 * i + 1] = dom.state_energy(i, t, w);
    }
    dom.reset_history(&state);
    let mut taps = vec![sensors[0], sensors[1]];
    if dim > 1 {
        taps.push(sensors[1] + shape[0] * edge);
    }
    let indices = taps
        .iter()
        .map(|id| roots.iter().position(|v| v == id).unwrap())
        .collect::<Vec<_>>();
    chamber_series(&p, &dom, state, &indices, &c.air, &c.case, variant, hours)
}
#[allow(clippy::too_many_arguments)]
fn chamber_series(
    p: &Project,
    dom: &Domain,
    mut state: Vec<f64>,
    indices: &[usize],
    air: &[[f64; 5]],
    case: &str,
    variant: &str,
    hours: f64,
) -> Result<Value> {
    let shape = p.shape();
    let sample = |s: &[f64], t: f64| {
        let fields = dom.fields(s);
        let mut row = vec![t];
        for &idx in indices {
            let f = fields[idx].1;
            row.extend([f.t, f.rh]);
        }
        row
    };
    let mut frames = Vec::new();
    let mut overshoot = dom.bounds(&state);
    let frame = |s: &[f64], t: f64| {
        let mut fields = vec![None; p.cells.len()];
        for (root, f) in dom.fields(s) {
            fields[root] = Some(f);
        }
        solver::Frame {moving_leaves:vec![],
            fields,
            water_kg: dom.totals(s)[0],
            local: vec![],
            time: DateTime::<Utc>::UNIX_EPOCH + chrono::Duration::seconds(t.round() as i64),
        }
    };
    if variant == "3d" {
        frames.push(frame(&state, 0.));
    }
    let start = dom.totals(&state);
    let area = p.axes[1].last().unwrap() * p.axes[2].last().unwrap();
    let initial_inventory=dom.water_inventory(&state,area);
    let mut budget = Balance::default();
    let mut steps = 0;
    let mut rows = vec![sample(&state, 0.)];
    let mut loads = dom.loads(None, 0., 0.);
    let limit = if hours > 0. {
        hours * 3600.
    } else {
        f64::INFINITY
    };
    let max_step = if matches!(variant, "half" | "span-half") {
        450.
    } else {
        900.
    };
    for w in air.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a[0] >= limit {
            break;
        }
        let end = b[0].min(limit);
        let count = ((end - a[0]) / max_step).ceil() as usize;
        let dt = (end - a[0]) / count as f64;
        for j in 0..count {
            let ratio = (j as f64 + 0.5) * dt / (b[0] - a[0]);
            let lerp = |k: usize| a[k] + (b[k] - a[k]) * ratio;
            for k in 0..2 {
                loads[k].t = lerp(2 * k + 1);
                loads[k].rh = lerp(2 * k + 2);
            }
            steps += dom
                .advance(&mut state, &loads, dt, &mut budget)
                .map_err(|e| anyhow::anyhow!("{} {} t={} s: {e}", case, variant, a[0]))?;
        }
        overshoot = overshoot.max(dom.bounds(&state));
        if variant == "3d" && (end % 21600. < 1e-6 || end >= limit || end == air.last().unwrap()[0])
        {
            frames.push(frame(&state, end));
        }
        rows.push(sample(&state, end));
    }
    let end = dom.totals(&state);
    let mut out = json!({"initial_inventory":initial_inventory,"final_inventory":dom.water_inventory(&state,area),"case":case,"variant":variant,"shape":shape,"steps":steps,"time_limit_h":hours,
       "water_residual_kg_m2":(end[0]-start[0]-budget.mass)/area,
       "energy_residual_J_m2":(end[1]-start[1]-budget.heat_mj)*1e6/area,
       "rows":rows,"overshoot":overshoot});
    if variant == "3d" {
        let mut project = p.clone();
        project.name = format!("Tampere {case} · 3D-Ausschnitt · Zeit ab Versuchsbeginn");
        project.layers.clear();
        project.climate.mode = WeatherMode::Constant;
        project.climate.hours = (rows.last().unwrap()[0] / 3600.).ceil() as usize;
        project.step_minutes = 15.;
        project.output_hours = 6;
        for i in 0..2 {
            project.boundaries[i].t = air[0][1 + 2 * i];
            project.boundaries[i].rh = 100. * air[0][2 + 2 * i];
        }
        let init = &frames[0].fields[0].unwrap();
        project.initial_t = init.t;
        project.initial_rh = init.rh;
        project.validate()?;
        out["cube"]=serde_json::to_value(solver::Outcome{movement:None,radiation_coverage:None,warmup:None,iterations:Default::default(),readings:vec![],adaptation:vec![],
           weather_hours:project.climate.hours,frames,leaves:vec![],project,accepted_steps:steps,
           outdoor_area_m2:area,curve_overshoot_kg_m3:overshoot,boundary_totals:budget,
           water_balance_kg:end[0]-start[0]-budget.mass,heat_balance_j:(end[1]-start[1]-budget.heat_mj)*1e6,
           weather_source:"Tampere · Laborzeit ab 01.01.1970 als Nullpunkt · Messklima nur über --chamber reproduzierbar".into()
        })?;
    }
    Ok(out)
}

// Conditional prediction. Only the end probes are prescribed. The third
// temperature and humidity are deliberately absent from the input schema.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Span {
    case: String,
    material: Material,
    xs: [f64; 3], // left, target, right
    ends: Vec<[f64; 5]>,
    storage: [f64; 2],
}

fn span_run(input: &Path, variant: &str, hours: f64) -> Result<Value> {

    let c: Span = serde_json::from_slice(&std::fs::read(input)?)?;
    let [l, m, r] = c.xs;
    ensure!(
        m - l >= 0.01
            && r - m >= 0.01
            && r - l < 1.
            && c.ends.len() >= 2
            && hours.is_finite()
            && hours >= 0.
            && c.ends[0][0] == 0.
            && c.ends
                .windows(2)
                .all(|s| s[1][0] > s[0][0] && s[1][0] - s[0][0] < 7200.)
            && c.ends.iter().all(|a| (-65. ..=85.).contains(&a[1])
                && (-65. ..=85.).contains(&a[3])
                && a[2] > 0.
                && a[2] <= 1.
                && a[4] > 0.
                && a[4] <= 1.)
            && (-65. ..=85.).contains(&c.storage[0])
            && c.storage[1] > 0.
            && c.storage[1] <= 1.,
        "Ungültiger Dämmstoffausschnitt"
    );
    let scale = if variant == "span-fine" { 3 } else { 1 };
    let half = 0.004 / scale as f64;
    let na = ((m - l - half) / 0.008 * scale as f64).ceil() as usize;
    let nb = ((r - m - half) / 0.008 * scale as f64).ceil() as usize;
    let mut x = uniform(m - l - half, na);
    x.extend(uniform(r - m - half, nb).iter().map(|u| m - l + half + u));
    let mut p = slab([x, vec![0., 1.], vec![0., 1.]], false)?;
    p.physics = crate::project::Physics::coupled();
    p.materials[0] = c.material;
    p.boundaries[0] = Boundary::new(Kind::Fixed);
    p.boundaries[1] = Boundary::new(Kind::Fixed);
    let dom = Domain::new(&p, false)?;

    let a = c.ends[0];
    let mut state = dom.initial(c.storage[0], 100. * c.storage[1]);
    let roots = dom.fields(&state);
    let tap = roots.iter().position(|v| v.0 == na).unwrap();
    if variant != "span-storage" {
        for (i, &(j, _)) in roots.iter().enumerate() {
            let f = (p.axes[0][j] + p.axes[0][j + 1]) / (2. * (r - l));
            let t = a[1] + f * (a[3] - a[1]);
            let rh = a[2] + f * (a[4] - a[2]);
            let w=dom.initial_water(i,t,rh);
            state[2 * i] = w;
            state[2 * i + 1] = dom.state_energy(i, t, w);
        }
        dom.reset_history(&state);
    }
    chamber_series(&p, &dom, state, &[tap], &c.ends, &c.case, variant, hours)
}
