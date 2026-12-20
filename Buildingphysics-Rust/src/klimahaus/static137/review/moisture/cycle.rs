//! Monthly steady diffusion through a one-dimensional path, outside first.
//! Condensation planes are contacts of the vapour-pressure line with the
//! saturation envelope, not every node overrun by the unconstrained line.
use super::*;
const DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const DELTA: f64 = 2.0e-10; // water vapour permeability of air [kg/(m s Pa)]
const EPS: f64 = 1e-8; // g/m²
pub fn saturation(t: f64) -> f64 {
    let (a, b) = if t < 0. {
        (21.875, 265.5)
    } else {
        (17.269, 237.3)
    };
    610.5 * (a * t / (b + t)).exp()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Climate {
    pub te: f64,
    pub ti: f64,
    pub rh_e: f64,
    pub rh_i: f64,
}
impl Climate {
    pub fn valid(self) -> bool {
        (-80.0..=70.).contains(&self.te)
            && (-50.0..=70.).contains(&self.ti)
            && (0.0..=100.).contains(&self.rh_e)
            && (0.0..=100.).contains(&self.rh_i)
    }
    fn outside(self) -> f64 {
        saturation(self.te) * self.rh_e / 100.
    }
    fn inside(self) -> f64 {
        saturation(self.ti) * self.rh_i / 100.
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub material: String,
    pub mm: f64,
    pub lambda: f64,
    pub mu: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub layer: usize,
    pub mm: f64,
    pub sd: f64,
    pub r: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Section {
    pub fraction: f64,
    pub rsi: f64,
    pub rse: f64,
    pub layers: Vec<Layer>,
    pub nodes: Vec<Node>,
}
impl Section {
    pub fn new(fraction: f64, rsi: f64, rse: f64, layers: Vec<Layer>) -> Option<Self> {
        if !(0.0..=2.).contains(&rsi) || !(0.0..=2.).contains(&rse) || layers.is_empty() {
            return None;
        }
        let mut nodes = vec![Node {
            layer: 0,
            mm: 0.,
            sd: 0.,
            r: rse,
        }];
        let (mut depth, mut sd, mut r) = (0., 0., rse);
        for (i, p) in layers.iter().enumerate() {
            let d = p.mm * 0.001;
            let dr = d / p.lambda;
            let ds = d * p.mu;
            if !dr.is_finite() || !ds.is_finite() || dr <= 0. || ds <= 0. || d <= 0. {
                return None;
            }
            let n = (dr / 0.25 - 1e-10).ceil().max(1.);
            if n > 512. || n as usize + nodes.len() > 513 {
                return None;
            }
            for k in 1..=n as usize {
                let x = k as f64 / n;
                let here = sd + x * ds;
                if here <= nodes.last()?.sd || !here.is_finite() {
                    return None;
                }
                nodes.push(Node {
                    layer: i + 1,
                    mm: depth + x * p.mm,
                    sd: here,
                    r: r + x * dr,
                });
            }
            sd += ds;
            r += dr;
            depth += p.mm;
        }
        Some(Self {
            fraction,
            rsi,
            rse,
            layers,
            nodes,
        })
    }
    pub fn plane(&self, i: usize, l: Lang) -> String {
        let material = |n: usize| {
            let name = &self.layers[n].name;
            name.split_once(" / ").map_or(name.as_str(), |v| l.pair(v))
        };
        let node = &self.nodes[i];
        let k = node.layer;
        if k == 0 {
            return l.t("Außenseite", "Esterno").into();
        }
        let mut label = format!("{k} · {}", material(k - 1));
        if self.nodes.get(i + 1).is_some_and(|v| v.layer > k) {
            label.push_str(&format!("  /  {} · {}", k + 1, material(k)));
        }
        label
    }
    pub fn resistance(&self) -> f64 {
        self.nodes.last().map_or(0., |p| p.r) + self.rsi
    }
    /// One calendar month starting dry. Unlike Year::run there is no carry-over.
    pub fn dry_month(&self, month: usize, climate: Climate) -> Option<Month> {
        if !(1..=12).contains(&month) || !climate.valid() || self.nodes.len() < 2 {
            return None;
        }
        let q = self.flux(month - 1, climate, &vec![0.; self.nodes.len()]);
        let total = q.delta.iter().sum();
        Some(Month {
            month,
            boundary: climate,
            temperature: q.temperature,
            pressure: q.pressure,
            stores: q.delta,
            condensed: total,
            evaporated: 0.,
            total,
            inside_surface: q.inside_surface,
            outside_surface: q.outside_surface,
        })
    }
    fn temperatures(&self, climate: Climate) -> Vec<f64> {
        let flux = (climate.ti - climate.te) / self.resistance();
        self.nodes.iter().map(|p| climate.te + flux * p.r).collect()
    }
    fn flux(&self, month: usize, climate: Climate, stored: &[f64]) -> Flux {
        let temps = self.temperatures(climate);
        let mut p: Vec<_> = temps.iter().map(|&t| saturation(t)).collect();
        let last = p.len() - 1;
        let outside_surface = climate.outside() > p[0] + 1e-7;
        let inside_surface = climate.inside() > p[last] + 1e-7;
        p[0] = climate.outside();
        p[last] = climate.inside();
        let x = |i: usize| self.nodes[i].sd;
        // The lower convex chain between two wet planes is the largest
        // convex profile that nowhere exceeds saturation. Wet planes stay
        // saturated even when their net flux reverses during evaporation.
        let mut active = Vec::with_capacity(p.len());
        for i in 0..=last {
            while active.len() >= 2 {
                let b = active[active.len() - 1];
                let a = active[active.len() - 2];
                if stored[b] > EPS || (p[b] - p[a]) * (x(i) - x(b)) < (p[i] - p[b]) * (x(b) - x(a))
                {
                    break;
                }
                active.pop();
            }
            active.push(i);
        }
        let mut delta = vec![0.; p.len()];
        let scale = DELTA * 86400. * f64::from(DAYS[month]) * 1000.;
        let slope = |a: usize, b: usize| (p[b] - p[a]) / (x(b) - x(a));
        for w in active.windows(3) {
            let i = w[1];
            let diff = (slope(i, w[2]) - slope(w[0], i)) * scale;
            delta[i] = if diff.abs() < EPS {
                0.
            } else {
                diff.max(-stored[i])
            };
        }
        for w in active.windows(2) {
            let (a, b) = (w[0], w[1]);
            let m = (p[b] - p[a]) / (x(b) - x(a));
            for i in a + 1..b {
                p[i] = p[a] + m * (x(i) - x(a))
            }
        }
        Flux {
            temperature: temps,
            pressure: p,
            delta,
            inside_surface,
            outside_surface,
        }
    }
}
struct Flux {
    temperature: Vec<f64>,
    pressure: Vec<f64>,
    delta: Vec<f64>,
    inside_surface: bool,
    outside_surface: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Month {
    pub month: usize,
    pub boundary: Climate,
    pub temperature: Vec<f64>,
    pub pressure: Vec<f64>,
    pub stores: Vec<f64>,
    pub condensed: f64,
    pub evaporated: f64,
    pub total: f64,
    pub inside_surface: bool,
    pub outside_surface: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Year {
    pub section: Section,
    pub months: Vec<Month>,
    pub peak: f64,
    pub peak_month: usize,
    pub remaining: f64,
    pub continuous: bool,
}
impl Year {
    pub fn dry(&self) -> bool {
        !self.continuous && self.remaining <= EPS
    }
    pub fn within(&self, limit: f64) -> bool {
        self.peak < limit && self.dry()
    }
    pub fn run(section: Section, climate: &[Climate; 12]) -> Self {
        let mut stores = vec![0.; section.nodes.len()];
        let mut risk = [false; 12];
        for i in 0..12 {
            risk[i] = section
                .flux(i, climate[i], &stores)
                .delta
                .iter()
                .any(|&v| v > EPS);
        }
        // Begin at the onset of a condensation season. If January is
        // already wet, step backwards through December to the last dry month.
        let all = risk.into_iter().all(|v| v);
        let mut first = 0;
        if risk[0] && !all {
            while risk[(first + 11) % 12] {
                first = (first + 11) % 12
            }
        } else if !risk[0] {
            first = risk.into_iter().position(|v| v).unwrap_or(0)
        }
        let mut months = Vec::with_capacity(12);
        let (mut peak, mut peak_month) = (0., 0);
        let mut total = 0.;
        for offset in 0..12 {
            let i = (first + offset) % 12;
            let q = section.flux(i, climate[i], &stores);
            let mut condensed = 0.;
            let mut evaporated = 0.;
            for (s, v) in stores.iter_mut().zip(q.delta) {
                condensed += v.max(0.);
                evaporated += (-v).max(0.);
                *s = (*s + v).max(0.);
            }
            total = stores.iter().sum::<f64>();
            if total > peak {
                peak = total;
                peak_month = i + 1
            }
            months.push(Month {
                month: i + 1,
                boundary: climate[i],
                temperature: q.temperature,
                pressure: q.pressure,
                stores: stores.clone(),
                condensed,
                evaporated,
                total,
                inside_surface: q.inside_surface,
                outside_surface: q.outside_surface,
            });
        }
        Self {
            section,
            months,
            peak,
            peak_month,
            remaining: total,
            continuous: all,
        }
    }
}

#[cfg(test)]
mod glaser_tests {
    use super::*;
    fn layer(mu: f64) -> Layer {
        Layer {
            name: "Test".into(),
            material: String::new(),
            mm: 100.,
            lambda: 0.5,
            mu,
        }
    }
    #[test]
    fn dry_profile_is_linear_in_sd_not_depth() {
        let s = Section::new(1., 0., 0., vec![layer(10.), layer(30.)]).unwrap();
        let c = Climate {
            te: 20.,
            ti: 20.,
            rh_e: 20.,
            rh_i: 60.,
        };
        let m = s.dry_month(1, c).unwrap();
        assert_eq!(m.total, 0.);
        assert!((m.pressure[1] - 0.3 * saturation(20.)).abs() < 1e-8);
        assert!(s.dry_month(0, c).is_none() && s.dry_month(13, c).is_none());
        assert!(s.dry_month(1, Climate { rh_i: 101., ..c }).is_none());
        assert!(Section::new(1., 0., 0., vec![layer(0.)]).is_none());
    }
    #[test]
    fn single_plane_mass_and_reversed_flow() {
        let c = Climate {
            te: 0.,
            ti: 20.,
            rh_e: 90.,
            rh_i: 90.,
        };
        let s = Section::new(1., 0., 0., vec![layer(30.), layer(10.)]).unwrap();
        let m = s.dry_month(4, c).unwrap();
        let expected = ((0.9 * saturation(20.) - saturation(10.))
            - (saturation(10.) - 0.9 * saturation(0.)) / 3.)
            * 2e-10
            * 86400.
            * 30.
            * 1000.;
        assert!(expected > 0. && (m.total - expected).abs() < 1e-7);
        assert_eq!(m.stores[1], m.total);
        assert_eq!(m.pressure[1], saturation(10.));
        let rev = Section::new(1., 0., 0., vec![layer(10.), layer(30.)]).unwrap();
        let feb = rev
            .dry_month(
                2,
                Climate {
                    te: 20.,
                    ti: 0.,
                    ..c
                },
            )
            .unwrap();
        assert!((feb.total - expected * 28. / 30.).abs() < 1e-7);
    }
    #[test]
    fn surface_risk_is_separate_from_internal_mass() {
        let s = Section::new(1., 0.25, 0.04, vec![layer(10.)]).unwrap();
        let m = s
            .dry_month(
                1,
                Climate {
                    te: -10.,
                    ti: 20.,
                    rh_e: 70.,
                    rh_i: 90.,
                },
            )
            .unwrap();
        assert!(m.inside_surface && !m.outside_surface);
        assert_eq!(m.total, 0.);
    }
}
