//! Circular and hyperbolic functions used together by layer transfer matrices.
//! Different system libraries can put the same construction on opposite
//! sides of a rounding boundary when a downstream value is converted to text.
use super::{Pair, exp};

pub(crate) fn sin(x: f64) -> f64 {
    circular(x, false)
}
pub(crate) fn cos(x: f64) -> f64 {
    circular(x, true)
}

fn circular(x: f64, cosine: bool) -> f64 {
    // Limit this short reduction to the interval covered by the tests.
    // Large arguments require a full range reduction from the platform.
    if !x.is_finite() || x.abs() > 64.0 {
        return if cosine { x.cos() } else { x.sin() };
    }
    if x == 0. {
        return if cosine { 1. } else { x };
    }
    // pi/2 split across two doubles. Reduce to [-pi/4, pi/4] before
    // choosing the sine or cosine series for the corresponding quadrant.
    let quarter = Pair(std::f64::consts::FRAC_PI_2, 6.123233995736766e-17);
    let steps = (x * std::f64::consts::FRAC_2_PI).round();
    let local = Pair(x, 0.).add(quarter.mul(Pair(-steps, 0.)));
    let quadrant = ((steps as i32) + i32::from(cosine)).rem_euclid(4);
    let sine = quadrant & 1 == 0;
    let u = local.mul(Pair(-local.0, -local.1));
    let series = series(u, sine);
    let y = if sine { local.mul(series).0 } else { series.0 };
    if quadrant >= 2 { -y } else { y }
}

// For |x| <= 1 the first omitted cosine term is bounded by 1/30!.
// Use -x^2 for circular functions and x^2 for hyperbolic sine.
fn series(square: Pair, odd: bool) -> Pair {
    let mut sum = Pair::ONE;
    for i in (1..=14).rev() {
        let n = 2 * i + i32::from(odd);
        sum = Pair::ONE.add(sum.mul(square).div(Pair(f64::from(n * (n - 1)), 0.)));
    }
    sum
}

pub(crate) fn sinh(x: f64) -> f64 {
    if !x.is_finite() || x == 0. {
        return x;
    }
    // Avoid subtracting two nearly equal exponentials around zero.
    if x.abs() < 1. {
        let arg = Pair(x, 0.);
        return arg.mul(series(arg.mul(arg), true)).0;
    }
    if x.abs() >= 709. {
        return half_exp(x.abs()).copysign(x);
    }
    (exp(x) - exp(-x)) * 0.5
}

pub(crate) fn cosh(x: f64) -> f64 {
    if !x.is_finite() {
        return x.abs();
    }
    if x.abs() >= 709. {
        return half_exp(x.abs());
    }
    // Match the separate roundings of EXP(x) and EXP(-x) observed in
    // the blank Excel test, even when the final sum is very close to 2.
    (exp(x) + exp(-x)) * 0.5
}

// At this magnitude the inverse exponential cannot affect the last bit.
// EXP(x) itself can overflow even when EXP(x)/2 is still representable.
fn half_exp(x: f64) -> f64 {
    let r = exp(x * 0.5);
    (r * 0.5) * r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_uses_separately_rounded_exponentials() {
        for (x, expected) in [
            (0.001, 0x3ff000008637bdc2),
            (0.01, 0x3ff000346de27852),
            (0.125, 0x3ff0200aac16db6f),
            (1., 0x3ff8b07551d9f550),
            (7.8, 0x409311346c1db0f5),
        ] {
            assert_eq!(cosh(x).to_bits(), expected, "{x}");
            assert_eq!(cosh(-x).to_bits(), expected, "{x}");
        }
    }

    #[test]
    fn quadrants_limits_and_small_arguments() {
        use std::f64::consts::{FRAC_PI_2, PI};
        assert_eq!(sin(-0.).to_bits(), (-0.0_f64).to_bits());
        assert_eq!(sinh(-0.).to_bits(), (-0.0_f64).to_bits());
        assert_eq!((cos(0.), cosh(0.)), (1., 1.));
        assert_eq!(sin(FRAC_PI_2), 1.);
        assert_eq!(cos(PI), -1.);
        assert_eq!(cos(FRAC_PI_2), 6.123233995736766e-17);
        assert!(sin(f64::INFINITY).is_nan() && cos(f64::NAN).is_nan());
        assert!(sinh(f64::NAN).is_nan() && cosh(f64::NAN).is_nan());
        assert_eq!(cosh(f64::NEG_INFINITY), f64::INFINITY);
        assert_eq!(sinh(f64::NEG_INFINITY), f64::NEG_INFINITY);
        for x in [1e-100, 1e-13, 1e-9] {
            assert_eq!(sinh(x), x);
            assert_eq!(sin(x), x);
        }
        assert!(sinh(710.).is_finite() && cosh(710.).is_finite());
        assert!(sinh(711.).is_infinite() && cosh(711.).is_infinite());
        for i in -1024..=1024 {
            let x = f64::from(i) / 16.;
            assert_eq!(sin(x), -sin(-x));
            assert_eq!(cos(x), cos(-x));
            assert_eq!(sinh(x), -sinh(-x));
            assert_eq!(cosh(x), cosh(-x));
            assert!((sin(x).powi(2) + cos(x).powi(2) - 1.).abs() <= 2. * f64::EPSILON);
            assert!((sinh(x) - x.sinh()).abs() <= 4. * f64::EPSILON * cosh(x));
            assert!((cosh(x) - x.cosh()).abs() <= 4. * f64::EPSILON * cosh(x));
        }
    }

    #[test]
    #[ignore = "local output of Excel-Funktionen.ps1"]
    fn compare_blank_excel_functions() {
        let file = std::env::var_os("KIONOV_EXCEL_MATH").expect("KIONOV_EXCEL_MATH");
        let raw = std::fs::read_to_string(file).unwrap();
        let mut count = 0;
        let mut equal = [0; 4];
        for line in raw.lines() {
            let cells: Vec<_> = line
                .split_whitespace()
                .map(|s| {
                    assert_eq!(s.len(), 16);
                    let x = f64::from_bits(u64::from_str_radix(s, 16).unwrap());
                    assert!(x.is_finite());
                    x
                })
                .collect();
            let &[x, s, c, h, k, positive, negative] = cells.as_slice() else {
                panic!("columns")
            };
            assert_eq!(k, (positive + negative) * 0.5);
            if x.abs() >= 1. {
                assert_eq!(h, (positive - negative) * 0.5);
            }
            for (i, (a, b)) in [(sin(x), s), (cos(x), c), (sinh(x), h), (cosh(x), k)]
                .into_iter()
                .enumerate()
            {
                if a == b {
                    equal[i] += 1;
                }
                let tolerance = 4. * f64::EPSILON * if i < 2 { 1. } else { b.abs() };
                assert!((a - b).abs() <= tolerance, "{i}({x}): {a} / {b}");
            }
            count += 1;
        }
        assert_eq!(count, 3880);
        println!("Excel · {count} · exact SIN COS SINH COSH {equal:?}");
    }
}
