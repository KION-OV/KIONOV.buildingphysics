//! Read-only comparison before attaching an export to a submission phase.
//! The same mapping, tolerances and layout checks are used by attach().
use super::*;
pub mod hourly;

pub const SOLAR_AREA: &str = "Solaranlage - Impianti solari!J40";
pub const RATE: &str = "Daten-Dati!D22";

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Equal,
    Decoded,
    Missing,
    Different,
    Additional,
    Error,
    Unmapped,
}
impl Status {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Equal => l.t("Gleich", "Uguale"),
            Self::Decoded => l.t("Typ über Kennung", "Tipo dal codice"),
            Self::Missing => l.t("Fehlt in XLSX", "Assente in XLSX"),
            Self::Different => l.t("Abweichend", "Diverso"),
            Self::Additional => l.t("Zusatzwert in XLSX", "Dato aggiuntivo in XLSX"),
            Self::Error => l.t("Fehler in XLSX", "Errore in XLSX"),
            Self::Unmapped => l.t("Ohne Zuordnung", "Non associato"),
        }
    }
    pub fn attention(self) -> bool {
        !matches!(self, Self::Equal | Self::Decoded)
    }
}

#[derive(Serialize)]
pub struct Item {
    pub model: Option<String>,
    pub xlsx: Option<String>,
    pub status: Status,
    pub original: Option<Input>,
    pub sent: Option<Input>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoded: Option<Input>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
impl Item {
    pub fn hint(&self, layout: Layout, l: Lang) -> &'static str {
        match (self.model.as_deref(),self.xlsx.as_deref(),self.status,layout) {
            (Some(key),_,Status::Different,Layout::Excel)
                if self.original.as_ref().zip(self.sent.as_ref()).is_some_and(|(a,b)|layout::cent_rounding(key,&a.value(),&b.value()))=>l.t(
                "Der Export enthält den auf Cent gerundeten Betrag. Den genaueren Originalwert vor der Übernahme prüfen.",
                "L’importo esportato è arrotondato ai centesimi. Verificare il valore originale più preciso prima di procedere."),
            (Some(SOLAR_AREA),_,Status::Missing,_)=>l.t(
                "Die bebaute Fläche für die PV-Prüfung fehlt im Solarblatt der XLSX. Nach dem Import J40 und das Ergebnis G45 prüfen.",
                "Manca la superficie edificata per la verifica FV nel foglio solare XLSX. Dopo l’importazione controllare J40 e l’esito G45."),
            (Some(RATE),_,Status::Unmapped,Layout::Launcher)=>l.t(
                "Das Launcher-Format enthält kein Feld für den Marktzins. D22 nach dem Import mit der Ausgangsmappe vergleichen.",
                "Il formato del launcher non prevede il tasso di mercato. Dopo l’importazione confrontare D22 con il file originale."),
            (Some(layout::DISTRICT_RENEWABLE),_,Status::Unmapped,Layout::Launcher)=>l.t(
                "Der erneuerbare Primärenergiefaktor der Fernwärme fehlt im Launcher-Export. K189 mit der ursprünglichen XLSM vergleichen. C95 enthält den nicht erneuerbaren Faktor.",
                "Il fattore di energia primaria rinnovabile del teleriscaldamento manca nell’esportazione del launcher. Confrontare K189 con il file XLSM originale. C95 contiene il fattore non rinnovabile."),
            (Some(layout::DISTRICT_EFFICIENT),_,Status::Unmapped,Layout::Launcher)=>l.t(
                "Die Einstufung der Fernwärme in L191 fehlt im Launcher-Export. C97 gehört zur Direktstromheizung. Ein leeres L191 ist keine Bestätigung für „Nein“.",
                "La qualifica del teleriscaldamento in L191 manca nell’esportazione del launcher. C97 riguarda la resistenza elettrica. L191 vuoto non conferma «No»."),
            (Some(layout::PUBLIC),_,Status::Unmapped,_)=>l.t(
                "Die öffentliche Nutzung lässt sich aus dieser XLSX nicht eindeutig ablesen. J6 nach dem Import prüfen. Ein leeres Feld bestätigt keine private Nutzung.",
                "L’uso pubblico non è identificabile in questo XLSX. Verificare J6 dopo l’importazione. Un campo vuoto non conferma l’uso privato."),
            (None,Some("Costi-Benefici!B546"),Status::Error,Layout::Launcher)=>l.t(
                "Fehler im Kostenblatt ohne zugeordnetes Eingabefeld. Hieraus lässt sich kein Marktzins ableiten.",
                "Errore nel foglio dei costi senza campo associato. Non permette di ricavare il tasso di mercato."),
            (None,Some("Daten!B402"),Status::Error,Layout::Excel)=>l.t(
                "Fehler im Datenblatt ohne zugeordnetes Eingabefeld. Die Ursache bleibt offen.",
                "Errore nel foglio dati senza campo associato. La causa resta da chiarire."),
            (Some(_),_,Status::Error,_)=>l.t("Anstelle der Eingabe steht im Export ein Fehlerwert.","Il valore esportato contiene un errore al posto del dato."),
            (_,_,Status::Unmapped,_)=>l.t("Kein eindeutig zugeordnetes Exportfeld. Im Original prüfen.","Campo esportato non identificato in modo univoco. Verificare nell’originale."),
            _=>""
        }
    }
}

#[derive(Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub variant: String,
    pub model_sha256: String,
    pub input_sha256: String,
    pub template_sha256: String,
    pub audit: Audit,
    pub local_hourly: hourly::Local,
    pub rows: Vec<Item>,
}
impl Report {
    pub fn open_count(&self) -> usize {
        self.rows.iter().filter(|x| x.status.attention()).count()
    }
    pub fn write(&self, dir: &Path) -> Result<()> {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            "Modell / Modello",
            "XLSX",
            "Befund",
            "Esito",
            "Entwurf / Progetto",
            "Export",
            "Typ / Tipo",
            "Fehler / Errore",
            "Hinweis",
            "Nota",
        ])?;
        for item in &self.rows {
            csv.write_record([
                item.model.as_deref().unwrap_or_default(),
                item.xlsx.as_deref().unwrap_or_default(),
                item.status.label(Lang::De),
                item.status.label(Lang::It),
                &imported::csv_value(&item.original),
                &imported::csv_value(&item.sent),
                &imported::csv_value(&item.decoded),
                item.error.as_deref().unwrap_or_default(),
                item.hint(self.audit.layout, Lang::De),
                item.hint(self.audit.layout, Lang::It),
            ])?;
        }
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(csv.into_inner()?);
        let json = serde_json::to_vec_pretty(self)?;
        crate::klimahaus::new_directory(dir, |tmp| {
            store::write(&tmp.join("Exportvergleich.json"), &json)?;
            store::write(&tmp.join("Exportvergleich.csv"), &bytes)?;
            self.local_hourly.write(tmp)
        })
    }
}
pub fn check(
    study: &Path,
    variant: &str,
    file: &Path,
    dir: &Path,
    template: Option<&Path>,
) -> Result<()> {
    ensure!(!dir.exists(), "Neuer Ordner / Nuova cartella");
    let s = Study::open(study)?;
    let t = Template::load(template)?;
    let report = compare(&t, &s, variant, file)?;
    report.write(dir)?;
    println!(
        "{} Felder / campi · {} abweichend / diversi · {} ohne Zuordnung / non associati · {} Fehler / errori",
        report.audit.fields,
        report.audit.different.len(),
        report.audit.unmapped.len(),
        report.audit.errors.len()
    );
    for l in [Lang::De, Lang::It] {
        println!("{} · {}", report.local_hourly.summary(l), hourly::advice(l));
    }
    Ok(())
}
/// Use the actual model version in both the CLI and the handover pane.
/// No study, template, existing phase record or uploaded file is modified.
pub fn compare(t: &Template, s: &Study, variant: &str, path: &Path) -> Result<Report> {
    s.linked_ok()?;
    let p = &s.project;
    let mut matching = p.cases.iter().filter(|c| c.name == variant);
    let case = matching
        .next()
        .with_context(|| format!("Variante · {variant}"))?;
    ensure!(matching.next().is_none(), "Variante · {variant}");
    let settings = Settings::for_case(p, case);
    let fields = plan(t, p, case, &settings)?.fields;
    let (audit, book) = inspect_book(t, path, &fields)?;
    let rows = rows(t, &audit, &book, &fields)?;
    Ok(Report {
        schema: "kionov.klimahaus.export-check/1",
        variant: variant.to_owned(),
        model_sha256: stamp(p, case, &settings),
        input_sha256: store::fingerprint(&fields),
        template_sha256: t.sha256.clone(),
        local_hourly: hourly::Local::assess(t, &fields, settings.weather.as_ref())?,
        audit,
        rows,
    })
}
fn recorded(book: &Book, addr: &str) -> Result<Value> {
    let (sheet, cell) = addr.rsplit_once('!').context("XLSX")?;
    let key = book.key(sheet, cell)?;
    ensure!(!book.is_formula(key), "XLSX · {addr}");
    Ok(book.stored(key))
}
fn mismatch(sent: &Value) -> Status {
    match sent {
        Value::Error(_) => Status::Error,
        Value::Empty => Status::Missing,
        _ => Status::Different,
    }
}
fn rows(t: &Template, a: &Audit, book: &Book, fields: &Fields) -> Result<Vec<Item>> {
    let different: BTreeSet<_> = a.different.iter().collect();
    let mut errors = a.errors.clone();
    let mut labels = t.book.calculation();
    let mut rows = Vec::with_capacity(fields.len() + errors.len());
    for (id, original) in fields {
        let mut item = Item {
            model: Some(id.clone()),
            xlsx: None,
            status: Status::Unmapped,
            original: Some(original.clone()),
            sent: None,
            decoded: None,
            error: None,
        };
        if let Some(addr) = a.cells.get(id) {
            let sent = recorded(book, addr)?;
            item.xlsx = Some(addr.clone());
            item.error = errors.remove(addr);
            item.status = if different.contains(id) {
                mismatch(&sent)
            } else {
                Status::Equal
            };
            if item.error.is_none() {
                item.sent = Some(Input::from_value(sent)?);
            }
        } else if let Some(target) = a.type_labels.get(id) {
            let (addr, code, text) = type_label(t, book, &mut labels, id)?.context("Typ / Tipo")?;
            ensure!(&addr == target, "XLSX · {target}");
            item.xlsx = Some(addr);
            item.sent = Some(Input::from_value(code)?);
            item.decoded = Some(Input::from_value(text)?);
            item.status = if different.contains(id) {
                Status::Different
            } else {
                Status::Decoded
            };
        }
        rows.push(item);
    }
    for addr in a.different.iter().filter_map(|s| s.strip_prefix('+')) {
        let error = errors.remove(addr);
        let sent = if error.is_none() {
            Some(Input::from_value(recorded(book, addr)?)?)
        } else {
            None
        };
        rows.push(Item {
            status: if error.is_some() {
                Status::Error
            } else {
                Status::Additional
            },
            model: None,
            xlsx: Some(addr.to_owned()),
            sent,
            original: None,
            decoded: None,
            error,
        });
    }
    for (addr, error) in errors {
        rows.push(Item {
            status: Status::Error,
            model: None,
            xlsx: Some(addr),
            sent: None,
            original: None,
            decoded: None,
            error: Some(error),
        });
    }
    rows.sort_by_key(|x| match x.status {
        Status::Missing | Status::Different | Status::Additional => 0,
        Status::Error => 1,
        Status::Unmapped if x.model.as_deref() == Some(RATE) => 2,
        Status::Unmapped => 3,
        _ => 4,
    });
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "local 1.3.7 template, R solar studies and the original ESPORTA file"]
    fn export_cannot_verify_the_hourly_climate() -> Result<()> {
        let template = Template::load(None)?;
        let folder = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
        let xlsx = PathBuf::from(std::env::var("KIONOV_KH_TEST_XLSX")?);
        let mut reports = Vec::new();
        for kind in ["R-Vorlage", "R-Station"] {
            let study = Study::open(&folder.join(format!("{kind}.kionovbp")))?;
            let report = compare(&template, &study, "B", &xlsx)?;
            assert!(report.audit.different.is_empty());
            assert!(report.audit.unmapped.is_empty());
            reports.push(serde_json::to_value(report)?);
        }
        let (a, b) = (&reports[0], &reports[1]);
        assert_eq!(a["input_sha256"], b["input_sha256"]);
        assert_eq!(a["audit"], b["audit"]);
        assert_ne!(a["model_sha256"], b["model_sha256"]);
        assert_eq!(a["local_hourly"]["basis"], "template");
        assert_eq!(a["local_hourly"]["verified_by_xlsx"], false);
        assert!(a["local_hourly"].get("values").is_none());
        let weather = &b["local_hourly"];
        assert_eq!(weather["basis"], "station");
        assert_eq!(weather["verified_by_xlsx"], false);
        assert_eq!(weather["vs_template"]["hours"], 8760);
        assert_eq!(weather["vs_template"]["changed"], 8760);
        assert_eq!(
            weather["vs_template"]["profile"]["source"]["station"],
            "Bolzano"
        );
        let costs = &weather["values"]["global_cost"];
        assert!((costs["template"].as_f64().unwrap() - 130599.7476583).abs() < 1e-5);
        assert!((costs["station"].as_f64().unwrap() - 130775.6097723).abs() < 1e-5);
        assert!((costs["delta"].as_f64().unwrap() - 175.862114).abs() < 1e-5);
        assert!(weather["values"]["primary"]["delta"].as_f64().unwrap() < -3.72);
        assert_eq!(weather["values"]["heat"]["delta"], 0.);
        assert_eq!(weather["values"].as_object().unwrap().len(), 18);
        assert_eq!(weather["values"]["cool"]["delta"], 0.);
        assert_eq!(weather["values"]["cool_total"]["delta"], -1.);
        assert!(weather["values"]["pv_used"]["delta"].as_f64().unwrap() < -72.);
        let study = Study::open(&folder.join("R-Station.kionovbp"))?;
        let p = &study.project;
        let case = &p.cases[1];
        let cfg = Settings::for_case(p, case);
        let fields = plan(&template, p, case, &cfg)?.fields;
        let mut changed = cfg.weather.context("station")?;
        changed.sha256 = "0".repeat(64);
        let invalid = hourly::Local::assess(&template, &fields, Some(&changed))?;
        assert!(matches!(invalid.basis, hourly::Basis::Unavailable));
        Ok(())
    }

    #[test]
    fn zero_false_and_text_are_not_an_empty_record() {
        assert_eq!(mismatch(&Value::Empty), Status::Missing);
        for v in [Value::Bool(false), Value::Number(0.), Value::from("")] {
            assert_eq!(mismatch(&v), Status::Different);
        }
    }
}
