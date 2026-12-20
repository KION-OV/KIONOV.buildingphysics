//! Lumped sub-grid slit connections between resolved gas cells and room or
//! ambient pressure reservoirs. These are point sources to a control volume,
//! not resolved free jets. The dry carrier has fixed reference density.
//! Volumetric balance and actual advected vapor and heat are all accounted for.
//! Slit pressure drop R Q + K Q |Q|, positive from cell to reservoir.
//! R=12 μ L/(h² A), K=ζ ρ/(2 A²). Any pressure used here is the perturbation
//! relative to a dry hydrostatic reference column, not absolute barometric pressure.
use super::*;
use crate::project::AirPort;

pub(super) struct Opening {
    pub face: usize,
    pub spec: AirPort,
    pub r: f64,
    pub k: f64,
    pub height: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Flow {
    pub boundary: usize,
    pub inlet_m3_s: f64,
    pub vapor_in_kg_s: f64,
    pub dry_air_heat_w: f64,
    pub vapor_heat_w: f64,
    pub upstream_t_c: f64,
    pub pressure_loss_pa: f64,
}
impl Flow {
    pub(super) fn heat(&self) -> f64 {
        self.dry_air_heat_w + self.vapor_heat_w
    }
}
impl Opening {
    // Hydrostatic pressure is referenced to the same vertical datum for
    // both reservoirs. Include the short head from cell centre to tap.
    pub(super) fn driving(&self, c: &Network, local: Local, loads: &[Load]) -> f64 {
        let l = loads[self.spec.boundary];
        let head = G
            * (c.density * (l.t - 20.) / TR + (RV / RD - 1.) * l.rh * saturation(l.t) / (RV * TR));
        (self.spec.xyz[1] - self.height) * c.buoyancy(local)
            - self.spec.pressure_pa
            - (self.spec.xyz[1] - self.spec.reference_y) * head
    }
    pub(super) fn flow(&self, c: &Network, v: f64, local: Local, loads: &[Load]) -> Flow {
        let b = loads[self.spec.boundary];
        let (t, p) = if v > 0. {
            (local.t, local.pressure)
        } else {
            (b.t, b.rh * saturation(b.t))
        };
        let m = -v * p / (RV * (t + 273.15));
        Flow {
            boundary: self.spec.boundary,
            inlet_m3_s: -v,
            vapor_in_kg_s: m,
            dry_air_heat_w: -v * c.capacity * t,
            vapor_heat_w: m * (LATENT + CV * t),
            upstream_t_c: t,
            pressure_loss_pa: -v * (self.r + self.k * v.abs()),
        }
    }
}
/// Add one tree path from each additional tap to the first in the same gas
/// pocket. Every new path has its own port as pivot, so the columns are
/// independent of the internal cycles and of the other port paths.
pub(super) fn connect(
    p: &Project,
    leaves: &[Leaf],
    ids: &[usize],
    faces: &mut Vec<Face>,
    adj: &[[usize; 6]],
    modes: &mut usize,
    rho: f64,
) -> Result<Vec<Opening>> {
    if p.air_ports.is_empty() {
        return Ok(vec![]);
    }
    let start = faces.len();
    let mut list = Vec::new();
    for spec in &p.air_ports {
        let at = ids.iter().copied().find(|&i| {
            (0..3).all(|j| spec.xyz[j] >= leaves[i].lo[j] && spec.xyz[j] < leaves[i].hi[j])
        });
        let Some(i) = at else {
            bail!("Luftanschluss {} liegt außerhalb der Luftzellen", spec.name)
        };
        let area = spec.area_mm2 * 1e-6;
        let gap = spec.gap_mm * 1e-3;
        let r = 12. * MU * spec.length_mm * 1e-3 / (area * gap * gap);
        let k = spec.zeta * rho / (2. * area * area);
        let face = faces.len();
        list.push(Opening {
            face,
            spec: spec.clone(),
            r,
            k,
            height: 0.5 * (leaves[i].lo[1] + leaves[i].hi[1]),
        });
        // Unresolved branch, distinct from all internal velocity faces.
        faces.push(Face {
            index: face - start,
            a: i,
            b: i,
            area,
            da: 0.,
            db: 0.,
            axis: 3,
            coeff: vec![],
        });
    }
    let mut prev = vec![NONE; leaves.len()];
    let mut todo = VecDeque::new();
    for (j, root) in list.iter().enumerate() {
        let src = faces[root.face].a;
        if prev[src] != NONE {
            continue;
        }
        prev[src] = root.face;
        todo.push_back(src);
        let mut active = Vec::new();
        while let Some(i) = todo.pop_front() {
            for &f in &adj[i] {
                if f == NONE {
                    continue;
                }
                let other = if faces[f].a == i {
                    faces[f].b
                } else {
                    faces[f].a
                };
                if prev[other] == NONE {
                    prev[other] = f;
                    todo.push_back(other);
                }
            }
        }
        for u in list.iter().skip(j + 1) {
            let mut i = faces[u.face].a;
            if prev[i] == NONE {
                continue;
            }
            // A previously visited pocket already has a pivot.
            if !faces[u.face].coeff.is_empty() {
                continue;
            }
            while i != src {
                let f = prev[i];
                ensure!(f < start, "Unvollständige Verbindung der Luftanschlüsse");
                let positive = faces[f].a == i;
                faces[f]
                    .coeff
                    .push((*modes, if positive { 1. } else { -1. }));
                i = if positive { faces[f].b } else { faces[f].a };
            }
            faces[u.face].coeff.push((*modes, -1.));
            faces[root.face].coeff.push((*modes, 1.));
            active.push(u.face);
            *modes += 1;
        }
        ensure!(
            !active.is_empty(),
            "Luftanschluss {} ohne Rückweg im gleichen Luftvolumen",
            root.spec.name
        );
    }
    ensure!(*modes <= 6500, "Zu viele Strömungswege im Luftnetz");
    Ok(list)
}
impl Network {
    pub(crate) fn air_flows(&self, state: &[Local], loads: &[Load]) -> Vec<Flow> {
        if self.ports.is_empty() {
            return vec![];
        }
        let q = self.volumes_at(state, loads);
        self.ports
            .iter()
            .map(|p| p.flow(self, q[p.face], state[self.faces[p.face].a], loads))
            .collect()
    }
    pub(super) fn drag(&self, q: &[f64], dq: Option<&[f64]>, projected: &mut [f64]) {
        for port in &self.ports {
            let j = port.face;
            let rate = port.k * q[j].abs() * dq.map_or(q[j], |x| 2. * x[j]);
            for &(m, s) in &self.faces[j].coeff {
                projected[m] += s * rate;
            }
        }
    }
}
