//! Reconstruct the editable part of the local template. A non-empty direct
//! record in the official export always wins. No addresses from the JSON are
//! passed into the evaluator until they match the canonical allowlist.
use super::*;

struct Mapped {
    at: String,
    value: Value,
    decoded: bool,
}

fn mapped(
    t: &Template,
    export: &Export,
    labels: &mut Calculation<'_>,
    name: &str,
) -> Result<Option<Mapped>> {
    if let Some((sheet, addr)) = export.layout.destination(name) {
        let key = export.book.key(sheet, &addr)?;
        let value = export.book.stored(key);
        if value.is_empty() {
            return Ok(None);
        }
        ensure!(!matches!(value, Value::Error(_)), "XLSX · {sheet}!{addr}");
        return Ok(Some(Mapped {
            at: export.book.label(key),
            value,
            decoded: false,
        }));
    }
    Ok(
        type_label(t, &export.book, labels, name)?.map(|(at, _, value)| Mapped {
            at,
            value,
            decoded: true,
        }),
    )
}

fn original_value(book: &Book, t: &Template, k: Key, name: &str) -> Result<Value> {
    let key = book.key(&t.book.sheets()[k.sheet as usize], &k.address())?;
    ensure!(
        !book.is_formula(key),
        "Formel im Eingabefeld / Formula in un dato · {name}"
    );
    Ok(book.stored(key))
}

fn checked_value(name: &str, v: Value) -> Result<Input> {
    let input = Input::from_value(v).with_context(|| format!("Eingabe / Dato · {name}"))?;
    input
        .check()
        .with_context(|| format!("Eingabe / Dato · {name}"))?;
    Ok(input)
}

enum Origin<'a> {
    Project(&'a Book),
    Record(&'a [Supplement]),
}

fn indexed(entries: &[Supplement]) -> Result<BTreeMap<&str, &Input>> {
    let mut fields = BTreeMap::new();
    let mut last = "";
    for item in entries {
        let name = item.xlsm.as_str();
        ensure!(
            name > last && name.len() <= 256,
            "Begleitdatei · Reihenfolge oder Wiederholung / File integrativo · Ordine o duplicato"
        );
        item.value.check()?;
        fields.insert(name, &item.value);
        last = name;
    }
    Ok(fields)
}

pub(super) struct Reconstruction {
    pub weather: Option<climate::Profile>,
    pub fields: Fields,
    pub source: Vec<Position>,
    pub allowed: usize,
    pub supplied: usize,
    pub decoded: usize,
}

impl Reconstruction {
    /// Only the pin is carried by the companion. Resolve and verify the
    /// current station on this machine, including the derived height.
    pub fn evaluate<'a>(&self, t: &'a Template) -> Result<Calculation<'a>> {
        let mut calc = t.evaluate(&self.fields)?;
        let profile = climate::apply(t, &mut calc, self.weather.as_ref().map(|w| &w.source))?;
        ensure!(
            profile == self.weather,
            "Höhenkorrektur / Correzione di quota"
        );
        Ok(calc)
    }

    pub fn supplements(&self) -> Vec<Supplement> {
        self.source
            .iter()
            .filter(|item| item.origin == Provider::Companion)
            .map(|p| Supplement {
                xlsm: p.xlsm.clone(),
                value: p.value.clone(),
            })
            .collect()
    }
    fn build(t: &Template, export: &Export, origin: Origin<'_>) -> Result<Self> {
        let mut extra = match &origin {
            Origin::Project(_) => BTreeMap::new(),
            Origin::Record(entries) => indexed(entries)?,
        };
        let mut labels = t.book.calculation();
        let mut fields = Fields::new();
        let mut source = vec![];
        let mut used = BTreeSet::new();
        let mut allowed = 0;
        let mut supplied = 0;
        let mut decoded = 0;
        for k in t.book.inputs().filter(|k| t.allowed_input(*k)) {
            let name = t.book.label(k);
            let default = t.book.stored(k);
            allowed += 1;
            let record = mapped(t, export, &mut labels, &name)?;
            let (value, xlsx, provider) = if let Some(row) = record {
                // Older companion files included these formerly unassigned
                // fields. Only consume an exact duplicate. The exported
                // literal remains authoritative, including its type.
                if let Some(legacy) = extra.remove(name.as_str()) {
                    ensure!(
                        export.layout.slab_or_parking(&name).is_some()
                            && !row.decoded
                            && row.value != default
                            && row.value == legacy.value(),
                        "Begleitdatei · Belegte Zelle / File integrativo · Cella occupata · {name}"
                    );
                }
                if let Origin::Project(book) = &origin {
                    let expected = original_value(book, t, k, &name)?;
                    if export.layout == Layout::Excel
                        && layout::cent_rounding(&name, &expected, &row.value)
                    {
                        bail!(
                            "Auf Cent gerundet / Arrotondato ai centesimi · {name} ({expected}) → {} ({})",
                            row.at,
                            row.value
                        );
                    }
                    ensure!(
                        expected == row.value,
                        "XLSX und Original weichen ab / XLSX e originale diversi · {} → {name}",
                        row.at
                    );
                }
                let provider = if row.decoded {
                    decoded += 1;
                    Provider::Type
                } else {
                    ensure!(
                        used.insert(row.at.clone()),
                        "XLSX · Doppelte Zuordnung / Duplicato · {}",
                        row.at
                    );
                    supplied += 1;
                    Provider::Export
                };
                (row.value, Some(row.at), provider)
            } else {
                let value = match &origin {
                    Origin::Project(book) => original_value(book, t, k, &name)?,
                    Origin::Record(_) => {
                        let Some(value) = extra.remove(name.as_str()) else {
                            continue;
                        };
                        ensure!(
                            value.value() != default,
                            "Unnötige Ergänzung / Dato superfluo · {name}"
                        );
                        value.value()
                    }
                };
                if value == default {
                    continue;
                }
                let address = export
                    .layout
                    .destination(&name)
                    .map(|(s, a)| format!("{s}!{a}"));
                (value, address, Provider::Companion)
            };
            let differs = value != default;
            let v = checked_value(&name, value)?;
            if differs {
                fields.insert(name.clone(), v.clone());
            }
            source.push(Position {
                xlsm: name,
                xlsx,
                origin: provider,
                value: v,
                different_from_template: differs,
            });
        }
        ensure!(
            extra.is_empty(),
            "Unzulässige oder belegte Zelle in der Begleitdatei / Cella non ammessa o già valorizzata"
        );
        ensure!(
            supplied > 0
                && fields.get(&format!("{GENERAL}!E13"))
                    == Some(&Input::Text(export.project.clone())),
            "Projekt / Progetto · E13"
        );
        source.sort_by(|x, y| x.xlsm.cmp(&y.xlsm));
        let weather = if let Origin::Project(book) = origin {
            let mut calc = t.evaluate(&fields)?;
            climate::identify(t, &mut calc, book)?
        } else {
            None
        };
        Ok(Self {
            weather,
            fields,
            source,
            allowed,
            supplied,
            decoded,
        })
    }
    pub fn prepare(t: &Template, export: &Export, book: &Book) -> Result<Self> {
        Self::build(t, export, Origin::Project(book))
    }
    pub fn read(t: &Template, export: &Export, items: &[Supplement]) -> Result<Self> {
        Self::build(t, export, Origin::Record(items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unsafe_or_ambiguous_entries() {
        let one = |key: &str, value: Input| Supplement {
            xlsm: key.to_owned(),
            value,
        };
        let a = one("S!A1", Input::Blank);
        let b = one("S!A2", Input::Number(1.));
        assert_eq!(indexed(&[a.clone(), b.clone()]).unwrap().len(), 2);
        assert!(indexed(&[a.clone(), a.clone()]).is_err());
        assert!(indexed(&[b, a]).is_err());
        assert!(indexed(&[one("", Input::Flag(false))]).is_err());
        for v in [
            Input::Number(f64::INFINITY),
            Input::Number(f64::NAN),
            Input::Text("\t=1".into()),
            Input::Text("@A1".into()),
        ] {
            assert!(indexed(&[one("S!A2", v)]).is_err());
        }
    }
}
