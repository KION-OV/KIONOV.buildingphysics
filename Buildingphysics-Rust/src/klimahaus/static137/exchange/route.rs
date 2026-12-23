//! Inspect the exchange file before opening the official IMPORTA dialog.
//! This is an input inventory. It cannot certify the project or prove
//! that records omitted by the writer were empty in the original.
use super::*;
use companion::Provider;

#[derive(Serialize)]
pub struct Inspection {
    schema: &'static str,
    pub layout: Layout,
    pub version: String,
    pub project: String,
    pub export_sha256: String,
    pub template_sha256: String,
    pub direct: usize,
    pub decoded: usize,
    pub costs: usize,
    pub market_rate: Option<f64>,
    pub solar_area: Option<f64>,
    pub public_use: Option<bool>,
    pub errors: BTreeMap<String, String>,
    pub excel_import: bool,
    /// ESPORTA can contain the bridge pair that IMPORTA then drops.
    pub slab_bridge: bool,
    approved: bool,
    // Use these only for a read-back from the newly populated workbook.
    // They never supply values to the macro or to a project.
    #[cfg(windows)]
    #[serde(skip)]
    pub(crate) expected: Fields,
}

impl Layout {
    pub fn import_guide(self, l: Lang) -> &'static str {
        match self {
            Self::Launcher => l.t(
                "Diese XLSX mit 16 Blättern nicht mit IMPORTA öffnen. Der Marktzins fehlt im Format. Die Investitionen beginnen eine Zeile früher. Das Original in Excel mit ESPORTA neu exportieren.",
                "Non aprire questo XLSX di 16 fogli con IMPORTA. Il formato non prevede il tasso di mercato. Gli investimenti iniziano una riga prima. Esportare di nuovo l’originale con ESPORTA in Excel.",
            ),
            Self::Excel => l.t(
                "In Excel ein neues, leeres Launcher-Projekt öffnen und mit IMPORTA einlesen. Beim Import über den Launcher können Kosten und PV-Fläche verloren gehen. Danach Original und Import vergleichen.",
                "In Excel aprire un nuovo progetto vuoto creato dal launcher e usare IMPORTA. L’importazione dal launcher può perdere costi e superficie FV. Confrontare poi originale e progetto importato.",
            ),
        }
    }
}

impl Inspection {
    pub fn guide(&self, l: Lang) -> &'static str {
        if self.slab_bridge {
            return l.t(
                "Bodenplatte F2 · IMPORTA kann ψ-Wert und Länge der Wärmebrücke verlieren. In Excel ein leeres Launcher-Projekt öffnen. Für den Abgleich die Originalmappe zur XLSX wählen.",
                "Pavimento F2 · IMPORTA può perdere il valore ψ e la lunghezza del ponte termico. Aprire in Excel un progetto vuoto creato dal launcher. Per il confronto scegliere il progetto originale dell’XLSX.",
            );
        }
        self.layout.import_guide(l)
    }
    pub fn summary(&self, l: Lang) -> String {
        format!(
            "{} · {} · {} {} · {} {}",
            self.project,
            self.layout.label(l),
            self.direct,
            l.t("direkte Felder", "campi diretti"),
            self.costs,
            l.t("Kostenfelder", "campi di costo")
        )
    }
    pub fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        ensure!(
            !dir.try_exists()? && dir.symlink_metadata().is_err(),
            "Neuer Ordner / Nuova cartella"
        );
        let mut data = serde_json::to_value(self)?;
        data["guidance"] = self.guide(l).into();
        let data = serde_json::to_vec_pretty(&data)?;
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir(dir)?;
        store::write(&dir.join("Importquelle.json"), &data)
    }
}

pub fn check(t: &Template, path: &Path) -> Result<Inspection> {
    Ok(read(t, path)?.1)
}

pub(super) fn read(
    t: &Template,
    path: &Path,
) -> Result<(Export, Inspection, BTreeMap<String, String>)> {
    let export = open_xlsx(path)?;
    let layout = export.layout;
    let errors = companion::export_errors(&export)?;
    let excel_import = layout == Layout::Excel;
    if excel_import {
        ensure!(
            export.version == format!("versione: {VERSION}"),
            "Excel · 1.3.7"
        );
    }
    let positions = companion::raw_positions(t, &export)?;
    let decoded = positions
        .iter()
        .filter(|x| x.origin == Provider::Type)
        .count();
    let mut cost_slots = BTreeSet::new();
    let mut assigned = BTreeMap::new();
    let mut direct = Fields::new();
    for x in positions
        .into_iter()
        .filter(|x| x.origin == Provider::Export)
    {
        let at = x.xlsx.context("XLSX")?;
        ensure!(
            assigned.insert(at.clone(), x.xlsm.clone()).is_none(),
            "XLSX · {at}"
        );
        if layout::economic(&x.xlsm) {
            ensure!(cost_slots.insert(at), "Costi-Benefici · Duplicato");
        }
        ensure!(direct.insert(x.xlsm, x.value).is_none(), "XLSX · Duplicato");
    }
    for n in 1..=1976 {
        let k = export.book.key(layout::COSTS, &format!("B{n}"))?;
        let v = export.book.stored(k);
        if v.is_empty() || layout == Layout::Launcher && n == 546 && matches!(v, Value::Error(_)) {
            continue;
        }
        ensure!(
            cost_slots.contains(&export.book.label(k)),
            "Costi-Benefici!B{n} · Belegung prüfen / Verificare valore"
        );
    }
    let numeric = |s: &str| -> Result<Option<f64>> {
        direct
            .get(s)
            .map(|v| v.number().with_context(|| s.to_owned()))
            .transpose()
    };
    let market_rate = numeric(proof::RATE)?;
    let solar_area = numeric(proof::SOLAR_AREA)?;
    let public_use = match direct.get(layout::PUBLIC) {
        Some(Input::Flag(v)) => Some(*v),
        None => None,
        _ => bail!("{}", layout::PUBLIC),
    };
    ensure!(
        store::file_hash(path)? == export.sha256 && store::file_hash(&t.path)? == t.sha256,
        "Quelle geändert / Origine modificata"
    );
    let result = Inspection {
        schema: "kionov.klimahaus.import-source/1",
        project: export.project.clone(),
        export_sha256: export.sha256.clone(),
        template_sha256: t.sha256.clone(),
        version: export.version.clone(),
        layout,
        direct: direct.len(),
        decoded,
        costs: cost_slots.len(),
        market_rate,
        solar_area,
        public_use,
        errors,
        excel_import,
        slab_bridge: excel_import
            && ["K14", "L14"]
                .iter()
                .any(|a| direct.contains_key(&format!("{}!{a}", ground::SHEET))),
        approved: false,
        #[cfg(windows)]
        expected: direct,
    };
    Ok((export, result, assigned))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn describe_both_import_routes() {
        for lang in [Lang::De, Lang::It] {
            for layout in [Layout::Excel, Layout::Launcher] {
                assert!(layout.import_guide(lang).contains("IMPORTA"));
                assert!(
                    layout
                        .import_guide(lang)
                        .contains(if layout == Layout::Launcher {
                            "ESPORTA"
                        } else {
                            "launcher"
                        })
                        || layout.import_guide(lang).contains("Launcher")
                );
            }
        }
    }
    #[test]
    #[ignore = "controlled R-A and R-B exports, Excel and launcher"]
    fn distinguish_real_import_sources() -> Result<()> {
        let t = Template::load(None)?;
        for (case, flag) in [("A", true), ("B", false)] {
            let probe = |kind: &str| -> Result<Inspection> {
                let path = std::env::var_os(format!("KIONOV_KH_{kind}_{case}")).context("XLSX")?;
                check(&t, Path::new(&path))
            };
            let x = probe("MACRO")?;
            let a = probe("HEAT_R_EXPORT")?;
            assert_eq!(x.project, a.project);
            assert!(x.excel_import && !a.excel_import);
            assert_eq!(
                (x.costs, x.market_rate, x.public_use),
                (109, Some(0.039), Some(flag))
            );
            assert_eq!(x.solar_area, Some(95.3296));
            assert_eq!(
                (a.costs, a.market_rate, a.public_use, a.solar_area),
                (108, None, None, None)
            );
        }
        Ok(())
    }
}
