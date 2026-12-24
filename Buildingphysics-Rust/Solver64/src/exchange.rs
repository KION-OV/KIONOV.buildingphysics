//! Conservative, zero storage face. Positive flux points from the left
//! side (air or material A) to the right (material B). SI throughout.
use super::*;
use serde_json::{Value, json};
#[derive(Clone, Copy, Default)]
pub(super) struct Node {
    pub(super) t: f64,
    pub(super) rh: f64,
    pub(super) material_rh: f64,
    pub(super) mass: f64,
    pub(super) heat: f64,
    pub(super) rain: f64,
    residual: f64,
    defect: f64,
}
#[derive(Clone, Copy)]
struct Arm<'a> {
    f: Local,
    m: &'a Properties,
    dx: f64,
    thermal_half: f64,
    head: f64,
    darcy:bool,
    visc: f64,
    sd: f64,
    extra_l: f64,
    split: f64,
    mixing: f64,
}
impl Arm<'_> {
    fn vapor_g(&self) -> f64 {
        self.f.vapor / (self.dx + self.sd * self.f.vapor / crate::material::DELTA_AIR)
    }
    fn hydraulic(&self) -> f64 {
        self.f.k / (self.dx + self.extra_l)
    }
    fn conductance(&self) -> f64 {
        self.f.lambda / (self.dx + self.f.lambda * self.thermal_half)
    }
    // Flux from cell centre to junction per unit area and derivative wrt suction.
    fn flow(&self, s: f64, pv: f64, kelvin: f64, t: f64) -> (f64, f64, f64, f64, f64) {
        let f = self.f;
        let (liquid, d) =
            if self.darcy {
                let (q,k)=self.m.vertical_transfer(f.suction,s,self.head);
                (q*self.visc,k*self.visc)
            }else if self.m.multiple() || self.head != 0. || !self.m.spec.adsorption.is_empty()
            {
                (f.k * (s - f.suction - self.head), f.k)
            } else {
                let (p, d) = self.m.potential_derivative(s);
                (self.m.potential_jump(f.suction,s,f.potential,p) * self.visc, d * self.visc)
            };
        if self.sd == 0. && self.extra_l == 0. && self.split == 0. && self.mixing == 0. {
            return (
                liquid / self.dx,
                f.vapor * (f.pressure - pv) / self.dx,
                (d + f.vapor * pv / kelvin) / self.dx,
                0.,
                0.,
            );
        }
        let g = self.vapor_g();
        let dx = self.dx + self.extra_l;
        let [film, dv, ds, q] =
            structure::correction(f, t, pv, kelvin, g, self.split, self.mixing / self.dx);
        let l = liquid / dx;
        // The two liquid-equivalent paths may have opposite upstream temperatures.
        let dh = if film == 0. {
            0.
        } else {
            CW * (l * upwind(l, f.t, t) + film * upwind(film, f.t, t)
                - (l + film) * upwind(l + film, f.t, t))
        };
        (
            l + film,
            g * (f.pressure - pv) + dv,
            d / dx + g * pv / kelvin + ds,
            q + dh,
            ds,
        )
    }
    fn energy(&self, t: f64, liquid: f64, vapor: f64) -> f64 {
        self.conductance() * (self.f.t - t) + enthalpy(liquid, vapor, self.f.t, t)
    }
}
fn enthalpy(l: f64, v: f64, from: f64, to: f64) -> f64 {
    l * CW * upwind(l, from, to) + v * (LATENT + CV * upwind(v, from, to))
}
#[derive(Clone, Copy)]
enum Left<'a> {
    Air(&'a Boundary, Load, film::Film),
    Solid(Arm<'a>),
}

impl Domain {
    pub(super) fn kelvin(&self, t: f64) -> f64 {
        if self.physics.kelvin {
            461500. * (t + 273.15).max(100.)
        } else {
            KELVIN
        }
    }
    pub(super) fn transport(&self, t: f64) -> (f64, f64) {
        if !self.physics.thermal {
            return (1., 1.);
        }
        // Reference 20 °C, constant barometric pressure. Liquid viscosity
        // extrapolation stops at the endpoints. No ice phase.
        (
            ((273.15 + t).max(100.) / 293.15).powf(0.81),
            10f64.powf(247.8 * (1. / 153.15 - 1. / (133.15 + t.clamp(0., 100.)))),
        )
    }
    fn arm(&self, i: usize, mut f: Local, dx: f64, dz: f64, axis: usize) -> Arm<'_> {
        let factor = self.materials[self.cells[i].material].spec.liquid_axes[axis];
        let spec=&self.materials[self.cells[i].material].spec;
        f.lambda = spec.normal_lambda(f.t,f.lambda,axis);
        f.vapor *= spec.vapor_axes[axis];
        f.k *= factor;
        Arm {
            f,
            m: &self.materials[self.cells[i].material],
            dx,
            thermal_half: 0.,
            head: if self.gravity { 9810. * dz } else { 0. },
            darcy:self.darcy_vertical && dz!=0. && self.materials[self.cells[i].material].exact_primitive(),
            visc: self.transport(f.t).1 * factor,
            sd: 0.,
            extra_l: 0.,
            split: self
                .variant
                .split(&self.materials[self.cells[i].material].spec.name, f),
            mixing: self
                .variant
                .mixing(&self.materials[self.cells[i].material].spec.name),
        }
    }
    pub(super) fn outer(&self, s: &Surface, f: Local, l: Load) -> Node {
        let b = &self.conditions[s.bc];
        if self.cell_exchange {
            let mass = b.beta * (l.rh * saturation(l.t) - f.pressure);
            let heat = b.h * (l.t - f.t) + l.radiation
                + mass * (LATENT + CV * upwind(mass, l.t, f.t));
            let rh = f.pressure / saturation(f.t);
            return Node { t: f.t, rh, material_rh: rh, mass, heat, ..Default::default() };
        }
        let a = self.arm(s.i, f, s.dx, s.dz, s.axis);
        if b.kind == Kind::Fixed {
            let k = self.kelvin(l.t);
            let (liquid, vapor, _, q, _) =
                a.flow(if b.head_mm>0.{-9.81*b.head_mm}else{-k * l.rh.max(1e-12).ln()}, l.rh * saturation(l.t), k, l.t);
            return Node {
                t: l.t,
                rh: l.rh,material_rh:l.rh,
                mass: -liquid - vapor,
                heat: -a.energy(l.t, liquid, vapor) - q,
                ..Default::default()
            };
        }
        self.exchange(Left::Air(b, l,self.film_rate(s)), a,0.)
    }
    pub(super) fn junction(&self, e: &Link, a: Local, b: Local) -> Node {
        self.contact_heat(e,a,b,0.)
    }
    // Positive source on the massless node. The returned heat flux
    // enters b. Subtract that source to obtain the flux leaving a.
    pub(super) fn contact_heat(&self,e:&Link,a:Local,b:Local,source:f64)->Node{
        let direction = e.dz.signum() * if e.dz == 0. { 0. } else { 1. };
        let mut left = self.arm(e.a, a, e.da, direction * e.da, e.axis);
        let mut right = self.arm(e.b, b, e.db, -direction * e.db, e.axis);
        if e.moisture_continuous() {
            // Symmetric approximation for a dry thermal contact resistance:
            // phase exchange occurs at a massless node halfway through R_th.
            // Its T* follows total enthalpy continuity, not an arithmetic mean
            // of adjacent temperatures. Only here is Kelvin equilibrium imposed
            // between the common suction and common vapour pressure. A jump in
            // T cannot maintain both at local equilibrium on both surfaces.
            // Water paths, gravity and upwinding keep the original half cells.
            left.thermal_half = 0.5 * e.contact[0];
            right.thermal_half = left.thermal_half;
            if self.cells[e.a].material != self.cells[e.b].material {
                let [sd, extra] = self.variant.contact(a, b);
                left.sd = sd;
                right.sd = sd;
                left.extra_l = extra;
                right.extra_l = extra;
            }
        } else {
            // An explicit barrier keeps its original constitutive law.
            left.split = 0.;
            right.split = 0.;
            left.mixing = 0.;
            right.mixing = 0.;
        }
        self.exchange(Left::Solid(left), right,source)
    }
    fn exchange(&self, left: Left<'_>, right: Arm<'_>, source:f64) -> Node {
        let (h, ta, pa, delta, lw, sw, rain, trad) = match left {
            Left::Air(b, l,stock) => (
                b.h+b.wind_h*l.wind_ms,
                l.t,
                l.rh * saturation(l.t),
                b.beta,
                if l.measured_lw {
                    0.
                } else {
                    b.emissivity * 5.670374419e-8
                },
                l.radiation,
                l.available + stock.mass,
                l.t + 273.15 + b.radiant_offset,
            ),
            Left::Solid(a) => (
                a.conductance(),
                a.f.t,
                a.f.pressure,
                a.vapor_g(),
                0.,
                source,
                0.,
                0.,
            ),
        };
        let hb = right.conductance();
        let db = right.vapor_g();
        let eval = |t: f64| -> Node {
            let ps = saturation(t);
            let k = self.kelvin(t);
            if matches!(left,Left::Air(b,..) if b.kind==Kind::Indoor && b.beta==0.) {
                // Heat-transfer boundary with an impermeable membrane. A
                // cold, condensing gas may store water; there is no drain.
                let q=h*(ta-t)+sw+lw*(trad.powi(4)-(t+273.15).powi(4));
                let rh=(right.f.pressure/ps).clamp(0.,1.);
                return Node{t,rh,material_rh:rh,
                    heat:q,residual:q+hb*(right.f.t-t),..Default::default()};
            }
            let resistance=match left {
                Left::Air(b,..) if b.coating_sd_m>0.=>b.coating_sd_m/(crate::material::DELTA_AIR*self.transport(t).0),
                _=>0.,
            };
            let rates = |s: f64| {
                // Water pressure above atmospheric does not supersaturate
                // the gas. Its derivative in the active branch vanishes.
                let vk=if s<0. {f64::INFINITY} else {k};
                let pv = ps * (-s.max(0.) / k).exp();
                let (la, va, da, qa, sa) = match left {
                    Left::Air(..) if resistance>0.=>{
                        let v=coating::split(delta,resistance,pa,ps,pv,k);
                        (v.liquid,v.vapor,v.derivative,0.,0.)
                    }
                    Left::Air(..) => (rain, delta * (pa - pv), delta * pv / k, 0., 0.),
                    Left::Solid(a) => a.flow(s, pv, vk, t),
                };
                let (lb, vb, dd, qb, sb) = right.flow(s, pv, vk, t);
                (
                    la + va + lb + vb,
                    da + dd,
                    la,
                    va,
                    lb,
                    vb,
                    pv,
                    qa,
                    qb,
                    sa + sb,
                )
            };
            // Monotone mass equation. The saturation constraint is active
            // only at an air face. Discharge excess rain/condensate as liquid.
            let mut lo = 0.;
            let mut hi = 1.0e11;
            // A saturated end state cannot be the solution if both
            // hydraulic gradients point strictly into the cells or vanish
            // there, and net vapour + rain is already negative. This is a
            // sign bound, not a local linearisation. It saves integrating
            // both liquid paths from the dry state to saturation at every
            // internal temperature iteration. Never use it for additional
            // pore currents or an intervening vapour coating.
            let negative_at_zero=right.darcy && right.split==0. && right.mixing==0.
                && right.f.suction+right.head>=0. && resistance==0.
                && match left {
                    Left::Solid(a)=>a.split==0.&&a.mixing==0.&&a.f.suction+a.head>=0.,
                    Left::Air(..)=>true,
                }
                && delta*(pa-ps)+db*(right.f.pressure-ps)+rain<0.;
            let guess=||{
                let dry = ((pa * delta + right.f.pressure * db + rain) / ((delta + db) * ps))
                    .clamp(1e-10, 1.);
                -k*dry.ln()
            };
            let mut s=if negative_at_zero{guess()}else{0.};
            let mut vals = rates(s);
            let pressurized=self.mixed_pressure && matches!(left,Left::Solid(_))
                && !negative_at_zero && vals.0>0.;
            if !negative_at_zero && vals.0 >= 0. && !pressurized {
                match left {
                    Left::Air(..) => {
                        vals.2 -= vals.0;
                        vals.0 = 0.;
                    }
                    Left::Solid(_) => {
                        // Saturated contact. Share excess in proportion to mobility
                        // (positive liquid pressure, equilibrium vapour pressure capped).
                        let ka = (vals.1 - (delta + db) * ps / k - vals.9).max(0.);
                        if ka > 1e-30 && matches!(left, Left::Solid(a) if a.hydraulic()+right.hydraulic()>0.) {
                            let ratio = match left {
                                Left::Solid(a) => {
                                    a.hydraulic() / (a.hydraulic() + right.hydraulic())
                                }
                                _ => 0.,
                            };
                            vals.2 -= ratio * vals.0;
                            vals.4 -= (1. - ratio) * vals.0;
                            vals.0 = 0.;
                        }
                    }
                }
            } else {
                if pressurized {
                    // Solve the same two half cells at one signed interfacial
                    // pressure. Only a free surface may drain excess water.
                    hi=0.;
                    lo=-(vals.0/vals.1).max(1.);
                    for _ in 0..64 {
                        if rates(lo).0<=0. {break;}
                        lo*=4.;
                    }
                    s=0.;
                } else if !negative_at_zero {s=guess();}
                // A Newton correction can round back onto the active endpoint.
                // That used to throw away an accurate root and bisect all the
                // way back from 1e11 Pa. Keep the best *complete* flux tuple.
                // The physical mass/energy acceptance test below is unchanged.
                let mut best=vals;
                for iter in 0..64 {
                    if iter>0 || !negative_at_zero {vals = rates(s);}
                    if vals.0.abs()<best.0.abs(){best=vals;}
                    if vals.0.abs() < 2e-17 {
                        break;
                    }
                    if vals.0 > 0. {
                        hi = s;
                    } else {
                        lo = s;
                    }
                    let next = s - vals.0 / vals.1;
                    if next==s && vals.0.abs()<2e-13 {break;}
                    let new = if next > lo && next < hi {
                        next
                    } else {
                        (hi + lo) * 0.5
                    };
                    if (s - new).abs() < 2e-15 * (1. + s) {
                        break;
                    }
                    s = new;
                }
                if best.0.abs()<vals.0.abs() {
                    if self.trace_newton && vals.0.abs()>=2e-13 && best.0.abs()<2e-13 {
                        eprintln!("Kontaktiteration Ende={:.4e} Minimum={:.4e}",vals.0,best.0);
                    }
                    vals=best;
                }
            }
            let (defect, _, la, va, lb, vb, pv, dqa, dqb, _) = vals;
            let qa = h * (ta - t)
                + sw
                + lw * (trad.powi(4) - (t + 273.15).powi(4))
                + match left {
                    Left::Air(b,l,stock) if b.film_capacity>0.=>enthalpy(0.,va,ta,t)+CW*(l.available*(ta-t)+stock.mass*(stock.t-t)+la*t),
                    _=>enthalpy(la, va, ta, t),
                }
                + dqa;
            let qb = right.energy(t, lb, vb) + dqb;
            Node {
                t,
                rh: if resistance>0.{coating::split(delta,resistance,pa,ps,pv,k).outer/ps}else{pv/ps},
                material_rh:pv/ps,
                mass: la + va,
                heat: qa,
                rain: if matches!(left, Left::Air(..)) {
                    la
                } else {
                    0.
                },
                residual: qa + qb,
                defect,
            }
        };
        // Secant solve for continuity of *total* enthalpy. Recompute the mass
        // balance at each temperature. No additional latent source in the bulk.
        let mut t = (h * ta + hb * right.f.t + sw) / (h + hb);
        let mut deriv = -(h + hb + 4. * lw * (t + 273.15).powi(3));
        let mut prev = None;
        for _ in 0..18 {
            let v = eval(t);
            if v.residual.abs() < 1e-9 && v.defect.abs() < 2e-13 {
                return v;
            }
            if let Some((x, y)) = prev {
                let slope = (v.residual - y) / (t - x);
                if slope < -0.01 * (h + hb) {
                    deriv = slope;
                }
            }
            prev = Some((t, v.residual));
            let dt = (-v.residual / deriv).clamp(-40., 40.);
            if dt.abs() < 1e-12 && v.residual.abs() < 1e-6 && v.defect.abs() < 2e-13 {
                return v;
            }
            t += dt;
        }
        if self.trace_newton {
            let v=eval(t);
            eprintln!("Kontaktiteration T={t:.9} phi={:.12} Masse={:.4e} Energie={:.4e} w={:.10} S={:.6} dx={:.8} Regen={:.6e}",v.rh,v.defect,v.residual,right.m.storage(right.f.suction),right.f.suction,right.dx,rain);
        }
        Node {
            t: f64::NAN,
            rh: f64::NAN,
            mass: f64::NAN,
            heat: f64::NAN,
            ..Default::default()
        }
    }
    /// Exterior positions in a one-dimensional benchmark. Evaluate the
    /// converged surface closure with its last load, never the first cell.
    /// These benchmarks have a unique storage curve and no retained film.
    pub(crate) fn benchmark_surface(&self, state:&[f64], loads:&[Load], id:usize) -> Result<[f64;3]> {
        ensure!(self.faces.len()==2 && self.physics.faces && id<2 && self.conditions[id].film_capacity==0.,
            "Randknoten erfordert einfachen gekoppelten 1D-Fall ohne Film");
        let s=self.faces.iter().find(|s|s.bc==id).ok_or_else(||anyhow::anyhow!("Rand fehlt"))?;
        let node=self.outer(s,self.locals(state)[s.i],loads[id]);
        ensure!(node.t.is_finite() && node.rh.is_finite() && (0.0..=1.00000000001).contains(&node.rh),"Ungültige Oberfläche");
        let psi=-self.kelvin(node.t)*node.rh.clamp(1e-30,1.).ln();
        let m=&self.materials[self.cells[s.i].material];
        Ok([m.storage(psi),node.t,100.*node.rh])
    }
    // Validation cases are contiguous one-dimensional chains in +X.
    pub fn chamber_nodes(&self, state: &[f64], air: [Load; 2], n: usize) -> [(f64, f64); 4] {
        let f = self.locals(state);
        let outer = |id| {
            let s = self.faces.iter().find(|s| s.bc == id).unwrap();
            let v = self.outer(s, f[s.i], air[id]);
            (v.t, 100. * v.rh)
        };
        let inner = |j| {
            let e = self.edges.iter().find(|e| e.b == j).unwrap();
            let v = self.junction(e, f[e.a], f[e.b]);
            if e.moisture_continuous() && e.contact[0] > 0. {
                // HF3 sits on the left layer's right face. HF2 sits on MW,
                // left in WA1 and right in WA2-4. Use this same material face
                // for T/RH, so the adjacent half-cell gradient gives the
                // conductive heat flux measured on the selected side.
                let mw = |i: usize| self.materials[self.cells[i].material].spec.name == "MW";
                let side = if j == n || mw(e.a) {
                    Some((f[e.a], e.da))
                } else if mw(e.b) {
                    Some((f[e.b], e.db))
                } else {
                    None
                };
                if let Some((cell, dx)) = side {
                    let r = 0.5 * e.contact[0];
                    let t = v.t + (cell.t - v.t) * (r / (dx / cell.lambda + r));
                    // Same p_v across a thermal-only contact. Report any
                    // supersaturation instead of clipping the sensor value.
                    return (t, 100. * v.rh * saturation(v.t) / saturation(t));
                }
            }
            (v.t, 100. * v.rh)
        };
        [outer(0), inner(n), inner(2 * n), outer(1)]
    }
}

fn thermal_contact_audit() -> Result<Value> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.gravity = false;
    p.is_3d = false;
    p.axes = [vec![0., 0.005, 0.010, 0.015], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0), Some(1), Some(2)];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[0] = Boundary::new(Kind::Indoor);
    p.boundaries[1] = Boundary::new(Kind::Indoor);
    p.materials = crate::validation::lock_materials()?;

    // At CS/MW a change in phase is possible even though MW has negligible
    // liquid conductivity. Test the actual edge dispatch at R_th -> 0+.
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 97.);
    y[2..].copy_from_slice(&d.initial(20., 90.)[2..]);
    d.reset_history(&y);
    let f = d.locals(&y);
    let mut e = *d.edges.iter().find(|e| e.a == 0 && e.b == 1).unwrap();
    let q0 = d.flux(&e, f[0], f[1]);
    e.contact[0] = 1e-12;
    let qe = d.flux(&e, f[0], f[1]);
    let dm = (qe[0] - q0[0]).abs();
    let dh = (qe[1] - q0[1]).abs() * MEGA;
    e.contact[0] = 0.06;
    let q = d.flux(&e, f[0], f[1]);
    let rev = Link {
        a: e.b,
        b: e.a,
        da: e.db,
        db: e.da,
        dz: -e.dz,
        ..e
    };
    let qr = d.flux(&rev, f[1], f[0]);
    let reverse_mass = (q[0] + qr[0]).abs();
    let reverse_heat = (q[1] + qr[1]).abs() * MEGA;

    // Independent series law for dry conduction, including sensor sides.
    // Leave the primary storage curves in place but remove moisture fluxes.
    for m in &mut p.materials {
        m.vapor = Some(vec![[0., -40.], [1000., -40.]]);
        m.liquid = vec![[0., -55.], [1000., -55.]];
        m.drying.clear();
        m.redistribution.clear();
    }
    let r = 0.06;
    let mut heat_err = 0_f64;
    let mut sensor_err = 0_f64;
    for ids in [[0, 1, 2], [2, 0, 1]] {
        p.cells = ids.map(Some).to_vec();
        p.contacts = ids
            .windows(2)
            .map(|pair| crate::project::Contact {
                pair: [pair[0], pair[1]],
                thermal: r,
                vapor: 0.,
                liquid: 0.,
            })
            .collect();
        let d = Domain::new(&p, false)?;
        let mut y = d.initial(20., 50.);
        for (i, t) in [24., 20., 16.].into_iter().enumerate() {
            y[2 * i + 1] = d.state_energy(i, t, y[2 * i]);
        }
        let f = d.locals(&y);
        let air = d.loads(None, 0., 0.);
        let nodes = d.chamber_nodes(&y, [air[0], air[1]], 1);
        for e in &d.edges {
            let a = f[e.a];
            let b = f[e.b];
            let ra = e.da / a.lambda;
            let rb = e.db / b.lambda;
            let exact = (a.t - b.t) / (ra + r + rb);
            let face_t = if e.b == 1 || ids[e.a] == 1 {
                a.t - exact * ra
            } else {
                b.t + exact * rb
            };
            let calculated = d.flux(e, a, b)[1] * MEGA / e.area;
            ensure!(
                calculated.is_finite() && nodes[e.b].0.is_finite(),
                "Nicht endliche Kontakttemperatur"
            );
            heat_err = heat_err.max((calculated - exact).abs());
            sensor_err = sensor_err.max((nodes[e.b].0 - face_t).abs());
        }
    }
    let ok = q0[0].abs() > 1e-10
        && dm < 1e-13
        && dh < 1e-7
        && reverse_mass < 1e-13
        && reverse_heat < 1e-7
        && heat_err < 1e-8
        && sensor_err < 1e-9;
    Ok(
        json!({"passed":ok,"ideal_mass_kg_m2s":q0[0],"near_zero_dm_kg_m2s":dm,
        "near_zero_dq_W_m2":dh,"reverse_dm_kg_m2s":reverse_mass,
        "reverse_dq_W_m2":reverse_heat,"series_dq_W_m2":heat_err,"sensor_error_K":sensor_err}),
    )
}

pub fn exchange_audit() -> Result<Value> {
    let contact = thermal_contact_audit()?;
    let mut p = Project::demo()?;
    p.axes = [vec![0., 0.02], vec![0., 0.02, 0.04], vec![0., 1.]];
    p.cells = vec![Some(0), Some(0)];
    p.is_3d = false;
    p.gravity = true;
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[0] = Boundary::new(Kind::Indoor);
    p.boundaries[0].emissivity = 0.9;
    p.materials[0].vapor = Some(vec![[0., -50.], [1000., -50.]]);
    p.materials[0].liquid = vec![[0., -12.], [1000., -9.]];
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 50.);
    for i in 0..2 {
        let w = d.materials[0].storage(150000. + 196.2 * i as f64);
        y[2 * i] = w;
        y[2 * i + 1] = d.state_energy(i, 20., w);
    }
    let f = d.locals(&y);
    let g = d.flux(&d.edges[0], f[0], f[1])[0];
    p.materials[0].liquid = vec![[0., -55.], [1000., -55.]];
    p.materials[0].vapor = Some(vec![[0., -30.], [1000., -30.]]);
    let d = Domain::new(&p, false)?;
    let mut air = d.loads(None, 0., 0.)[0];
    air.t = 25.;
    air.rh = 0.95;
    let f = d.locals(&d.initial(5., 65.))[0];
    let s = &d.faces[0];
    let node = d.outer(s, f, air);
    let cond = p.boundaries[0].beta * (air.rh * saturation(25.) - saturation(node.t));
    let exact = p.boundaries[0].h * (25. - node.t)
        + 0.9 * 5.670374419e-8 * (298.15_f64.powi(4) - (node.t + 273.15).powi(4))
        + cond * (LATENT + CV * 25. - CW * node.t);
    let err = (exact - f.lambda / s.dx * (node.t - 5.)).abs();
    let eq = d.outer(
        s,
        d.locals(&d.initial(20., 50.))[0],
        d.loads(None, 0., 0.)[0],
    );
    Ok(
        json!({"passed":contact["passed"]==true&&g.abs()<1e-14&&node.mass.abs()<1e-13&&node.rain<0.&&node.rh>0.99999&&err<1e-6&&eq.heat.abs()<1e-8&&eq.mass.abs()<1e-12, "thermal_contact":contact,
 "summary":format!("Hydrostatik {:.2e} kg/s · Kondensat {:.3} g/(m² h) · Energierest {:.2e} W/m²",g,-node.rain*3.6e6,err),
 "hydrostatic_kg_s":g,"surface_t":node.t,"net_kg_m2s":node.mass,"drain_kg_m2s":-node.rain,"heat_error_w_m2":err,"equilibrium_heat":eq.heat}),
    )
}
