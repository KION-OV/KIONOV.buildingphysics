//! Anlage 8 A.11. First calculate the unchanged heat-loss schedule. Only
//! explicitly selected, evidenced positions can leave it. Verify the class
//! again after the reduction so a promotion to Gold cannot justify itself.
use super::*;

pub(in crate::klimahaus::static137) type Decisions = BTreeMap<String, Decision>;

impl Survey {
    pub fn requests_resolution(&self) -> bool {
        self.types
            .values()
            .chain(self.places.values())
            .any(|q| q.omit_resolved)
    }
    pub fn accepts_resolution(&self, key: &str) -> bool {
        key.strip_prefix("a11-").is_some_and(|id| {
            hex(id)
                && self
                    .types
                    .get(id)
                    .into_iter()
                    .chain(self.places.get(id))
                    .any(|q| q.omit_resolved)
        })
    }
    pub fn resolution_key(&self, q: &Link) -> String {
        let id = if self.places.contains_key(&q.place) {
            &q.place
        } else {
            &q.token
        };
        format!("a11-{id}")
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Applied,
    Evidence,
    Scope,
    Class,
    Temperature,
    Gold,
    Proof,
    NoEntry,
    Manual,
}
impl State {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Applied => l.t(
                "Als gelöst aus der Bilanz genommen",
                "Escluso dal bilancio come nodo risolto",
            ),
            Self::Evidence => l.t(
                "Genau einen aktuellen PDF-Beleg zuordnen",
                "Associare un solo PDF aggiornato",
            ),
            Self::Scope => l.t(
                "Geltungsbereich prüfen",
                "Verificare il campo di applicazione",
            ),
            Self::Class => l.t("Gebäudeklasse offen", "Classe dell’edificio da verificare"),
            Self::Temperature => l.t(
                "Temperaturgrenze A.11 nicht erreicht",
                "Limite di temperatura A.11 non raggiunto",
            ),
            Self::Gold => l.t(
                "Für Gold sind auch nach Abzug 17 °C erforderlich",
                "Per Gold occorrono 17 °C anche dopo l’esclusione",
            ),
            Self::Proof => l.t(
                "Temperatur und Fundstelle prüfen",
                "Verificare temperatura e riferimento",
            ),
            Self::NoEntry => l.t(
                "Kein zugeordneter Verlust in der Ausgangsbilanz",
                "Nessuna dispersione associata nel bilancio di partenza",
            ),
            Self::Manual => l.t(
                "Manuell belegte Wärmebrückenzeilen prüfen",
                "Verificare i ponti termici inseriti manualmente",
            ),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub key: String,
    pub state: State,
    pub minimum: f64,
    pub original_psi: Option<f64>,
    pub original_origin: Origin,
    pub original_row: Option<usize>,
    pub original_class: String,
    pub trial_class: Option<String>,
    pub report_sha256: Option<String>,
}
impl Decision {
    pub fn applied(&self) -> bool {
        self.state == State::Applied
    }
}
fn report_hash(a: &Audit, key: &str, scope: &str) -> Option<String> {
    let mut candidates = a
        .evidence
        .get(key)?
        .iter()
        .filter(|f| f.scope == scope && f.name.to_ascii_lowercase().ends_with(".pdf"));
    let first = candidates.next()?;
    if candidates.next().is_some() || first.file().is_err() {
        return None;
    }
    Some(first.sha256.clone())
}
pub(super) fn minimum(ventilation: bool, gold: bool) -> f64 {
    if ventilation && !gold { 12.6 } else { 17. }
}
fn decision(
    s: &Summary,
    r: &Row,
    d: &Proof,
    class: &str,
    manual: bool,
    evidence: bool,
) -> (State, f64) {
    let rank = rank(class);
    let gold = rank == Some(0) || s.gold;
    let threshold = minimum(s.ventilation, gold);
    let check = || {
        if !s.checks_active {
            return State::Scope;
        }
        if rank.is_none() {
            return State::Class;
        }
        if r.link.row.is_none() || r.link.psi.is_none() {
            return State::NoEntry;
        }
        if manual {
            return State::Manual;
        }
        let Some(t) = d.surface else {
            return State::Proof;
        };
        if d.reference.trim().is_empty() || t > 20.0 || s.coldest.is_none_or(|v| v >= 20. || t < v)
        {
            return State::Proof;
        }
        // A sill, the 9.5 °C rehabilitation exception and active protection
        // do not independently satisfy the A.11 loss criterion.
        if t < threshold {
            return if gold {
                State::Gold
            } else {
                State::Temperature
            };
        }
        let acceptable = match d.method {
            Method::Fem => d.validated && r.outcome == Outcome::Met,
            Method::Catalogue | Method::ExistingFem => {
                d.comparable
                    && r.outcome == Outcome::Review
                    && r.reasons.iter().any(|k| k == "catalogue")
                    && !gold
            }
            _ => false,
        };
        if !acceptable {
            return State::Proof;
        }
        if !evidence {
            return State::Evidence;
        }
        State::Applied
    };
    (check(), threshold)
}
fn proposals(s: &Settings, run: &Run) -> Decisions {
    let mut entries = Decisions::new();
    let review = &run.result.review;
    let Some(summary) = review.joints.as_ref() else {
        return entries;
    };
    let class = run.result.string("rating");
    let mut evidence = BTreeMap::new();
    let manual = s
        .fields
        .keys()
        .any(|k| k.rsplit_once('!').is_some_and(|(sheet, _)| sheet == BRIDGE));
    let manual_soil = s.fields.keys().any(|k| {
        k.rsplit_once('!').is_some_and(|(sheet, cell)| {
            sheet == "calc boden-terr(det)" && cell.starts_with(['K', 'L', 'M'])
        })
    });
    for row in &summary.rows {
        let q = &row.link;
        let d = s.audit.joints.proof(q);
        if !d.omit_resolved {
            continue;
        }
        let key = s.audit.joints.resolution_key(q);
        let hash = evidence
            .entry(key.clone())
            .or_insert_with(|| report_hash(&s.audit, &key, &review.scope))
            .clone();
        let (state, minimum) = decision(
            summary,
            row,
            &d,
            &class,
            if q.ground { manual_soil } else { manual },
            hash.is_some(),
        );
        entries.insert(
            q.place.clone(),
            Decision {
                key,
                state,
                minimum,
                original_psi: q.psi,
                original_origin: q.origin,
                original_row: q.row,
                original_class: class.clone(),
                trial_class: None,
                report_sha256: hash,
            },
        );
    }
    entries
}
// Soft limits are tested against the class of the proposed building. Keep
// rejected reductions rejected even if restoring them lowers the class.
fn confirm(d: &mut Decision, temperature: Option<f64>, class: &str) -> bool {
    d.trial_class = Some(class.into());
    match rank(class) {
        None => {
            d.state = State::Class;
            false
        }
        Some(0) => {
            d.minimum = 17.;
            if !temperature.is_some_and(|v| v >= d.minimum) {
                d.state = State::Gold;
                false
            } else {
                true
            }
        }
        _ => true,
    }
}
pub(in crate::klimahaus::static137) fn evaluate(
    t: &Template,
    p: &Project,
    c: &Case,
    s: &Settings,
    base: Plan,
) -> Result<Plan> {
    let baseline = report::prepared(t, p, c, s, false, base)?;
    let mut choices = proposals(s, &baseline);
    let mut out = baseline.plan;
    if choices.values().any(Decision::applied) {
        // Every retry removes at least one grant. Reductions cannot be
        // reinstated during this run, even if a restored loss changes the class.
        loop {
            out = base_plan(t, p, c, s, &choices)?;
            if !choices.values().any(Decision::applied) {
                break;
            }
            let mut calc = t.evaluate(&out.fields)?;
            let metric = metrics()
                .iter()
                .find(|m| m.id == "rating")
                .context("A.11")?;
            let key = t.book.key(metric.sheet, metric.cell)?;
            let rating = calc.value(key).to_string();
            ensure!(calc.first_failure().is_none(), "A.11 · Klasse / Classe");
            let mut restore = false;
            for q in &out.joints {
                if let Some(d) = choices.get_mut(&q.place).filter(|d| d.applied()) {
                    let proof = s.audit.joints.proof(q);
                    if !confirm(d, proof.surface, &rating) {
                        restore = true;
                    } else if rank(&rating) == Some(0) && proof.method != Method::Fem {
                        d.state = State::Proof;
                        restore = true;
                    }
                }
            }
            if !restore {
                break;
            }
        }
    }
    for q in &mut out.joints {
        let d = choices.remove(&q.place);
        ensure!(
            d.as_ref().is_some_and(Decision::applied) == (q.origin == Origin::Resolved),
            "A.11 · {}",
            q.id
        );
        q.resolution = d;
    }
    ensure!(choices.is_empty(), "A.11 · Zuordnung / Associazione");
    Ok(out)
}

pub(super) fn checks(a: &mut Assess<'_>, summary: &Summary) {
    let mut documents = BTreeSet::new();
    let mut requested = 0;
    let mut removed = 0;
    let mut length = 0.;
    let mut heat = 0.;
    for row in &summary.rows {
        let q = &row.link;
        let Some(d) = &q.resolution else { continue };
        requested += 1;
        if documents.insert(&d.key) {
            let label = if a.cfg.joints.places.contains_key(&q.place) {
                &q.id
            } else {
                &q.detail
            };
            a.doc(
                &d.key,
                "A.11",
                &format!("{label} · Temperaturbeleg als PDF"),
                &format!("{label} · Verifica della temperatura in PDF"),
            );
        }
        if d.applied() {
            removed += 1;
            length += q.metres;
            heat += d.original_psi.unwrap_or_default() * q.metres;
        }
    }
    if requested > 0 {
        a.test(
            "joint-a11",
            "A.11",
            "Als gelöst aus der Verlustbilanz genommen",
            "Nodi risolti esclusi dal bilancio",
            format!(
                "{removed} / {requested} · {} m · ∑ψL {} W/K",
                val(Some(length)),
                val(Some(heat))
            ),
            if removed == requested {
                Outcome::Review
            } else {
                Outcome::Missing
            },
        );
    }
}
/// Recheck the actual bytes at handover. A saved project can outlive a local attachment.
pub(in crate::klimahaus::static137) fn verify(r: &Review, a: &Audit) -> Result<()> {
    let Some(s) = &r.joints else { return Ok(()) };
    let mut checked = BTreeSet::new();
    for row in &s.rows {
        let q = &row.link;
        if let Some(d) = q.resolution.as_ref().filter(|d| d.applied()) {
            let proof = a.joints.proof(q);
            ensure!(
                q.row.is_none()
                    && q.psi.is_none()
                    && q.origin == Origin::Resolved
                    && proof.omit_resolved
                    && proof
                        .surface
                        .is_some_and(|v| v >= minimum(s.ventilation, s.gold))
                    && a.joints.resolution_key(q) == d.key,
                "A.11 · {}",
                q.id
            );
            if checked.insert((&d.key, &d.report_sha256)) {
                ensure!(
                    d.report_sha256.is_some()
                        && d.report_sha256 == report_hash(a, &d.key, &r.scope),
                    "A.11 · Beleg fehlt oder geändert / Documento mancante o modificato · {}",
                    q.id
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(link: Link, outcome: Outcome) -> Row {
        Row {
            link,
            work: Work::Renovated,
            method: Method::Fem,
            minimum: Some(12.6),
            surface: Some(12.6),
            f_rsi: None,
            required_rsi: 0.25,
            outcome,
            reasons: vec![],
        }
    }
    #[test]
    fn energy_limit_is_independent_of_single_sill_and_renovation_exceptions() {
        let (mut s, q, mut d) = super::super::tests::sample();
        let mut r = row(q, Outcome::Met);
        assert_eq!(
            decision(&s, &r, &d, "A", false, true),
            (State::Temperature, 17.)
        );
        s.ventilation = true;
        assert_eq!(
            decision(&s, &r, &d, "A", false, true),
            (State::Applied, 12.6)
        );
        assert_eq!(
            decision(&s, &r, &d, "Gold", false, true),
            (State::Gold, 17.)
        );
        assert_eq!(decision(&s, &r, &d, "–", false, true).0, State::Class);
        assert_eq!(decision(&s, &r, &d, "A", true, true).0, State::Manual);
        assert_eq!(decision(&s, &r, &d, "A", false, false).0, State::Evidence);
        d.surface = Some(9.5);
        s.repair = true;
        r.outcome = Outcome::Exception;
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::Temperature);
        d.surface = Some(17.);
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::Proof);
        r.outcome = Outcome::Met;
        d.method = Method::Water;
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::Proof);
        d.method = Method::Fem;
        d.validated = false;
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::Proof);
        d.validated = true;
        d.surface = Some(20.1);
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::Proof);
        d.surface = Some(17.);
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::Applied);
        d.method = Method::Catalogue;
        d.comparable = true;
        r.reasons.push("catalogue".into());
        r.outcome = Outcome::Review;
        assert_eq!(decision(&s, &r, &d, "B", false, true).0, State::Applied);
        assert_eq!(decision(&s, &r, &d, "Gold", false, true).0, State::Proof);
        r.link.row = None;
        assert_eq!(decision(&s, &r, &d, "A", false, true).0, State::NoEntry);
    }
    #[test]
    fn recheck_after_promotion_to_gold() {
        let mut d = Decision {
            key: "a11-demo".into(),
            state: State::Applied,
            minimum: 12.6,
            original_psi: Some(1.),
            original_origin: Origin::Fallback,
            original_row: Some(12),
            original_class: "A0".into(),
            trial_class: None,
            report_sha256: None,
        };
        assert!(confirm(&mut d, Some(12.6), "A0"));
        let mut ok = d.clone();
        assert!(confirm(&mut ok, Some(17.), "Gold"));
        assert!(!confirm(&mut d, Some(16.999), "Gold"));
        assert_eq!(d.state, State::Gold);
        assert_eq!(d.minimum, 17.);
        assert_eq!(d.trial_class.as_deref(), Some("Gold"));
        assert!(!confirm(&mut ok, Some(17.), ""));
        assert_eq!(ok.state, State::Class);
    }
    #[test]
    fn individual_proof_does_not_inherit_the_type_report() {
        let (_, q, mut d) = super::super::tests::sample();
        let mut s = Survey::default();
        assert!(!s.requests_resolution());
        assert!(!serde_json::to_string(&d).unwrap().contains("omit_resolved"));
        d.omit_resolved = true;
        s.types.insert(q.token.clone(), d.clone());
        assert!(s.requests_resolution());
        let family = s.resolution_key(&q);
        assert!(s.accepts_resolution(&family));
        s.places.insert(q.place.clone(), d);
        let place = s.resolution_key(&q);
        assert_ne!(place, family);
        assert!(s.accepts_resolution(&place));
        assert!(!s.accepts_resolution("a11-KH-09-001"));
        assert!(application::valid_type(&place, "Nachweis.PDF"));
        assert!(!application::valid_type(&place, "Nachweis.csv"));
    }
}
