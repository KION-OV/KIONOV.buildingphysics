use super::*;
#[derive(Serialize)]
pub struct Entry {
    pub kind: Kind,
    pub review: Review,
    pub source: String,
    pub original_sha256: String,
    pub attached: bool,
    pub available: bool,
    pub file: Option<String>,
    pub sha256: Option<String>,
    pub widgets: BTreeMap<u32, String>,
    pub skipped: Vec<String>,
    pub signed: bool,
    pub approved: bool,
    pub sent: bool,
}
impl Entry {
    pub fn collect(
        k: Kind,
        a: &Application,
        plan: &Fields,
        province: bool,
        path: &Path,
    ) -> Result<Self> {
        let blank = Sheet::default();
        let s = a.sheets.get(&k).unwrap_or(&blank);
        let mut review = assess(k, s, a, plan);
        let (hash, url) = original(k)?;
        let attached = s.form.is_some();
        let available = attached && registered(k);
        review.add(
            "template",
            "Originalformular vor Ort",
            "Modulo originale in locale",
            k.source(),
            if available {
                Outcome::Met
            } else {
                Outcome::Missing
            },
        );
        if !province {
            review.add(
                "province",
                "Provinz Bozen prüfen",
                "Verificare provincia di Bolzano",
                "",
                Outcome::Failed,
            );
        }
        let mut entry = Self {
            kind: k,
            review,
            source: url,
            original_sha256: hash,
            attached,
            available,
            file: None,
            sha256: None,
            widgets: BTreeMap::new(),
            skipped: vec![],
            signed: false,
            approved: false,
            sent: false,
        };
        if available && entry.review.may_fill() {
            let draft = fill(k, a, plan)?;
            entry.widgets = draft.widgets;
            entry.skipped = draft.skipped;
            // A partial mass table could be mistaken for an accurate supplier declaration.
            if !entry.skipped.is_empty() {
                entry.review.add(
                    "display",
                    "Lange Werte von Hand eintragen",
                    "Inserire a mano i valori lunghi",
                    &entry.skipped.join(" · "),
                    Outcome::Review,
                );
            }
            if entry.skipped.is_empty() || !(k == Kind::Concrete || k.word()) {
                fs::write(path.join(k.output()), &draft.bytes)?;
                entry.file = Some(k.output().into());
                entry.sha256 = Some(store::hash(&draft.bytes));
            } else {
                entry.review.add(
                    "incomplete",
                    if k.word() {
                        "Angaben passen nicht in das Formular"
                    } else {
                        "Betontabelle passt nicht in das Formular"
                    },
                    if k.word() {
                        "I dati non entrano nel modulo"
                    } else {
                        "La tabella non entra nel modulo"
                    },
                    "",
                    Outcome::Failed,
                );
                entry.widgets.clear();
            }
        }
        Ok(entry)
    }
}
pub fn write(
    path: &Path,
    caption: &str,
    cfg: &Settings,
    plan: &Fields,
    r: &ResultSet,
    l: Lang,
) -> Result<Vec<Entry>> {
    let a = &cfg.application;
    let zone = !r.review.checks.iter().any(|q| q.id == "scope")
        && (plan.get(&format!("{OBJECT}!I15")).and_then(Input::number) == Some(2.)
            || cfg.audit.has("south_tyrol"));
    let mut items = vec![];
    for k in Kind::ALL {
        if k.available(a)
            && (matches!(k, Kind::B3 | Kind::B4) || a.sheets.get(&k).is_some_and(|s| !s.empty()))
        {
            items.push(Entry::collect(k, a, plan, zone, path)?);
        }
    }
    if !items.is_empty() {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(path.join("Zusatzpruefung.csv"))?;
        csv.write_record([
            l.t("Formular", "Modulo"),
            "ID",
            l.t("Prüfpunkt", "Verifica"),
            l.t("Angabe", "Dato"),
            l.t("Ergebnis", "Esito"),
            l.t("Quelle", "Fonte"),
        ])?;
        for item in &items {
            for q in &item.review.checks {
                csv.write_record([
                    item.kind.key(),
                    &q.id,
                    q.label(l),
                    &q.value,
                    q.outcome.label(l),
                    &item.source,
                ])?;
            }
        }
        csv.flush()?;
        let json = serde_json::json!({"schema":"kionov.klimahaus.supplements/1","variant":r.variant,"example":r.example,"scope":r.review.application_scope,"items":items,"signed":false,"approved":false,"sent":false});
        fs::write(
            path.join("Zusatzformulare.json"),
            serde_json::to_vec_pretty(&json)?,
        )?;
        let pdf = crate::pdf::application::supplements(caption, &items, r.example, l)?;
        fs::write(path.join("Zusatzpruefung.pdf"), pdf)?;
    }
    Ok(items)
}
