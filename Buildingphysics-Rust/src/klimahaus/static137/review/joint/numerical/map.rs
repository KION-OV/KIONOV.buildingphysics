//! Same scalar field in the interactive preview and the working PDF.
//! Surface markers refer to the unrounded solution, not to raster colours.
use super::*;

pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 400;
const PAD: f64 = 17.;

#[derive(Debug)]
pub struct Map {
    pub rgb: Vec<u8>,
    x: f64,
    y: f64,
    scale: f64,
}

pub fn colour(t: f64) -> [u8; 3] {
    const RAMP: [[u8; 3]; 7] = [
        [23, 54, 102],
        [24, 96, 152],
        [23, 153, 187],
        [100, 200, 193],
        [246, 224, 132],
        [244, 146, 69],
        [186, 53, 43],
    ];
    let f = t.clamp(0., 1.) * 6.;
    let i = (f.floor() as usize).min(5);
    std::array::from_fn(|c| {
        let v = RAMP[i][c] as f64;
        (v + (RAMP[i + 1][c] as f64 - v) * (f - i as f64)).round() as u8
    })
}

impl Map {
    pub fn to_point(&self, u: f64, v: f64) -> Point {
        [self.x + u / self.scale, self.y - v / self.scale]
    }
    fn pixel(&self, p: Point) -> [i32; 2] {
        [
            ((p[0] - self.x) * self.scale).round() as i32,
            ((self.y - p[1]) * self.scale).round() as i32,
        ]
    }
    fn line(&mut self, a: Point, b: Point) {
        let [x, y] = self.pixel(a);
        let [u, v] = self.pixel(b);
        // Thin continuous line along the true interface, including a
        // diagonal mitre. Clip strokes when showing a frame close-up.
        let steps = (x - u).abs().max((y - v).abs()).max(1);
        for at in 0..=steps {
            let f = at as f64 / steps as f64;
            let i = x + ((u - x) as f64 * f).round() as i32;
            let j = y + ((v - y) as f64 * f).round() as i32;
            if !(0..WIDTH as i32).contains(&i) || !(0..HEIGHT as i32).contains(&j) {
                continue;
            }
            let k = 3 * (j as usize * WIDTH + i as usize);
            for (s, n) in self.rgb[k..k + 3].iter_mut().zip([16, 35, 52]) {
                *s = ((*s as u16 * 3 + n * 2) / 5) as u8;
            }
        }
    }

    pub fn render(q: &Model, t: &fem::Field) -> Self {
        Self::draw(q, t, true)
    }
    pub fn overview(q: &Model, t: &fem::Field) -> Self {
        Self::draw(q, t, false)
    }
    fn draw(q: &Model, t: &fem::Field, crop: bool) -> Self {
        let mut x1 = t.x[0];
        let mut x2 = t.x[t.x.len() - 1];
        let mut y1 = t.y[0];
        let mut y2 = t.y[t.y.len() - 1];
        if let Some(roof) = &q.roof {
            let mut corners = roof.edges.iter().flatten();
            if let Some(&[x, y]) = corners.next() {
                [x1, y1, x2, y2] = [x, y, x, y];
                for [u, v] in corners {
                    x1 = x1.min(*u);
                    y1 = y1.min(*v);
                    x2 = x2.max(*u);
                    y2 = y2.max(*v);
                }
            }
        }
        // The entire adiabatic cut is part of the solution. Only the display
        // is cropped, keeping both the reveal and the global minimum in view.
        if crop && let Some(base) = &q.soil {
            // The soil extends well beyond the building. Frame the junction,
            // keeping both the buried rim and the coldest indoor node visible.
            let [u, v] = t.summary.surface.at;
            let left = base
                .joint
                .rim
                .filter(|_| !base.joint.spec.continuous)
                .map_or(0., |p| p.width_m);
            let below = base.joint.drop_m() + base.joint.rim.map_or(0., |p| p.depth_m);
            x1 = x1.max(-left - 0.31);
            x2 = x2.min((base.wall_m + 0.53).max(u + 0.06));
            y1 = y1.max(-below.max(base.slab_m) - 0.07);
            y2 = y2.min(0.42_f64.max(v + 0.07));
        } else if crop && q.mount.is_some() {
            let extent = ((x2 - x1) * 0.46).clamp(0.10, 0.40);
            let low = t.summary.surface.at[1];
            if q.form == Form::Sill {
                y1 = y1.max((-extent).min(low));
            } else {
                y2 = y2.min(extent.max(low));
            }
        }
        let scale =
            ((WIDTH as f64 - 2. * PAD) / (x2 - x1)).min((HEIGHT as f64 - 2. * PAD) / (y2 - y1));
        let x = (x1 + x2 - WIDTH as f64 / scale) / 2.;
        let y = (y1 + y2 + HEIGHT as f64 / scale) / 2.;
        let mut map = Self {
            rgb: Vec::with_capacity(WIDTH * HEIGHT * 3),
            x,
            y,
            scale,
        };
        let outside = q.surface.outside_c;
        let dt = q.surface.inside_c - outside;
        let mut previous = [None; WIDTH];
        for j in 0..HEIGHT {
            let mut last = None;
            for (i, above) in previous.iter_mut().enumerate() {
                let p = map.to_point(i as f64 + 0.5, j as f64 + 0.5);
                let mut rgb = [244, 247, 250];
                if let Some(c) = t.sample(p) {
                    let fraction = (c - outside) / dt;
                    rgb = colour(fraction);
                    let band = (fraction * 10.).floor() as i32;
                    if [*above, last].iter().any(|b| b.is_some_and(|v| v != band)) {
                        rgb = rgb.map(|shade| ((shade as u16 * 2 + 255) / 3) as u8);
                    }
                    last = Some(band);
                } else {
                    last = None;
                }
                *above = last;
                map.rgb.extend(rgb);
            }
        }
        if let Some(roof) = &q.roof {
            for layer in &roof.materials {
                let v = layer.vertices;
                for i in 0..4 {
                    map.line(v[i], v[(i + 1) % 4]);
                }
            }
        } else if !q.interfaces.is_empty() {
            for [a, b] in &q.interfaces {
                map.line(*a, *b);
            }
            for edge in &q.surface.edges {
                map.line(edge.a, edge.b);
            }
        } else {
            for r in &q.surface.regions {
                let (a, b) = (r.a, r.b);
                map.line(a, [a[0], b[1]]);
                map.line(a, [b[0], a[1]]);
                map.line(b, [a[0], b[1]]);
                map.line(b, [b[0], a[1]]);
            }
        }
        let [x, y] = map.pixel(t.summary.surface.at);
        for j in -9i32..=9 {
            for i in -9i32..=9 {
                let d = i * i + j * j;
                if d > 81
                    || !(0..HEIGHT as i32).contains(&(y + j))
                    || !(0..WIDTH as i32).contains(&(x + i))
                {
                    continue;
                }
                let color = match d {
                    0..=7 | 33..=55 => [13, 30, 51],
                    _ => [255, 255, 255],
                };
                let k = 3 * ((y + j) as usize * WIDTH + (x + i) as usize);
                map.rgb[k..k + 3].copy_from_slice(&color);
            }
        }
        map
    }
}
