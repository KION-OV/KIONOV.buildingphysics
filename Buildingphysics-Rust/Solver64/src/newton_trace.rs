//! Opt-in Newton localization. Does not modify trial states or cached fluxes.
//! HYGRO3D_TRACE_NEWTON=local  writes the scaled residual and a tangent
//! consistency estimate at each line-search proposal in the job log.
use super::*;

impl Domain {
    pub(super) fn local_trace(&self, stage: &str, y: &[f64], r: &[f64], alpha: f64, rhs: &[f64]) {
        let mut max_index = 0;
        let mut lim = -1.;
        let mut j_worst = 0;
        let mut defect = -1.;
        let mut integral = 0.;
        let mut length = 0.;
        for (j, &v) in r.iter().enumerate() {
            let c = &self.cells[j / 2];
            let h = c.scale;
            let a = v.abs() * h;
            if a > lim || !v.is_finite() {
                lim = a;
                max_index = j;
            }
            if !rhs.is_empty() {
                // In the linear limit, r(y + a*dy) = (a-1)*rhs.
                let d = (v + (1. - alpha) * rhs[j]).abs() * h;
                if d > defect || !v.is_finite() {
                    defect = d;
                    j_worst = j;
                }
            }
            length += a * a;
            integral += v * v * c.volume;
        }
        let j = max_index / 2;
        let ind = 2 * j;
        let l = self.leaves[j];
        let c = &self.cells[j];
        let w = y[ind];
        let mat = &self.materials[c.material];
        let dj = if rhs.is_empty() { max_index } else { j_worst };
        let dl = self.leaves[dj / 2];
        eprintln!(
            "Ort {stage} a={alpha:.9e} max={lim:.9e} l2={:.9e} volume={:.9e} i={j} row={} root={} mat={} xyz={:.6},{:.6},{:.6} h={:.6},{:.6},{:.6} state={w:.12e} saturation={:.12e} tangent={defect:.6e} dof={} cell={} root2={} xyz2={:.6},{:.6},{:.6}",
            length.sqrt(),
            integral.sqrt(),
            max_index % 2,
            l.root,
            c.material,
            500. * (l.lo[0] + l.hi[0]),
            500. * (l.lo[1] + l.hi[1]),
            500. * (l.lo[2] + l.hi[2]),
            1000. * l.width(0),
            1000. * l.width(1),
            1000. * l.width(2),
            mat.wet,
            dj % 2,
            dj / 2,
            dl.root,
            500. * (dl.lo[0] + dl.hi[0]),
            500. * (dl.lo[1] + dl.hi[1]),
            500. * (dl.lo[2] + dl.hi[2])
        );
    }
}
