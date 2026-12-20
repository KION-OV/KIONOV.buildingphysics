use super::*;
use serde_json::{Value as Json, json};
pub const COPY: &str = "Ansuchen-Entwurf.pdf";
pub const MAX_BYTES: u64 = 15_000_000;
pub const MAX_B3_BYTES: u64 = 10_000_000;
pub fn state(
    l: Lang,
    conditional: bool,
    working: bool,
    attached: bool,
    changed: bool,
    errors: bool,
) -> &'static str {
    if errors {
        l.t("Zellfehler prüfen", "Verificare errori celle")
    } else if changed {
        l.t("Zuordnung prüfen", "Verificare allegati")
    } else if attached {
        l.t("Inhalt prüfen", "Verificare contenuto")
    } else if working {
        l.t("Entwurf prüfen", "Verificare bozza")
    } else if conditional {
        l.t("Anwendbarkeit prüfen", "Verificare applicabilità")
    } else {
        l.t("Offen", "Aperto")
    }
}
pub fn instructions_b3(l: Lang) -> &'static str {
    l.t("Eine E-Mail oder alternativ eine PEC an technicaldp@pec.agenziacasaclima.it. Alle Anlagen in einer komprimierten ZIP-Datei mit höchstens 10 MB. Ohne digitale Unterschrift Ausweisdokumente beilegen. Die Protokollnummer bei Zahlung und Rückfragen angeben.","Una sola e-mail o in alternativa una PEC a technicaldp@pec.agenziacasaclima.it. Allegare un solo ZIP compresso fino a 10 MB. In assenza di firma digitale includere i documenti d’identità. Citare il protocollo per il pagamento e le comunicazioni.")
}
pub fn instructions(l: Lang) -> &'static str {
    l.t("Alle Anlagen gemeinsam als ZIP vorbereiten. Der antragstellende Techniker prüft die Unterlagen, signiert das Archiv qualifiziert elektronisch und verschickt es in einer PEC. Maximal 15 MB einschließlich der Signatur. Den Betreff abgleichen. Die Beispiele auf Seite 5 ergänzen den Kodex zur Bezeichnung auf Seite 4.",
 "Preparare tutti gli allegati in un unico ZIP. Il tecnico richiedente verifica i documenti, firma l’archivio con firma elettronica qualificata e lo trasmette con una sola PEC. Massimo 15 MB inclusa la firma. Verificare l’oggetto. Gli esempi a pagina 5 aggiungono il codice alla denominazione di pagina 4.")
}
#[allow(clippy::too_many_arguments)]
pub fn write(
    dir: &Path,
    variant: &str,
    caption: &str,
    cfg: &Settings,
    fields: &Fields,
    r: &ResultSet,
    valid: &BTreeMap<String, Vec<String>>,
    xlsx_errors: &BTreeSet<String>,
    l: Lang,
) -> Result<Json> {
    let root = dir
        .parent()
        .and_then(Path::parent)
        .context("Projektmappe / Dossier")?;
    let a = &cfg.application;
    a.validate()?;
    let path = dir.join("Ansuchen");
    fs::create_dir(&path)?;
    let out = assess(cfg, fields, r);
    let draft = if out.form_ready {
        let result = fill(cfg, fields)?;
        fs::write(path.join(COPY), &result.bytes)?;
        Some(result)
    } else {
        None
    };
    let supplements = supplement::write(&path, caption, cfg, fields, r, l)?;
    let mut docs = a.requirements(l);
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(path.join("Unterlagen.csv"))?;
    csv.write_record([
        "ID",
        l.t("Tabelle", "Tabella"),
        l.t("Phase", "Fase"),
        l.t("Dokument", "Documento"),
        l.t("Stand", "Stato"),
        l.t("Arbeitshilfe", "Elaborato"),
        l.t("Anlagen", "Allegati"),
        l.t("Quelle", "Fonte"),
    ])?;
    for d in &mut docs {
        let key = d.id.as_str();
        d.files = valid.get(key).cloned().unwrap_or_default();
        let changed = cfg
            .audit
            .evidence
            .get(key)
            .is_some_and(|v| v.len() != d.files.len());
        d.working = match key {
            "app-b3" | "app-b4" => supplements
                .iter()
                .find(|q| q.kind.key().eq_ignore_ascii_case(&key[4..]))
                .and_then(|q| q.file.as_ref())
                .map(|file| format!("Belege/{variant}/Ansuchen/{file}"))
                .unwrap_or_default(),
            "doc-01" if draft.is_some() => format!("Belege/{variant}/Ansuchen/{COPY}"),
            "doc-05" | "doc-06" | "doc-07" => {
                crate::klimahaus::documents::drawing(root, variant, key).unwrap_or_default()
            }
            "app-dates"
                if draft.is_some()
                    && !a.value(Field::Start).is_empty()
                    && !a.value(Field::Finish).is_empty() =>
            {
                format!("Belege/{variant}/Ansuchen/{COPY}")
            }
            "app-result" | "app-final" => format!("Berechnung/{variant}/Berechnung.pdf"),
            _ => String::new(),
        };
        d.state = state(
            l,
            d.conditional,
            !d.working.is_empty(),
            !d.files.is_empty(),
            changed,
            xlsx_errors.contains(key),
        )
        .into();
        csv.write_record([
            key,
            &d.letter,
            &d.phase.to_string(),
            &d.title,
            &d.state,
            &d.working,
            &d.files.join(" | "),
            d.source(),
        ])?;
    }
    csv.flush()?;
    let archive = if a.archive {
        Some(bundle::write(dir, variant, &docs)?)
    } else {
        None
    };
    let subject = a.subject(fields, l);
    let skipped = draft
        .as_ref()
        .map(|d| d.skipped.as_slice())
        .unwrap_or_default();
    let mail = if out.regular {
        "technicaldp@pec.agenziacasaclima.it"
    } else if out.code == Some(Code::B3) {
        l.t("technik@klimahausagentur.it", "tecnica@agenziacasaclima.it")
    } else {
        ""
    };
    let pdf = crate::pdf::application::write(
        caption,
        &out,
        &docs,
        &subject,
        skipped,
        mail,
        r.example,
        archive.as_ref(),
        l,
    )?;
    fs::write(path.join("Pruefliste.pdf"), pdf)?;
    let links = SOURCES
        .iter()
        .filter_map(|id| review::source_url(id).map(|s| (*id, s)))
        .collect::<BTreeMap<_, _>>();
    let form = draft.as_ref().map(|d| {
        json!({"file":COPY,"version":FORM_VERSION,"sha256":store::hash(&d.bytes),
    "original_sha256":a.form,"text_fields":d.fields,"suap":d.suap,"skipped":skipped,"signed":false})
    });
    let data = json!({"schema":"kionov.klimahaus.application/1","variant":r.variant,"example":r.example,
    "scope":r.review.application_scope,"inputs":r.input_sha256,"report":out,"documents":docs,
    "form":form,"supplements":supplements,"archive":archive,
 "class_g":if out.code==Some(Code::B3){Some(json!({"to":mail,"pec_alternative":"technicaldp@pec.agenziacasaclima.it","subject":subject,"note":instructions_b3(l),"max_bytes":MAX_B3_BYTES}))}else{None},"approved":false,"sent":false,"sources":links,"pec":if out.regular{
        Some(json!({"to":mail,"subject":subject,"note":instructions(l),"max_bytes":MAX_BYTES,"qualified_signature":true}))
    }else{None}});
    fs::write(
        path.join("Ansuchen.json"),
        serde_json::to_vec_pretty(&data)?,
    )?;
    Ok(
        json!({"code":a.code,"summary":format!("Belege/{variant}/Ansuchen/Ansuchen.json"),"draft":draft.is_some() || supplements.iter().any(|q|q.file.is_some()),
    "documents":docs.len(),"approved":false}),
    )
}
