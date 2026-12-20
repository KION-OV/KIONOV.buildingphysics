use super::*;
#[derive(Clone, Debug, Serialize)]
pub struct Requirement {
    pub id: String,
    pub title: String,
    pub letter: String,
    pub phase: usize,
    pub source: String,
    pub conditional: bool,
    pub working: String,
    pub files: Vec<String>,
    pub state: String,
}
impl Requirement {
    pub fn source(&self) -> &str {
        review::source_url(&self.source).unwrap_or_default()
    }
}
impl Application {
    pub fn requirements(&self, l: Lang) -> Vec<Requirement> {
        let a = self;
        let mut docs = a.code.map(|c| requirements(c, l)).unwrap_or_default();
        for d in &mut docs {
            if d.id == "app-identity" {
                d.conditional = a
                    .sheets
                    .get(&supplement::Kind::B3)
                    .is_some_and(|s| s.yes("digital"));
            }
            if d.id == "app-previous"
                && a.sheets
                    .get(&supplement::Kind::B4)
                    .is_some_and(|s| s.get("basis") == "certificate")
            {
                d.title = l
                    .t(
                        "Früherer Ausweis und Anwendbarkeit von Tabelle g prüfen",
                        "Verificare il certificato precedente e la tabella g",
                    )
                    .into();
                d.conditional = true;
            }
        }
        docs
    }
}
pub fn requirements(code: Code, l: Lang) -> Vec<Requirement> {
    let mut docs = vec![];
    let letters = code.letters();
    let mut add =
        |id: &str, letter: &str, title: &str, phase: usize, source: &str, conditional: bool| {
            docs.push(Requirement {
                id: id.to_owned(),
                title: title.to_owned(),
                letter: letter.to_owned(),
                phase,
                source: source.into(),
                conditional,
                working: String::new(),
                files: vec![],
                state: String::new(),
            });
        };
    if code.standard() {
        add(
            "doc-01",
            "1",
            l.t("Ansuchen und Erklärungen", "Domanda e dichiarazioni"),
            1,
            "1299",
            false,
        );
    }
    if letters.contains('a') || letters.contains('c') {
        for (i, t) in crate::klimahaus::documents::checklist(l)
            .into_iter()
            .enumerate()
        {
            let n = i + 1;
            if n == 1
                || n == 3 && !letters.contains('c')
                || matches!(n, 12..=17 | 19) && !code.nature()
            {
                continue;
            }
            let letter = if matches!(n, 12..=17 | 19) {
                "b"
            } else if letters.contains('a') {
                "a"
            } else {
                "c"
            };
            add(
                &format!("doc-{n:02}"),
                letter,
                t.title,
                t.phase,
                t.source,
                matches!(n, 3 | 8..=11 | 19 | 22),
            );
        }
    }
    if letters.contains('d') {
        add(
            "doc-02",
            "d",
            l.t("Baurechtstitel", "Titolo edilizio"),
            1,
            "1299",
            false,
        );
        add(
            "doc-05",
            "d",
            l.t(
                "Projekt und Bauphasen, z. B. Rot-Gelb-Pläne",
                "Progetto e fasi, ad es. rosso e giallo",
            ),
            1,
            "1299",
            false,
        );
        add(
            "app-dates",
            "d",
            l.t(
                "Voraussichtlicher Baubeginn und Abschluss",
                "Date previste di inizio e fine",
            ),
            1,
            "1299",
            false,
        );
    }
    if letters.contains('d') || letters.contains('e') {
        let x = if letters.contains('d') { "d" } else { "e" };
        add(
            "app-result",
            x,
            l.t(
                "Ergebnis-PDF des qualifizierten Technikers",
                "Risultati in PDF del tecnico qualificato",
            ),
            1,
            "1299",
            false,
        );
        add(
            "doc-04",
            x,
            l.t(
                "ProCasaClima-Export als XLSX",
                "Esportazione XLSX di ProCasaClima",
            ),
            1,
            "1299",
            false,
        );
        if x == "d" {
            add(
                "app-final",
                "d",
                l.t(
                    "Aktualisierte Berechnung bei Bauende",
                    "Calcolo aggiornato a fine lavori",
                ),
                3,
                "1299",
                false,
            );
        } else {
            add(
                "doc-05",
                "e",
                l.t("Bestandspläne", "Planimetrie dell'esistente"),
                1,
                "1299",
                false,
            );
            add(
                "app-plants",
                "e",
                l.t(
                    "Technische Zeichnungen der Anlagen",
                    "Progetto degli impianti",
                ),
                1,
                "1299",
                false,
            );
        }
    }
    if letters.contains('f') {
        add(
            "app-identity",
            "f",
            l.t(
                "Ausweise ohne digitale Unterschrift",
                "Documenti d’identità se manca la firma digitale",
            ),
            1,
            "1039",
            true,
        );
        add(
            "app-b3",
            "f",
            l.t(
                "Gesondertes Ansuchen für Klasse G",
                "Domanda specifica per la classe G",
            ),
            1,
            "1039",
            false,
        );
    }
    if letters.contains('g') {
        add(
            "app-previous",
            "g",
            l.t(
                "Hinterlegte Berechnung nach DLH 34/2004",
                "Calcolo depositato ai sensi del DPP 34/2004",
            ),
            1,
            "1299",
            false,
        );
        add(
            "app-b4",
            "g",
            l.t("Fragebogen Anlagentechnik B4", "Questionario impianti B4"),
            1,
            "1053",
            false,
        );
    }
    if letters.contains('h') {
        for (key, title) in [
            (
                "sides",
                l.t(
                    "Mindestens ein Foto jeder Gebäudeseite",
                    "Almeno una foto per ogni lato dell'edificio",
                ),
            ),
            (
                "insulation",
                l.t("Fotos der Dämmung", "Foto dell'isolamento"),
            ),
            (
                "windows",
                l.t("Fotos aller Fenstertypen", "Foto di ogni tipo di finestra"),
            ),
            (
                "emission",
                l.t(
                    "Fotos der Wärmeabgabe",
                    "Foto della distribuzione del calore",
                ),
            ),
            (
                "generator",
                l.t(
                    "Fotos der Wärmeerzeuger",
                    "Foto della generazione del calore",
                ),
            ),
            (
                "systems",
                l.t("Fotos weiterer Anlagen", "Foto degli altri impianti"),
            ),
        ] {
            let extra = code == Code::B3 && key == "insulation";
            add(
                &format!("app-photo-{key}"),
                "h",
                title,
                1,
                if code == Code::B3 && !extra {
                    "1039"
                } else {
                    "1299"
                },
                extra,
            );
        }
    }
    if letters.contains('i') {
        add(
            "app-wood",
            "i",
            l.t(
                "Holzbau nach Anhang 11, Art. 3",
                "Edificio in legno secondo allegato 11, art. 3",
            ),
            1,
            "32026",
            false,
        );
    }
    docs
}
pub fn scope<'a>(key: &str, technical: &'a str, application: &'a str) -> &'a str {
    if key.starts_with("app-") || (key == "doc-01" && !application.is_empty()) {
        application
    } else {
        technical
    }
}
pub fn digest(a: &Application, technical: &str) -> String {
    if a.empty() {
        return String::new();
    }
    let mut copy = a.clone();
    copy.form = None;
    copy.archive = false;
    copy.sheets.retain(|_, sheet| {
        sheet.form = None;
        !sheet.empty()
    });
    store::fingerprint(&("KH-application/1", technical, &copy))
}
pub fn attach(s: &mut Study, files: &[(String, String, PathBuf)]) -> Result<()> {
    let p = &s.project;
    let mut changed = BTreeMap::new();
    for (name, key, path) in files {
        let mut cases = p.cases.iter().enumerate().filter(|(_, c)| &c.name == name);
        let (i, c) = cases.next().context("Variante")?;
        ensure!(cases.next().is_none(), "Variante");
        let cfg = changed.entry(i).or_insert_with(|| Settings::for_case(p, c));
        let technical = review::scope(p, c, cfg);
        let hash = if key.starts_with("a11-") {
            ensure!(
                cfg.audit.joints.accepts_resolution(key),
                "A.11 · Zuordnung / Associazione"
            );
            technical
        } else if key.starts_with("nature-water-") {
            ensure!(
                review::water::accepts(cfg, key),
                "Wasserbeleg / Documento idrico · {key}"
            );
            technical
        } else if key.starts_with("nat-") {
            ensure!(
                cfg.audit
                    .products
                    .products
                    .iter()
                    .any(|(id, v)| v.proofs().into_iter().any(|kind| kind.id(id) == *key)),
                "Produktbeleg / Documento prodotto · {key}"
            );
            technical
        } else {
            let a = &cfg.application;
            let code = a.code.context("Verfahren / Procedura")?;
            ensure!(
                (key.starts_with("app-") || key == "doc-01")
                    && requirements(code, Lang::De).iter().any(|d| &d.id == key)
                    && key != "app-dates",
                "Anlage / Allegato · {key}"
            );
            digest(a, &technical)
        };
        let filename = path
            .file_name()
            .and_then(|v| v.to_str())
            .context("Dateiname / Nome file")?;
        ensure!(valid_type(key, filename), "Dateityp / Tipo di file · {key}");
        let rec = review::Record::import(path, &hash)?;
        let items = cfg.audit.evidence.entry(key.clone()).or_default();
        ensure!(
            !items
                .iter()
                .any(|q| q.sha256 == rec.sha256 && q.scope == hash),
            "Doppelt / Duplicato"
        );
        items.push(rec);
        cfg.audit.validate()?;
    }
    for (i, cfg) in changed {
        s.project.cases[i].kh_static = Some(cfg)
    }
    Ok(())
}
pub fn valid_type(key: &str, name: &str) -> bool {
    if !review::products::accepts(key, name) {
        return false;
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if key.starts_with("app-photo-") || key == "app-identity" {
        matches!(
            ext.as_str(),
            "jpg" | "jpeg" | "png" | "tif" | "tiff" | "pdf"
        )
    } else if key.starts_with("a11-") || matches!(key, "app-result" | "app-b3" | "app-b4") {
        ext == "pdf"
    } else {
        true
    }
}
