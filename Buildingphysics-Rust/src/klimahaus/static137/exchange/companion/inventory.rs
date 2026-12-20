//! Account for every non-empty literal in the transfer. Repeated codes for
//! type labels already belong to a direct cell. An identical value elsewhere
//! in the file never establishes a second mapping.
use super::*;
use crate::klimahaus::csv_text;
use std::sync::Arc;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Atom {
    Numeric(u64),
    Boolean(bool),
    Text(Arc<str>),
}
impl Atom {
    fn new(v: &Value) -> Option<Self> {
        match v {
            Value::Number(x) if x.is_finite() => {
                Some(Self::Numeric(if *x == 0. { 0 } else { x.to_bits() }))
            }
            Value::Bool(v) => Some(Self::Boolean(*v)),
            Value::Text(s) => Some(Self::Text(s.clone())),
            _ => None,
        }
    }
}

#[derive(Default, Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Occurrences {
    pub assigned: usize,
    pub unassigned: usize,
    pub example: Option<String>,
    pub rain_area: bool,
}
impl Occurrences {
    fn record(&mut self, label: &str, assigned: bool) {
        if assigned {
            self.assigned += 1;
        } else {
            self.unassigned += 1;
        }
        // Keep the address only for a unique instance, with no inference.
        self.example = (self.assigned + self.unassigned == 1).then(|| label.to_owned());
    }
    pub fn note(&self, l: Lang) -> String {
        if self.rain_area {
            return l.t("Derselbe Wert steht in Wkw-idrico!E3. Er ist der Regenfläche in Wkw-idrico!I16 zugeordnet. Die PV-Fläche bleibt eine eigene Eingabe.",
            "Lo stesso valore in Wkw-idrico!E3 si riferisce alla superficie esposta alla pioggia in Wkw-idrico!I16. La superficie per la verifica FV resta un dato separato.").into();
        }
        if self.assigned + self.unassigned == 0 {
            return l
                .t(
                    "Keine XLSX-Zelle enthält genau diesen Wert mit demselben Datentyp.",
                    "Questo valore non compare in una cella XLSX dello stesso tipo.",
                )
                .into();
        }
        let a = count(self.assigned);
        let b = count(self.unassigned);
        let mut note = match l {
            Lang::De => {
                format!("Treffer mit gleichem Wert und Typ · {a} zugeordnet · {b} ohne Zuordnung")
            }
            Lang::It => format!(
                "Celle con lo stesso valore e tipo · {a} associate · {b} senza associazione"
            ),
        };
        if let Some(ref address) = self.example {
            note.push_str(" · ");
            note.push_str(address);
        }
        note
    }
}

#[derive(Default, Debug, Serialize, PartialEq, Eq)]
pub struct Sheet {
    pub assigned: usize,
    pub numbers: usize,
    pub flags: usize,
    pub texts: usize,
    pub errors: usize,
}
impl Sheet {
    fn unassigned(&self) -> usize {
        self.numbers + self.flags + self.texts + self.errors
    }
}

struct Row {
    address: String,
    kind: &'static str,
    assigned: Option<String>,
}

#[derive(Default, Serialize)]
pub struct Inventory {
    pub populated: usize,
    pub assigned: usize,
    pub unassigned: usize,
    pub by_sheet: BTreeMap<String, Sheet>,
    pub supplements: BTreeMap<String, Occurrences>,
    #[serde(skip)]
    rows: Vec<Row>,
}

impl Inventory {
    fn scan<'a>(
        sheets: &[String],
        items: impl Iterator<Item = (&'a str, String, Value)>,
        sources: &[Position],
    ) -> Result<Self> {
        let mut targets = BTreeMap::new();
        let mut wanted = BTreeMap::new();
        for p in sources {
            match p.origin {
                Provider::Export => {
                    let label = p.xlsx.as_deref().context("XLSX")?;
                    ensure!(targets.insert(label, p).is_none(), "XLSX · {label}");
                }
                Provider::Companion => {
                    if let Some(v) = Atom::new(&p.value.value()) {
                        wanted.insert(v, Occurrences::default());
                    }
                }
                Provider::Type => {}
            }
        }
        let mut out = Self::default();
        for name in sheets {
            out.by_sheet.insert(name.clone(), Sheet::default());
        }
        for (page, address, value) in items {
            if value.is_empty() {
                continue;
            }
            let sheet = out.by_sheet.get_mut(page).context("XLSX")?;
            let assigned = targets.remove(address.as_str());
            if let Some(p) = assigned {
                ensure!(p.value.value() == value, "XLSX · {address}");
                sheet.assigned += 1;
            }
            if let Some(atom) = Atom::new(&value)
                && let Some(found) = wanted.get_mut(&atom)
            {
                found.record(&address, assigned.is_some());
            }
            let kind = match value {
                Value::Number(_) => {
                    sheet.numbers += usize::from(assigned.is_none());
                    "number"
                }
                Value::Bool(_) => {
                    sheet.flags += usize::from(assigned.is_none());
                    "bool"
                }
                Value::Text(_) => {
                    sheet.texts += usize::from(assigned.is_none());
                    "text"
                }
                Value::Error(_) => {
                    sheet.errors += 1;
                    "error"
                }
                Value::Empty => unreachable!(),
            };
            out.rows.push(Row {
                address,
                kind,
                assigned: assigned.map(|p| p.xlsm.clone()),
            });
        }
        ensure!(targets.is_empty(), "XLSX · Zellbestand / Celle presenti");
        let rain = sources.iter().find(|p| {
            p.origin == Provider::Export
                && p.xlsm == "Wkw-idrico!I16"
                && p.xlsx.as_deref() == Some("Wkw-idrico!E3")
        });
        for p in sources.iter().filter(|p| p.origin == Provider::Companion) {
            // An empty override carries no literal. It is not a failed match.
            if let Some(atom) = Atom::new(&p.value.value()) {
                let mut hits = wanted[&atom].clone();
                hits.rain_area = p.xlsm == proof::SOLAR_AREA
                    && matches!(p.value,Input::Number(n) if n>0.)
                    && rain.is_some_and(|r| r.value == p.value)
                    && hits.example.as_deref() == Some("Wkw-idrico!E3");
                out.supplements.insert(p.xlsm.clone(), hits);
            }
        }
        out.rows.sort_unstable_by(|a, b| a.address.cmp(&b.address));
        ensure!(
            out.rows.windows(2).all(|p| p[0].address != p[1].address),
            "XLSX · Doppelte Adresse / Indirizzo duplicato"
        );
        out.populated = out.rows.len();
        out.assigned = out.by_sheet.values().map(|s| s.assigned).sum();
        out.unassigned = out.by_sheet.values().map(Sheet::unassigned).sum();
        ensure!(out.populated == out.assigned + out.unassigned, "XLSX");
        Ok(out)
    }
    pub(super) fn read(book: &Book, sources: &[Position]) -> Result<Self> {
        let sheets = book.sheets();
        Self::scan(
            sheets,
            book.cells().map(|k| {
                (
                    sheets[k.sheet as usize].as_str(),
                    book.label(k),
                    book.stored(k),
                )
            }),
            sources,
        )
    }
    pub fn summary(&self, l: Lang) -> String {
        let n = count(self.populated);
        let a = count(self.assigned);
        let b = count(self.unassigned);
        match l {
            Lang::De => format!(
                "{n} belegte XLSX-Zellen · {a} direkt zugeordnet · {b} nicht als Eingabe genutzt"
            ),
            Lang::It => format!(
                "{n} celle XLSX valorizzate · {a} associate direttamente · {b} non usate per il calcolo"
            ),
        }
    }
    pub fn scope(&self, l: Lang) -> &'static str {
        l.t("XLSX-Zellen.csv enthält auch Bezeichnungen, Versionsangaben und Fehler. Ein gleicher Wert mit gleichem Datentyp in einer anderen Zelle belegt keine Zuordnung.",
        "XLSX-Zellen.csv include anche etichette, versioni ed errori. Un valore identico dello stesso tipo in un’altra cella non dimostra l’associazione.")
    }
    pub(super) fn csv(&self, l: Lang) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        w.write_record([
            "XLSX",
            l.t("Datentyp", "Tipo"),
            l.t("Direktes Eingabefeld", "Campo di input diretto"),
        ])?;
        for r in &self.rows {
            w.write_record([
                csv_text(&r.address),
                r.kind.to_owned(),
                csv_text(r.assigned.as_deref().unwrap_or_default()),
            ])?;
        }
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(w.into_inner()?);
        Ok(bytes)
    }
}
