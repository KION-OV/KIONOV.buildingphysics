//! Candidate rectangles for an extension of an existing rooftop PV array.
//! Every proposal goes through the same placement checks as a manual draft.
//! In particular, a failed search says nothing about the maximum usable area.
use super::super::balance::same;
use super::*;

#[derive(Clone, Debug)]
pub struct Extension {
    pub survey: Survey,
    pub first: usize,
    pub added: usize,
    pub turned: usize,
    pub kw: f64,
    pub required: f64,
}

impl Balance {
    /// Use the selected roof module. Do not treat different credits or
    /// exemptions as power that can be supplied by another roof field.
    pub fn extension_count(&self, q: &Survey, limit: usize, module: usize) -> Option<usize> {
        q.validate().ok()?;
        let target = self.limits.get(limit)?;
        let installed = self.cell("G42")?;
        let source = q.arrays.get(module)?;
        let w = source.peak_w?;
        let layout = self.layout.as_ref()?;
        if source.kind != Kind::Pv
            || !self.pv
            || !self.matches_kw()
            || !w.is_finite()
            || w <= 0.
            || !installed.is_finite()
            || installed <= 0.
            || !q.projected
            || target.exception
            || target.joint
            || target.outcome != Outcome::Failed
            || self.parking.is_some()
            || !same(target.peak, Some(installed))
            || !same(layout.footprint, target.area)
            || layout.fields.len() != q.arrays.len()
            || layout
                .fields
                .iter()
                .zip(&q.arrays)
                .any(|(f, a)| f.module != *a)
            || layout.fields.get(module)?.installation != Outcome::Met
            || q.arrays.len() >= 40
        {
            return None;
        }
        let kw = q
            .arrays
            .iter()
            .filter(|a| a.kind == Kind::Pv)
            .filter_map(Array::kw)
            .sum::<f64>();
        if !same(Some(kw), Some(installed)) || kw >= target.required? {
            return None;
        }
        let capacity = 1200usize.checked_sub(q.arrays.iter().map(Array::count).sum())?;
        let required = target.required?;
        (1..=capacity).find(|n| kw + (*n as f64) * w / 1000. >= required)
    }

    pub fn extend(
        &self,
        q: &Survey,
        limit: usize,
        module: usize,
        rotate: bool,
    ) -> Result<Extension> {
        q.validate()?;
        let added = self.extension_count(q, limit, module).context(
            "PV · Mindestleistung und Dachbelegung prüfen / Verificare minimo e disposizione",
        )?;
        let required = self.limits[limit].required.context("kWp")?;
        let original = self.layout.as_ref().context("PV")?;
        let roof = &original.roof;
        let mut next = q.clone();
        let mut fields = original.fields.clone();
        let first = fields.len();
        let mut left = added;
        let mut turned = 0;
        let mut budget = 8_000_000;
        while left > 0 {
            ensure!(
                fields.len() < 40,
                "PV · Maximal 40 Felder / Massimo 40 campi"
            );
            let (field,rotated)=locate(roof,&fields,&q.arrays[module],left,q.setback,rotate,&mut budget)
                .context("PV · Keine passende Ergänzung gefunden. Anordnung und Abstände prüfen. / Nessuna aggiunta trovata. Verificare disposizione e distanze.")?;
            if rotated {
                turned += field.count;
            }
            left -= field.count;
            next.arrays.push(field.module.clone());
            fields.push(field);
        }
        next.confirmed = false;
        let layout = arrange(roof, &next)?;
        ensure!(
            layout.fields == fields,
            "PV · Ursprüngliche Positionen prüfen / Verificare le posizioni iniziali"
        );
        let kw = next
            .inputs(layout.footprint)?
            .into_iter()
            .find(|(k, _)| *k == "G42")
            .and_then(|(_, v)| v.number())
            .context("G42")?;
        ensure!(kw >= required, "PV · Mindestleistung / Potenza minima");
        Ok(Extension {
            survey: next,
            first,
            added,
            turned,
            kw,
            required,
        })
    }
}

// Candidate centers are combinations of projected edge coordinates. This
// also finds strips that lie between two samples of the regular roof grid.
fn coordinates(
    roof: &Roof,
    previous: &[Field],
    axis: DVec2,
    half: f64,
    setback: f64,
    gap: f64,
) -> Vec<f64> {
    let points = roof.rings.iter().flatten().map(|p| p.v().dot(axis));
    let lo = points.clone().fold(f64::INFINITY, f64::min) + half + setback;
    let hi = points.clone().fold(f64::NEG_INFINITY, f64::max) - half - setback;
    if lo > hi + 1e-8 {
        return vec![];
    }
    // Stay clear of contacts within the geometry kernel's tolerance.
    const EPS: f64 = 1e-6;
    let mut list = vec![lo, hi, (lo + hi) * 0.5];
    let mut edge = |x: f64, margin: f64| {
        for v in [x - half - margin, x + half + margin] {
            if v >= lo - 1e-8 && v <= hi + 1e-8 {
                list.push(v);
            }
        }
    };
    for p in roof.rings.iter().chain(&roof.dormers).flatten() {
        edge(p.v().dot(axis), setback + EPS);
    }
    for ridge in &roof.ridges {
        let d = DVec2::from_array(ridge.normal).dot(axis);
        if (d.abs() - 1.).abs() < 1e-8 {
            edge(ridge.ridge * d, setback + EPS);
        }
    }
    for p in previous.iter().flat_map(|f| &f.points) {
        edge(p.v().dot(axis), gap + EPS);
    }
    list.sort_by(f64::total_cmp);
    list.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    list
}

fn locate(
    roof: &Roof,
    previous: &[Field],
    module: &Array,
    left: usize,
    setback: f64,
    rotate: bool,
    budget: &mut usize,
) -> Option<(Field, bool)> {
    let angle = (module.azimuth + 180. + roof.north?).rem_euclid(360.);
    let mut shapes = Vec::new();
    for columns in 1..=left {
        for rows in 1..=left / columns {
            shapes.push((columns, rows, false));
            if rotate && roof.pitched() && (module.width - module.length).abs() > 1e-8 {
                shapes.push((columns, rows, true));
            }
        }
    }
    // Place large groups first, with the original mounting orientation on ties.
    shapes.sort_by_key(|&(x, y, t)| (std::cmp::Reverse(x * y), t, x.abs_diff(y), y));
    let cost = roof
        .rings
        .iter()
        .chain(&roof.dormers)
        .map(Vec::len)
        .sum::<usize>()
        + 4 * previous.len()
        + 1;
    for (columns, rows, turned) in shapes {
        *budget = budget.checked_sub(cost)?;
        let mut a = module.clone();
        a.rows = rows as u16;
        a.columns = columns as u16;
        if turned {
            std::mem::swap(&mut a.width, &mut a.length);
        }
        let g = Grid::new(&a, angle, roof.pitched());
        let gap = DVec2::new(g.dx - g.width, g.dy - g.length);
        let x = coordinates(roof, previous, g.across, g.overall.x * 0.5, setback, gap.x);
        let y = coordinates(roof, previous, g.along, g.overall.y * 0.5, setback, gap.y);
        for u in &y {
            for v in &x {
                *budget = budget.checked_sub(cost)?;
                let center = g.across * *v + g.along * *u;
                let clearance = g.rectangle(center, g.overall + gap * 2.);
                if previous
                    .iter()
                    .any(|old| polygon::overlap(&clearance, &old.points))
                {
                    continue;
                }
                a.center = Some(center.into());
                if let Ok(f) = place(roof, previous, &a, setback, previous.len(), budget) {
                    return Some((f, turned));
                }
            }
        }
    }
    None
}
