use crate::value::*;
use std::sync::Arc;

pub(crate) const MAX_ROWS: u32 = 1_048_576;
pub(crate) const MAX_COLS: u32 = 16_384;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Coord {
    pub row: u32,
    pub col: u32,
    fixed_row: bool,
    fixed_col: bool,
}
impl Coord {
    pub fn parse(token: &str) -> Option<Self> {
        let b = token.as_bytes();
        let fixed_col = b.first() == Some(&b'$');
        let mut i = usize::from(fixed_col);
        let mut col = 0;
        while let Some(c) = b.get(i).filter(|v| v.is_ascii_alphabetic()) {
            col = col * 26 + (c.to_ascii_uppercase() - b'A' + 1) as u32;
            if col > MAX_COLS {
                return None;
            }
            i += 1;
        }
        let fixed_row = b.get(i) == Some(&b'$') || (col == 0 && fixed_col);
        if b.get(i) == Some(&b'$') {
            i += 1;
        }
        let row = if i == b.len() {
            0
        } else {
            if !b[i].is_ascii_digit() {
                return None;
            }
            let r = token[i..].parse().ok()?;
            if r == 0 || r > MAX_ROWS {
                return None;
            }
            r
        };
        (row > 0 || col > 0).then_some(Self {
            row,
            col,
            fixed_row,
            fixed_col,
        })
    }
    pub fn shift(&self, dr: i32, dc: i32) -> Res<(u32, u32)> {
        let mov = |x: u32, fixed: bool, delta: i32, max: u32| {
            if fixed || x == 0 {
                Ok(x)
            } else {
                x.checked_add_signed(delta)
                    .filter(|&v| v > 0 && v <= max)
                    .ok_or(Fault::Ref)
            }
        };
        Ok((
            mov(self.row, self.fixed_row, dr, MAX_ROWS)?,
            mov(self.col, self.fixed_col, dc, MAX_COLS)?,
        ))
    }
}
pub(crate) fn address(row: u32, mut col: u32) -> String {
    let mut letters = Vec::new();
    while col != 0 {
        col -= 1;
        letters.push((b'A' + (col % 26) as u8) as char);
        col /= 26;
    }
    let mut s: String = letters.into_iter().rev().collect();
    s.push_str(&row.to_string());
    s
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Add,
    Sub,
    FinalAdd,
    FinalSub,
    Mul,
    Div,
    Pow,
    Percent,
    Cat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Range,
    At,
}
/// Excel compensates cancellation only on the last addition/subtraction
/// of a formula or numeric sum. In a blank workbook the cutoff is strictly
/// below eight units in the last place of the left operand, including at a
/// power of two. Keep all intermediate results and genuine small magnitudes.
pub(crate) fn finish_sum(left: f64, result: f64) -> f64 {
    let exponent = |x: f64| x.abs().to_bits() >> 52;
    if left.is_finite() && exponent(result) + 49 < exponent(left) {
        0.
    } else {
        result
    }
}
impl Op {
    pub fn compare(self, o: std::cmp::Ordering) -> bool {
        match self {
            Self::Eq => o.is_eq(),
            Self::Ne => o.is_ne(),
            Self::Lt => o.is_lt(),
            Self::Le => o.is_le(),
            Self::Gt => o.is_gt(),
            Self::Ge => o.is_ge(),
            _ => false,
        }
    }
    pub fn apply(self, a: &Value, b: &Value) -> Res<Value> {
        use Op::*;
        a.fail()?;
        b.fail()?;
        Ok(match self {
            Eq | Ne | Lt | Le | Gt | Ge => self.compare(a.ord(b)?).into(),
            Cat => {
                let mut s = a.text()?;
                let t = b.text()?;
                if s.len() + t.len() > 131072 {
                    return Err(Fault::Value);
                }
                s.push_str(&t);
                s.into()
            }
            _ => {
                let x = a.number_coerced()?;
                let y = b.number_coerced()?;
                match self {
                    Add => x + y,
                    Sub => x - y,
                    FinalAdd => finish_sum(x, x + y),
                    FinalSub => finish_sum(x, x - y),
                    Mul => x * y,
                    Div => {
                        if y == 0. {
                            return Err(Fault::Div0);
                        } else {
                            x / y
                        }
                    }
                    Pow => crate::power::power(x, y)?,
                    Percent => x / 100.,
                    _ => return Err(Fault::Unsupported("operator".into())),
                }
                .into()
            }
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Missing,
    Const(Value),
    Point(Option<Arc<str>>, Coord),
    Name(Option<Arc<str>>, Arc<str>),
    Unary(Op, Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(Arc<str>, Vec<Expr>),
    List(usize, Vec<Expr>),
}
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(Arc<str>),
    String(Arc<str>),
    Number(f64),
    Err(Fault),
    Op(Op),
    Bang,
    Left,
    Right,
    Comma,
    Start,
    End,
    Semi,
    Eof,
}
fn syntax() -> Fault {
    Fault::Unsupported("syntax".into())
}
fn tokenize(raw: &str) -> Res<Vec<Token>> {
    if raw.len() > 65536 {
        return Err(Fault::Budget);
    }
    let s = raw.trim_start().strip_prefix('=').unwrap_or(raw).trim();
    let b = s.as_bytes();
    let mut i = 0;
    let mut v = Vec::new();
    while i < b.len() {
        if v.len() > 8192 {
            return Err(Fault::Budget);
        }
        let start = i;
        let c = b[i];
        i += 1;
        let tok = match c {
            b' ' | b'\t' | b'\n' | b'\r' => continue,
            b'=' => Token::Op(Op::Eq),
            b'!' => Token::Bang,
            b'(' => Token::Left,
            b')' => Token::Right,
            b'{' => Token::Start,
            b'}' => Token::End,
            b',' => Token::Comma,
            b';' => Token::Semi,
            b'&' => Token::Op(Op::Cat),
            b'%' => Token::Op(Op::Percent),
            b'@' => Token::Op(Op::At),
            b'+' => Token::Op(Op::Add),
            b'-' => Token::Op(Op::Sub),
            b'*' => Token::Op(Op::Mul),
            b'/' => Token::Op(Op::Div),
            b'^' => Token::Op(Op::Pow),
            b':' => Token::Op(Op::Range),
            b'<' | b'>' => Token::Op(match (c, b.get(i)) {
                (b'<', Some(b'>')) => {
                    i += 1;
                    Op::Ne
                }
                (b'<', Some(b'=')) => {
                    i += 1;
                    Op::Le
                }
                (b'>', Some(b'=')) => {
                    i += 1;
                    Op::Ge
                }
                (b'<', _) => Op::Lt,
                _ => Op::Gt,
            }),
            b'"' | b'\'' => {
                let mut t = String::new();
                loop {
                    let j = i;
                    while i < b.len() && b[i] != c {
                        i += 1;
                    }
                    if i == b.len() {
                        return Err(syntax());
                    }
                    t.push_str(&s[j..i]);
                    i += 1;
                    if b.get(i) != Some(&c) {
                        break;
                    }
                    t.push(c as char);
                    i += 1;
                }
                if c == b'"' {
                    Token::String(t.into())
                } else {
                    Token::Word(t.into())
                }
            }
            b'#' => {
                let word = [
                    "#N/A", "#REF!", "#VALUE!", "#DIV/0!", "#NUM!", "#NAME?", "#NULL!",
                ]
                .into_iter()
                .find(|e| s[start..].starts_with(e))
                .ok_or_else(syntax)?;
                i = start + word.len();
                Token::Err(Fault::from_str(word))
            }
            b'0'..=b'9' | b'.' if c != b'.' || b.get(i).is_some_and(u8::is_ascii_digit) => {
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                if matches!(b.get(i), Some(b'e' | b'E')) {
                    i += 1;
                    if matches!(b.get(i), Some(b'+' | b'-')) {
                        i += 1;
                    }
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                Token::Number(s[start..i].parse().map_err(|_| syntax())?)
            }
            b'[' => return Err(Fault::Unsupported("external reference".into())),
            _ => {
                while i < b.len()
                    && (b[i].is_ascii_alphanumeric()
                        || b[i] >= 128
                        || matches!(b[i], b'_' | b'.' | b'$' | b'\\' | b'?'))
                {
                    i += 1;
                }
                if b.get(i) == Some(&b'[') {
                    let mut depth = 0;
                    while i < b.len() {
                        match b[i] {
                            b'[' => depth += 1,
                            b']' => depth -= 1,
                            b'\'' if i + 1 < b.len() => i += 1,
                            _ => (),
                        }
                        i += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    if depth != 0 {
                        return Err(syntax());
                    }
                }
                Token::Word(s[start..i].into())
            }
        };
        v.push(tok);
    }
    v.push(Token::Eof);
    Ok(v)
}
struct Parser {
    v: Vec<Token>,
    i: usize,
    depth: usize,
}
impl Parser {
    fn peek(&self) -> &Token {
        self.v.get(self.i).unwrap_or(&Token::Eof)
    }
    fn take(&mut self) -> Token {
        let tok = self.peek().clone();
        self.i += 1;
        tok
    }
    fn eat(&mut self, t: Token) -> bool {
        if *self.peek() == t {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: Token) -> Res<()> {
        if self.eat(t) { Ok(()) } else { Err(syntax()) }
    }
    fn expr(&mut self, min: u8) -> Res<Expr> {
        self.depth += 1;
        if self.depth > 128 {
            return Err(Fault::Budget);
        }
        let t = self.take();
        let mut sheet = None;
        let t = if self.eat(Token::Bang) {
            sheet = Some(match t {
                Token::Word(s) => s.to_uppercase().into(),
                Token::Number(n) => n.to_string().into(),
                _ => return Err(syntax()),
            });
            self.take()
        } else {
            t
        };
        let mut expr = match t {
            Token::Number(n)
                if (min == 10 || matches!(self.peek(), Token::Op(Op::Range)))
                    && n >= 1.
                    && n.fract() == 0. =>
            {
                Expr::Point(sheet, Coord::parse(&n.to_string()).ok_or_else(syntax)?)
            }
            Token::Number(n) => Expr::Const(n.into()),
            Token::String(s) => Expr::Const(Value::Text(s)),
            Token::Err(e) => Expr::Const(e.into()),
            Token::Word(s) if self.eat(Token::Left) => {
                let mut args = Vec::new();
                if !self.eat(Token::Right) {
                    loop {
                        args.push(if matches!(self.peek(), Token::Comma | Token::Right) {
                            Expr::Missing
                        } else {
                            self.expr(0)?
                        });
                        if self.eat(Token::Right) {
                            break;
                        }
                        self.expect(Token::Comma)?;
                    }
                }
                let s = s.to_ascii_uppercase();
                let s = s.strip_prefix("_XLFN.").unwrap_or(&s);
                Expr::Call(s.into(), args)
            }
            Token::Word(s) if s.eq_ignore_ascii_case("TRUE") || s.eq_ignore_ascii_case("FALSE") => {
                Expr::Const(s.eq_ignore_ascii_case("TRUE").into())
            }
            Token::Word(s) => {
                if let Some(coord) = Coord::parse(&s).filter(|k| {
                    k.row > 0 || min == 10 || matches!(self.peek(), Token::Op(Op::Range))
                }) {
                    Expr::Point(sheet, coord)
                } else {
                    Expr::Name(sheet, s.to_uppercase().into())
                }
            }
            Token::Left => {
                let ex = self.expr(0)?;
                self.expect(Token::Right)?;
                ex
            }
            Token::Start => {
                let mut width = 0;
                let mut items = Vec::new();
                loop {
                    let start = items.len();
                    loop {
                        items.push(self.expr(0)?);
                        if !self.eat(Token::Comma) {
                            break;
                        }
                    }
                    if width == 0 {
                        width = items.len()
                    }
                    if items.len() - start != width {
                        return Err(syntax());
                    }
                    if !self.eat(Token::Semi) {
                        break;
                    }
                }
                self.expect(Token::End)?;
                Expr::List(width, items)
            }
            Token::Op(op @ (Op::Add | Op::Sub | Op::At)) => {
                Expr::Unary(op, Box::new(self.expr(8)?))
            }
            _ => return Err(syntax()),
        };
        let mut ops = 0;
        while let Token::Op(op) = *self.peek() {
            use Op::*;
            let p = match op {
                Eq | Ne | Ge | Gt | Le | Lt => 1,
                Cat => 2,
                Add | Sub => 3,
                Mul | Div => 4,
                Pow => 5,
                Percent => 6,
                Range => 9,
                At | FinalAdd | FinalSub => return Err(syntax()),
            };
            if p < min {
                break;
            }
            ops += 1;
            if ops > 256 {
                return Err(Fault::Budget);
            }
            self.i += 1;
            expr = if op == Percent {
                Expr::Unary(op, Box::new(expr))
            } else {
                let mut rhs = self.expr(p + 1)?;
                if op == Range {
                    if let (Expr::Point(Some(s), _), Expr::Point(sheet @ None, _)) =
                        (&expr, &mut rhs)
                    {
                        *sheet = Some(s.clone());
                    }
                }
                // Parentheses are normally elided from the tree. Decide here
                // while (a-b), IF(...,a-b,...) and a-b are still distinct.
                let op = if self.depth == 1 && matches!(self.peek(), Token::Eof) {
                    match op {
                        Add => FinalAdd,
                        Sub => FinalSub,
                        other => other,
                    }
                } else {
                    op
                };
                Expr::Binary(op, Box::new(expr), Box::new(rhs))
            };
        }
        self.depth -= 1;
        Ok(expr)
    }
}
pub(crate) fn parse(text: &str) -> Res<Expr> {
    let mut p = Parser {
        v: tokenize(text)?,
        i: 0,
        depth: 0,
    };
    let expr = p.expr(0)?;
    p.expect(Token::Eof)?;
    Ok(expr)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expressions() {
        for s in [
            "1+1",
            "-2^2*1.1E-4",
            "IF(TRUE,,2)",
            "'A B''s'!A$2:$F2",
            "SUM(1:10)",
            "{1,2;3,4}",
            "SUM(A:A)",
            "IFERROR(#REF!,0)",
            r#"CONCATENATE("a""b",1)"#,
        ] {
            assert!(parse(s).is_ok(), "{s}")
        }
        for s in ["IF(", "A1 B3", "'abc!a1", "SUM([example]Sheet!A1)"] {
            assert!(parse(s).is_err(), "{s}")
        }
        assert_eq!(address(6, 16384), "XFD6");
        assert_eq!(
            Coord::parse("$XFD5").unwrap().shift(1, 1).unwrap(),
            (6, 16384)
        );
    }
}
