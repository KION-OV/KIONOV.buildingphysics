//! Generate editable views from a fresh set of drawings. The working copies
//! are deliberately outside the printed set and outside the submission dossier.
use super::*;
use std::path::PathBuf;
mod directory;
mod writer;

/// Each renderer records the actual PDF page before the work copies are made.
/// A section split across sheets has several pages under the same plan ID.
#[derive(Default)]
pub(in crate::klimahaus) struct Catalog(BTreeMap<String, (&'static str, Vec<usize>)>);

impl Catalog {
    pub(in crate::klimahaus) fn add(
        &mut self,
        file: &'static str,
        pages: impl IntoIterator<Item = (String, Vec<usize>)>,
    ) -> Result<()> {
        for (code, numbers) in pages {
            ensure!(
                !numbers.is_empty()
                    && numbers[0] > 0
                    && numbers.windows(2).all(|p| p[0] < p[1])
                    && self.0.insert(code.clone(), (file, numbers)).is_none(),
                "PDF · {file} · {code}"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Native,
}

pub fn preferred() -> Format {
    if writer::program().is_ok_and(|p| p.is_file()) {
        Format::Native
    } else {
        Format::Json
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Return {
    Floor,
    Parcel,
    Independent,
}

impl Return {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Floor => l.t("Räume und Öffnungen", "Locali e aperture"),
            Self::Parcel => l.t("Grundstück und Teilflächen", "Lotto e superfici"),
            Self::Independent => l.t("Eigenständige Zeichnung", "Disegno indipendente"),
        }
    }
}

#[derive(Serialize)]
struct Sheet {
    variant: String,
    case: String,
    code: String,
    uid: String,
    items: usize,
    return_to_model: Return,
    reference: String,
    reference_sha256: String,
    dxf: String,
    dxf_sha256: String,
    pdf: String,
    pdf_pages: Vec<usize>,
    paper: String,
    scale: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    native_print_preview: Option<bool>,
    working_json: String,
    json_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    native_sha256: Option<String>,
}

impl Sheet {
    fn preview_label(&self, l: Lang) -> &'static str {
        match self.native_print_preview {
            Some(true) => l.t("Passt auf das Blatt", "Entra nel foglio"),
            Some(false) => l.t("PDF zum Drucken verwenden", "Per la stampa usare il PDF"),
            None => l.t("Ungeprüft", "Non verificata"),
        }
    }

    fn working_file(&self) -> String {
        if self.native_sha256.is_some() {
            format!("{}/{}.kplan", self.variant, self.code)
        } else {
            self.working_json.clone()
        }
    }
}

// Include the individual sections, elevations, aids, detail drawings and all
// Nature sheets emitted by the regular PDF/DXF generator. Reject ambiguous IDs.
fn collect(dir: &Path, sheets: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let file = entry.path();
        ensure!(!kind.is_symlink(), "KIONOV.plan · Pfad / Percorso");
        if kind.is_dir() {
            collect(&file, sheets)?;
        } else if dir.ends_with("KIONOV.plan") {
            let code = file
                .file_stem()
                .and_then(|v| v.to_str())
                .context("Plan-ID")?;
            ensure!(
                kind.is_file()
                    && file.extension().is_some_and(|x| x == "json")
                    && code.starts_with("KH-")
                    && code.len() <= 18
                    && code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
                "KIONOV.plan · {code}"
            );
            ensure!(
                sheets.insert(code.to_owned(), file.clone()).is_none(),
                "Doppelte Plan-ID / ID tavola duplicato · {code}"
            );
        }
    }
    Ok(())
}

fn relative(root: &Path, file: &Path) -> Result<String> {
    Ok(file
        .strip_prefix(root)?
        .to_str()
        .context("Plan-ID")?
        .replace('\\', "/"))
}

fn make(
    root: &Path,
    study: &Study,
    dst: &Path,
    code: String,
    file: &Path,
    catalog: &Catalog,
    l: Lang,
) -> Result<Sheet> {
    let c = study.case();
    let index = study.selected;
    let input = store::read(file, 32)?;
    let mut data: Value = serde_json::from_slice(&input)?;
    let path = dst.join("KIONOV.plan").join(format!("{code}.json"));
    let kind = if code.starts_with("KH-30-") {
        // The clipped reference drawing includes labels. Use the same
        // editable closed contours as the individual plot command.
        let inv = derive(&study.project, c)?;
        let pages = nature::derive(&study.project, c, &inv, l)?;
        let sheet = pages
            .iter()
            .find(|p| p.code == code && p.subject == nature::Subject::Parcel)
            .context("Grundstück / Lotto")?;
        handback::parcel::working(dst, study, &inv, sheet, l)?;
        data = serde_json::from_slice(&store::read(&path, 32)?)?;
        Return::Parcel
    } else {
        let kind = if let Some(floor) = code.strip_prefix("KH-02-") {
            let floor = floor.parse::<usize>()?;
            handback::identify(&mut data, &study.project, c, index, floor, l)?;
            Return::Floor
        } else {
            handback::drawing(&mut data, &study.project, c, index, &code, l)?;
            Return::Independent
        };
        store::write(&path, &serde_json::to_vec(&data)?)?;
        kind
    };
    let meta = &data["cad_ng"]["meta"];
    ensure!(
        meta["code"] == code && data["format_version"] == 1,
        "KIONOV.plan · {code}"
    );
    let json_sha256 = store::file_hash(&path)?;
    if kind != Return::Independent {
        let check = handback::preview(study, &path)?;
        ensure!(
            check.matches(study) && check.review.empty() && check.review.sha256 == json_sha256,
            "KIONOV.plan · {code} · Rückgabe / Rientro"
        );
    }
    let dxf = file
        .parent()
        .and_then(Path::parent)
        .context("DXF")?
        .join(format!("{code}.dxf"));
    let (pdf, numbers) = catalog
        .0
        .get(&code)
        .with_context(|| format!("PDF · {code}"))?;
    let paper = ["A3", "A2", "A1"]
        .get(meta["format"].as_u64().context("A3")? as usize)
        .context("A1")?;
    Ok(Sheet {
        pdf: format!("Plaene/V{:02}/{pdf}", index + 1),
        pdf_pages: numbers.clone(),
        paper: (*paper).into(),
        scale: meta["scale"].as_u64().context("1:100")?,
        native_print_preview: None,
        variant: format!("V{:02}", index + 1),
        case: c.name.clone(),
        code,
        uid: meta["uid"]
            .as_str()
            .context("KIONOV.plan · UID")?
            .to_owned(),
        items: data["items"].as_array().context("KIONOV.plan · CAD")?.len(),
        return_to_model: kind,
        reference: relative(root, file)?,
        reference_sha256: store::hash(&input),
        dxf: relative(root, &dxf)?,
        dxf_sha256: store::file_hash(&dxf)?,
        working_json: relative(root, &path)?,
        json_sha256,
        native_sha256: None,
    })
}

fn index(root: &Path, label: &str, sheets: &[Sheet], l: Lang) -> Result<()> {
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    out.write_record(match l {
        Lang::De => [
            "Stand",
            "Variante",
            "Plan",
            "Zeichenobjekte",
            "Rückgabe ins Modell",
            "Arbeitskopie",
            "DXF",
            "PDF",
            "PDF-Seite",
            "Blatt KIONOV.plan",
            "Maßstab KIONOV.plan",
            "Druckvorschau KIONOV.plan",
            "SHA-256 Arbeitskopie",
        ],
        Lang::It => [
            "Stato",
            "Variante",
            "Tavola",
            "Oggetti",
            "Rientro nel modello",
            "Copia di lavoro",
            "DXF",
            "PDF",
            "Pagina PDF",
            "Foglio KIONOV.plan",
            "Scala KIONOV.plan",
            "Anteprima di stampa KIONOV.plan",
            "SHA-256 copia di lavoro",
        ],
    })?;
    let mut list = Vec::new();
    let mut pdf_sha256 = BTreeMap::<String, String>::new();
    for row in sheets {
        if !pdf_sha256.contains_key(&row.pdf) {
            pdf_sha256.insert(row.pdf.clone(), store::file_hash(&root.join(&row.pdf))?);
        }
        let path = row.working_file();
        let digest = row.native_sha256.as_ref().unwrap_or(&row.json_sha256);
        ensure!(
            store::file_hash(&root.join(&path))? == *digest
                && store::file_hash(&root.join(&row.working_json))? == row.json_sha256
                && store::file_hash(&root.join(&row.reference))? == row.reference_sha256
                && store::file_hash(&root.join(&row.dxf))? == row.dxf_sha256,
            "KIONOV.plan · {} · SHA-256",
            row.code
        );
        out.write_record([
            row.variant.as_str(),
            &csv_text(&row.case),
            &row.code,
            &row.items.to_string(),
            row.return_to_model.label(l),
            &path,
            &row.dxf,
            &row.pdf,
            &row.pdf_pages
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            &row.paper,
            &format!("1:{}", row.scale),
            row.preview_label(l),
            digest,
        ])?;
        let mut item = serde_json::to_value(row)?;
        item["working_file"] = json!(path);
        list.push(item);
    }
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend(out.into_inner()?);
    store::write(&root.join("Planverzeichnis.csv"), &bytes)?;
    let html = directory::render(root, label, sheets, l)?;
    store::write(&root.join("Planverzeichnis.html"), html.as_bytes())?;
    let data = json!({"schema":"kionov.klimahaus.work-plans/1","approved":false,
        "pdf_sha256":pdf_sha256,"html_sha256":store::hash(html.as_bytes()),
        "project":label,"sheets":list,"csv_sha256":store::hash(&bytes)});
    store::write(
        &root.join("Planverzeichnis.json"),
        &serde_json::to_vec_pretty(&data)?,
    )?;
    Ok(())
}

pub fn export(s: &Study, dir: &Path, l: Lang, format: Format) -> Result<usize> {
    s.linked_ok()?;
    let writer = if format == Format::Native {
        Some(writer::Writer::installed()?)
    } else {
        None
    };
    let mut count = 0;
    new_directory(dir, |root| {
        let drawings = root.join("Plaene");
        let catalogs = crate::klimahaus::export_indexed(s, &drawings, l, true)?;
        ensure!(catalogs.len() == s.project.cases.len(), "PDF");
        let mut list = Vec::new();
        let mut work = s.clone();
        let mut ids = BTreeSet::new();
        for (index, catalog) in catalogs.iter().enumerate() {
            work.selected = index;
            let name = format!("V{:02}", index + 1);
            let dst = root.join(&name);
            let mut plans = BTreeMap::new();
            collect(&drawings.join(&name), &mut plans)?;
            ensure!(!plans.is_empty(), "KIONOV.plan · {name}");
            fs::create_dir(&dst)?;
            fs::create_dir(dst.join("KIONOV.plan"))?;
            let start = list.len();
            for (code, file) in plans {
                let item = make(root, &work, &dst, code.clone(), &file, catalog, l)
                    .map_err(|e| anyhow::anyhow!("{name} · {code} · {e:#}"))?;
                ensure!(
                    ids.insert(item.uid.clone()),
                    "KIONOV.plan · {} · UID",
                    item.code
                );
                list.push(item);
            }
            if let Some(helper) = &writer {
                helper.convert(&dst, &mut list[start..])?;
            }
        }
        ensure!(!list.is_empty(), "KIONOV.plan");
        count = list.len();
        index(root, &s.project.name, &list, l)
    })?;
    Ok(count)
}
