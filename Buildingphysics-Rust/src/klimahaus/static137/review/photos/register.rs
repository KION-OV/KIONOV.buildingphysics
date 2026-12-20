use super::*;
pub const KEY: &str = "doc-18";
#[derive(Serialize, Clone, Debug)]
pub struct Row {
    pub name: String,
    pub sha256: String,
    pub filename: String,
    pub binding: Option<Binding>,
    pub detail: String,
    pub position: String,
    pub sheets: Vec<String>,
    pub surfaces: Vec<String>,
    pub zones: Vec<String>,
    pub rooms: Vec<String>,
    pub issue: Option<&'static str>,
}
impl Row {
    pub fn status(&self, l: Lang) -> &'static str {
        match self.issue {
            None => l.t("Inhalt prüfen", "Verificare contenuto"),
            Some("revision") => l.t("Stand geändert", "Revisione diversa"),
            Some("photo-format") => l.t("Format prüfen", "Verificare formato"),
            Some("duplicate") => l.t("Nummer oder Datei doppelt", "Numero o file duplicato"),
            Some("missing-or-changed") => {
                l.t("Datei fehlt oder geändert", "File mancante o modificato")
            }
            _ => l.t("Zuordnung prüfen", "Verificare il collegamento"),
        }
    }
    pub fn ruler(&self, l: Lang) -> &'static str {
        match self.binding.as_ref().and_then(|b| b.ruler) {
            Some(true) => l.t("Ja", "Sì"),
            Some(false) => l.t("Nein", "No"),
            _ => "–",
        }
    }
    pub fn target(&self, l: Lang) -> String {
        self.binding
            .as_ref()
            .map(|b| match b.subject {
                Subject::Detail => self.detail.clone(),
                Subject::Position => format!("{}   /   {}", self.position, self.detail),
                _ => b.subject.label(l).to_owned(),
            })
            .unwrap_or_default()
    }
}
pub fn rows(index: &Index, items: &[Record], scope: &str, verify_files: bool) -> Vec<Row> {
    let mut ids = BTreeSet::new();
    let mut files = BTreeSet::new();
    let mut output = vec![];
    for d in items {
        let binding = index.get(d);
        let mut row = Row {
            name: d.name.clone(),
            sha256: d.sha256.clone(),
            filename: String::new(),
            binding,
            detail: String::new(),
            position: String::new(),
            sheets: vec![],
            surfaces: vec![],
            zones: vec![],
            rooms: vec![],
            issue: None,
        };
        row.issue = if d.scope != scope {
            Some("revision")
        } else if !supported(&d.name) {
            Some("photo-format")
        } else if row.binding.is_none() {
            Some("photo-code")
        } else if verify_files && d.file().is_err() {
            Some("missing-or-changed")
        } else {
            None
        };
        if let Some(b) = &row.binding {
            let id = b.stem().to_ascii_lowercase();
            row.filename = format!("{}.{}", b.stem(), suffix(&d.name).unwrap_or_default());
            if row.issue.is_none() {
                if ids.contains(&id) || files.contains(&d.sha256) {
                    row.issue = Some("duplicate");
                } else {
                    ids.insert(id);
                    files.insert(d.sha256.clone());
                }
            }
            if let Some(spot) = index.resolve(b) {
                row.detail = spot.detail.clone();
                // Only a position-specific assignment identifies the point at
                // which a photo was taken, never all instances of that type.
                if b.subject == Subject::Position {
                    row.position = spot.id.clone();
                    row.surfaces = spot.surfaces.clone();
                    row.zones = spot.zones.clone();
                    row.rooms = spot.rooms.clone();
                    row.sheets = index
                        .positions
                        .iter()
                        .filter(|s| s.ids.contains(&spot.id))
                        .map(|s| s.code.clone())
                        .collect();
                }
            }
        }
        output.push(row);
    }
    output
}
pub fn register(
    a: &mut Audit,
    index: &Index,
    mut item: Record,
    b: Binding,
    replace: Option<usize>,
) -> Result<()> {
    index.verify(&b)?;
    ensure!(supported(&item.name), "PDF, JPG, PNG, TIF");
    item.file()?;
    let tag = b.stem();
    let mut list = a.evidence.get(KEY).cloned().unwrap_or_default();
    if let Some(i) = replace {
        ensure!(
            list.get(i).is_some_and(|d| d.sha256 == item.sha256),
            "Fotodatei geändert / File foto diverso"
        );
        list.remove(i);
    }
    for q in list.iter().filter(|q| q.scope == item.scope) {
        ensure!(
            q.sha256 != item.sha256,
            "Datei bereits zugeordnet / File già associato · {}",
            q.name
        );
        ensure!(
            index
                .get(q)
                .is_none_or(|old| !old.stem().eq_ignore_ascii_case(&tag)),
            "Vergebene Nummer / Numero già usato · {tag}"
        );
    }
    ensure!(
        list.len() < 2000,
        "Höchstens 2000 Fotos / Massimo 2000 foto"
    );
    item.photo = Some(b);
    item.validate()?;
    list.insert(replace.unwrap_or(list.len()), item);
    a.evidence.insert(KEY.into(), list);
    Ok(())
}
pub fn attach(s: &mut Study, incoming: &[(String, String, String, PathBuf)]) -> Result<()> {
    let p = &s.project;
    let mut cases = p.cases.clone();
    for (variant, anchor, tag, file) in incoming {
        ensure!(
            cases.iter().filter(|c| &c.name == variant).count() == 1,
            "Variante / Variante · {variant}"
        );
        let c = cases.iter_mut().find(|c| &c.name == variant).unwrap();
        let index = Index::new(c);
        let binding = index.binding(anchor, tag)?;
        let mut cfg = Settings::for_case(p, c);
        let revision = scope(p, c, &cfg);
        let item = Record::import(file, &revision)?;
        register(&mut cfg.audit, &index, item, binding, None)?;
        cfg.audit.validate()?;
        c.kh_static = Some(cfg);
    }
    s.project.cases = cases;
    Ok(())
}
fn quote(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_owned()
    }
}
pub(crate) fn write(dir: &Path, variant: &str, items: &[Row], l: Lang) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let mut table = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Fotoverzeichnis.csv"))?;
    table.write_record([
        l.t("Aufnahme", "Foto"),
        l.t("Bezug", "Riferimento"),
        l.t("Detail", "Dettaglio"),
        l.t("Position", "Posizione"),
        l.t("Lageplan", "Tavola"),
        l.t("Bauteile", "Elementi"),
        l.t("Räume", "Locali"),
        l.t("Maßband", "Metro"),
        l.t("Bemerkung", "Nota"),
        l.t("Datei", "File"),
        l.t("Originalname", "Nome originale"),
        "SHA256",
        l.t("Status", "Stato"),
    ])?;
    for row in items {
        let b = row.binding.as_ref();
        table.write_record([
            b.map(|x| x.stem()).unwrap_or_default().as_str(),
            b.map_or("", |x| x.subject.label(l)),
            &row.detail,
            &row.position,
            &row.sheets.join(" / "),
            &quote(&row.surfaces.join(" / ")),
            &quote(&row.rooms.join(" / ")),
            row.ruler(l),
            &b.map(|x| quote(&x.note)).unwrap_or_default(),
            &if row.issue.is_none() {
                format!("Fotodokumentation/{}", row.filename)
            } else {
                String::new()
            },
            &quote(&row.name),
            &row.sha256,
            row.status(l),
        ])?;
    }
    table.flush()?;
    fs::write(
        dir.join("Fotoverzeichnis.pdf"),
        crate::pdf::photos::write(variant, items, l)?,
    )?;
    Ok(())
}
