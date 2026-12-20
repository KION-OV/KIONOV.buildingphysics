//! Windows PowerShell 5.1 used a decimal intermediate when reading old JSON.
//! Keep the direct comparison untouched. Reconstruct the conversion solely
//! from the planned inputs, never from saved cell values or formulas.
use super::*;

#[derive(Clone, Serialize, Deserialize)]
pub struct Shift {
    pub address: String,
    pub local: f64,
    pub saved: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Precision {
    pub inputs: Vec<Shift>,
    pub windows_decimal: bool,
    pub encoded: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<cells::Audit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_input_sha256: Option<String>,
}

pub(in crate::klimahaus::static137) fn windows_decimal(n: f64) -> f64 {
    // Match the exact JSON representation produced by report::transfer.
    // The legacy decimal path is limited to plain decimal tokens. Do not
    // extrapolate to exponents, subnormals or larger System.Decimal scales.
    let Ok(token) = serde_json::to_string(&n) else {
        return n;
    };
    let Some((whole, fraction)) = token.split_once('.') else {
        return n;
    };
    if fraction.len() > 19 || !fraction.bytes().all(|c| c.is_ascii_digit()) {
        return n;
    }
    let Ok(integer) = format!("{}{fraction}", whole.trim_start_matches('-')).parse::<u64>() else {
        return n;
    };
    let out = (integer as f64) / (10_u64.pow(fraction.len() as u32) as f64);
    out.copysign(n)
}

fn single_step(local: f64, saved: f64) -> bool {
    local.is_finite()
        && saved.is_finite()
        && local.signum() == saved.signum()
        && local.to_bits().abs_diff(saved.to_bits()) == 1
        && windows_decimal(local) == saved
}

fn atom(s: &str) -> Option<(&str, f64)> {
    let (tag, body) = s.strip_prefix("<F")?.split_once('>')?;
    if tag.is_empty() || !tag.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let v = body
        .strip_suffix(&format!("</F{tag}>"))?
        .replace(',', ".")
        .parse::<f64>()
        .ok()?;
    v.is_finite().then_some((tag, v))
}
pub(in crate::klimahaus::static137) fn close_atoms(a: &str, b: &str) -> bool {
    let (Some((ka, va)), Some((kb, vb))) = (atom(a), atom(b)) else {
        return false;
    };
    ka == kb && va != vb && (va - vb).abs() <= 1.1e-14 * va.abs().max(vb.abs())
}

impl Precision {
    pub(super) fn observe(fields: &Fields, differences: Vec<Shift>) -> Option<Self> {
        if differences.is_empty() {
            return None;
        }
        let expected = fields
            .values()
            .filter_map(Input::number)
            .filter(|&v| windows_decimal(v) != v)
            .count();
        let windows_decimal = expected == differences.len()
            && differences.iter().all(|s| single_step(s.local, s.saved));
        Some(Self {
            inputs: differences,
            windows_decimal,
            encoded: vec![],
            control: None,
            control_input_sha256: None,
        })
    }

    pub(super) fn compare(
        &mut self,
        t: &Template,
        run: &Run,
        reference: &Book,
        raw: &cells::Audit,
    ) -> Result<()> {
        if !self.windows_decimal
            || raw.total.changed == 0
            || raw.total.changed != raw.total.differences()
        {
            return Ok(());
        }
        let Some(sheet) = raw
            .sheets
            .iter()
            .find(|s| s.sheet == "Radix" && s.complete_helper)
        else {
            return Ok(());
        };
        if sheet.counts.changed != raw.total.changed || sheet.examples.len() != raw.total.changed {
            return Ok(());
        }
        // Never allow an arbitrary label, code, number, formula, error, missing
        // result or unlisted difference to qualify as a precision discrepancy.
        let mut encoded = Vec::new();
        for f in &sheet.examples {
            if f.reason != cells::Reason::Value {
                return Ok(());
            }
            let key = t.book.key(&sheet.sheet, &f.address)?;
            let other = reference.key(&sheet.sheet, &f.address)?;
            if key.col != 3 || !reference.is_formula(other) {
                return Ok(());
            }
            let Some((_, Value::Text(a))) = run.evaluated_cells.iter().find(|(k, _)| *k == key)
            else {
                return Ok(());
            };
            let Value::Text(b) = reference.stored(other) else {
                return Ok(());
            };
            if !close_atoms(a, &b) {
                return Ok(());
            }
            encoded.push(format!("{}!{}", sheet.sheet, f.address));
        }
        let mut fields = run.plan.fields.clone();
        for input in fields.values_mut() {
            if let Input::Number(v) = input {
                *v = windows_decimal(*v);
            }
        }
        let check = cells::control(t, &fields, reference, run.result.weather.as_ref())?;
        self.encoded = encoded;
        self.control_input_sha256 = Some(store::fingerprint(&fields));
        self.control = Some(check);
        Ok(())
    }

    pub(super) fn explains(&self, raw: &cells::Audit) -> bool {
        let Some(control) = &self.control else {
            return false;
        };
        let Some(sheet) = raw
            .sheets
            .iter()
            .find(|s| s.sheet == "Radix" && s.complete_helper)
        else {
            return false;
        };
        self.windows_decimal
            && !self.inputs.is_empty()
            && !self.encoded.is_empty()
            && self.inputs.iter().all(|s| single_step(s.local, s.saved))
            && self
                .control_input_sha256
                .as_ref()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            && raw.total.changed == raw.total.differences()
            && self.encoded.len() == raw.total.changed
            && sheet.counts.changed == self.encoded.len()
            && self.encoded.len() == sheet.examples.len()
            && self.encoded.iter().zip(&sheet.examples).all(|(name, s)| {
                s.reason == cells::Reason::Value && *name == format!("Radix!{}", s.address)
            })
            && control.matches()
            && control.total.evaluated == raw.total.evaluated
            && control
                .sheets
                .iter()
                .map(|s| (&s.sheet, s.expected, s.complete_helper, s.counts.evaluated))
                .eq(raw
                    .sheets
                    .iter()
                    .map(|s| (&s.sheet, s.expected, s.complete_helper, s.counts.evaluated)))
    }

    pub(super) fn write(&self, dir: &Path) -> Result<()> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        w.write_record([
            "Zelle / Cella",
            "KIONOV",
            "XLSM",
            "KIONOV IEEE 754",
            "XLSM IEEE 754",
            "Windows PowerShell 5.1",
        ])?;
        for q in &self.inputs {
            let mut addr = q.address.clone();
            if addr.trim_start().starts_with(['=', '+', '-', '@']) {
                addr.insert(0, '\'');
            }
            w.write_record([
                addr,
                q.local.to_string().replace('.', ","),
                q.saved.to_string().replace('.', ","),
                format!("0x{:016X}", q.local.to_bits()),
                format!("0x{:016X}", q.saved.to_bits()),
                if self.windows_decimal {
                    "1".to_string()
                } else {
                    "0".to_string()
                },
            ])?;
        }
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(w.into_inner()?);
        store::write(&dir.join("Zahlenuebergabe.csv"), &bytes)?;
        if let Some(control) = &self.control {
            let destination = dir.join("Rundungsprobe");
            std::fs::create_dir(&destination)?;
            cells::write(&destination, control)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_decimal_path_requires_the_exact_adjacent_value() {
        for (local, stored) in [
            (1.9999999999999998, 2.),
            (28.400000000000002, 28.4),
            (31.090400000000006, 31.09040000000001),
            (95.32959999999999, 95.3296),
            (10.474800000000005, 10.474800000000004),
            (-1.9999999999999998, -2.),
        ] {
            assert!(single_step(local, stored), "{local} -> {stored}");
            assert!(!single_step(stored, local));
            assert!(!single_step(local, local));
        }
        assert!(!single_step(2., 2.0000000000000004));
        assert_eq!(windows_decimal(4e-26), 4e-26);
        assert_eq!(windows_decimal(-0.).to_bits(), (-0.0f64).to_bits());
    }

    #[test]
    fn only_a_small_rounding_difference_in_the_same_numeric_tag_is_eligible() {
        let a = "<F17>1,99999999999999</F17>";
        assert!(close_atoms(a, "<F17>2</F17>"));
        for b in [
            "<F18>2</F18>",
            "<F17>2</F18>",
            "<F17>NaN</F17>",
            "2",
            "<F17>2,01</F17>",
            "<FX>2</FX>",
            "<F17>2</F17>extra",
            a,
        ] {
            assert!(!close_atoms(a, b), "{b}");
        }
    }
}
