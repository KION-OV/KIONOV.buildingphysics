//! Isothermal, massless vapour resistance between the indoor air film
//! and the hygroscopic substrate. Surface saturation is checked BEFORE
//! the coating. Excess condensate leaves at the common surface temperature.
//! Liquid transport through the coating and storage in the paint are absent.
//! The pressure behind the coating remains a separate unknown.
#[cfg(test)]
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Transfer {
    pub(super) outer: f64,      // air-facing vapour pressure [Pa]
    pub(super) vapor: f64,      // air to coating, positive in [kg/(m² s)]
    pub(super) liquid: f64,     // drainage at the air surface (negative)
    pub(super) derivative: f64, // d(total flux)/d(substrate suction)
}
/// The series path is solved in pressure using a single complementarity
/// condition. R is sd / vapour permeability of still air at surface T.
#[inline]
pub(super) fn split(beta: f64, r: f64, air: f64, sat: f64, inner: f64, k: f64) -> Transfer {
    let excess = beta * (air - sat);
    let loss = sat - inner;
    if excess > 0. && excess * r > loss {
        // Saturated paint: changing the substrate no longer changes the
        // supply from the room. It changes what must run off instead.
        Transfer {
            outer: sat,
            vapor: excess,
            liquid: loss / r - excess,
            derivative: inner / (r * k),
        }
    } else {
        let g = beta / (1. + r * beta);
        let vapor = g * (air - inner);
        Transfer {
            outer: inner + vapor * r,
            vapor,
            liquid: 0.,
            derivative: g * inner / k,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_series_and_active_condensation_both_have_consistent_tangents() {
        let beta = 3e-8;
        let r = 0.028 / crate::material::DELTA_AIR;
        let sat = 2000.;
        let temp = 293.15;
        let k = 461500. * temp;
        for (air, substrate, condensing) in [
            (750., 1400., false),
            (1600., 800., false),
            (2800., 1300., true),
        ] {
            let psi = -k * (substrate / sat as f64).ln();
            let at = |s: f64| split(beta, r, air, sat, sat * (-s / k).exp(), k);
            let f = at(psi);
            assert!((f.vapor - beta * (air - f.outer)).abs() < 1e-18);
            assert!((f.vapor + f.liquid - (f.outer - substrate) / r).abs() < 1e-18);
            assert_eq!(f.liquid < 0., condensing);
            if condensing {
                assert_eq!(f.outer, sat)
            } else {
                assert!((f.vapor - (air - substrate) / (1. / beta + r)).abs() < 1e-18);
            }
            let dy = |s| {
                let v = at(s);
                v.liquid + v.vapor
            };
            let fd = (dy(psi + 100.) - dy(psi - 100.)) / 200.;
            assert!((fd / f.derivative - 1.).abs() < 1e-8);
        }
    }

    fn single(sd: f64, beta: f64) -> Result<Domain> {
        let mut p = Project::demo()?;
        p.is_3d = false;
        p.cells = vec![Some(0)];
        p.layers.clear();
        p.axes = [vec![0., 0.02], vec![0., 1.], vec![0., 1.]];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.boundaries[0] = Boundary::new(Kind::Indoor);
        p.boundaries[0].beta = beta;
        p.boundaries[0].coating_sd_m = sd;
        p.materials[0].liquid = vec![[0., -50.], [1000., -50.]];
        p.materials[0].vapor = Some(vec![[0., -10.], [1000., -10.]]);
        p.materials[0].adsorption.clear();
        Domain::new(&p, false)
    }
    #[test]
    fn joint_thermal_solution_preserves_outer_and_substrate_pressures() -> Result<()> {
        for sd in [1e-5, 0.028, 0.1, 10.] {
            let beta = 3e-8;
            let d = single(sd, beta)?;
            for (ti, rhi, tw, rhw) in [
                (21., 0.63, 20., 34.),
                (18., 0.4, 22., 74.),
                (24., 0.98, 3., 33.),
            ] {
                let mut air = d.loads(None, 0., 0.)[0];
                air.t = ti;
                air.rh = rhi;
                let f = d.locals(&d.initial(tw, rhw))[0];
                let s = &d.faces[0];
                let node = d.outer(s, f, air);
                let rs = sd / (crate::material::DELTA_AIR * d.transport(node.t).0);
                let inner = node.material_rh * saturation(node.t);
                let outer = node.rh * saturation(node.t);
                let av = beta * (rhi * saturation(ti) - outer);
                let predicted = (outer - inner) / rs;
                assert!((av + node.rain - node.mass).abs() < 1e-16);
                assert!((node.mass - predicted).abs() < 1e-13);
                assert!((node.mass - f.vapor * (inner - f.pressure) / s.dx).abs() < 1e-12);
                assert!((0. ..=1.00000000001).contains(&node.rh));
                let net = (node.t - f.t) * f.lambda / s.dx
                    + node.mass * (LATENT + CV * upwind(node.mass, node.t, f.t));
                assert!(
                    node.rain <= 1e-19 && (node.heat - net).abs() < 2e-6,
                    "{net} {}",
                    node.heat
                );
                if node.rain < 0. {
                    assert!((node.rh - 1.).abs() < 1e-13 && node.material_rh < 1.);
                    let q = d.conditions[0].h * (ti - node.t)
                        + av * (LATENT + CV * ti)
                        + CW * node.t * node.rain;
                    assert!((node.heat - q).abs() < 1e-7);
                } else {
                    // Eliminating a dry isothermal coating must give
                    // the series coefficient in the full coupled solve.
                    let q = single(0., 1. / (1. / beta + rs))?;
                    let exact = q.outer(&q.faces[0], f, air);
                    assert!((node.t - exact.t).abs() < 1e-8);
                    assert!((node.mass - exact.mass).abs() < 1e-12);
                    assert!((node.material_rh - exact.rh).abs() < 1e-9);
                }
            }
        }
        Ok(())
    }
    #[test]
    fn no_silent_combination_with_liquid_film_or_invalid_data() -> Result<()> {
        let mut p = Project::demo()?;
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[0].coating_sd_m = 0.02;
        assert!(p.validate().is_err());
        p.boundaries[0].kind = Kind::Indoor;
        p.boundaries[0].coating_sd_m = -0.1;
        assert!(p.validate().is_err());
        p.boundaries[0].coating_sd_m = 0.2;
        p.physics.faces = false;
        assert!(p.validate().is_err());
        Ok(())
    }
}
