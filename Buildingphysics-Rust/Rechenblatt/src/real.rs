//! Deterministic real operations for spreadsheet calculations.
//! The Windows and Linux runtime libraries may differ by one ulp in exp.
//! Close to cancellation a downstream IF can turn that into a different
//! discrete result. Keep the low part during range reduction and summation,
//! then round each spreadsheet operation to one f64.
use std::f64::consts::{LN_2, LOG2_E, SQRT_2};

mod trig;
pub(crate) use trig::{cos, cosh, sin, sinh};

#[derive(Clone, Copy)]
struct Pair(f64, f64);

impl Pair {
    const ONE: Self = Self(1., 0.);
    // Residual after subtracting the nearest f64 from ln(2).
    const LOG_TWO: Self = Self(LN_2, 2.3190468138462996e-17);

    fn sum(a: f64, b: f64) -> Self {
        let s = a + b;
        let v = s - a;
        Self(s, (a - (s - v)) + (b - v))
    }
    fn add(self, b: Self) -> Self {
        let hi = Self::sum(self.0, b.0);
        Self::sum(hi.0, hi.1 + (self.1 + b.1))
    }
    fn mul(self, b: Self) -> Self {
        let hi = self.0 * b.0;
        let lo = self.0.mul_add(b.0, -hi) + (self.0 * b.1 + self.1 * b.0);
        Self::sum(hi, lo)
    }
    fn div(self, b: Self) -> Self {
        let hi = self.0 / b.0;
        let remainder = (-hi).mul_add(b.0, self.0) + (self.1 - hi * b.1);
        Self::sum(hi, remainder / b.0)
    }
}

pub(crate) fn ln(mut x: f64) -> f64 {
    if !x.is_finite() || x <= 0. {
        return x.ln();
    }
    let mut shift = 0;
    if x < f64::MIN_POSITIVE {
        x *= 18014398509481984.;
        shift = -54;
    }
    let mut exponent = (x.to_bits() >> 52) as i32 - 1023 + shift;
    let mut m = f64::from_bits((x.to_bits() & ((1u64 << 52) - 1)) | (1023u64 << 52));
    if m > SQRT_2 {
        m *= 0.5;
        exponent += 1;
    }
    // ln(m) = 2 atanh(z), |z| <= 0.172.
    let z = Pair(m - 1., 0.).div(Pair::sum(m, 1.));
    let square = z.mul(z);
    let mut sum = Pair(0., 0.);
    for i in (0..15).rev() {
        sum = sum
            .mul(square)
            .add(Pair::ONE.div(Pair((2 * i + 1) as f64, 0.)));
    }
    let local = z.mul(sum);
    let offset = Pair::LOG_TWO.mul(Pair(exponent as f64, 0.));
    offset.add(local.add(local)).0
}

pub(crate) fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > 710. {
        return f64::INFINITY;
    }
    if x < -709. {
        return 0.;
    }
    let n = (x * LOG2_E).round() as i32;
    let r = Pair(x, 0.).add(Pair::LOG_TWO.mul(Pair(-f64::from(n), 0.)));
    // |r| <= ln(2)/2. The remaining Taylor terms are below 4e-28.
    let mut sum = Pair::ONE;
    for k in (1..=19).rev() {
        sum = Pair::ONE.add(sum.mul(r).div(Pair(k as f64, 0.)));
    }
    let y = if n > 1023 {
        (sum.0 * 2.) * f64::from_bits(2046u64 << 52)
    } else if n < -1022 {
        0.
    } else {
        sum.0 * f64::from_bits(((n + 1023) as u64) << 52)
    };
    if y < f64::MIN_POSITIVE { 0. } else { y }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic_limits_and_inverses() {
        assert_eq!(ln(1.), 0.);
        assert_eq!(exp(0.), 1.);
        assert_eq!(ln(2.), LN_2);
        assert!(ln(-1.).is_nan() && ln(0.).is_infinite());
        assert_eq!(ln(f64::from_bits(1)), -744.4400719213812);
        assert_eq!(
            ln(f64::from_bits(1f64.to_bits() + 1)),
            2.2204460492503128e-16
        );
        assert_eq!(
            ln(f64::from_bits(1f64.to_bits() - 1)),
            -1.1102230246251565e-16
        );
        assert_eq!(exp(4.), 54.598150033144236);
        assert_eq!(exp(-709.), 0.);
        assert_eq!(exp(-708.), 3.307553003638408e-308);
        assert!(exp(709.).is_finite());
        assert!(exp(710.).is_infinite());
        for v in -708..=709 {
            let f = f64::from(v);
            assert!((ln(exp(f)) - f).abs() <= 2. * f64::EPSILON * f.abs().max(1.));
        }
    }
}
