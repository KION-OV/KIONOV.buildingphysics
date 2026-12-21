//! Two local calculations with the same model inputs. An XLSX cannot
//! establish which hourly temperatures and humidities an XLSM contains.
use super::*;

#[derive(Serialize)]
pub struct Local {
    verified_by_xlsx: bool,
    #[serde(flatten)]
    pub basis: Basis,
}

#[derive(Serialize)]
#[serde(tag = "basis", rename_all = "snake_case")]
pub enum Basis {
    Template,
    Unavailable,
    Station {
        vs_template: climate::Audit,
        values: BTreeMap<&'static str, Delta>,
    },
}

#[derive(Serialize)]
pub struct Delta {
    pub unit: &'static str,
    pub template: Option<f64>,
    pub station: Option<f64>,
    pub delta: Option<f64>,
}

fn number(value: Value) -> Option<f64> {
    match value {
        Value::Number(x) if x.is_finite() => Some(x),
        _ => None,
    }
}

impl Delta {
    fn new(unit: &'static str, a: Value, b: Value) -> Self {
        let template = number(a);
        let station = number(b);
        Self {
            unit,
            template,
            station,
            delta: template
                .zip(station)
                .map(|(a, b)| b - a)
                .filter(|x| x.is_finite()),
        }
    }
}

impl Local {
    pub(super) fn assess(
        t: &Template,
        fields: &Fields,
        source: Option<&climate::Source>,
    ) -> Result<Self> {
        let basis = match source {
            None => Basis::Template,
            Some(source) => compare(t, fields, source)?,
        };
        Ok(Self {
            verified_by_xlsx: false,
            basis,
        })
    }
}

fn compare(t: &Template, fields: &Fields, source: &climate::Source) -> Result<Basis> {
    let mut station = t.evaluate(fields)?;
    let Ok(vs_template) = climate::apply_against_template(t, &mut station, source) else {
        // A missing, changed or unsuitable station must not invalidate an
        // otherwise readable export, or silently fall back to template data.
        return Ok(Basis::Unavailable);
    };
    let mut template = t.evaluate(fields)?;
    let costs = fields
        .iter()
        .any(|(key, value)| cost_field(key) && outgoing::filled(value));
    let mut values = BTreeMap::new();
    for m in metrics() {
        let energy = matches!(
            m.id,
            "heat"
                | "cool"
                | "primary"
                | "co2"
                | "nonrenewable"
                | "renewable"
                | "cool_total"
                | "dehumidification"
                | "pv_used"
                | "pv_export"
                | "pv_coverage"
                | "pv_used_share"
        );
        let economic = matches!(
            m.id,
            "global_cost"
                | "user_cost"
                | "global_primary"
                | "cool_cost"
                | "aux_cost"
                | "light_cost"
        );
        if energy || (costs && economic) {
            let key = t.book.key(m.sheet, m.cell)?;
            values.insert(
                m.id,
                Delta::new(m.unit, template.value(key), station.value(key)),
            );
        }
    }
    Ok(Basis::Station {
        vs_template,
        values,
    })
}

/// The status of the model series and the contents of a saved project are
/// separate questions. Only a comparison with the XLSM can answer the latter.
pub fn advice(l: Lang) -> &'static str {
    l.t(
        "Die XLSX belegt das Stundenklima nicht. Alle 8.760 Stunden in der gespeicherten XLSM prüfen.",
        "Il file XLSX non documenta il clima orario. Verificare tutte le 8.760 ore nel file XLSM salvato.",
    )
}

impl Local {
    pub fn summary(&self, l: Lang) -> String {
        match &self.basis {
            Basis::Template => l.t(
                "Lokal sind die Stundenwerte der Vorlage aktiv. Keine Station gewählt.",
                "Il calcolo locale usa i valori orari del modello. Nessuna stazione selezionata.",
            ).into(),
            Basis::Unavailable => l.t(
                "Keine Gegenrechnung möglich. Stationsdatei, Prüfsumme und Standort prüfen.",
                "Confronto non disponibile. Verificare il file della stazione, la somma di controllo e la località.",
            ).into(),
            Basis::Station { vs_template, values } => {
                let name = vs_template.profile.as_ref().map(|p| p.source.station.as_str()).unwrap_or("–");
                let n = if vs_template.changed == 8760 { "8.760".into() } else { vs_template.changed.to_string() };
                let mut summary = match l {
                    Lang::De => format!("Lokal · {name} · {n} von 8.760 Stunden weichen von der Vorlage ab"),
                    Lang::It => format!("Calcolo locale · {name} · {n} ore su 8.760 diverse dal modello"),
                };
                for m in metrics().iter().filter(|m| matches!(m.id, "primary" | "global_cost")) {
                    if let Some(v) = values.get(m.id) {
                        summary.push_str(&format!(" · {} {} {}", m.label(l), v.change(l), v.unit));
                    }
                }
                summary
            }
        }
    }

    pub(super) fn write(&self, dir: &Path) -> Result<()> {
        let Basis::Station {
            vs_template,
            values,
        } = &self.basis
        else {
            return Ok(());
        };
        let profile = vs_template
            .profile
            .as_ref()
            .context("Stationsdaten / Dati della stazione")?;
        let station = crate::klimahaus::csv_text(&profile.source.station);
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            "ID",
            "Lokale Gegenrechnung",
            "Confronto locale",
            "Einheit / Unità",
            "Vorlage / Modello",
            "Station / Stazione",
            "Station minus Vorlage / Stazione meno modello",
            "Name / Nome",
            "SHA-256",
            "Höhenkorrektur / Correzione di quota (m)",
            "Stunden / Ore",
            "Abweichende Stunden / Ore diverse",
            "Erste Abweichung / Prima ora diversa",
            "XLSX-Nachweis / Conferma XLSX",
        ])?;
        let num = |v: Option<f64>| {
            v.map(|x| x.to_string().replace('.', ","))
                .unwrap_or_default()
        };
        for m in metrics() {
            if let Some(v) = values.get(m.id) {
                csv.write_record([
                    m.id,
                    m.de,
                    m.it,
                    m.unit,
                    &num(v.template),
                    &num(v.station),
                    &num(v.delta),
                    &station,
                    &profile.source.sha256,
                    &num(Some(profile.correction_m)),
                    &vs_template.hours.to_string(),
                    &vs_template.changed.to_string(),
                    &vs_template
                        .first_hour
                        .map(|x| x.to_string())
                        .unwrap_or_default(),
                    "Nein / No",
                ])?;
            }
        }
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(csv.into_inner()?);
        store::write(&dir.join("Stundenklima.csv"), &bytes)?;
        Ok(())
    }
}

impl Delta {
    pub fn change(&self, l: Lang) -> String {
        let Some(n) = self.delta else {
            return "–".into();
        };
        match n {
            0. => l.num(0., 2),
            x if x.abs() < 0.005 => format!("{x:+.2e}").replace('.', ","),
            x if x > 0. => format!("+{}", l.num(n, 2)),
            _ => l.num(n, 2),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_two_finite_numbers_yield_a_difference() {
        let v = Delta::new("€", Value::Number(12.5), Value::Number(0.));
        assert_eq!(v.station, Some(0.));
        assert_eq!(v.delta, Some(-12.5));
        for other in [
            Value::Empty,
            Value::Bool(false),
            Value::Text("0".into()),
            Value::Number(f64::NAN),
            Value::from(f64::INFINITY),
        ] {
            let v = Delta::new("€", other, Value::Number(2.));
            assert_eq!(v.template, None);
            assert_eq!(v.station, Some(2.));
            assert_eq!(v.delta, None);
        }
        let v = Delta::new("€", Value::Number(f64::MAX), Value::Number(-f64::MAX));
        assert_eq!(v.delta, None);
    }

    #[test]
    fn unknown_series_does_not_confirm_the_template() -> Result<()> {
        for (basis, code) in [
            (Basis::Template, "template"),
            (Basis::Unavailable, "unavailable"),
        ] {
            let local = Local {
                verified_by_xlsx: false,
                basis,
            };
            let json = serde_json::to_value(&local)?;
            assert_eq!(json["basis"], code);
            assert_eq!(json["verified_by_xlsx"], false);
            assert!(json.get("values").is_none());
            assert!(json.get("vs_template").is_none());
        }
        Ok(())
    }
}
