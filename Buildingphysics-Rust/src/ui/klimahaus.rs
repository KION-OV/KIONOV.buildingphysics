use super::{
    frame::App,
    style::{heading, note, pair, row, text},
};
use crate::store;
use anyhow::{Result, ensure};
#[cfg(windows)]
use std::{os::windows::process::CommandExt, process::Child};
use std::{path::PathBuf, process::Command};

mod static_view;
mod drawings;
mod photos;

#[derive(serde::Deserialize)]
struct Annual {
    study: String,
    uid: String,
    results: Vec<Year>,
}

#[derive(serde::Deserialize)]
struct Year {
    name: String,
    id: String,
    variant: String,
    version: String,
    source: PathBuf,
    sha256: String,
    plan_hash: String,
    checked: usize,
    heat: f64,
    cool: f64,
    hot_water: f64,
    primary: f64,
    renewable: f64,
    nonrenewable: f64,
    co2: f64,
    rating: String,
    summer: String,
    local_heat: f64,
    local_cool: f64,
}

#[cfg(test)]
#[test]
#[ignore = "requires a study with verified ProCasaClima workbooks"]
fn klimahaus_reference_report() -> Result<()> {
    let path = PathBuf::from(std::env::var("KIONOV_KH_REFERENCE")?);
    let study = crate::study::Study::open(&path)?;
    let dir = path.with_extension("klimahaus");
    let annual: Annual = serde_json::from_slice(&store::read(&dir.join("Jahresbilanz.json"), 1)?)?;
    annual.verify(&study, &dir)?;
    let mut csv = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
    csv.write_record(["Variante", "Bedarf", "Monatsabschätzung kWh", "Stundenrechnung kWh",
        "ProCasaClima 1.3.7 kWh", "Monat minus ProCasaClima kWh", "Abweichung Monat %",
        "Stunde minus ProCasaClima kWh", "Studie SHA256", "Arbeitsmappe SHA256"])?;
    for (case, y) in study.project.cases.iter().zip(&annual.results) {
        let m = crate::klimahaus::balance::calculate(&study.project, case)?;
        ensure!(m.months.len() == 12);
        for (label, month, hour, reference) in [
            ("Heizwärme", m.heating_kwh, y.local_heat, y.heat),
            ("Sensible Kühlung", m.cooling_kwh, y.local_cool, y.cool),
        ] {
            ensure!(month.is_finite() && month >= 0.);
            let num = |v: f64| format!("{v:.2}").replace('.', ",");
            let percent = if reference > 0. {
                num(100. * (month-reference) / reference)
            } else {
                String::new()
            };
            csv.write_record([&y.variant, label, &num(month), &num(hour), &num(reference),
                &num(month-reference), &percent, &num(hour-reference), &annual.study, &y.sha256])?;
        }
    }
    let mut data = vec![0xef, 0xbb, 0xbf];
    data.extend(csv.into_inner()?);
    std::fs::write(dir.join("Methodenvergleich.csv"), data)?;
    Ok(())
}

impl Annual {
    fn verify(&self, study: &crate::study::Study, dir: &std::path::Path) -> Result<()> {
        use crate::study::{Method, Output};
        use anyhow::Context;
        #[cfg(windows)]
        let root = PathBuf::from(std::env::var_os("USERPROFILE").context("USERPROFILE")?)
            .join("Documents/CasaClima/ProCasaClima/project")
            .canonicalize()?;
        #[cfg(not(windows))]
        let root = dir
            .join("ProCasaClima")
            .canonicalize()
            .context("ProCasaClima · Projektkopien fehlen / Copie dei progetti mancanti")?;
        let source = dir.with_extension("kionovbp");
        // View settings such as the A/B selector may have changed since export.
        let saved = crate::study::Study::open(&source)?;
        ensure!(
            self.study == store::fingerprint(&saved)
                && self.uid == study.project.uid
                && store::fingerprint(&saved.project) == store::fingerprint(&study.project)
                && self.results.len() >= 2
                && study.project.cases.len() == self.results.len()
                && self
                    .results
                    .iter()
                    .map(|y| &y.id)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == self.results.len()
                && self
                    .results
                    .iter()
                    .map(|y| &y.variant)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == self.results.len(),
            "Projektstand / Versione del progetto"
        );
        for (i, y) in self.results.iter().enumerate() {
            let v = study.project.cases[i].name.as_str();
            ensure!(
                (v.len() == 1 && v.as_bytes()[0].is_ascii_uppercase())
                    || v.strip_prefix('V')
                        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())),
                "Variante"
            );
            ensure!(
                y.version == "1.3.7"
                    && y.variant == v
                    && study.project.cases[i].name == v
                    && (!cfg!(windows) || y.source.is_absolute())
                    && y.source.extension().is_some_and(|s| s == "xlsm")
                    && y.name.ends_with(&format!(" {v}")),
                "Variante {v}"
            );
            #[cfg(windows)]
            let workbook = y.source.canonicalize()?;
            #[cfg(not(windows))]
            let workbook = {
                let file = y
                    .source
                    .to_str()
                    .context("Excel")?
                    .rsplit(['/', '\\'])
                    .next()
                    .context("Datei")?;
                root.join(v).join(file).canonicalize()?
            };
            let parent = workbook.parent().context("ProCasaClima")?;
            ensure!(
                parent.parent() == Some(root.as_path()) && store::file_hash(&workbook)? == y.sha256,
                "Excel-Datei geändert / File Excel modificato · {v}"
            );
            let meta: serde_json::Value =
                serde_json::from_slice(&store::read(&parent.join("info.json"), 1)?)?;
            let log = dir
                .parent()
                .context("Ordner / Cartella")?
                .join(format!("Launcher-{v}/Uebertragen.json"));
            let plan: serde_json::Value = serde_json::from_slice(&store::read(&log, 4)?)?;
            ensure!(
                meta["id"] == y.id
                    && meta["name"] == y.name
                    && meta["proVersion"] == y.version
                    && meta["isArchived"] == false
                    && meta["excelFile"]
                        .as_str()
                        .is_some_and(|s| std::path::Path::new(s) == y.source)
                    && plan["LauncherId"] == y.id
                    && plan["Variante"] == v
                    && plan["Projekt"] == self.uid
                    && plan["SHA256"]
                        .as_str()
                        .is_some_and(|h| h.eq_ignore_ascii_case(&self.study))
                    && plan["Eingaben"]
                        .as_object()
                        .is_some_and(|m| !m.is_empty() && m.len() == y.checked)
                    && store::file_hash(&log)? == y.plan_hash,
                "ProCasaClima · {v}"
            );
            let Some(Output::Energy(energy)) = study
                .active(Method::Energy, i, study.zone)
                .map(|r| &r.result)
            else {
                anyhow::bail!("Jahresrechnung fehlt / Calcolo annuale mancante")
            };
            ensure!(
                matches!(energy.hours, 8760 | 8784)
                    && energy.hours == study.project.weather.hours.len()
                    && (energy.heat - y.local_heat).abs() < 1e-6
                    && (energy.cool - y.local_cool).abs() < 1e-6
                    && (y.primary - y.renewable - y.nonrenewable).abs() < 1e-6
                    && [y.heat, y.cool, y.hot_water, y.primary, y.co2]
                        .iter()
                        .all(|x| x.is_finite() && *x >= 0.),
                "Bilanz / Bilancio · {v}"
            );
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Transfer {
    local: static_view::State,
    drawings: drawings::State,
    proof:static_view::Attachment,
    photos:photos::Editor,
    document: usize,
    view: usize,
    months: Option<(String, Result<crate::klimahaus::balance::Output, String>)>,
    initialized: bool,
    annual: Option<(String, Annual, PathBuf)>,
    #[cfg(windows)]
    job: Option<(Child, PathBuf)>,
    result: Option<(String, usize, PathBuf, serde_json::Value)>,
}

impl Transfer {
    pub(super) fn editing_plans(&self) -> bool {
        self.view == 6
    }
    pub(super) fn escape(&mut self)->bool {
        self.view == 4 && self.photos.escape()
            || self.view == 6 && self.drawings.cancel()
            || self.view == 5 && self.local.cancel_overlay()
    }
}
impl App {
    #[cfg(windows)]
    fn start_climate(&mut self, extra: Option<PathBuf>) -> Result<()> {
        self.study.linked_ok()?;
        let script = std::env::current_exe()?.with_file_name("KlimaHaus.ps1");
        ensure!(script.is_file(), "KlimaHaus.ps1");
        let dir = store::local()
            .join("KlimaHaus")
            .join(chrono::Utc::now().format("%Y%m%d-%H%M%S-%f").to_string());
        std::fs::create_dir_all(&dir)?;
        let snapshot = dir.join("Projekt.kionovbp");
        self.study.save(&snapshot)?;
        let log = std::fs::File::create(dir.join("Excel.log"))?;
        let mut cmd = Command::new("pwsh.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-File"])
            .arg(script)
            .arg("-Projekt")
            .arg(snapshot)
            .arg("-Ausgabe")
            .arg(dir.join("Excel"))
            .arg("-Oeffnen");
        if let Some(path) = extra {
            cmd.arg("-Zusatzdaten").arg(path);
        }
        let child = cmd
            .creation_flags(0x08000000)
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        self.climate.job = Some((child, dir));
        self.climate.result = None;
        Ok(())
    }

    fn load_climate(&mut self, dir: PathBuf) -> Result<()> {
        self.climate.annual = None;
        self.climate.result = None;
        let annual = dir.join("Jahresbilanz.json");
        if annual.is_file() {
            let year: Annual = serde_json::from_slice(&store::read(&annual, 1)?)?;
            year.verify(&self.study, &dir)?;
            self.climate.annual = Some((store::fingerprint(&self.study.project), year, dir));
            return Ok(());
        }
        let report: serde_json::Value =
            serde_json::from_slice(&store::read(&dir.join("Uebergabe.json"), 4)?)?;
        let data: serde_json::Value =
            serde_json::from_slice(&store::read(&dir.join("Ergebnisse.json"), 1)?)?;
        let l = self.lang();
        ensure!(
            report["Version"]["proVersion"] == "1.3.7"
                && report["SHA256"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&store::fingerprint(&self.study)))
                && report["Variante"] == self.study.case().name,
            "{}",
            l.t(
                "Projektstand oder Variante weicht ab.",
                "Versione del progetto o variante diversa."
            )
        );
        self.climate.result = Some((
            store::fingerprint(&self.study.project),
            self.study.selected,
            dir,
            data,
        ));
        Ok(())
    }

    fn init_year(&mut self) {
        if self.climate.initialized {
            return;
        }
        self.climate.initialized = true;
        self.climate.view = 5;
        if let Some(path) = &self.path {
            let dir = path.with_extension("klimahaus");
            if dir.is_dir() {
                if let Err(e) = self.load_climate(dir) {
                    self.warn(e.to_string());
                }
            }
        }
    }

    pub(super) fn year_page(&mut self, ui: &mut egui::Ui, mut r: egui::Rect) {
        use super::pages::{n, summary, table};
        use crate::study::{Method, Output};
        self.init_year();
        let l = self.lang();
        self.climate.drawings.completed(ui,&self.study,l);
        use crate::klimahaus::static137::services;
        let old=match self.climate.view {
            5 if matches!(self.climate.local.page,services::PLANT|19|28|30|31|services::AUXILIARY|services::AUTOMATION)=>1,
            5=>0,1=>2,6=>3,4=>4,0=>5,_=>6,
        };
        let mut tab=old;
        super::pages::band(
            ui,
            &mut r,
            "kh-view",
            &[
                l.t("Statik", "Calcolo"),
                l.t("Anlagen", "Impianti"),
                l.t("Hülle", "Involucro"),
                l.t("Pläne", "Tavole"),
                l.t("Nachweise", "Documenti"),
                l.t("Vergleich", "Confronto"),
                l.t("Schätzung", "Stima"),
            ],
            &mut tab,
        );
        if tab!=old{
            self.climate.view=match tab{
                0=>{self.climate.local.page=0;5}
                1=>{self.climate.local.page=services::PLANT;5}
                2=>1,3=>6,4=>4,5=>0,_=>2,
            };
        }
        if self.climate.view == 5 {
            self.static_page(ui, r);
            return;
        }
        if self.climate.view==6{
            self.climate.drawings.page(ui,r,&self.study,l);
            return;
        }
        if self.climate.view==0&&self.method_page(ui,r){return;}
        let c = self.study.case();
        if self.climate.view == 4 {
            let cfg=crate::klimahaus::static137::Settings::for_case(&self.study.project,c);
            let scope=crate::klimahaus::static137::review::scope(&self.study.project,c,&cfg);
            self.climate.photos.page(ui,&mut r,c,&scope,&cfg,l);
            if self.climate.photos.display(){return;}
            let request = crate::klimahaus::static137::application::digest(&cfg.application, &scope);
            let rows = crate::klimahaus::documents::checklist(l)
                .into_iter()
                .enumerate()
                .map(|(i,t)| {
                    let key = format!("doc-{:02}", i + 1);
                    let expected = crate::klimahaus::static137::application::scope(&key, &scope, &request);
                    let state=if let Some(files)=cfg.audit.evidence.get(&key){
                        if files.iter().any(|d|d.scope!=expected){l.t("Stand prüfen","Controllare revisione").to_owned()}
                        else{format!("{} · {}",files.len(),l.t("Zugeordnet","Allegati"))}
                    }else{t.state.into()};
                    vec![t.phase.to_string(), t.title.to_owned(),state]
                })
                .collect::<Vec<_>>();
            if let Some(i) = table(
                ui,
                r,
                "kh-checklist",
                &[
                    (l.t("Phase", "Fase"), 0.13),
                    (l.t("Unterlage", "Documento"), 0.54),
                    ("Status", 0.33),
                ],
                &rows,
                Some(self.climate.document),
            ) {
                self.climate.document = i;
                if i==17{self.climate.photos.focus();}
            }
            return;
        }
        if self.climate.view == 1 {
            match crate::klimahaus::derive(&self.study.project, c) {
                Ok(inv) => {
                    let q = &inv.totals;
                    summary(
                        ui,
                        &mut r,
                        &[
                            (
                                l.t("Netto beheizt", "Netta riscaldata"),
                                n(l, q.net_m2, 2, "m²"),
                            ),
                            (
                                l.t("Konturvolumen", "Volume contorno"),
                                n(l, q.contour_m3, 2, "m³"),
                            ),
                            (l.t("Hüllfläche", "Superficie"), n(l, q.surface(), 2, "m²")),
                        ],
                    );
                    let rows = inv
                        .surfaces
                        .iter()
                        .map(|s| {
                            let zone = c
                                .model
                                .zones
                                .iter()
                                .find(|z| z.id == s.zone)
                                .map(|z| z.name.clone())
                                .unwrap_or_default();
                            vec![
                                s.id.clone(),
                                zone,
                                n(l, s.area_m2, 2, ""),
                                n(l, s.u, 3, ""),
                                n(l, s.area_m2 * s.u, 2, ""),
                            ]
                        })
                        .collect::<Vec<_>>();
                    table(
                        ui,
                        r,
                        "kh-energy",
                        &[
                            ("ID", 0.15),
                            (l.t("Raum", "Locale"), 0.35),
                            ("m²", 0.15),
                            ("U W/(m²K)", 0.18),
                            ("UA W/K", 0.17),
                        ],
                        &rows,
                        None,
                    );
                }
                Err(e) => super::pages::empty(
                    ui,
                    r,
                    "Layers",
                    l.t("Hülle prüfen", "Verificare involucro"),
                    &e.to_string(),
                ),
            }
            return;
        }
        if self.climate.view >= 2 {
            let mut method=self.climate.view-2;
            super::pages::band(ui,&mut r,"kh-estimate",&[
               l.t("Monatsbilanz","Bilancio mensile"),
               l.t("Anlagenkosten","Costi impianti")
            ],&mut method);
            self.climate.view=method+2;
            let stamp = store::fingerprint(&(&self.study.project, self.study.selected));
            if !self
                .climate
                .months
                .as_ref()
                .is_some_and(|(key, _)| *key == stamp)
            {
                self.climate.months = Some((
                    stamp,
                    crate::klimahaus::balance::calculate(&self.study.project, c)
                        .map_err(|e| e.to_string()),
                ));
            }
            let a = match &self.climate.months.as_ref().unwrap().1 {
                Ok(a) => a,
                Err(e) => {
                    super::pages::empty(
                        ui,
                        r,
                        "ChartSpline",
                        l.t("Monatsbilanz offen", "Bilancio incompleto"),
                        e,
                    );
                    return;
                }
            };
            if self.climate.view == 2 {
                summary(
                    ui,
                    &mut r,
                    &[
                        (l.t("Wetterjahr UTC", "Anno meteo UTC"), a.year.to_string()),
                        (
                            l.t("Heizwärme", "Riscaldamento"),
                            n(l, a.heating_kwh, 1, "kWh"),
                        ),
                        (
                            l.t("Kühlung", "Raffrescamento"),
                            n(l, a.cooling_kwh, 1, "kWh"),
                        ),
                    ],
                );
                let rows = a
                    .months
                    .iter()
                    .map(|m| {
                        vec![
                            format!("{:02}", m.month),
                            n(l, m.outdoor_c, 1, ""),
                            n(l, m.solar_kwh, 1, ""),
                            n(l, m.internal_kwh, 1, ""),
                            n(l, m.heating_kwh, 1, ""),
                            n(l, m.cooling_kwh, 1, ""),
                        ]
                    })
                    .collect::<Vec<_>>();
                table(
                    ui,
                    r,
                    "kh-totals",
                    &[
                        ("kWh", 0.11),
                        ("°C", 0.12),
                        (l.t("Solar", "Solare"), 0.18),
                        (l.t("Intern", "Interni"), 0.18),
                        (l.t("Heizen", "Calore"), 0.2),
                        (l.t("Kühlen", "Freddo"), 0.21),
                    ],
                    &rows,
                    None,
                );
            } else if let Some(y) = &a.plant {
                summary(
                    ui,
                    &mut r,
                    &[
                        (
                            l.t("Primärenergie", "Energia primaria"),
                            n(l, y.nonrenewable_kwh + y.renewable_kwh, 0, "kWh"),
                        ),
                        ("CO₂", n(l, y.co2_kg, 1, "kg")),
                        (l.t("Energiebezug", "Acquisti"), n(l, y.cost_eur, 2, "€")),
                    ],
                );
                let rows = a
                    .months
                    .iter()
                    .map(|m| {
                        let v = m.services.as_ref().unwrap();
                        vec![
                            format!("{:02}", m.month),
                            n(l, v.electric_kwh, 1, ""),
                            n(l, v.pv_used_kwh, 1, ""),
                            n(l, v.grid_kwh, 1, ""),
                            n(l, v.pv_excess_kwh, 1, ""),
                            n(l, v.cost_eur, 2, ""),
                        ]
                    })
                    .collect::<Vec<_>>();
                table(
                    ui,
                    r,
                    "kh-totals",
                    &[
                        ("kWh", 0.10),
                        (l.t("Strom", "Elettricità"), 0.21),
                        (l.t("PV genutzt", "FV usato"), 0.19),
                        (l.t("Netz", "Rete"), 0.15),
                        (l.t("Überschuss", "Esubero"), 0.20),
                        ("€", 0.15),
                    ],
                    &rows,
                    None,
                );
            } else {
                super::pages::empty(ui,r,"FileSpreadsheet",l.t("Anlagendaten fehlen","Dati impianti mancanti"),l.t("Eine Eingabedatei über --kh-input laden. Die Monatsbilanz bleibt verfügbar.","Caricare i dati tramite --kh-input. Il bilancio mensile resta disponibile."));
            }
            return;
        }
        let annual = self
            .climate
            .annual
            .as_ref()
            .filter(|(stamp, _, _)| *stamp == store::fingerprint(&self.study.project))
            .map(|(_, a, _)| a);
        let heat = l.t("Heizwärme", "Riscaldamento");
        let cool = l.t("Kühlung sensibel", "Raffrescamento sensibile");
        if let Some(a) = annual {
            let x = &a.results[0];
            let y = &a.results[self.study.selected.max(1)];
            let sx = format!("{} {}", l.t("Sommerprüfung", "Verifica estiva"), x.variant);
            let sy = format!("{} {}", l.t("Sommerprüfung", "Verifica estiva"), y.variant);
            let delta = format!(
                "{} {} − {}",
                l.t("Kühlung", "Raffrescamento"),
                y.variant,
                x.variant
            );
            let status = |z: &Year| match z.summer.as_str() {
                "Non soddisfatto" => l.t("nicht erfüllt", "non soddisfatto").to_owned(),
                "Soddisfatto" => l.t("erfüllt", "soddisfatto").to_owned(),
                value => value.to_owned(),
            };
            summary(
                ui,
                &mut r,
                &[
                    (&sx, status(x)),
                    (&sy, status(y)),
                    (&delta, n(l, y.cool - x.cool, 0, "kWh/a")),
                ],
            );
            let mut rows = Vec::new();
            for z in [x, y] {
                for (title, v, u) in [(heat, z.heat, z.local_heat), (cool, z.cool, z.local_cool)] {
                    rows.push(vec![
                        z.variant.clone(),
                        title.into(),
                        n(l, u, 1, ""),
                        n(l, v, 1, ""),
                        n(l, v - u, 1, ""),
                    ]);
                }
            }
            let split = r.height() >= 395. && r.width() >= 485.;
            let mut top = r;
            if split {
                top.max.y = top.min.y + 211.;
            }
            table(
                ui,
                top,
                "kh-energy",
                &[
                    ("", 0.06),
                    ("kWh/a", 0.30),
                    ("buildingphysics", 0.24),
                    ("ProCasaClima", 0.23),
                    (l.t("Differenz", "Differenza"), 0.17),
                ],
                &rows,
                None,
            );
            if split {
                r.min.y = top.bottom() + 14.;
                let mut extra = vec![];
                for (title, a, b, unit) in [
                    (
                        l.t("Warmwasser", "Acqua calda"),
                        x.hot_water,
                        y.hot_water,
                        "kWh/a",
                    ),
                    (
                        l.t("Primärenergie", "Energia primaria"),
                        x.primary,
                        y.primary,
                        "kWh/a",
                    ),
                    (
                        l.t("davon erneuerbar", "di cui rinnovabile"),
                        x.renewable,
                        y.renewable,
                        "kWh/a",
                    ),
                    (
                        l.t("davon nicht erneuerbar", "di cui non rinnovabile"),
                        x.nonrenewable,
                        y.nonrenewable,
                        "kWh/a",
                    ),
                    ("CO₂", x.co2, y.co2, "kg/a"),
                ] {
                    extra.push(vec![title.into(), n(l, a, 1, unit), n(l, b, 1, unit)]);
                }
                extra.push(vec![
                    l.t("Rechenklasse", "Classe di calcolo").into(),
                    x.rating.clone(),
                    y.rating.clone(),
                ]);
                table(
                    ui,
                    r,
                    "kh-totals",
                    &[
                        ("ProCasaClima 1.3.7", 0.44),
                        (&x.variant, 0.28),
                        (&y.variant, 0.28),
                    ],
                    &extra,
                    None,
                );
            }
        } else {
            let mut rows = Vec::new();
            for (i, c) in self.study.project.cases.iter().enumerate() {
                let mut row = vec![c.name.clone()];
                if let Some(Output::Energy(e)) = self
                    .study
                    .active(Method::Energy, i, self.study.zone)
                    .map(|r| &r.result)
                {
                    row.extend([
                        format!("{} h", e.hours),
                        n(l, e.heat, 1, "kWh"),
                        n(l, e.cool, 1, "kWh"),
                    ]);
                } else {
                    row.extend(["–".into(), "–".into(), "–".into()]);
                }
                rows.push(row);
            }
            summary(
                ui,
                &mut r,
                &[
                    (
                        l.t("Lokale Rechnung", "Calcolo locale"),
                        "buildingphysics".into(),
                    ),
                    (
                        "ProCasaClima 1.3.7",
                        l.t("Import ausstehend", "Da importare").into(),
                    ),
                ],
            );
            table(
                ui,
                r,
                "kh-local",
                &[
                    (l.t("Variante", "Variante"), 0.23),
                    (l.t("Zeitraum", "Periodo"), 0.21),
                    (heat, 0.26),
                    (cool, 0.30),
                ],
                &rows,
                None,
            );
        }
    }

    #[cfg(test)]
    pub(super) fn stage_plan(&mut self,file:PathBuf) {
        self.climate.drawings.import_test(&self.study,file);
    }

    #[cfg(test)]
    pub(super) fn stage_storeys(&mut self, file: PathBuf) {
        self.climate.drawings.storeys_test(&self.study, file);
    }

    pub(super) fn climate_panel(&mut self, ui: &mut egui::Ui) {
        use super::pages::n;
        let l = self.lang();
        self.init_year();
        // In the narrow properties tab year_page is not rendered. Collect
        // completed plan exports and incoming drawing checks here as well.
        if self.show_details {
            self.climate.drawings.completed(ui, &self.study, l);
        }
        if self.climate.view==4&&self.climate.photos.display(){
            let c=self.study.case();
            let mut cfg=crate::klimahaus::static137::Settings::for_case(&self.study.project,c);
            let scope=crate::klimahaus::static137::review::scope(&self.study.project,c,&cfg);
            if self.climate.photos.side(ui,l,c,&scope,&mut cfg){self.save_settings(cfg);}
            return;
        }
        let plan_edits=self.climate.local.plan_edits(&self.study,l);
        if self.climate.view!=5 && plan_edits && self.climate.local.plan_notice(ui,&self.study,l){
            self.climate.view=5;
            return;
        }
        if self.climate.view==6{
            if let Some(cfg)=self.climate.drawings.panel(ui,&self.study,l,plan_edits){
                self.save_settings(cfg);
            }
            if let Some(draft) = self.climate.drawings.take_plan() {
                match draft.apply(&mut self.study) {
                    Ok(()) => {
                        self.dirty = true;
                        self.invalidate_local();
                        self.moisture_joints = Default::default();
                        self.climate.annual = None;
                        self.climate.result = None;
                        self.climate.months = None;
                        self.notice(l.t(
                            "Plan übernommen. In der Statik neu berechnen.",
                            "Pianta aggiornata. Ripetere il calcolo."
                        ), false);
                        ui.ctx().request_repaint();
                    }
                    Err(e) => self.warn(format!("{e:#}")),
                }
            }
            return;
        }
        if self.climate.view == 5 {
            self.static_panel(ui);
            if self.detached_workbook() {
                return;
            }
        } else {
        heading(
            ui,
            if self.climate.view == 0 {
                "ProCasaClima 1.3.7"
            } else {
                "KIONOV.buildingphysics"
            },
        );
        }
        if row(
            ui,
            "kh-plans",
            "Download",
            if plan_edits {
                l.t("Prüfpläne · übernommener Stand", "Tavole · dati applicati")
            } else {
                l.t("Prüfpläne · PDF und DXF", "Tavole di verifica · PDF e DXF")
            },
        ) {
            let dir = store::local()
                .join("KlimaHaus")
                .join(chrono::Utc::now().format("KH-%Y%m%d-%H%M%S-%f").to_string());
            match crate::klimahaus::export(&self.study, &dir, l) {
                Err(e) => self.warn(e.to_string()),
                Ok(()) => {
                    if Command::new(if cfg!(windows) {
                        "explorer.exe"
                    } else {
                        "xdg-open"
                    })
                    .arg(&dir)
                    .spawn()
                    .is_err()
                    {
                        self.warn(dir.display().to_string());
                    }
                }
            }
        }
        if self.climate.view == 5 {
            return;
        }
        pair(
            ui,
            l.t("Wetterzeitraum", "Dati meteo"),
            format!("{} h", self.study.project.weather.hours.len()),
        );
        self.init_year();
        if self.climate.view == 4 {
            let tasks = crate::klimahaus::documents::checklist(l);
            let t = &tasks[self.climate.document];
            heading(
                ui,
                [
                    l.t("Projektphase", "Progetto"),
                    l.t("Bauphase", "Cantiere"),
                    l.t("Endkontrolle", "Verifica finale"),
                ][t.phase - 1],
            );
            text(ui, t.title);
            let mut cfg=crate::klimahaus::static137::Settings::for_case(&self.study.project,self.study.case());
            let scope=crate::klimahaus::static137::review::scope(&self.study.project,self.study.case(),&cfg);
            let request = crate::klimahaus::static137::application::digest(&cfg.application, &scope);
            let key = format!("doc-{:02}", self.climate.document + 1);
            let expected = crate::klimahaus::static137::application::scope(&key, &scope, &request);
            if self.climate.document == 0 && row(ui, "kh-application", "ClipboardList", l.t("Ansuchen öffnen", "Apri domanda")) {
                self.climate.local.page = 27;
                self.climate.view = 5;
                ui.ctx().request_repaint();
                return;
            }
            if self.climate.document==17{
                if row(ui,"kh-photo-open","FileText",l.t("Baustellenfotos","Foto cantiere")){self.climate.photos.focus();}
            }else if self.climate.proof.show(ui,l,&key,expected,&mut cfg){
                self.save_settings(cfg);
            }
            note(ui,l.t("Prüfliste für Südtirol. Anwendbarkeit und Regelstand im Einzelfall prüfen. Dateien werden nicht automatisch freigegeben.","Lista per l’Alto Adige. Verificare applicabilità e versione. Nessuna approvazione automatica."),true);
            if let Ok(docs) = serde_json::from_slice::<Vec<serde_json::Value>>(include_bytes!(
                "../../KlimaHaus-Quellen.json"
            )) {
                if let Some(url) = docs
                    .iter()
                    .find(|r| r["id"] == t.source)
                    .and_then(|d| d["link"].as_str())
                {
                    if row(
                        ui,
                        "kh-copy",
                        "FileText",
                        l.t("Quellenlink kopieren", "Copia link alla fonte"),
                    ) {
                        ui.ctx().copy_text(url.to_string());
                    }
                }
            }
            return;
        }
        if self.climate.view > 0 {
            if self.climate.view == 1 {
                note(ui,l.t("Konturmaße und horizontale Modellflächen prüfen. U × A enthält keine Wärmebrücken oder Temperaturkorrekturen.","Verificare contorni e superfici orizzontali. U × A esclude ponti termici e correzioni."),true);
                if let Ok(inv) = crate::klimahaus::derive(&self.study.project, self.study.case()) {
                    let q = &inv.totals;
                    pair(
                        ui,
                        l.t("Konturfläche", "Area contorno"),
                        n(l, q.contour_m2, 2, "m²"),
                    );
                    pair(
                        ui,
                        l.t("Nettovolumen", "Volume netto"),
                        n(l, q.net_m3, 2, "m³"),
                    );
                    pair(ui, "S/V", n(l, q.ratio(), 3, "1/m"));
                    pair(ui, "Σ U × A", n(l, q.ua_w_k, 2, "W/K"));
                    if !inv.issues.is_empty() {
                        heading(ui, l.t("Prüfpunkte", "Controlli"));
                        for id in &inv.issues {
                            text(ui, &inv.issue_text(id, l));
                        }
                    }
                }
            } else {
                note(ui,l.t("Lokale Monatsabschätzung mit Projektwetter. Die Methode ist noch nicht gegen ProCasaClima validiert.","Stima mensile con meteo del progetto. Metodo non ancora validato con ProCasaClima."),true);
                if let Some(input) = &self.study.case().kh {
                    text(ui, &input.source);
                    for g in &input.generators {
                        pair(ui, &g.name, format!("{:.0} %", g.share * 100.));
                    }
                    if let Some((_, Ok(o))) = &self.climate.months {
                        if let Some(a) = &o.plant {
                            if let Some(e) = &a.economics {
                                pair(ui, l.t("Kapitalwert", "VAN"), n(l, e.npv_eur, 2, "€"));
                            }
                            if let Some(k) = &a.class_check {
                                pair(ui, l.t("Klasse · Entwurf", "Classe · bozza"), k.worst);
                            }
                        }
                    }
                }
            }
            return;
        }
        if self.method_panel(ui){return;}
        if let Some((stamp, annual, folder)) = &self.climate.annual {
            if *stamp != store::fingerprint(&self.study.project) {
                note(
                    ui,
                    l.t(
                        "Projekt geändert. Excel erneut prüfen.",
                        "Progetto modificato. Verificare nuovamente Excel.",
                    ),
                    true,
                );
            } else if let Some(y) = annual.results.get(self.study.selected) {
                text(ui, &y.name);
                pair(
                    ui,
                    l.t("Geprüfte Eingaben", "Dati verificati"),
                    y.checked.to_string(),
                );
                text(
                    ui,
                    l.t(
                        "Differenz = ProCasaClima − buildingphysics.",
                        "Differenza = ProCasaClima − buildingphysics.",
                    ),
                );
                note(ui,l.t("Beispiel mit unterschiedlichen Klimadaten und Anlagenannahmen. Kein Zertifikat.","Esempio con dati climatici e ipotesi impiantistiche diversi. Non è un certificato."),true);
                #[cfg(not(windows))]
                note(ui,l.t("Geprüfte Kopie aus Windows. Excel berechnet die Jahresbilanz unter Windows.","Copia verificata da Windows. Excel calcola il bilancio annuale su Windows."),false);
                if row(
                    ui,
                    "year-source",
                    "Folder",
                    l.t("Excel-Datei anzeigen", "Mostra file Excel"),
                ) {
                    #[cfg(windows)]
                    let _ = Command::new("explorer.exe")
                        .arg("/select,")
                        .arg(&y.source)
                        .spawn();
                    #[cfg(not(windows))]
                    let _ = Command::new("xdg-open")
                        .arg(folder.join("ProCasaClima").join(&y.variant))
                        .spawn();
                }
                if row(
                    ui,
                    "year-check",
                    "Check",
                    l.t("Quellen erneut prüfen", "Verifica le fonti"),
                ) {
                    let dir = folder.clone();
                    if let Err(e) = self.load_climate(dir) {
                        self.warn(e.to_string());
                    }
                }
            }
        }
        #[cfg(windows)]
        heading(ui, l.t("Übergabe", "Trasferimento"));
        #[cfg(windows)]
        {
            text(
            ui,
            l.t(
                "Excel-Entwurf der gewählten Variante. Anlagen und Klima in ProCasaClima prüfen.",
                "Bozza Excel della variante. Verificare impianti e clima in ProCasaClima.",
            ),
        );
            if let Some((child, dir)) = &mut self.climate.job {
                let path = dir.clone();
                match child.try_wait() {
                    Ok(None) => {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs(1));
                        text(
                            ui,
                            l.t("Excel prüft die Eingaben …", "Verifica in Excel in corso …"),
                        );
                        return;
                    }
                    Ok(Some(status)) if status.success() => {
                        self.climate.job = None;
                        if let Err(e) = self.load_climate(path.join("Excel")) {
                            self.warn(e.to_string());
                        }
                    }
                    _ => {
                        self.climate.job = None;
                        self.warn(format!(
                            "{} · {}",
                            l.t("Übertragung fehlgeschlagen", "Trasferimento non riuscito"),
                            path.join("Excel.log").display()
                        ));
                    }
                }
            }
            if row(
                ui,
                "kh-xlsm",
                "Download",
                l.t("Excel-Entwurf öffnen", "Apri bozza Excel"),
            ) {
                if let Err(e) = self.start_climate(None) {
                    self.warn(e.to_string());
                }
            }
            if row(
                ui,
                "kh-extra",
                "Folder",
                l.t("Mit Zusatzdaten öffnen", "Apri con dati integrativi"),
            ) {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    if let Err(e) = self.start_climate(Some(file)) {
                        self.warn(e.to_string());
                    }
                }
            }
            if row(
                ui,
                "kh-results",
                "Folder",
                l.t("Ergebnisordner einlesen", "Leggi cartella risultati"),
            ) {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    if let Err(e) = self.load_climate(path) {
                        self.warn(e.to_string());
                    }
                }
            }
        }
        #[cfg(not(windows))]
        if self.climate.annual.is_none() {
            text(ui,l.t("Excel-Entwürfe entstehen unter Windows. Den gleichnamigen .klimahaus-Ordner und beide Launcher-Protokolle neben die Studie kopieren.","Le bozze Excel si creano su Windows. Copiare la cartella .klimahaus e i due registri Launcher accanto allo studio."));
            if row(
                ui,
                "kh-retry",
                "Check",
                l.t("Ergebnisse einlesen", "Leggi risultati"),
            ) {
                self.climate.initialized = false;
                self.init_year();
            }
        }
        if let Some((stamp, idx, path, data)) = &self.climate.result {
            if *idx != self.study.selected || *stamp != store::fingerprint(&self.study.project) {
                note(
                    ui,
                    l.t("Abweichender Projektstand", "Progetto modificato"),
                    true,
                );
                return;
            }
            note(
                ui,
                l.t(
                    "Teilergebnisse aus Excel. Die Jahresbilanz ist offen.",
                    "Risultati parziali di Excel. Bilancio annuale da completare.",
                ),
                true,
            );
            if let Some(map) = data["U_W_m2K"].as_object() {
                for (id, value) in map {
                    if let Some(u) = value.as_f64() {
                        pair(ui, id, format!("{u:.3} W/(m²K)"));
                    }
                }
            }
            if row(
                ui,
                "kh-dir",
                "Folder",
                l.t("Ordner anzeigen", "Mostra cartella"),
            ) {
                let _ = Command::new(if cfg!(windows) {
                    "explorer.exe"
                } else {
                    "xdg-open"
                })
                .arg(path)
                .spawn();
            }
        }
    }
}
