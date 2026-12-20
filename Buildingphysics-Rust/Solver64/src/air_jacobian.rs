//! Linearize implicit water and heat transport *through* the pressure
//! projection. In normalized flow coordinates z, q=Zz and R(z,y)=0.
//! At a thermal Newton iterate the momentum equation has already been
//! solved. The correction system is [D C; -B A] [dy dz] = [-F 0], where
//! A=R_z, B=-R_y, C=F_q Z. Eliminating dz gives D+C A^-1 B. Keeping the
//! small flow vector in the Krylov solve avoids nested iterative inverses.
//! The nonlinear line search always re-solves R at the trial state.
use super::*;

// Change of units for normalized flow coordinates (sqrt W). Multiplies
// both the momentum equations and their unknowns by the same factor.
// It affects conditioning, never material, slit or convergence parameters.
const SCALE: f64 = 100.;
pub(in crate::solver) struct Response {
    dt: f64,
    q: Vec<f64>,
    db: Vec<[f64; 2]>,
    flux: Vec<[f64; 2]>,
}

impl Network {
    // x W'(x) for W = 1/x - 1/(exp(x)-1). Use the same small- and
    // large-Peclet limits as the actual exponential-fitting flux.
    fn downstream_slope(x: f64) -> f64 {
        if x < 0.02 {
            let u = x * x;
            x * (-1. / 12. + u * (1. / 240. - u / 6048.))
        } else if x > 50. {
            -1. / x
        } else {
            let t = x.exp_m1();
            -1. / x + x * (1. + t) / (t * t)
        }
    }
    pub(super) fn advective_slope(&self, f: &Face, q: f64, a: Local, b: Local) -> [f64; 2] {
        let (up, down) = if q >= 0. { (a, b) } else { (b, a) };
        let rv = (f.da / a.vapor + f.db / b.vapor) / f.area;
        let pe = q.abs() * rv / (RV * (down.t + 273.15));
        let cu = up.pressure / (RV * (up.t + 273.15));
        let cd = down.pressure / (RV * (down.t + 273.15));
        let rho = cu + (cd - cu) * Self::downstream(pe);
        let change = (cd - cu) * Self::downstream_slope(pe); // q d(rho)/dq
        let dv = rho + change;
        let rt = (f.da / a.lambda + f.db / b.lambda) / f.area;
        let ph = q.abs() * (self.capacity + CV * rho) * rt;
        let t = up.t + (down.t - up.t) * (Self::downstream(ph) + Self::downstream_slope(ph));
        [dv, ((self.capacity + CV * dv) * t + LATENT * dv) / MEGA]
    }
    pub(super) fn response(
        &self,
        base: &[Local],
        loads: &[Load],
        perturb: &[Vec<Local>; 2],
        q: Vec<f64>,
        dt: f64,
        eps: impl Fn(usize) -> f64,
    ) -> Response {
        let mut db = vec![[0.; 2]; base.len()];
        for &i in &self.cells {
            for j in 0..2 {
                db[i][j] = (self.buoyancy(perturb[j][i]) - self.buoyancy(base[i])) / eps(2 * i + j);
            }
        }
        let flux = self
            .faces
            .iter()
            .zip(&q)
            .map(|(f, &v)| {
                if f.axis != 3 {
                    self.advective_slope(f, v, base[f.a], base[f.b])
                } else {
                    // q positive outwards. A zero-flow reversal has two one-sided
                    // derivatives; their average is a generalized derivative.
                    let side = |s: f64| {
                        let flow = self.ports[f.index].flow(self, s, base[f.a], loads);
                        [-s * flow.vapor_in_kg_s, -s * flow.heat() / MEGA]
                    };
                    if v == 0. {
                        let a = side(-1.);
                        let b = side(1.);
                        [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
                    } else {
                        side(v.signum())
                    }
                }
            })
            .collect();
        Response { dt, q, db, flux }
    }

    // Both terms use the same projection. On non-rectangular gaps
    // assemble C' [d(inertia) - d(buoyancy)] and port drag before
    // applying L^-1 once. dz and dq are still in scaled coordinates.
    fn momentum_direction(&self, r: &Response, dy: &[f64], dq: &[f64], z: &mut [f64]) {
        let b = |i: usize| r.db[i][0] * dy[2 * i] + r.db[i][1] * dy[2 * i + 1];
        let head = |f: &Face| match f.axis {
            1 => f.da * b(f.a) + f.db * b(f.b),
            3 => {
                let port = &self.ports[f.index];
                (port.spec.xyz[1] - port.height) * b(f.a)
            }
            _ => 0.,
        };
        let mut g: Vec<f64> = self.faces.iter().map(|f| -SCALE * head(f)).collect();
        if let Some(a) = &self.inertia {
            a.face_direction(self, &r.q, dq, &mut g);
        }
        if let Some(grid) = &self.rectangular {
            z.copy_from_slice(&grid.force(&g));
            return;
        }
        z.fill(0.);
        for (f, v) in self.faces.iter().zip(g) {
            if v != 0. {
                for &(m, s) in &f.coeff {
                    z[m] += s * v;
                }
            }
        }
        if self.inertia.is_some() {
            self.drag(&r.q, Some(dq), z);
        }
        self.factor.forward(z);
    }

    fn add_transport(&self, d: &Domain, r: &Response, dq: &[f64], out: &mut [f64]) {
        for ((f, dj), &q) in self.faces.iter().zip(&r.flux).zip(dq) {
            for j in 0..2 {
                let v = r.dt * q * dj[j];
                out[2 * f.a + j] += v / d.cells[f.a].volume;
                if f.axis != 3 {
                    out[2 * f.b + j] -= v / d.cells[f.b].volume;
                }
            }
        }
    }

    pub(in crate::solver) fn coupled_direction(
        &self,
        d: &Domain,
        r: &Response,
        local: &Rows,
        b: &[f64],
        work: &mut crate::linear::KrylovWork,
        tolerance: f64,
    ) -> Option<Vec<f64>> {
        let n = self
            .rectangular
            .as_ref()
            .map_or_else(|| self.factor.diag.len(), |g| g.dimension());
        let mut step = d
            .matrix
            .augmented(local, b, n, work, tolerance, |dy, dz, y, z| {
                // dz here denotes SCALE times the physical increment.
                let mut dq = self.expand(dz);
                self.momentum_direction(r, dy, &dq, z);
                for (v, change) in z.iter_mut().zip(dz) {
                    *v += change;
                }
                for q in &mut dq {
                    *q /= SCALE;
                }
                self.add_transport(d, r, &dq, y)
            })?;
        if !d.air_predictor {
            step.truncate(b.len());
        }
        Some(step)
    }
    pub(in crate::solver) fn prediction(&self, dz: &[f64]) -> Option<momentum::Prediction<'_>> {
        self.inertia.as_ref()?.prediction(dz, SCALE)
    }
    pub(in crate::solver) fn momentum_stats(&self, reset: bool) -> Option<MomentumWork> {
        self.inertia.as_ref().map(|m| m.stats(reset))
    }
}
