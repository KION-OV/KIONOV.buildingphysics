//! Supplementary helper on the local 1.3.7 worksheet. Its numbers are
//! diagnostic only and never populate WB-PT or the ground contact ledger.
use super::*;

pub const SHEET: &str = "Konstruktionen";

pub(super) fn allowed(k: Key) -> bool {
    matches!((k.row, k.col), (193..=198, 5) | (204..=207, 5 | 7..=9 | 39))
}

pub(crate) fn check(k: Key, value: &Input) -> Result<()> {
    value.check()?;
    ensure!(
        allowed(k)
            && (matches!(value, Input::Blank)
                || match (k.col, value) {
                    (5, Input::Text(_) | Input::Number(_)) => true,
                    (7 | 8, Input::Number(n)) => n.fract() == 0. && (1.0..=4.0).contains(n),
                    (9, Input::Number(n)) => *n >= 0.,
                    (39, Input::Number(n)) => n.fract() == 0. && (0.0..=2.0).contains(n),
                    _ => false,
                }),
        "Eingabe prüfen / Verificare dato · {SHEET}!{}",
        k.address()
    );
    Ok(())
}

// The four selectors were outside the old exchange scope. Preserve the
// total for historical files only for literal, identical factory zeroes.
// In particular an empty return is a change and must remain visible.
pub(super) fn factory_pair(t: &Template, k: Key, a: &Value, b: &Value) -> bool {
    k.col == 39
        && (204..=207).contains(&k.row)
        && t.book.sheets()[k.sheet as usize] == SHEET
        && a.number() == Some(0.)
        && b.number() == Some(0.)
        && t.book.stored(k).number() == Some(0.)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Helper {
    pub rows: Vec<Line>,
    pub total: Reading,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub row: u32,
    pub selection: Option<u32>,
    pub material: Option<u32>,
    pub length_m: Option<f64>,
    pub source_row: Option<u32>,
    pub u_value: Reading,
    pub capacity: Reading,
    pub lookup: Reading,
    pub psi: Reading,
    pub product: Reading,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Reading {
    fn new(v: Value) -> Self {
        Self {
            number: v.number(),
            error: matches!(v, Value::Error(_)).then(|| v.to_string()),
        }
    }
    pub fn display(&self, l: Lang) -> String {
        self.number
            .map(|n| l.num(n, 4))
            .or_else(|| self.error.clone())
            .unwrap_or_else(|| "–".into())
    }
    fn csv(&self) -> String {
        self.number
            .map(|n| n.to_string().replace('.', ","))
            .or_else(|| self.error.clone())
            .unwrap_or_default()
    }
}

impl Line {
    pub fn ready(&self) -> bool {
        self.source_row.is_some()
            && self.material.is_some_and(|x| x > 0)
            && self.length_m.is_some_and(|v| v > 0.)
    }
    pub fn inconsistent(&self) -> bool {
        match (self.u_value.number, self.lookup.number) {
            (Some(u), Some(v)) => (u - v).abs() > 1e-8 + 1e-10 * u.abs(),
            _ => self.selection.is_some(),
        }
    }
}

pub(super) fn read(
    t: &Template,
    fields: &Fields,
    calc: &mut Calculation<'_>,
) -> Result<Option<Helper>> {
    if !fields.keys().any(|k| k.starts_with("Konstruktionen!")) {
        return Ok(None);
    }
    let mut reading = |column: &str, row: u32| -> Result<Reading> {
        let k = t.book.key(SHEET, &format!("{column}{row}"))?;
        Ok(Reading::new(calc.value(k)))
    };
    let mut lines = Vec::new();
    for row in 204..=207 {
        let field = |col: &str| fields.get(&format!("{SHEET}!{col}{row}"));
        if !["E", "G", "H", "I", "AM"].iter().any(|col| {
            field(col).is_some_and(|v| {
                !matches!(v, Input::Blank) && (*col != "AM" || v.number() != Some(0.))
            })
        }) {
            continue;
        }
        let selection = field("G").and_then(Input::number).map(|v| v as u32);
        let mut source_row = None;
        if let Some(number) = selection {
            for source in 8..=11 {
                if reading("B", source)?.number == Some(f64::from(number)) {
                    source_row = Some(source);
                    break;
                }
            }
        }
        let (u_value, capacity) = if let Some(source) = source_row {
            (reading("G", source)?, reading("I", source)?)
        } else {
            (Reading::default(), Reading::default())
        };
        lines.push(Line {
            row,
            selection,
            material: reading("AM", row)?.number.map(|v| v as u32),
            length_m: field("I").and_then(Input::number),
            source_row,
            u_value,
            capacity,
            lookup: reading("AN", row)?,
            psi: reading("J", row)?,
            product: reading("K", row)?,
        });
    }
    if lines.is_empty() {
        return Ok(None);
    }
    Ok(Some(Helper {
        rows: lines,
        total: reading("K", 208)?,
    }))
}

pub fn notice(l: Lang) -> &'static str {
    l.t("Die Balkonhilfe liest für den U-Wert Spalte I (c innen). Der U-Wert steht in G. Werte getrennt prüfen. Keine Übernahme in die Wärmebrückenbilanz.",
        "Il calcolo dei balconi legge la colonna I (c interna) per la trasmittanza. Il valore U è in G. Verificare i dati separatamente. Nessun riporto nel bilancio dei ponti termici.")
}

impl Helper {
    pub(super) fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("Balkone.csv"))?;
        w.write_record([
            l.t("Zeile", "Riga"),
            l.t("G · Bauteil", "G · Elemento"),
            l.t("AM · Wandtyp", "AM · Materiale"),
            l.t("I · Länge m", "I · Lunghezza m"),
            l.t("Quellzeile", "Riga di origine"),
            "G · U W/(m²K)",
            l.t("I · c innen", "I · c interna"),
            l.t("AN · Lesewert", "AN · Valore letto"),
            "J · ψ W/(mK)",
            "K · W/K",
            l.t("Eingaben vollständig", "Dati completi"),
            l.t("G und AN weichen ab", "G e AN divergono"),
            l.t("Bilanz", "Bilancio"),
        ])?;
        let n = |v: Option<u32>| v.map(|x| x.to_string()).unwrap_or_default();
        let flag = |x: bool| {
            if x {
                l.t("Ja", "Sì").to_string()
            } else {
                l.t("Nein", "No").to_string()
            }
        };
        for q in &self.rows {
            w.write_record([
                q.row.to_string(),
                n(q.selection),
                n(q.material),
                q.length_m
                    .map(|x| x.to_string().replace('.', ","))
                    .unwrap_or_default(),
                n(q.source_row),
                q.u_value.csv(),
                q.capacity.csv(),
                q.lookup.csv(),
                q.psi.csv(),
                q.product.csv(),
                flag(q.ready()),
                flag(q.inconsistent()),
                notice(l).to_string(),
            ])?;
        }
        w.write_record([
            "208",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            &self.total.csv(),
            "",
            "",
            notice(l),
        ])?;
        w.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(row: u32, col: u32) -> Key {
        Key { sheet: 0, row, col }
    }

    #[test]
    fn only_door_captions_and_the_four_helper_rows_can_be_edited() {
        let total = (1..=240)
            .flat_map(|r| (1..=50).map(move |c| key(r, c)))
            .filter(|k| allowed(*k))
            .count();
        assert_eq!(total, 26);
        for (r, c) in [
            (193, 6),
            (192, 5),
            (199, 5),
            (204, 6),
            (204, 10),
            (204, 11),
            (204, 40),
            (208, 9),
            (203, 39),
            (208, 39),
        ] {
            assert!(check(key(r, c), &Input::Blank).is_err());
        }
        for (col, v) in [
            (39, 3.),
            (39, -1.),
            (39, 1.9),
            (7, 0.),
            (8, 5.),
            (9, -0.01),
            (9, f64::INFINITY),
        ] {
            assert!(check(key(207, col), &Input::Number(v)).is_err());
        }
        for (col, v) in [(39, 0.), (39, 2.), (7, 3.), (8, 4.), (9, 3.8)] {
            assert!(check(key(207, col), &Input::Number(v)).is_ok());
            assert!(check(key(207, col), &Input::from("Text")).is_err());
        }
        assert!(check(key(198, 5), &Input::from("Tür 6")).is_ok());
        assert!(check(key(193, 5), &Input::from("=X")).is_err());
    }

    #[test]
    #[ignore = "Uses the locally licensed 1.3.7 template"]
    fn balcony_cells_are_separate_from_the_annual_balance() -> Result<()> {
        let t = Template::load(None)?;
        let keys = t.inputs(SHEET)?;
        assert_eq!(keys.len(), 26);
        for k in keys {
            assert!(allowed(k));
            let zero = Value::Number(0.);
            assert_eq!(factory_pair(&t, k, &zero, &zero), k.col == 39);
            assert!(!factory_pair(&t, k, &Value::Empty, &zero));
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("Beispiel/Bauteile.kionovbp");
        let s = residential_example(Study::open(&src)?)?;
        let p = &s.project;
        let c = &p.cases[0];
        let mut cfg = Settings::for_case(p, c);
        let mut original = calculate(&t, p, c, &cfg, true)?;
        assert!(original.result.balconies.is_none());
        for i in 0..4 {
            let r = 204 + i;
            for (col, v) in [
                ("G", 3. + (i % 2) as f64),
                ("I", 2. + i as f64),
                ("AM", 1. + (i / 2) as f64),
            ] {
                cfg.fields
                    .insert(format!("{SHEET}!{col}{r}"), Input::Number(v));
            }
        }
        cfg.fields
            .insert(format!("{SHEET}!H204"), Input::Number(4.));
        cfg.fields
            .insert(format!("{SHEET}!E204"), Input::from("Balkon"));
        cfg.fields
            .insert(format!("{SHEET}!E193"), Input::from("Tür 1"));
        let mut probe = calculate(&t, p, c, &cfg, true)?;
        let data = probe.result.balconies.as_ref().unwrap();
        assert_eq!(data.rows.len(), 4);
        for x in &data.rows {
            eprintln!(
                "{} G={:?} I={:?} AN={:?} J={:?} K={:?}",
                x.row, x.u_value, x.capacity, x.lookup, x.psi, x.product
            );
            assert!(x.ready() && x.inconsistent());
            assert_eq!(x.source_row, Some(10 + x.row % 2));
            let rounded = (x.capacity.number.unwrap() * 100.).round() / 100.;
            assert_eq!(Some(rounded), x.lookup.number);
            assert!(x.u_value.number.unwrap() < 0.3 && x.capacity.number.unwrap() > 1.);
            if let Some(psi) = x.psi.number {
                assert!((x.product.number.unwrap() - psi * x.length_m.unwrap()).abs() < 1e-8);
            } else {
                assert!(x.psi.error.is_some() && x.product.error.is_some());
            }
        }
        assert_ne!(original.result.input_sha256, probe.result.input_sha256);
        assert!(probe.result.issues.iter().any(|k| k == "balcony-helper"));
        assert_eq!(original.result.values, probe.result.values);
        assert_eq!(original.result.errors, probe.result.errors);
        assert_eq!(
            serde_json::to_value(&original.result.months)?,
            serde_json::to_value(&probe.result.months)?
        );
        original.evaluated_cells.sort_unstable_by_key(|(k, _)| *k);
        probe.evaluated_cells.sort_unstable_by_key(|(k, _)| *k);
        assert_eq!(original.evaluated_cells.len(), probe.evaluated_cells.len());
        let mut changed = Vec::new();
        for ((k, a), (key, b)) in original
            .evaluated_cells
            .iter()
            .zip(probe.evaluated_cells.iter())
        {
            assert_eq!(k, key);
            if a != b {
                let name = t.book.label(*k);
                assert!(
                    name.starts_with("Konstruktionen!") && (204..=208).contains(&k.row),
                    "{name}"
                );
                changed.push(k.address());
            }
        }
        eprintln!(
            "BP-BALCONY {} {:?}",
            original.evaluated_cells.len(),
            changed
        );
        assert!(changed.iter().any(|x| x == "AN204"));
        Ok(())
    }
}
