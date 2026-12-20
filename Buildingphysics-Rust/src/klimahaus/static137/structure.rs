//! Formula layout is checked independently of the values cached by Excel.
//! Keep only counters and affected coordinates, never the expressions.
use super::*;
use kionov_rechenblatt::{DefinitionSummary, FormulaDifference};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Group {
    pub expected: usize,
    pub changed: usize,
    pub missing: usize,
    pub additional: usize,
}
impl Group {
    pub fn differences(&self) -> usize {
        self.changed + self.missing + self.additional
    }
}
impl From<DefinitionSummary> for Group {
    fn from(v: DefinitionSummary) -> Self {
        Self {
            expected: v.expected,
            changed: v.changed,
            missing: v.missing,
            additional: v.additional,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Text,
    Origin,
    Array,
    Missing,
    Additional,
    Overlap,
    Validation,
}
impl Reason {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Validation => l.t(
                "Auswahl oder Bezug geändert",
                "Elenco o riferimento diverso",
            ),
            Self::Text => l.t("Formel geändert", "Formula modificata"),
            Self::Origin => l.t("Formelbezug verschoben", "Origine della formula diversa"),
            Self::Array => l.t("Berechnungsart geändert", "Tipo di matrice diverso"),
            Self::Missing => l.t("Formel fehlt", "Formula assente"),
            Self::Additional => l.t("Zusätzliche Formel", "Formula aggiuntiva"),
            Self::Overlap => l.t("Überlagerte Formel", "Formula sovrapposta"),
        }
    }
}
impl From<FormulaDifference> for Reason {
    fn from(v: FormulaDifference) -> Self {
        match v {
            FormulaDifference::Changed => Self::Text,
            FormulaDifference::Origin => Self::Origin,
            FormulaDifference::Array => Self::Array,
            FormulaDifference::Missing => Self::Missing,
            FormulaDifference::Additional => Self::Additional,
            FormulaDifference::Overlap => Self::Overlap,
            FormulaDifference::Validation => Self::Validation,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Example {
    pub cell: String,
    pub reason: Reason,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Audit {
    pub schema: String,
    pub formulas: Group,
    pub overlaps: usize,
    pub template_spill: usize,
    pub project_spill: usize,
    pub sheets_equal: bool,
    pub date_system_equal: bool,
    pub definitions: Group,
    pub tables: Group,
    #[serde(default)]
    pub controls: Group,
    pub examples: Vec<Example>,
}
impl Audit {
    pub(in crate::klimahaus::static137) fn compare(t: &Template, source: &Book) -> Self {
        let r = t.book.compare_formulas(source);
        let mut examples = Vec::new();
        for (sheet, findings) in r.examples {
            for (key, reason) in findings {
                examples.push(Example {
                    cell: format!("{}!{}", sheet, key.address()),
                    reason: reason.into(),
                });
            }
        }
        Self {
            schema: "kionov.klimahaus.formulas/1".into(),
            formulas: Group {
                expected: r.expected,
                changed: r.changed,
                missing: r.missing,
                additional: r.additional,
            },
            overlaps: r.overlaps,
            template_spill: r.spill_outputs,
            project_spill: r.other_spill_outputs,
            sheets_equal: r.sheet_order_equal,
            date_system_equal: r.date_system_equal,
            definitions: r.names.into(),
            tables: r.tables.into(),
            controls: r.controls.into(),
            examples,
        }
    }
    pub fn differences(&self) -> usize {
        self.formulas.differences()
            + self.overlaps
            + self.definitions.differences()
            + self.tables.differences()
            + self.controls.differences()
            + usize::from(self.controls.expected == 0)
            + usize::from(!self.sheets_equal)
            + usize::from(!self.date_system_equal)
    }
    pub fn matches(&self) -> bool {
        self.schema == "kionov.klimahaus.formulas/1"
            && self.formulas.expected > 0
            && self.differences() == 0
            && self.examples.is_empty()
    }
    pub fn summary(&self, l: Lang) -> String {
        format!(
            "{} {}   /   {} {}   /   {} {}   /   {} {}   /   {} {}",
            self.formulas.expected,
            l.t("Formelpositionen", "posizioni con formula"),
            self.definitions.expected,
            l.t("definierte Namen", "nomi definiti"),
            self.tables.expected,
            l.t("Tabellen", "tabelle"),
            self.controls.expected,
            l.t(
                "Listenbereiche und Steuerelemente",
                "intervalli di elenco e controlli"
            ),
            self.differences(),
            l.t("Strukturabweichungen", "differenze strutturali")
        )
    }
}
