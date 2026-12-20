//! Compare the complete typed content of two ESPORTA files. A match of
//! exported records cannot establish that the source XLSM had no other data.
use super::*;
use crate::klimahaus::{csv_text, new_directory};
use companion::count;
use route::Inspection;

#[derive(Serialize, Default)]
pub struct Sheet {
    pub equal: usize,
    pub changed: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Serialize)]
pub struct Literal {
    pub kind: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    timestamp: Option<chrono::NaiveDateTime>,
}
impl Literal {
    fn new(v: &Value, time: bool, later: bool) -> Self {
        Self {
            kind: match v {
                Value::Number(_) => "number",
                Value::Text(_) => "text",
                Value::Bool(_) => "bool",
                Value::Error(_) => "error",
                Value::Empty => "missing",
            },
            text: v.to_string(),
            timestamp: if time {
                v.number().and_then(|v| timestamp(v, later))
            } else {
                None
            },
        }
    }

    pub fn clock(&self, l: Lang) -> String {
        self.timestamp.map_or_else(
            || self.text.clone(),
            |dt| {
                dt.format(l.t("%d.%m.%Y %H:%M:%S,%3f", "%d/%m/%Y %H:%M:%S,%3f"))
                    .to_string()
            },
        )
    }

    pub fn label(&self, l: Lang) -> String {
        let kind = match self.kind {
            "text" => l.t("Text", "Testo"),
            "bool" => l.t("Wahrheitswert", "Valore logico"),
            "number" => l.t("Zahl", "Numero"),
            "error" => l.t("Fehler", "Errore"),
            _ => return l.t("fehlt", "assente").to_owned(),
        };
        format!("{kind} · {}", self.text)
    }
}

#[derive(Serialize)]
pub struct Difference {
    pub xlsx: String,
    pub xlsm: Option<String>,
    pub first: Literal,
    pub second: Literal,
    pub time: bool,
}
impl Difference {
    pub fn category(&self, l: Lang) -> &'static str {
        if self.time {
            l.t("Zeitfeld im Export", "Orario di esportazione")
        } else if self.xlsm.as_deref().is_some_and(cost_field) {
            l.t("Kosten", "Costi")
        } else if self.xlsm.is_some() {
            l.t("Eingabe", "Dato di ingresso")
        } else {
            l.t("Ohne direkte Zuordnung", "Senza associazione diretta")
        }
    }
}

#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    pub first: Inspection,
    pub second: Inspection,
    pub sheets: BTreeMap<String, Sheet>,
    pub compared: usize,
    pub equal: usize,
    pub times: usize,
    pub direct_changes: usize,
    pub cost_changes: usize,
    pub differences: Vec<Difference>,
    pub pdf_sha256: String,
    approved: bool,
}

// The two DB rows observed in the 17-sheet writer store an Excel serial
// in seconds and a second value with fractions. Keep both in the report.
// Text, isolated numbers, unknown labels or an inconsistent pair are not
// classified as time values. This is not a proof of the time of creation.
fn time_values(a: &Value, b: &Value) -> bool {
    let (Some(a), Some(b)) = (a.number(), b.number()) else {
        return false;
    };
    let seconds = a * 86_400.;
    (1.0..2_958_466.).contains(&a)
        && (1.0..2_958_466.).contains(&b)
        && (seconds - seconds.round()).abs() < 0.0001
        && (b - a).abs() * 86_400. <= 1.0001
}
// Excel serials hold local wall-clock values, without a time zone. The
// fictitious 1900-02-29 cannot be displayed as a Gregorian date.
fn timestamp(serial: f64, later: bool) -> Option<chrono::NaiveDateTime> {
    use chrono::{NaiveDate, TimeDelta};
    let limit = if later { 2_957_004. } else { 2_958_466. };
    if !(1.0..limit).contains(&serial) || (!later && (60.0..61.0).contains(&serial)) {
        return None;
    }
    let base = if later {
        NaiveDate::from_ymd_opt(1904, 1, 1)
    } else if serial < 60. {
        NaiveDate::from_ymd_opt(1899, 12, 31)
    } else {
        NaiveDate::from_ymd_opt(1899, 12, 30)
    }?;
    base.and_hms_opt(0, 0, 0)?
        .checked_add_signed(TimeDelta::milliseconds(
            (serial * 86_400_000.).round() as i64
        ))
}

fn has_time_pair(book: &Book) -> Result<bool> {
    let get = |a| -> Result<_> { Ok(book.stored(book.key(DATA, a)?)) };
    let a = get("B403")?;
    let b = get("B404")?;
    Ok(get("A403")? == Value::from("DB")
        && get("A404")? == Value::from("DB")
        && time_values(&a, &b)
        && [&a, &b].into_iter().all(|v| {
            v.number()
                .and_then(|x| timestamp(x, book.uses_1904_calendar()))
                .is_some()
        }))
}

impl Report {
    pub fn other(&self) -> usize {
        self.differences.len() - self.times
    }

    pub fn summary(&self, l: Lang) -> String {
        let equal = count(self.equal);
        let all = count(self.compared);
        let time = count(self.times);
        let other = count(self.other());
        match l {
            Lang::De => format!(
                "{equal} von {all} Zellen gleich · {time} geänderte Zeitfelder · {other} weitere Unterschiede"
            ),
            Lang::It => format!(
                "{equal} su {all} celle uguali · {time} orari modificati · {other} altre differenze"
            ),
        }
    }

    pub fn scope(&self, l: Lang) -> &'static str {
        l.t("Geprüft sind Werte und Datentypen der beiden XLSX. Inhalte, die in beiden Exporten fehlen, lassen sich nur mit dem Original prüfen.",
        "Sono stati confrontati valori e tipi di dati dei due file XLSX. I dati mancanti in entrambi i file si verificano solo con l’originale.")
    }

    fn csv(&self, l: Lang) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        w.write_record(match l {
            Lang::De => [
                "XLSX", "XLSM", "Bereich", "Typ 1", "Wert 1", "Typ 2", "Wert 2",
            ],
            Lang::It => [
                "XLSX", "XLSM", "Sezione", "Tipo 1", "Valore 1", "Tipo 2", "Valore 2",
            ],
        })?;
        for d in &self.differences {
            w.write_record([
                csv_text(&d.xlsx),
                csv_text(d.xlsm.as_deref().unwrap_or_default()),
                d.category(l).to_owned(),
                d.first.kind.to_owned(),
                csv_text(&d.first.text),
                d.second.kind.to_owned(),
                csv_text(&d.second.text),
            ])?;
        }
        let mut raw = vec![0xef, 0xbb, 0xbf];
        raw.extend(w.into_inner()?);
        Ok(raw)
    }
}

pub fn check(
    t: &Template,
    original: &Path,
    second: &Path,
    expected: Option<&str>,
    out: &Path,
    l: Lang,
) -> Result<Report> {
    let (a, first, left) = route::read(t, original)?;
    ensure!(
        expected.is_none_or(|pin| pin == first.export_sha256),
        "Erste XLSX wurde geändert / Primo XLSX modificato"
    );
    let (b, next, right) = route::read(t, second)?;
    ensure!(
        first.excel_import
            && next.excel_import
            && a.book.sheets() == b.book.sheets()
            && a.book.compare_formulas(&b.book).date_system_equal,
        "Zwei Excel-Exporte mit 17 Blättern wählen / Scegliere due esportazioni Excel con 17 fogli"
    );
    ensure!(
        first.project == next.project
            && a.book.stored(a.book.key(DATA, "C2")?) == b.book.stored(b.book.key(DATA, "C2")?),
        "Projektbezeichnung weicht ab / Nome progetto diverso · Daten!C2"
    );
    ensure!(
        first.export_sha256 != next.export_sha256,
        "Identische Datei. Zweiten Export auswählen. / File identico. Scegliere la seconda esportazione."
    );
    let times = has_time_pair(&a.book)? && has_time_pair(&b.book)?;
    let sheets = a
        .book
        .sheets()
        .iter()
        .map(|name| (name.clone(), Sheet::default()))
        .collect();
    let mut report = Report {
        schema: "kionov.klimahaus.exports/1",
        first,
        second: next,
        sheets,
        compared: 0,
        equal: 0,
        times: 0,
        direct_changes: 0,
        cost_changes: 0,
        differences: Vec::new(),
        pdf_sha256: String::new(),
        approved: false,
    };
    let keys = a
        .book
        .cells()
        .chain(b.book.cells())
        .collect::<BTreeSet<_>>();
    for k in keys {
        let xlsx = a.book.label(k);
        let p = a.book.stored(k);
        let q = b.book.stored(k);
        let one = left.get(&xlsx);
        let two = right.get(&xlsx);
        ensure!(one.zip(two).is_none_or(|(a, b)| a == b), "XLSX · {xlsx}");
        let sheet = report
            .sheets
            .get_mut(&a.book.sheets()[k.sheet as usize])
            .context("XLSX")?;
        report.compared += 1;
        if p == q && one == two {
            report.equal += 1;
            sheet.equal += 1;
            continue;
        }
        if p.is_empty() {
            sheet.added += 1;
        } else if q.is_empty() {
            sheet.removed += 1;
        } else {
            sheet.changed += 1;
        }
        let xlsm = one.or(two).cloned();
        let time = times && xlsm.is_none() && matches!(xlsx.as_str(), "Daten!B403" | "Daten!B404");
        report.times += usize::from(time);
        report.direct_changes += usize::from(xlsm.is_some());
        report.cost_changes += usize::from(xlsm.as_deref().is_some_and(cost_field));
        report.differences.push(Difference {
            xlsx,
            xlsm,
            first: Literal::new(&p, time, a.book.uses_1904_calendar()),
            second: Literal::new(&q, time, b.book.uses_1904_calendar()),
            time,
        });
    }
    let pdf = crate::pdf::import::reexport::render(&report, l)?;
    report.pdf_sha256 = store::hash(&pdf);
    let csv = report.csv(l)?;
    let mut json = serde_json::to_value(&report)?;
    json["summary"] = report.summary(l).into();
    json["scope"] = report.scope(l).into();
    let bytes = serde_json::to_vec_pretty(&json)?;
    new_directory(out, |dir| {
        store::write(&dir.join("Exportvergleich.pdf"), &pdf)?;
        store::write(&dir.join("Exportvergleich.json"), &bytes)?;
        store::write(&dir.join("Unterschiede.csv"), &csv)?;
        ensure!(
            store::file_hash(original)? == report.first.export_sha256
                && store::file_hash(second)? == report.second.export_sha256
                && store::file_hash(&t.path)? == report.first.template_sha256,
            "Quelle geändert / Origine modificata"
        );
        Ok(())
    })?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_respect_the_workbook_calendar_and_retain_the_original_number() {
        let v = Value::Number(46_373.945_928_935_19);
        let a = Literal::new(&v, true, false);
        assert_eq!(a.clock(Lang::De), "17.12.2026 22:42:08,260");
        assert_eq!(a.clock(Lang::It), "17/12/2026 22:42:08,260");
        assert_eq!(a.text, v.to_string());
        assert_eq!(timestamp(46_373.5, false), timestamp(44_911.5, true));
        assert_eq!(
            timestamp(1., false).unwrap().to_string(),
            "1900-01-01 00:00:00"
        );
        assert_eq!(
            timestamp(61., false).unwrap().to_string(),
            "1900-03-01 00:00:00"
        );
        for x in [60., 60.9, -1., f64::NAN, 2_958_466.] {
            assert!(timestamp(x, false).is_none());
        }
        assert!(timestamp(2_957_004., true).is_none());
        assert!(Literal::new(&v, false, false).timestamp.is_none());
    }
    #[test]
    fn only_a_consistent_pair_of_numeric_serials_is_recognized() {
        let a = Value::Number(46_123.);
        for seconds in [-0.5, 0., 0.87] {
            assert!(time_values(&a, &Value::Number(46_123. + seconds / 86_400.)));
        }
        for b in [
            Value::from("46123"),
            Value::Empty,
            Value::Number(46_123.5),
            Value::Number(0.),
        ] {
            assert!(!time_values(&a, &b));
        }
        assert!(!time_values(&Value::Number(46_123. + 0.5 / 86_400.), &a));
        assert!(!time_values(&Value::Number(0.), &Value::Number(0.)));
    }
}
