use super::*;
use std::collections::BTreeSet;

const SHAPE: &str = "FEM · Schnittgeometrie prüfen / Verificare la geometria della sezione";
const MATERIAL: &str = "FEM · Materialflächen prüfen / Verificare le aree dei materiali";
const LIMIT: &str = "FEM · Netz zu groß / Griglia troppo grande";
const BORDER: &str = "FEM · Randbedingungen prüfen / Verificare le condizioni al contorno";
const TOL: f64 = 1e-10;

pub(super) struct Mesh {
    x: Vec<f64>,
    y: Vec<f64>,
    mat: Vec<u16>,
    edges: Vec<(usize, usize, usize, f64)>,
}

fn index(axis: &[f64], p: f64) -> Result<usize> {
    let i = axis.partition_point(|&v| v < p - TOL);
    ensure!(
        axis.get(i).is_some_and(|v| (*v - p).abs() <= TOL),
        "{SHAPE}"
    );
    Ok(i)
}

fn axis(cuts: Vec<f64>, step: f64, split: usize) -> Result<Vec<f64>> {
    graded(cuts, step, split, false)
}
fn graded(mut cuts: Vec<f64>, step: f64, split: usize, soil: bool) -> Result<Vec<f64>> {
    ensure!(
        cuts.iter().all(|v| v.is_finite() && v.abs() <= 100.),
        "{SHAPE}"
    );
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() <= TOL);
    ensure!(cuts.len() >= 2, "{SHAPE}");
    let mut points = vec![cuts[0]];
    for p in cuts.windows(2) {
        let w = p[1] - p[0];
        ensure!(w >= 1e-7, "{SHAPE}");
        // Short elements at all material transitions and corners. Grade the
        // interior towards the requested pitch, retaining the exact end cuts.
        let mut offsets = vec![];
        let mut edge = 0.;
        let mut dx = step / 8.;
        // The large undisturbed parts of the soil block can be several
        // tens of metres across. Keep the fine spacing on both sides and
        // all material cuts. Refinement still bisects every interval.
        let step = if soil && w > 1.5 {
            (w / 16.).clamp(step, 24. * step)
        } else {
            step
        };
        while dx < step && w - 2. * edge >= 3. * dx {
            edge += dx;
            offsets.push(edge);
            dx *= 1.6;
        }
        let count = ((w - 2. * edge) / step.min(dx)).ceil().max(1.) as usize;
        ensure!(
            points.len() + (count + 2 * offsets.len()) * split <= 8192,
            "{LIMIT}"
        );
        let mut add = |end: f64| {
            let from = *points.last().unwrap();
            for i in 1..split {
                points.push(from + (end - from) * (i as f64 / split as f64));
            }
            points.push(end);
        };
        for &offset in &offsets {
            add(p[0] + offset);
        }
        for i in 1..count {
            add(p[0] + edge + (w - 2. * edge) * (i as f64 / count as f64));
        }
        for &offset in offsets.iter().rev() {
            add(p[1] - offset);
        }
        add(p[1]);
    }
    Ok(points)
}

/// All diagonal interfaces in a mitred corner lie on one line. Generate
/// the subdivisions *once* in the longer direction, then project them onto
/// both axes. This also accounts for off-centre edges on adjoining arms.
fn axes(q: &Section, step: f64, split: usize) -> Result<[Vec<f64>; 2]> {
    let cuts = |i: usize| {
        q.regions
            .iter()
            .flat_map(|m| [m.a[i], m.b[i]])
            .chain(q.edges.iter().flat_map(|e| [e.a[i], e.b[i]]))
            .collect::<Vec<_>>()
    };
    let marked = || q.regions.iter().filter(|m| m.below.is_some());
    if !q.regions.iter().any(|m| m.below.is_some()) {
        let soil = q.edges.iter().any(|e| e.side == Side::Soil);
        return Ok([
            graded(cuts(0), step, split, soil)?,
            graded(cuts(1), step, split, soil)?,
        ]);
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for m in marked() {
        for d in 0..2 {
            ensure!(
                m.a[d].is_finite() && m.b[d].is_finite() && m.a[d] < m.b[d],
                "{SHAPE}"
            );
            lo[d] = lo[d].min(m.a[d]);
            hi[d] = hi[d].max(m.b[d]);
        }
    }
    let size = [hi[0] - lo[0], hi[1] - lo[1]];
    let span = size[0].max(size[1]);
    let project = |d: usize, v: f64| (v - lo[d]) * span / size[d];
    for m in marked() {
        let secondary = m.below.as_ref().unwrap();
        ensure!(
            !secondary.id.trim().is_empty()
                && secondary.id.len() <= 256
                && (0.0001..=2000.).contains(&secondary.lambda),
            "{MATERIAL}"
        );
        for v in [m.a, m.b] {
            ensure!(
                (project(0, v[0]) - project(1, v[1])).abs() <= TOL,
                "{SHAPE}"
            );
        }
    }
    let mut common = vec![0., span];
    let mut before = [vec![lo[0]], vec![lo[1]]];
    let mut after = [vec![hi[0]], vec![hi[1]]];
    for d in 0..2 {
        for v in cuts(d) {
            if v < lo[d] - TOL {
                before[d].push(v);
            } else if v > hi[d] + TOL {
                after[d].push(v);
            } else {
                common.push(project(d, v));
            }
        }
    }
    let grid = axis(common, step, split)?;
    let mut out = [vec![], vec![]];
    for d in 0..2 {
        if before[d].len() > 1 {
            out[d] = axis(std::mem::take(&mut before[d]), step, split)?;
            out[d].pop();
        }
        out[d].extend(grid.iter().map(|&v| lo[d] + size[d] * v / span));
        if after[d].len() > 1 {
            out[d].extend(
                axis(std::mem::take(&mut after[d]), step, split)?
                    .into_iter()
                    .skip(1),
            );
        }
        ensure!(
            out[d].len() <= 8192 && out[d].windows(2).all(|p| p[1] - p[0] >= 1e-9),
            "{LIMIT}"
        );
    }
    Ok(out)
}

fn boundary_count(mat: &[u16], width: usize, stop: &Cancel) -> Result<usize> {
    let mut visited = vec![false; mat.len()];
    let first = mat.iter().position(|&id| id != 0).context(MATERIAL)?;
    visited[first] = true;
    let mut stack = vec![first];
    let mut count = 0;
    let mut edges = 0;
    while let Some(k) = stack.pop() {
        count += 1;
        if count % 8192 == 0 {
            stop.check()?;
        }
        for j in [
            k.checked_sub(width),
            (k + width < mat.len()).then_some(k + width),
            (!k.is_multiple_of(width)).then(|| k - 1),
            (!(k + 1).is_multiple_of(width)).then_some(k + 1),
        ] {
            if let Some(i) = j.filter(|&i| mat[i] != 0) {
                if !visited[i] {
                    visited[i] = true;
                    stack.push(i);
                }
            } else {
                edges += 1;
            }
        }
        // Diagonally touching material regions do not share an edge.
        if k + width < mat.len() {
            if !(k + 1).is_multiple_of(width) && mat[k + 1] == 0 && mat[k + width] == 0 {
                ensure!(mat[k + width + 1] == 0, "{SHAPE}");
            }
            if !k.is_multiple_of(width) && mat[k - 1] == 0 && mat[k + width] == 0 {
                ensure!(mat[k + width - 1] == 0, "{SHAPE}");
            }
        }
    }
    ensure!(
        count == mat.iter().filter(|&&id| id != 0).count(),
        "{SHAPE}"
    );
    Ok(edges)
}

impl Mesh {
    pub fn make(q: &Section, step: f64, split: usize, stop: &Cancel) -> Result<Self> {
        ensure!(
            matches!(split, 1 | 2 | 4 | 8) && (0.00005..=0.25).contains(&step),
            "{LIMIT}"
        );
        ensure!(
            (1..=4096).contains(&q.regions.len()) && (3..=8192).contains(&q.edges.len()),
            "{SHAPE}"
        );
        ensure!(
            (-100.0..=100.0).contains(&q.inside_c)
                && (-100.0..=100.0).contains(&q.outside_c)
                && q.inside_c - q.outside_c >= 0.001,
            "{BORDER}"
        );
        ensure!(
            q.soil_c.is_none_or(|t| t.is_finite()
                && (-100.0..q.inside_c).contains(&t)
                && q.edges.iter().any(|e| e.side == Side::Soil)),
            "{BORDER}"
        );
        let [x, y] = axes(q, step, split)?;
        let nx = x.len();
        let ny = y.len();
        let w = nx - 1;
        let h = ny - 1;
        ensure!(nx * ny <= 600_000, "{LIMIT}");
        let mut mat = vec![0u16; w * h];
        for (i, m) in q.regions.iter().enumerate() {
            ensure!(
                !m.id.trim().is_empty()
                    && m.id.len() <= 256
                    && (0.0001..=2000.).contains(&m.lambda),
                "{MATERIAL}"
            );
            let (left, right) = (index(&x, m.a[0])?, index(&x, m.b[0])?);
            let (bottom, top) = (index(&y, m.a[1])?, index(&y, m.b[1])?);
            ensure!(left < right && bottom < top, "{MATERIAL}");
            if m.below.is_some() {
                ensure!(right - left == top - bottom, "{SHAPE}");
            }
            for j in bottom..top {
                for id in &mut mat[j * w + left..j * w + right] {
                    ensure!(*id == 0, "{MATERIAL} · {}", m.id);
                    *id = (i + 1) as u16;
                }
            }
        }
        let count = boundary_count(&mat, w, stop)?;
        let mut edges = Vec::with_capacity(count);
        let mut used = BTreeSet::new();
        let mut interior = false;
        let mut exterior = false;
        for (k, e) in q.edges.iter().enumerate() {
            match e.side {
                Side::Inside => interior = true,
                Side::Outside => exterior = true,
                Side::Soil => {
                    ensure!(
                        (e.r > 0.) == q.soil_c.is_some() && e.a[1] == e.b[1],
                        "{BORDER}"
                    );
                }
                Side::Adiabatic => ensure!(e.r == 0., "{BORDER}"),
            }
            ensure!(e.r == 0. || (1e-6..=100.).contains(&e.r), "{BORDER}");
            let (u, v) = (index(&x, e.a[0])?, index(&y, e.a[1])?);
            let (s, t) = (index(&x, e.b[0])?, index(&y, e.b[1])?);
            ensure!((u == s) ^ (v == t), "{BORDER}");
            let mut add = |a: usize, b: usize, len: f64| -> Result<()> {
                ensure!(used.insert((a, b)), "{BORDER} · {}", k + 1);
                edges.push((k, a, b, len));
                Ok(())
            };
            for i in u.min(s)..u.max(s) {
                let below = v > 0 && mat[(v - 1) * w + i] != 0;
                let above = v < h && mat[v * w + i] != 0;
                ensure!(above ^ below, "{BORDER} · {}", k + 1);
                add(v * nx + i, v * nx + i + 1, x[i + 1] - x[i])?;
            }
            for j in v.min(t)..v.max(t) {
                let left = u > 0 && mat[j * w + u - 1] != 0;
                let right = u < w && mat[j * w + u] != 0;
                ensure!(left ^ right, "{BORDER} · {}", k + 1);
                add(j * nx + u, (j + 1) * nx + u, y[j + 1] - y[j])?;
            }
        }
        ensure!(interior && exterior && edges.len() == count, "{BORDER}");
        Ok(Self { x, y, mat, edges })
    }

    pub fn solve(self, q: &Section, plane: Option<RoofPlane>, stop: &Cancel) -> Result<Field> {
        let Self {
            x,
            y,
            mat,
            mut edges,
        } = self;
        let n = x.len();
        let coords = |i: usize| {
            let at = [x[i % n], y[i / n]];
            plane.map_or(at, |p| p.point(at))
        };
        if plane.is_some() {
            for (_, a, b, len) in &mut edges {
                let [x1, y1] = coords(*a);
                let [x2, y2] = coords(*b);
                *len = section_length(x2 - x1, y2 - y1);
                ensure!(len.is_finite() && *len > 0., "{BORDER}");
            }
        }
        let mut sys = system::System::new(n, y.len());
        let mut elements = 0;
        for (j, ys) in y.windows(2).enumerate() {
            if j % 32 == 0 {
                stop.check()?;
            }
            let dy = ys[1] - ys[0];
            for (i, xs) in x.windows(2).enumerate() {
                let id = mat[j * (n - 1) + i];
                if id == 0 {
                    continue;
                }
                let r = &q.regions[id as usize - 1];
                let (upper, lower) = if let Some(other) = &r.below {
                    let dx = r.b[0] - r.a[0];
                    let dy = r.b[1] - r.a[1];
                    let g = |x: f64, y: f64| (x - r.a[0]) / dx - (y - r.a[1]) / dy;
                    let a = g(xs[0], ys[0]);
                    let d = g(xs[1], ys[1]);
                    if a.abs() < 1e-8 && d.abs() < 1e-8 {
                        (r.lambda, other.lambda)
                    } else if g(xs[0], ys[1]) >= -1e-8 {
                        (other.lambda, other.lambda)
                    } else {
                        ensure!(g(xs[1], ys[0]) <= 1e-8, "{SHAPE}");
                        (r.lambda, r.lambda)
                    }
                } else {
                    (r.lambda, r.lambda)
                };
                let a = j * n + i;
                if plane.is_some() {
                    sys.mapped(a, [a, a + 1, a + n, a + n + 1].map(coords), upper, lower)?;
                } else {
                    sys.triangles(a, xs[1] - xs[0], dy, upper, lower);
                }
                elements += 2;
            }
        }
        let mut prescribed = false;
        let air = |side: Side| match side {
            Side::Inside => Some(q.inside_c),
            Side::Outside => Some(q.outside_c),
            Side::Soil => q.soil_c,
            Side::Adiabatic => None,
        };
        for &(k, a, b, len) in &edges {
            let e = q.edges[k];
            let Some(t) = air(e.side) else {
                continue;
            };
            if e.r == 0. {
                prescribed = true;
                sys.fix(a, t);
                sys.fix(b, t);
            } else {
                sys.film(a, b, len / e.r, t);
            }
        }
        let (c, nodes, iterations, residual) = sys.solve(stop)?;
        let mut min_c = f64::INFINITY;
        let mut at = [0.; 2];
        let mut hot = 0.;
        let mut cold = 0.;
        let mut ground = 0.;
        for &(k, a, b, len) in &edges {
            let e = q.edges[k];
            if e.side == Side::Inside {
                for i in [a, b] {
                    if c[i] < min_c {
                        min_c = c[i];
                        at = coords(i);
                    }
                }
            }
            let Some(t) = air(e.side).filter(|_| !prescribed) else {
                continue;
            };
            let diff = t - 0.5 * (c[a] + c[b]);
            if e.side == Side::Inside {
                hot += diff * len / e.r;
            } else {
                cold -= diff * len / e.r;
                if e.side == Side::Soil {
                    ground -= diff * len / e.r;
                }
            }
        }
        let dt = q.inside_c - q.outside_c;
        let flux = if prescribed {
            None
        } else {
            ensure!(
                hot.is_finite() && hot > 0. && cold.is_finite() && cold > 0.,
                "{BORDER}"
            );
            let avg = (cold + hot) * 0.5;
            Some(Flux {
                in_w_m: hot,
                out_w_m: cold,
                soil_w_m: q.soil_c.map(|_| ground),
                imbalance: (hot - cold).abs() / avg,
                l2d_w_mk: avg / dt,
            })
        };
        let surface = Surface {
            c: min_c,
            at,
            factor: (min_c - q.outside_c) / dt,
        };
        let summary = Summary {
            nodes,
            elements,
            iterations,
            residual,
            surface,
            flux,
        };
        Ok(Field {
            summary,
            x,
            y,
            c,
            material: mat,
            plane,
        })
    }
}
