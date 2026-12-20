use std::{cmp::Ordering, fmt, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Ref,
    Name,
    Value,
    Div0,
    Num,
    Na,
    Null,
    Spill,
    // These are runtime limitations, never legitimate spreadsheet results.
    Unsupported(Arc<str>),
    Cycle,
    Budget,
}
impl Fault {
    pub fn engine(&self) -> bool {
        matches!(self, Self::Unsupported(_) | Self::Cycle | Self::Budget)
    }
    pub(crate) fn from_str(s: &str) -> Self {
        match s {
            "#REF!" => Self::Ref,
            "#NAME?" => Self::Name,
            "#VALUE!" => Self::Value,
            "#DIV/0!" => Self::Div0,
            "#NUM!" => Self::Num,
            "#N/A" => Self::Na,
            "#NULL!" => Self::Null,
            "#SPILL!" => Self::Spill,
            _ => Self::Unsupported("error type".into()),
        }
    }
}
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ref => "#REF!",
            Self::Name => "#NAME?",
            Self::Value => "#VALUE!",
            Self::Div0 => "#DIV/0!",
            Self::Num => "#NUM!",
            Self::Na => "#N/A",
            Self::Null => "#NULL!",
            Self::Spill => "#SPILL!",
            Self::Budget => "#LIMIT!",
            Self::Cycle => "#CYCLE!",
            Self::Unsupported(reason) => return write!(f, "#UNSUPPORTED({reason})"),
        })
    }
}
impl std::error::Error for Fault {}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Empty,
    Number(f64),
    Text(Arc<str>),
    Bool(bool),
    Error(Fault),
}
impl From<f64> for Value {
    fn from(n: f64) -> Self {
        if n.is_finite() {
            Self::Number(n)
        } else {
            Self::Error(Fault::Num)
        }
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::Text(s.into())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::Text(s.into())
    }
}
impl From<Fault> for Value {
    fn from(e: Fault) -> Self {
        Self::Error(e)
    }
}
pub(crate) type Res<T> = Result<T, Fault>;

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => Ok(()),
            Self::Number(n) if *n == 0. => f.write_str("0"),
            Self::Number(n) => write!(f, "{n}"),
            Self::Text(s) => f.write_str(s),
            Self::Bool(b) => f.write_str(if *b { "TRUE" } else { "FALSE" }),
            Self::Error(e) => e.fmt(f),
        }
    }
}
impl Value {
    pub fn number(&self) -> Option<f64> {
        if let Self::Number(n) = self {
            Some(*n)
        } else {
            None
        }
    }
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }
    pub fn same(&self, other: &Self, absolute: f64, relative: f64) -> bool {
        match (self, other) {
            (Self::Number(x), Self::Number(y)) => {
                (x - y).abs() <= absolute.max(relative * x.abs().max(y.abs()))
            }
            _ => self == other,
        }
    }
    pub(crate) fn number_coerced(&self) -> Res<f64> {
        match self {
            Self::Empty => Ok(0.),
            Self::Number(n) => Ok(*n),
            Self::Bool(b) => Ok(u8::from(*b) as f64),
            Self::Text(s) => {
                let t = s.trim();
                let (t, k) = if let Some(t) = t.strip_suffix('%') {
                    (t.trim(), 0.01)
                } else {
                    (t, 1.)
                };
                t.replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .map(|x| x * k)
                    .ok_or(Fault::Value)
            }
            Self::Error(e) => Err(e.clone()),
        }
    }
    pub(crate) fn boolean(&self) -> Res<bool> {
        match self {
            Self::Text(s) if s.eq_ignore_ascii_case("true") => Ok(true),
            Self::Text(s) if s.eq_ignore_ascii_case("false") => Ok(false),
            Self::Text(_) => Err(Fault::Value),
            _ => Ok(self.number_coerced()? != 0.),
        }
    }
    pub(crate) fn text(&self) -> Res<String> {
        if let Self::Error(e) = self {
            return Err(e.clone());
        }
        // Both supported workbook locales use a decimal comma. Excel's
        // General format uses at most 15 significant decimal digits.
        if let Self::Number(n) = self {
            if *n == 0. {
                return Ok("0".into());
            }
            let exp = n.abs().log10().floor() as i32;
            if !(-9..15).contains(&exp) {
                let raw = format!("{n:.14E}");
                let (mantissa, exponent) = raw.split_once('E').ok_or(Fault::Value)?;
                let mantissa = mantissa
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",");
                return Ok(format!(
                    "{mantissa}E{:+03}",
                    exponent.parse::<i32>().map_err(|_| Fault::Value)?
                ));
            }
            let digits = (14 - exp) as usize;
            if digits == 0 {
                return Ok(format!("{n:.0}"));
            }
            let s = format!("{n:.digits$}");
            return Ok(s
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ","));
        }
        Ok(self.to_string())
    }
    pub(crate) fn ord(&self, b: &Self) -> Res<Ordering> {
        use Value::*;
        Ok(match (self, b) {
            (Error(e), _) | (_, Error(e)) => return Err(e.clone()),
            (Empty, Empty) => Ordering::Equal,
            (Empty, Bool(y)) => false.cmp(y),
            (Bool(x), Empty) => x.cmp(&false),
            (Empty, Text(y)) => "".cmp(y.as_ref()),
            (Text(x), Empty) => x.as_ref().cmp(""),
            (Empty, Number(y)) => 0f64.partial_cmp(y).ok_or(Fault::Num)?,
            (Number(x), Empty) => x.partial_cmp(&0.).ok_or(Fault::Num)?,
            (Bool(x), Bool(y)) => x.cmp(y),
            (Text(x), Text(y)) => {
                if x.eq_ignore_ascii_case(y) {
                    Ordering::Equal
                } else {
                    x.to_uppercase().cmp(&y.to_uppercase())
                }
            }
            (Number(x), Number(y)) => x.partial_cmp(y).ok_or(Fault::Num)?,
            (Number(_), _) | (_, Bool(_)) => Ordering::Less,
            (_, Number(_)) | (Bool(_), _) => Ordering::Greater,
        })
    }
    pub(crate) fn fail(&self) -> Res<()> {
        if let Self::Error(e) = self {
            if e.engine() {
                return Err(e.clone());
            }
        }
        Ok(())
    }
    pub(crate) fn present(self) -> Self {
        if self.is_empty() {
            Self::Number(0.)
        } else {
            self
        }
    }
}
