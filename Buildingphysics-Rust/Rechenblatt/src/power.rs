//! Excel arithmetic for both `^` and POWER. For a fractional exponent
//! rounding the logarithm and product separately is observable, for example
//! when a later comparison uses a nearly cancelling difference.
use crate::value::{Fault, Res};

fn integer_power(mut x: f64, mut n: f64) -> f64 {
    // At and above 2^53 all representable integers are even. Halving the
    // exponent also avoids saturating a conversion to an integer type.
    let mut value = 1.;
    while n >= 1. {
        if n % 2. == 1. {
            value *= x;
        }
        n = (n * 0.5).floor();
        if n >= 1. {
            x *= x;
        }
    }
    value
}

pub(crate) fn power(x: f64, exponent: f64) -> Res<f64> {
    if !x.is_finite() || !exponent.is_finite() {
        return Err(Fault::Num);
    }
    if x == 0. {
        return if exponent > 0. {
            Ok(0.)
        } else if exponent < 0. {
            Err(Fault::Div0)
        } else {
            Err(Fault::Num)
        };
    }
    let y = exponent.abs();
    let mut value = if y.fract() == 0. {
        integer_power(x, y)
    } else if y == 0.5 && x > 0. {
        x.sqrt()
    } else {
        // Real odd roots are defined for negative bases. A general
        // fractional exponent such as 2/3 is not a reciprocal odd integer.
        if x < 0. && y.recip() % 2. != 1. {
            return Err(Fault::Num);
        }
        crate::real::exp(crate::real::ln(x.abs()) * y).copysign(x)
    };
    if value.abs() < f64::MIN_POSITIVE {
        value = 0.;
    }
    if exponent < 0. {
        if value == 0. {
            return Err(Fault::Div0);
        }
        value = value.recip();
    }
    if !value.is_finite() {
        return Err(Fault::Num);
    }
    Ok(if value.abs() < f64::MIN_POSITIVE {
        0.
    } else {
        value
    })
}
