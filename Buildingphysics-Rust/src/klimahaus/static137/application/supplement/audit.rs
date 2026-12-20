use super::*;
use Outcome::{Failed, Met, Missing, Review as Recheck};

#[derive(Clone, Debug, Serialize)]
pub struct Review {
    pub kind: Kind,
    pub checks: Vec<Check>,
    pub dates: Option<Dates>,
    pub concrete: Option<Concrete>,
}
impl Review {
    pub(super) fn add(&mut self, id: &str, de: &str, it: &str, value: &str, outcome: Outcome) {
        if self.checks.iter().any(|q| q.id == id) {
            return;
        }
        self.checks.push(Check {
            id: id.into(),
            de: de.into(),
            it: it.into(),
            value: value.into(),
            outcome,
            source: self.kind.source().into(),
            section: self.kind.key().into(),
        });
    }
    pub(super) fn need(&mut self, id: &str, de: &str, it: &str, present: bool) {
        if !present {
            self.add(id, de, it, "", Missing);
        }
    }
    pub(super) fn require(&mut self, s: &Sheet, key: &str) {
        if s.marked(key) {
            return;
        }
        let label = |l| {
            fields(self.kind, l)
                .into_iter()
                .find(|f| f.key == key)
                .map(|f| f.title)
                .unwrap_or_else(|| key.to_string())
        };
        self.add(
            &format!("field-{key}"),
            &label(Lang::De),
            &label(Lang::It),
            "",
            Missing,
        );
    }
    pub fn may_fill(&self) -> bool {
        if self.checks.iter().any(|q| q.outcome == Failed) {
            return false;
        }
        let passed = |id: &str| self.checks.iter().any(|q| q.id == id && q.outcome == Met);
        match self.kind {
            Kind::B3 => passed("legacy"),
            Kind::CertificateData | Kind::M2 | Kind::M2It => passed("draft-fields"),
            Kind::B4 => {
                passed("legacy")
                    && !self.checks.iter().any(|q| {
                        q.id == "field-basis"
                            || q.id == "field-document"
                            || q.id.strip_prefix("field-").is_some_and(b4::historic)
                    })
            }
            Kind::Renewal => {
                passed("no-class-change")
                    && passed("expiry")
                    && self
                        .checks
                        .iter()
                        .any(|q| q.id == "window" && matches!(q.outcome, Met | Recheck))
            }
            Kind::Concrete => {
                passed("share") && !self.checks.iter().any(|q| q.id.starts_with("row-"))
            }
        }
    }
}
pub fn assess(k: Kind, s: &Sheet, a: &Application, plan: &Fields) -> Review {
    let mut v = Review {
        kind: k,
        checks: vec![],
        dates: None,
        concrete: None,
    };
    if !k.available(a) {
        v.add(
            "procedure",
            "Formular und Verfahren stimmen nicht überein",
            "Modulo e procedura non corrispondono",
            "",
            Failed,
        );
    }
    for f in fields(k, Lang::De) {
        let value = f.value(s, a, plan);
        if f.required && value.trim().is_empty() {
            v.require(s, &f.key);
        }
        if !value.is_empty() && f.validate(&value).is_err() {
            let it = fields(k, Lang::It)
                .into_iter()
                .find(|q| q.key == f.key)
                .map(|q| q.title)
                .unwrap_or_default();
            v.add(&format!("invalid-{}", f.key), &f.title, &it, "", Failed);
        }
    }
    if matches!(k, Kind::B3 | Kind::B4) {
        compare::check(&mut v, s, plan);
    }
    match k {
        Kind::B3 => b3::check(&mut v, s, a, plan),
        Kind::B4 => b4::check(&mut v, s, a),
        Kind::Renewal => renewal::check(&mut v, s),
        Kind::Concrete => concrete::check(&mut v, s),
        Kind::CertificateData | Kind::M2 | Kind::M2It => word::check(&mut v, s, a, plan),
    }
    v
}
