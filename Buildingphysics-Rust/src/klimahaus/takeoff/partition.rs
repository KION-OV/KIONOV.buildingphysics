//! Vertical strips of the heated outline. Intersections are evaluated at
//! strip midpoints. Edges may meet at vertices, but never cross in a strip.
use super::*;

const EPS: f64 = 1e-8;

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Strip {
    pub x0: f64,
    pub x1: f64,
    pub bottom: [f64; 2],
    pub top: [f64; 2],
}
impl Strip {
    pub fn width(self) -> f64 {
        self.x1 - self.x0
    }
    pub fn height(self, i: usize) -> f64 {
        self.top[i] - self.bottom[i]
    }
    pub fn area(self) -> f64 {
        self.width() * (self.height(0) + self.height(1)) * 0.5
    }
    pub fn centre(self) -> Pt {
        Pt {
            x: self.x0 + self.width() * 0.5,
            y: (self.bottom[0] + self.top[0] + self.bottom[1] + self.top[1]) * 0.25,
        }
    }
    pub fn outline(self) -> Vec<Pt> {
        let mut v = vec![
            Pt {
                x: self.x0,
                y: self.bottom[0],
            },
            Pt {
                x: self.x1,
                y: self.bottom[1],
            },
        ];
        if self.height(1) > EPS {
            v.push(Pt {
                x: self.x1,
                y: self.top[1],
            });
        }
        if self.height(0) > EPS {
            v.push(Pt {
                x: self.x0,
                y: self.top[0],
            });
        }
        v
    }
    fn join(&mut self, other: Self) -> bool {
        if (self.x1 - other.x0).abs() > EPS {
            return false;
        }
        let straight = |a: [f64; 2], b: [f64; 2]| {
            let offset = (b[0] - a[1]).abs();
            let split = a[0] + (b[1] - a[0]) * self.width() / (other.x1 - self.x0);
            offset < EPS && (a[1] - split).abs() < EPS
        };
        if !straight(self.top, other.top) || !straight(self.bottom, other.bottom) {
            return false;
        }
        self.x1 = other.x1;
        self.top[1] = other.top[1];
        self.bottom[1] = other.bottom[1];
        true
    }
}

pub(super) fn split(rings: &[&[Pt]]) -> Option<Vec<Strip>> {
    let mut xs = vec![];
    let mut edges = vec![];
    for ring in rings {
        if ring.len() < 3 {
            return None;
        }
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            if !a.v().is_finite() {
                return None;
            }
            xs.push(a.x);
            if (a.x - b.x).abs() > EPS {
                edges.push(if a.x < b.x { (a, b) } else { (b, a) });
            }
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let mut strips = Vec::<Strip>::new();
    let mut previous = Vec::<usize>::new();
    // Bound the analysis independently from the editable drawing's 20,000
    // item limit. The source outline remains available for a manual check.
    if xs.len().saturating_mul(edges.len()) > 16_000_000 {
        return None;
    }
    for span in xs.windows(2) {
        let (x0, x1) = (span[0], span[1]);
        let middle = (x0 + x1) / 2.;
        let mut crossings = Vec::new();
        for &(a, b) in &edges {
            if !(a.x < middle && middle < b.x) {
                continue;
            }
            let y = |x: f64| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x));
            crossings.push((y(middle), [y(x0), y(x1)]));
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        if crossings.len() % 2 != 0 {
            return None;
        }
        let mut runs = Vec::<Strip>::new();
        for pair in crossings.chunks_exact(2) {
            let next = Strip {
                x0,
                x1,
                bottom: pair[0].1,
                top: pair[1].1,
            };
            if next.height(0) < -EPS || next.height(1) < -EPS {
                return None;
            }
            if next.area() <= EPS * EPS {
                continue;
            }
            if let Some(last) = runs.last_mut() {
                if (0..2).any(|i| last.top[i] > next.bottom[i] + EPS) {
                    return None;
                }
                if (0..2).all(|i| (last.top[i] - next.bottom[i]).abs() < EPS) {
                    last.top = next.top;
                    continue;
                }
            }
            runs.push(next);
        }
        let mut active = Vec::with_capacity(runs.len());
        for next in runs {
            if let Some(&j) = previous.iter().find(|&&j| strips[j].join(next)) {
                active.push(j);
            } else {
                active.push(strips.len());
                strips.push(next);
                if strips.len() > 500 {
                    return None;
                }
            }
        }
        previous = active;
    }
    strips.sort_by(|a, b| {
        a.x0.total_cmp(&b.x0)
            .then_with(|| a.bottom[0].total_cmp(&b.bottom[0]))
    });
    (!strips.is_empty()).then_some(strips)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ring(points: &[(f64, f64)]) -> Vec<Pt> {
        points.iter().map(|&(x, y)| Pt { x, y }).collect()
    }
    fn verify(paths: &[&[Pt]], expected: f64, n: usize) {
        let rows = split(paths).unwrap();
        assert_eq!(rows.len(), n, "{rows:?}");
        assert!((rows.iter().map(|q| q.area()).sum::<f64>() - expected).abs() < 1e-8);
        for r in rows {
            assert!((area(&r.outline()) - r.area()).abs() < 1e-8);
        }
    }
    #[test]
    fn setback_and_room_edges() {
        let a = ring(&[(0., 0.), (5.6, 0.), (5.6, 2.), (0., 2.)]);
        let b = ring(&[(5.6, 0.), (8., 0.), (8., 2.), (5.6, 2.)]);
        let c = ring(&[(0., 2.), (12., 2.), (12., 8.), (0., 8.)]);
        verify(&[&a, &b, &c], 88., 2);
        let q = split(&[&a, &b, &c]).unwrap();
        assert_eq!((q[0].width(), q[0].height(0)), (8., 8.));
        assert_eq!((q[1].width(), q[1].height(0)), (4., 6.));
    }
    #[test]
    fn void_and_distant_wing() {
        let a = ring(&[(0., 0.), (10., 0.), (10., 7.), (0., 7.)]);
        let b = ring(&[(3., 2.), (3., 4.), (7., 4.), (7., 2.)]);
        let c = ring(&[(12., 0.), (14., 0.), (14., 3.), (12., 3.)]);
        verify(&[&b, &a, &c], 68., 5);
    }
    #[test]
    fn oblique_and_reversed() {
        let mut a = ring(&[(-2., 1.), (0., -1.), (2., 1.), (0., 3.)]);
        verify(&[&a], 8., 2);
        a.reverse();
        verify(&[&a], 8., 2);
        verify(&[&ring(&[(-1., 1.), (2., 1.), (2., 5.), (-1., 3.)])], 9., 1);
    }
    #[test]
    fn rotated_setback_conserves_area_and_returns_real_edges() {
        let footprint = [(0., 0.), (8., 0.), (8., 2.), (12., 2.), (12., 8.), (0., 8.)];
        for degree in 0..360 {
            let (s, c) = (degree as f64).to_radians().sin_cos();
            let vertices = footprint.map(|(x, y)| Pt {
                x: 1234. + x * c - y * s,
                y: -711. + x * s + y * c,
            });
            let parts = split(&[&vertices]).unwrap();
            let sum = parts.iter().map(|t| t.area()).sum::<f64>();
            assert!((sum - 88.).abs() < 1e-7, "{degree} · {sum}");
            for seg in parts {
                let polygon = seg.outline();
                assert!((area(&polygon) - seg.area()).abs() < 1e-6);
                for q in polygon {
                    let dx = q.x - 1234.;
                    let dy = q.y + 711.;
                    let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
                    let edge = [u, u - 8., u - 12., v, v - 2., v - 8.];
                    assert!(edge.iter().any(|e| e.abs() < 1e-6), "{degree} · {u}, {v}");
                }
            }
        }
    }

    #[test]
    fn crossing_and_degenerate_are_unusable() {
        assert!(split(&[&ring(&[(0., 0.), (2., 2.), (2., 0.), (0., 2.)])]).is_none());
        assert!(split(&[]).is_none());
        assert!(split(&[&ring(&[(0., 0.), (1., 0.), (2., 0.)])]).is_none());
    }
}
