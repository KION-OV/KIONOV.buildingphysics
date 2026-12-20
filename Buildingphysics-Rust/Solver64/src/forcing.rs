//! Adaptive inner tolerance for the *augmented* Newton search only.
//! Inspired by Eisenstat and Walker (1996), choice 2. Outer norm is
//! the scaled cell maximum, inner norm is the block-preconditioned
//! Euclidean norm. It is not a bound on the time discretisation error.
pub(super) const TIGHT: f64 = 1e-8;
pub(super) fn forcing(cap: f64, current: f64, previous: Option<f64>) -> f64 {
    if cap <= TIGHT || !current.is_finite() || current <= 2e-6 {
        return TIGHT;
    }
    // Shrink the forcing term as the nonlinear residual decreases.
    let ew = previous
        .filter(|x| *x > 0. && x.is_finite())
        .map_or(cap, |p| 0.9 * (current / p).powf(1.5));
    let local = cap * (current / 0.01).min(1.);
    ew.min(local).max(TIGHT)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tightening_and_disabled_setting() {
        for c in [0., 1e-8, 0.001, 0.01, 0.05] {
            assert_eq!(forcing(c, 0.1, None), c.max(TIGHT));
            assert_eq!(forcing(c, 1e-6, None), TIGHT);
            assert_eq!(forcing(c, 1e-6, Some(0.02)), TIGHT);
            for k in -10..=4 {
                let q = forcing(c, 10_f64.powi(k), Some(0.5));
                assert!(q >= TIGHT && q <= c.max(TIGHT));
            }
        }
        let a = forcing(0.01, 1e-3, Some(1.));
        assert!((a - 0.9 * 1e-3_f64.powf(1.5)).abs() < 1e-14);
        assert!(a < forcing(0.01, 1e-3, Some(1e-3)));
    }
}
