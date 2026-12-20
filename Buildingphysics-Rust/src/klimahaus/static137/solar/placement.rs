use super::*;
mod extension;
pub use extension::Extension;

pub fn geometry(inv: &Envelope, ground: usize) -> Option<Roof> {
    let ext = inv.exterior.as_ref()?;
    let (&floor, top) = ext.bands.last_key_value()?;
    let mut ridges = Vec::new();
    for plane in ext.roofs.values().filter(|v| v.floor == floor) {
        let s = &plane.slope;
        if s.pitch_deg.abs() < 1e-8 {
            continue;
        }
        let r = Ridge {
            normal: s.normal,
            ridge: s.ridge,
            tilt: s.pitch_deg,
        };
        if !ridges.iter().any(|a: &Ridge| {
            let d = DVec2::from_array(a.normal).dot(DVec2::from_array(r.normal));
            (d.abs() - 1.).abs() < 1e-10
                && (a.ridge - r.ridge * d.signum()).abs() < 1e-6
                && (a.tilt - r.tilt).abs() < 1e-7
        }) {
            ridges.push(r)
        }
    }
    let footprint = projection::area(ext.bands.range(ground..).flat_map(|(_, b)| b.outer.iter()));
    Some(Roof {
        floor,
        rings: top.outer.clone(),
        ridges,
        footprint,
        north: inv.north_deg.filter(|_| !inv.north_assumed),
        dormers: inv
            .dormers
            .iter()
            .filter(|d| d.floor == floor)
            .map(|d| d.entry.points.clone())
            .collect(),
    })
}
pub(in crate::klimahaus) fn derive(
    inv: &Envelope,
    ground: usize,
    s: &Settings,
) -> Result<Option<Layout>> {
    let q = &s.solar;
    q.validate()?;
    if !q.projected && q.arrays.is_empty() {
        return Ok(None);
    }
    ensure!(
        !s.envelope_manual,
        "Solar · Modellhülle / Involucro del modello"
    );
    let roof = geometry(inv, ground)
        .context("Solar · Außenmaße fehlen / Mancano le dimensioni esterne")?;
    let layout = arrange(&roof, q)?;
    for (addr, v) in q.inputs(layout.footprint)? {
        if let Some(given) = s.fields.get(&format!("{SOLAR}!{addr}")) {
            ensure!(
                given.value().same(&v.value(), 1e-8, 1e-10),
                "Solar · Abweichende Eingabe / Valore diverso · {addr}"
            );
        }
    }
    Ok(Some(layout))
}

#[derive(Copy, Clone)]
struct Grid {
    along: DVec2,
    across: DVec2,
    width: f64,
    length: f64,
    dx: f64,
    dy: f64,
    overall: DVec2,
}
impl Grid {
    fn new(a: &Array, angle: f64, pitched: bool) -> Self {
        let (x, y) = angle.to_radians().sin_cos();
        let scale = a.tilt.to_radians().cos();
        let width = a.width;
        let length = a.length * scale;
        let dx = width + a.gap_x;
        let dy = length + a.gap_y * if pitched { scale } else { 1. };
        let overall = DVec2::new(
            width + dx * (a.columns as f64 - 1.),
            length + dy * (a.rows as f64 - 1.),
        );
        Self {
            along: DVec2::new(x, y),
            across: DVec2::new(-y, x),
            width,
            length,
            dx,
            dy,
            overall,
        }
    }
    fn rectangle(&self, center: DVec2, size: DVec2) -> Vec<Pt> {
        let a = self.across * size.x * 0.5;
        let b = self.along * size.y * 0.5;
        [
            center - a - b,
            center - a + b,
            center + a + b,
            center + a - b,
        ]
        .into_iter()
        .map(Pt::from)
        .collect()
    }
}
impl Field {
    /// Plan coordinates of the individual modules, row-major from the ridge.
    pub fn modules(&self, pitched: bool) -> Vec<Vec<Pt>> {
        let a = &self.module;
        let grid = Grid::new(a, self.plan_deg, pitched);
        let mut out = Vec::with_capacity(self.count);
        for i in 0..a.rows {
            for j in 0..a.columns {
                let pos = self.center.v()
                    + grid.across * grid.dx * (j as f64 - (a.columns as f64 - 1.) * 0.5)
                    + grid.along * grid.dy * (i as f64 - (a.rows as f64 - 1.) * 0.5);
                out.push(grid.rectangle(pos, DVec2::new(grid.width, grid.length)));
            }
        }
        out
    }
}
/// C.3 covers installation geometry. Documentation, site eligibility
/// and technical limitations are assessed separately.
pub(super) fn installation(a: &Array, pitched: bool) -> Outcome {
    use Outcome::{Failed, Met, Missing};
    let result = if pitched {
        a.flush
    } else {
        let dz = a.length * a.tilt.to_radians().sin();
        if a.highest_m.is_some_and(|h| h + 1e-9 < dz)
            || a.middle_m.is_some_and(|h| h + 1e-9 < dz / 2.)
            || a.highest_m
                .zip(a.middle_m)
                .is_some_and(|(h, m)| (h - m - dz / 2.).abs() > 0.01)
        {
            return Failed;
        }
        match a.parapet {
            Some(true) => a.parapet_m.zip(a.middle_m).map(|(p, y)| p > 0. && y <= p),
            Some(false) => a.highest_m.map(|h| h <= 0.30),
            None => None,
        }
    };
    match result {
        Some(true) => Met,
        Some(false) => Failed,
        None => Missing,
    }
}
impl Roof {
    pub fn pitched(&self) -> bool {
        !self.ridges.is_empty()
    }
    pub fn directions(&self) -> Vec<(f64, f64)> {
        let Some(north) = self.north else {
            return vec![];
        };
        if self.ridges.len() != 1 {
            return vec![];
        }
        let r = &self.ridges[0];
        let normal = DVec2::from_array(r.normal);
        let angle = normal.x.atan2(normal.y).to_degrees();
        [angle, angle + 180.]
            .into_iter()
            .map(|d| ((d - north).rem_euclid(360.) - 180., r.tilt.abs()))
            .collect()
    }
    fn slope(&self, a: &Array, dir: DVec2) -> Result<Option<(DVec2, f64)>> {
        let Some(r) = self.ridges.first() else {
            return Ok(None);
        };
        let n = DVec2::from_array(r.normal);
        let d = n.dot(dir);
        ensure!(
            self.ridges.len() == 1
                && (d.abs() - 1.).abs() <= 1e-10
                && (r.tilt.abs() - a.tilt).abs() < 1e-6,
            "{} · Ausrichtung und Neigung der Dachfläche / Orientamento e inclinazione della falda",
            a.kind.code()
        );
        let sign = (d * r.tilt).signum();
        Ok(Some((n * sign, r.ridge * sign)))
    }
}
fn intervals(d: f64) -> usize {
    if d < 1e-8 {
        0
    } else {
        (d / 0.1).ceil().clamp(1., 128.) as usize
    }
}
fn place(
    roof: &Roof,
    previous: &[Field],
    a: &Array,
    setback: f64,
    index: usize,
    budget: &mut usize,
) -> Result<Field> {
    let id = format!("{}-{:02}", a.kind.code(), index + 1);
    let north = roof
        .north
        .context("Solar · Nordrichtung prüfen / Verificare il nord")?;
    let angle = (a.azimuth + 180. + north).rem_euclid(360.);
    let grid = Grid::new(a, angle, roof.pitched());
    let slope = roof.slope(a, grid.along)?;
    let size = grid.overall + DVec2::splat(2. * setback);
    let half = (grid.across.abs() * size.x + grid.along.abs() * size.y) * 0.5;
    let holes: Vec<_> = roof
        .rings
        .iter()
        .filter(|p| projection::signed(p) < 0.)
        .chain(&roof.dormers)
        .collect();
    for ring in roof.rings.iter().filter(|p| projection::signed(p) > 0.) {
        let lo = ring
            .iter()
            .map(|p| p.v())
            .fold(DVec2::splat(f64::INFINITY), DVec2::min)
            + half;
        let hi = ring
            .iter()
            .map(|p| p.v())
            .fold(DVec2::splat(f64::NEG_INFINITY), DVec2::max)
            - half;
        if (hi - lo).min_element() < -1e-8 {
            continue;
        }
        let [nx, ny] = if a.center.is_some() {
            [0, 0]
        } else {
            [intervals(hi.x - lo.x), intervals(hi.y - lo.y)]
        };
        for iy in 0..=ny {
            for ix in 0..=nx {
                let f = DVec2::new(ix as f64 / nx.max(1) as f64, iy as f64 / ny.max(1) as f64);
                let center = a.center.map_or(lo + (hi - lo) * f, Pt::v);
                let boundary = grid.rectangle(center, size);
                if slope.is_some_and(|(n, r)| boundary.iter().any(|p| n.dot(p.v()) < r - 1e-8)) {
                    continue;
                }
                *budget = budget
                    .checked_sub(
                        ring.len()
                            + holes.iter().map(|p| p.len()).sum::<usize>()
                            + 4 * previous.len(),
                    )
                    .context(
                        "Solar · Mittelpunkt explizit setzen / Indicare il centro del campo",
                    )?;
                if !polygon::contained(&boundary, ring)
                    || holes.iter().any(|v| polygon::overlap(&boundary, v))
                {
                    continue;
                }
                let points = grid.rectangle(center, grid.overall);
                if previous
                    .iter()
                    .any(|p| polygon::overlap(&points, &p.points))
                {
                    continue;
                }
                return Ok(Field {
                    id,
                    index,
                    kind: a.kind,
                    center: center.into(),
                    plan_deg: angle,
                    module: a.clone(),
                    projected_m2: a.width * a.length * a.count() as f64 * a.tilt.to_radians().cos(),
                    surface: a.surface(),
                    count: a.count(),
                    kw: a.kw(),
                    installation: installation(a, roof.pitched()),
                    points,
                });
            }
        }
    }
    bail!(
        "{id} · Freie Dachfläche, First, Gauben und Abstände prüfen. Mittelpunkt bei Bedarf setzen. / Verificare tetto, colmo, abbaini e distanze. Indicare il centro se necessario."
    )
}

pub fn arrange(roof: &Roof, q: &Survey) -> Result<Layout> {
    q.validate()?;
    let footprint = if q.projected {
        Some(
            roof.footprint
                .context("Solar · Gebäudeprojektion / Proiezione edificio")?,
        )
    } else {
        None
    };
    ensure!(
        q.arrays.is_empty()
            || if roof.pitched() {
                q.flat != Some(true)
            } else {
                q.flat == Some(true)
            },
        "Solar · Dachform bestätigen / Confermare la forma del tetto"
    );
    let mut fields = Vec::new();
    let mut budget = 8_000_000;
    // Reserve explicitly positioned groups before searching free rectangles.
    for (i, a) in q
        .arrays
        .iter()
        .enumerate()
        .filter(|(_, a)| a.center.is_some())
        .chain(
            q.arrays
                .iter()
                .enumerate()
                .filter(|(_, a)| a.center.is_none()),
        )
    {
        fields.push(place(roof, &fields, a, q.setback, i, &mut budget)?);
    }
    fields.sort_by_key(|p| p.index);
    Ok(Layout {
        roof: roof.clone(),
        footprint,
        fields,
    })
}
