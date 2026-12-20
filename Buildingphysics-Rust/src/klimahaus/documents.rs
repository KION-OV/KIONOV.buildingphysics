use crate::model::Lang;
use anyhow::Result;
use std::path::Path;

pub struct Task {
    pub phase: usize,
    pub title: &'static str,
    pub state: &'static str,
    pub source: &'static str,
}

/// Link to the actual working drawings of this variant. The overview may
/// be unavailable for an incomplete geometry. Keep its A4 sheets accessible.
pub(crate) fn drawing(root: &Path, variant: &str, key: &str) -> Option<String> {
    let names: &[&str] = match key {
        "doc-05" => &["Einreichplan.pdf", "KlimaHaus.pdf"],
        "doc-06" => &["KlimaHaus.pdf", "Flaechen.csv"],
        "doc-07" => &["Anschluesse.pdf"],
        _ => return None,
    };
    names
        .iter()
        .map(|name| format!("Plaene/{variant}/{name}"))
        .find(|path| root.join(path).is_file())
}

pub fn checklist(l: Lang) -> Vec<Task> {
    let open = l.t("Offen", "Aperto");
    let conditional = l.t("Anwendbarkeit prüfen", "Verificare applicabilità");
    let draft = l.t("Teilweise erstellt", "Parzialmente elaborato");
    [
        (
            1,
            l.t(
                "Antrag und Auditgenehmigung",
                "Domanda e autorizzazione audit",
            ),
            open,
            "1299",
        ),
        (
            1,
            l.t(
                "Baugenehmigung oder gleichwertiger Beleg",
                "Titolo edilizio o equivalente",
            ),
            open,
            "1327",
        ),
        (
            1,
            l.t("Bauauflagen und Sanierung", "Vincoli e risanamento"),
            conditional,
            l.t("1219", "1221"),
        ),
        (
            1,
            l.t(
                "Energetische Berechnung · Export XLSX",
                "Calcolo energetico · esportazione XLSX",
            ),
            open,
            "1327",
        ),
        (
            1,
            l.t(
                "Einreichplan und thermische Grenze",
                "Elaborati e confine termico",
            ),
            draft,
            l.t("1223", "1225"),
        ),
        (
            1,
            l.t(
                "Fensterkennungen und Flächen",
                "Codici finestre e superfici",
            ),
            draft,
            "1145",
        ),
        (1, l.t("Anschlussdetails", "Nodi costruttivi"), open, "1043"),
        (
            1,
            l.t(
                "Oberflächentemperatur und FEM",
                "Temperatura superficiale e FEM",
            ),
            conditional,
            "1261",
        ),
        (
            1,
            l.t("Feuchteschutz", "Verifica igrometrica"),
            conditional,
            "1327",
        ),
        (
            1,
            l.t("Lüftungsgeräte", "Unità di ventilazione"),
            conditional,
            "1179",
        ),
        (
            1,
            l.t("Fernwärmefaktoren", "Fattori teleriscaldamento"),
            conditional,
            "1365",
        ),
        (
            1,
            l.t("Nature · Baustoffe und EPD", "Nature · Materiali ed EPD"),
            conditional,
            "1367",
        ),
        (
            1,
            l.t("Nature · Wasser", "Nature · Acqua"),
            conditional,
            "1367",
        ),
        (
            1,
            l.t("Nature · Innenraumluft", "Nature · Aria interna"),
            conditional,
            "1367",
        ),
        (
            1,
            l.t("Nature · Radon", "Nature · Radon"),
            conditional,
            "1367",
        ),
        (
            1,
            l.t("Nature · Tageslicht", "Nature · Luce naturale"),
            conditional,
            "1367",
        ),
        (
            1,
            l.t("Nature · Schallschutz", "Nature · Acustica"),
            conditional,
            "1367",
        ),
        (
            2,
            l.t(
                "Fotodokumentation · Anschluss-ID#Nummer",
                "Documentazione fotografica · ID nodo#numero",
            ),
            open,
            "1327",
        ),
        (
            2,
            l.t(
                "Materialbelege und Lieferscheine",
                "Attestati materiali e documenti di trasporto",
            ),
            conditional,
            "1367",
        ),
        (
            3,
            l.t("Endstand der Berechnung · XLSX", "Calcolo finale · XLSX"),
            open,
            "1327",
        ),
        (
            3,
            l.t("Daten für den Energieausweis", "Dati per il certificato"),
            open,
            "1089",
        ),
        (
            3,
            l.t("Luftdichtheitsmessung", "Prova di tenuta all’aria"),
            conditional,
            "1045",
        ),
    ]
    .into_iter()
    .map(|(phase, title, state, source)| Task {
        phase,
        title,
        state,
        source,
    })
    .collect()
}
pub fn export(dir: &Path, l: Lang) -> Result<()> {
    let raw = include_bytes!("../../KlimaHaus-Quellen.json");
    let docs: Vec<serde_json::Value> = serde_json::from_slice(raw)?;
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Nachweise.csv"))?;
    w.write_record([
        l.t("Phase", "Fase"),
        l.t("Unterlage", "Documento"),
        "Status",
        l.t("Quelle", "Fonte"),
        "SHA256",
    ])?;
    for item in checklist(l) {
        let doc = docs
            .iter()
            .find(|r| r["id"] == item.source)
            .ok_or_else(|| anyhow::anyhow!("Quelle / Fonte {}", item.source))?;
        w.write_record([
            &item.phase.to_string(),
            item.title,
            item.state,
            doc["link"].as_str().unwrap_or_default(),
            doc["files"][0]["sha256"].as_str().unwrap_or_default(),
        ])?;
    }
    w.flush()?;
    std::fs::write(dir.join("Quellen.json"), raw)?;
    Ok(())
}
