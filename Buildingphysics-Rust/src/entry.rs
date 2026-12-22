#[cfg(feature = "native")]
use crate::ui::App;
use crate::{
    model::Lang,
    study::{Method, Study},
    ui::probe,
};
use anyhow::{Context as _, Result, ensure};
use std::path::PathBuf;
mod roundtrip;
pub(crate) use roundtrip::{ReturnSources,ReturnView};
#[cfg(feature = "native")]
struct Native {
    app: App,
    test: Option<PathBuf>,
    frame: usize,
    complete: bool,
}
#[cfg(feature = "native")]
impl eframe::App for Native {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.paint(ctx);
        if let Some(path) = &self.test {
            if self.app.waiting_for_static(){
                ctx.request_repaint_after(std::time::Duration::from_millis(125));
                return;
            }
            self.frame += 1;
            let img = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = img {
                if let Err(e) = probe::shot(&image, path) {
                    failure(&format!("{e:#}"))
                }
                self.complete = true;
            }
            if self.complete || self.frame > 180 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            } else {
                if self.frame == 4 || self.frame == 30 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()))
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
            }
        }
    }
}
#[cfg(feature = "native")]
fn native(
    study: Study,
    file: Option<PathBuf>,
    probe: Option<PathBuf>,
    software: bool,
    view: Option<ReturnView>,
    bildgroesse: Option<[f32; 2]>,
) -> Result<()> {
    #[cfg(target_os = "windows")]
    if software {
        return crate::windows_window::run(study, file, probe, view);
    }
    let image = crate::ui::style::png(include_bytes!("../assets/Icon.png"));
    let icon = egui::IconData {
        rgba: image
            .pixels
            .iter()
            .flat_map(|p| p.to_srgba_unmultiplied())
            .collect(),
        width: image.width() as u32,
        height: image.height() as u32,
    };
    let [width, height] = bildgroesse.unwrap_or(if probe.is_some() {
        [1280., 760.]
    } else {
        [1440., 900.]
    });
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_min_inner_size([660., 540.])
            .with_icon(icon)
            .with_title("KIONOV.buildingphysics")
            .with_app_id("KIONOV.buildingphysics"),
        persist_window: false,
        hardware_acceleration: if software {
            eframe::HardwareAcceleration::Off
        } else {
            eframe::HardwareAcceleration::Preferred
        },
        ..Default::default()
    };
    let target = probe.clone();
    ansicht3d::nativ::starten(
        "KIONOV.buildingphysics",
        opts,
        software || std::env::args_os().any(|a| a == "--cpu"),
        Box::new(move |cc| {
            let mut app = App::for_start(&cc.egui_ctx, study, file, view);
            if probe.is_some() {
                app.dirty = false;
            }
            Ok(Box::new(Native {
                app,
                test: probe,
                frame: 0,
                complete: false,
            }))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    if let Some(f) = target {
        ensure!(f.is_file(), "Kein natives Bild / Nessuna immagine nativa")
    }
    Ok(())
}
#[cfg(not(feature = "native"))]
fn native(
    study: Study,
    file: Option<PathBuf>,
    probe: Option<PathBuf>,
    _software: bool,
    view: Option<ReturnView>,
    bildgroesse: Option<[f32; 2]>,
) -> Result<()> {
    let _ = bildgroesse;
    #[cfg(target_os = "linux")]
    {
        crate::linux_window::run(study, file, probe, view)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (study, file, probe, view);
        anyhow::bail!("Grafik nicht verfügbar / Grafica non disponibile")
    }
}
pub fn failure(message: &str) {
    let home = crate::store::local();
    let _ = std::fs::create_dir_all(&home);
    let _ = crate::store::write(&home.join("Fehler.txt"), message.as_bytes());
    eprintln!("{message}");
}
pub fn start() -> Result<()> {
    if std::env::args_os().any(|a| a == "--plan-3d") && std::env::args_os().any(|a| a == "--check") {
        return crate::link::raum::abgleich();
    }
 if std::env::args_os().nth(1).is_some_and(|s|s=="--expertise-check"||s=="--expertise-build"||s=="--expertise-collect"||s=="--expertise-export"){return crate::expertise::batch()}
    if let Some(flag) = std::env::args_os().nth(1)
        && let Some(mode)=roundtrip::Mode::from_flag(&flag) {
        return roundtrip::open(std::env::args_os().skip(2),mode);
    }
    let mut args = std::env::args_os().skip(1);
    if std::env::args_os().skip(1).any(|a| a == "--kh-check-roundtrip-pair") {
        return roundtrip::batch(args);
    }
    if std::env::args_os().skip(1).any(|a| a == "--kh-check-import-source" || a == "--kh-compare-exports" || a == "--kh-prepare-xlsx" || a == "--kh-recalculate-xlsx" || a == "--kh-match-xlsx" || a == "--kh-check-paired-import") {
        return crate::klimahaus::static137::exchange::companion::batch(args);
    }
    if std::env::args_os().skip(1).any(|a| a == "--kh-recalculate-xlsm") {
        return crate::klimahaus::static137::workbook::batch(args);
    }
    let mut path = None;
    let mut screen = None;
    let mut bildgroesse = None;
    let plan_3d = std::env::args_os().any(|a| a == "--plan-3d");
    let mut software = false;
    let mut language = None;
    let mut batch = None;
    let mut plans = None;
    let mut wb = false;
    let mut planning_aid = false;
    let mut working_set = None;
    let mut kh_data = None;
    let mut kh_static = None;
    let mut kh_dossier = false;
    let mut kh_settings = None;
    use crate::klimahaus::static137::HouseExample;
    let mut house = None;
    let mut kh_cad = None;
    let mut kh_work = None;
    let mut kh_back = None;
    let mut kh_template = None;
    let mut station_hours = false;
    let mut hourly_year = None;
    let mut kh_import_check = None;
    let mut kh_export_check = None;
    let mut kh_photos=vec![];
    let mut kh_application = None;
    let mut kh_forms = std::collections::BTreeMap::<String, Vec<std::path::PathBuf>>::new();
    let mut kh_attachments = vec![];
    let mut kh_pvgis=std::collections::BTreeMap::new();
    let mut kh_networks = std::collections::BTreeMap::new();
    let mut kh_vmc=std::collections::BTreeMap::new();
    let mut kh_references = std::collections::BTreeMap::new();
    let mut no_reference = false;
    let mut kh_exports = std::collections::BTreeMap::new();
    let mut kh_final = std::collections::BTreeMap::new();
    let mut solve = false;
    let mut joints = false;
    let mut only=None;
    let mut climate=None;
    let mut example=None;
    let mut save = None;
    let mut compute = false;
    let mut heat_only = false;
    let mut bz = false;
    while let Some(a) = args.next() {
        let mut next = || args.next().map(PathBuf::from).context("Pfad / percorso");
        match a.to_str() {
            Some("--kh-plans" | "--kh-wb" | "--kh-planning-aid" | "--kh-work-plans" | "--kh-native-plans") => {
                ensure!(plans.is_none(), "Eine Planausgabe wählen / Scegliere una sola esportazione");
                use crate::klimahaus::cad::series::Format;
                working_set = match a.to_str() {
                    Some("--kh-work-plans") => Some(Format::Json),
                    Some("--kh-native-plans") => Some(Format::Native),
                    _ => None,
                };
                wb = a == "--kh-wb";
                planning_aid = a == "--kh-planning-aid";
                plans = Some(next()?);
            }
            Some("--kh-input") => kh_data = Some(next()?),
            Some("--kh-static" | "--kh-dossier") => {
                ensure!(kh_static.is_none(),"Ausgabe / Output");
                kh_dossier=a=="--kh-dossier";
                kh_static = Some(next()?);
            }
            Some("--kh-check-export") => {
                ensure!(kh_export_check.is_none(), "--kh-check-export");
                let variant = next()?.into_os_string().into_string().map_err(|_| anyhow::anyhow!("Variante"))?;
                kh_export_check = Some((variant, next()?, next()?));
            }
            Some("--kh-check-import" | "--kh-check-roundtrip" | "--kh-check-return-copy" | "--kh-create-return-copy" | "--kh-check-in-excel" | "--kh-check-open-excel" | "--kh-review-excel") => {
                ensure!(kh_import_check.is_none(), "ProCasaClima · Import");
                let before = if a == "--kh-check-import" { None } else { Some(next()?) };
                let source = next()?;
                let project = next()?;
                let copy = if a == "--kh-check-return-copy" { Some(next()?) } else { None };
                let create = a == "--kh-create-return-copy";
                use crate::klimahaus::static137::exchange::imported::reconcile::measure::SourceMode;
                let measure = match a.to_str() {
                    Some("--kh-check-in-excel") => Some(SourceMode::Recalculate),
                    Some("--kh-check-open-excel") => Some(SourceMode::Opened),
                    Some("--kh-review-excel") => Some(SourceMode::Record(next()?)),
                    _ => None,
                };
                kh_import_check = Some((before, source, project, next()?, copy, create, measure));
            }
            Some("--kh-fem-test") => {
                let dest = next()?;
                let check = crate::engine::fem::validation::verify(&crate::engine::Cancel::default())?;
                let mut out = std::fs::OpenOptions::new().create_new(true).write(true).open(dest)?;
                serde_json::to_writer_pretty(&mut out, &check)?;
                ensure!(check.passed, "FEM · ISO 10211 · C.1 / C.2");
                return Ok(());
            }
            Some("--kh-verify-dossier") => {
                let count=crate::klimahaus::static137::dossier::verify(&next()?)?;
                println!("{count} Dateien geprüft / File verificati");
                return Ok(());
            }
            Some("--kh-settings") => kh_settings = Some(next()?),
            Some(flag @ ("--kh-residential-example" | "--kh-renovation-example"
                | "--kh-exterior-example" | "--kh-design-example" | "--kh-engineering-example" | "--kh-balance-example"
                | "--kh-nature-systems-example" | "--kh-nature-details-example"
                | "--kh-nature-example" | "--kh-r-example" | "--kh-r-a11-example"
                | "--kh-nature-ventilation")) => {
                ensure!(house.is_none(), "Ein Beispiel wählen / Scegliere un solo esempio");
                house = Some(match flag {
                    "--kh-residential-example" => HouseExample::Residential,
                    "--kh-renovation-example" => HouseExample::Renovation,
                    "--kh-exterior-example" => HouseExample::Exterior,
                    "--kh-design-example" => HouseExample::Design,
                    "--kh-engineering-example" => HouseExample::Engineering,
                    "--kh-balance-example" => HouseExample::Balance,
                    "--kh-nature-systems-example" => HouseExample::NatureSystems,
                    "--kh-nature-details-example" => HouseExample::NatureDetails,
                    "--kh-nature-example" => HouseExample::Nature,
                    "--kh-r-example" => HouseExample::CasaClimaR,
                    "--kh-r-a11-example" => HouseExample::CasaClimaRA11,
                    _ => HouseExample::Ventilation(next()?),
                });
            }
            Some("--kh-cad") => kh_cad = Some(next()?),
            Some("--kh-work-plan") => {
                ensure!(kh_work.is_none() && kh_back.is_none(), "--kh-work-plan");
                kh_work=Some((next()?, next()?, next()?));
            }
            Some("--kh-plan-preview" | "--kh-plan-return") => {
                ensure!(kh_work.is_none() && kh_back.is_none(), "--kh-plan-return");
                kh_back=Some((next()?, next()?, if a=="--kh-plan-preview" {Some(next()?)} else {None}));
            }
            Some("--kh-template") => kh_template = Some(next()?),
            Some("--kh-station-hours") if !station_hours => station_hours = true,
            Some("--kh-weather-year") if hourly_year.is_none() => {
                let year = next()?.to_str().context("Jahr / Anno")?.parse::<i32>()
                    .context("--kh-weather-year YYYY CSV")?;
                hourly_year = Some((year, next()?));
            }
            Some("--kh-pvgis") => {
                let name = next()?.into_os_string().into_string().map_err(|_| anyhow::anyhow!("Variante"))?;
                ensure!(kh_pvgis.insert(name,next()?).is_none(),"--kh-pvgis");
            }
            Some("--kh-network") => {
                let name = next()?.into_os_string().into_string().map_err(|_| anyhow::anyhow!("Variante"))?;
                let file = next()?;
                let row = next()?.to_string_lossy().parse::<u16>()?;
                let code = next()?.to_string_lossy().parse::<u16>()?;
                let kw = next()?.to_string_lossy().replace(',', ".").parse::<f64>()?;
                ensure!(kh_networks.insert(name, (file, row, code, kw)).is_none(), "--kh-network");
            }
            Some("--kh-vmc")=>{
                let name=next()?.into_os_string().into_string().map_err(|_|anyhow::anyhow!("Variante"))?;
                let device=next()?.to_string_lossy().parse::<u8>()?;
                let file=next()?;
                let kind=next()?.to_string_lossy().parse::<u8>()?;
                let row=next()?.to_string_lossy().parse::<u32>()?;
                let position=next()?.to_string_lossy().parse::<u32>()?;
                ensure!(kh_vmc.insert((name,device),(file,kind,row,position)).is_none(),"VMC · {device}");
            }
            Some("--kh-application") => {
                ensure!(kh_application.is_none(), "--kh-application");
                kh_application = Some(next()?);
            }
            Some("--kh-form" | "--kh-attachment") => {
                let name = next()?.into_os_string().into_string().map_err(|_| anyhow::anyhow!("Variante"))?;
                if a == "--kh-form" {
                    kh_forms.entry(name).or_default().push(next()?);
                } else {
                    let key = next()?.into_os_string().into_string().map_err(|_| anyhow::anyhow!("ID"))?;
                    kh_attachments.push((name, key, next()?));
                }
            }
            Some("--kh-photo")=>{
               let word=|p:PathBuf|p.into_os_string().into_string().map_err(|_|anyhow::anyhow!("--kh-photo"));
               kh_photos.push((word(next()?)?,word(next()?)?,word(next()?)?,next()?));
            }
            Some("--kh-xlsx" | "--kh-xlsx-final") => {
                let name=next()?.into_os_string().into_string().map_err(|_|anyhow::anyhow!("Variante"))?;
                let list=if a=="--kh-xlsx"{&mut kh_exports}else{&mut kh_final};
                ensure!(list.insert(name,next()?).is_none(),"Variante");
            }
            Some("--kh-no-reference") => no_reference = true,
            Some("--kh-reference") => {
                let variant = next()?.into_os_string().into_string().map_err(|_|anyhow::anyhow!("Variante"))?;
                ensure!(kh_references.insert(variant,next()?).is_none(),"Variante");
            }
            Some("--probe" | "--probe-solver") => {
                let dir = next()?;
                ensure!(!dir.exists(), "Neuen Testordner wählen / Nuova cartella");
                return probe::run(&dir, a == "--probe-solver");
            }
            Some("--size") if plan_3d => {
                let wert = next()?;
                let (w,h) = wert.to_str().and_then(|v| v.split_once('x')).context("--size 1280x720")?;
                let (w,h) = (w.parse::<u32>()?, h.parse::<u32>()?);
                ensure!(bildgroesse.is_none() && (660..=4096).contains(&w)
                    && (540..=4096).contains(&h), "--size 1280x720");
                bildgroesse = Some([w as f32, h as f32]);
            }
            Some("--native-probe" | "--capture") if a == "--native-probe" || plan_3d => {
                ensure!(screen.is_none(), "Nur eine Aufnahme / Una sola immagine");
                let png = next()?;
                ensure!(!png.exists(), "Datei vorhanden / File esistente");
                if let Some(d) = png.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(d)?
                }
                screen = Some(png)
            }
            Some("--expertise" | "--components" | "--junctions" | "--moisture" | "--glaser" | "--klimahaus") => {}
            Some("--plan-3d" | "--cpu") => {}
            Some("--software") => software = true,
            Some("--plan-bz") => bz = true,
            Some("--it") => language = Some(Lang::It),
            Some("--de") => language = Some(Lang::De),
            Some("--calculate") => compute = true,
            Some("--heat") => heat_only = true,
            Some("--export") => batch = Some(next()?),
            Some("--hygro") => solve = true,
            Some("--joint-hygro") => joints = true,
            Some("--joint-map"|"--joint-section"|"--joint-water"|"--temperature")=>{},
            Some("--joint-index")=>{
                let id:usize=next()?.to_string_lossy().parse()?;
                only=Some(id.checked_sub(1).context("ID ab 1 / ID da 1")?);
            }
            Some("--joint-weather")=>climate=Some(next()?),
            Some("--installation-example")=>{ensure!(example.is_none(),"Beispiel / Esempio");example=Some(3);}
            Some("--all-joints-example")=>{ensure!(example.is_none(),"Beispiel / Esempio");example=Some(2);}
            Some("--detail-example"|"--balcony-example")=>{ensure!(example.is_none(),"Beispiel / Esempio");example=Some(u8::from(a=="--balcony-example"));}
            Some("--save") => save = Some(next()?),
            Some("--version") => {
                println!("KIONOV.buildingphysics {}", crate::study::RELEASE);
                return Ok(());
            }
            _ => {
                ensure!(
                    path.is_none() && !a.to_string_lossy().starts_with("--"),
                    "Argument / Argomento"
                );
                path = Some(PathBuf::from(a))
            }
        }
    }
    let detached = house.is_some();
    ensure!(detached || hourly_year.is_none(),
        "--kh-weather-year · KlimaHaus-Beispiel wählen / Scegliere un esempio CasaClima");
    ensure!(!station_hours || (path.is_some() && (kh_static.is_some() || save.is_some())
        && kh_work.is_none() && kh_back.is_none() && kh_import_check.is_none()
        && kh_export_check.is_none() && screen.is_none()),
        "--kh-station-hours + --kh-static / --kh-dossier / --save");
    if detached {
        ensure!(
            path.as_ref().and_then(|p| p.extension()).is_some_and(|x| x.eq_ignore_ascii_case("kionovbp"))
                && example.is_none() && !bz && kh_settings.is_none()
                && kh_import_check.is_none() && kh_export_check.is_none() && kh_back.is_none()
                && kh_work.is_none() && kh_data.is_none() && kh_cad.is_none()
                && kh_vmc.is_empty() && climate.is_none(),
            "Ein KlimaHaus-Beispiel und Bauteile.kionovbp wählen. / Scegliere un esempio CasaClima e Bauteile.kionovbp."
        );
        if let Some(target) = &save {
            ensure!(
                !target.exists() && !target.is_symlink()
                    && target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("kionovbp")),
                "Neue Projektdatei erforderlich / Nuovo file richiesto · .kionovbp"
            );
        }
    }
    let requests = kh_application.is_some() || !kh_forms.is_empty() || !kh_attachments.is_empty();
    if let Some((variant, source, dir)) = kh_export_check {
        ensure!(
            !requests && kh_import_check.is_none() && kh_static.is_none() && save.is_none()
                && kh_references.is_empty() && kh_exports.is_empty() && kh_final.is_empty()
                && batch.is_none() && plans.is_none() && kh_vmc.is_empty() && kh_networks.is_empty()
                && kh_pvgis.is_empty() && kh_settings.is_none() && kh_photos.is_empty()
                && kh_cad.is_none() && kh_data.is_none() && kh_work.is_none() && kh_back.is_none()
                && !no_reference && !compute && !heat_only && !solve && !joints && !bz
                && example.is_none() && screen.is_none() && only.is_none() && climate.is_none(),
            "--kh-check-export Variante XLSX Ordner"
        );
        let project = path.as_deref().context("Projekt / Progetto")?;
        return crate::klimahaus::static137::exchange::proof::check(
            project, &variant, &source, &dir, kh_template.as_deref(),
        );
    }
    if kh_work.is_some() || kh_back.is_some() {
        ensure!(path.is_some() && !requests && kh_import_check.is_none() && kh_static.is_none()
            && kh_references.is_empty() && kh_exports.is_empty() && kh_final.is_empty()
            && batch.is_none() && plans.is_none() && kh_vmc.is_empty() && kh_networks.is_empty()
            && kh_pvgis.is_empty() && kh_photos.is_empty() && kh_settings.is_none()
            && kh_cad.is_none() && kh_data.is_none() && kh_template.is_none() && !no_reference
            && !solve && !joints && !bz && example.is_none() && screen.is_none()
            && only.is_none() && climate.is_none(), "KIONOV.plan · Arbeitskopie / Copia di lavoro");
    }
    if requests {
        ensure!(path.is_some() && (kh_dossier || save.is_some()) && kh_import_check.is_none(),
            "--kh-application + --kh-dossier / --save");
    }
    if let Some((before,source,project,dir,copy,create,measure))=kh_import_check{
        use crate::klimahaus::static137::{Template,exchange};
        ensure!(path.is_none()&&kh_static.is_none()&&save.is_none()&&kh_references.is_empty()&&kh_exports.is_empty()&&kh_final.is_empty()&&batch.is_none()&&plans.is_none()&&kh_vmc.is_empty()&&kh_networks.is_empty()&&kh_pvgis.is_empty()&&kh_settings.is_none()&&kh_cad.is_none()&&kh_data.is_none()&&!no_reference&&!compute&&!solve&&!joints&&!bz&&example.is_none()&&screen.is_none(),"--kh-check-import XLSX XLSM Ordner / --kh-check-roundtrip XLSM XLSX XLSM Ordner");
        let t=Template::load(kh_template.as_deref())?;
        if create || copy.is_some() || measure.is_some() {
            use exchange::imported::reconcile;
            let files = reconcile::Files { original: before.context("Original / Originale")?, export: source, imported: project };
            let lang = language.unwrap_or(Lang::De);
            #[cfg(not(windows))]
            ensure!(!create && matches!(&measure, None | Some(reconcile::measure::SourceMode::Record(_))), "Excel · Windows");
            let report = exchange::imported::compare_with(&t, Some(&files.original), &files.export, &files.imported)?;
            if let Some(mode) = measure {
                let request = reconcile::measure::prepare(&report)?;
                drop(report);
                let result = mode.run(&t, &files, &request, &dir, lang)?;
                println!("{}\n{}",result.note(lang),result.cross_checks(lang));
                return Ok(());
            }
            let plan = reconcile::prepare(&report)?;
            drop(report);
            let proof = match copy {
                Some(path) => reconcile::verify_copy(&t, &files, &plan, &path, &dir, lang)?,
                #[cfg(windows)]
                None => reconcile::create_copy(&t, &files, &plan, &dir, lang)?,
                #[cfg(not(windows))]
                None => anyhow::bail!("Excel · Windows"),
            };
            println!("{}", proof.note(lang));
            return Ok(());
        }
        let report = match before {
            Some(original) => exchange::imported::compare_with(&t, Some(&original), &source, &project)?,
            None => exchange::imported::compare(&t, &source, &project)?,
        };
        match language {
            Some(l) => report.write_localized(&dir, l)?,
            None => report.write(&dir)?,
        }
        println!("{} gleich / uguali · {} Abweichungen / differenze · {} Namen aus Typcodes / nomi dai codici tipo · {} ohne Zuordnung / non associati",report.equal,report.differences,report.confirmed_types(),report.unresolved());
        if let Some(audit) = &report.roundtrip {
            println!("{} Projektdaten geändert / dati modificati · {} Ergebnisse gleich / risultati uguali · {} Abweichungen / differenze · {} offen / da verificare",
                audit.changed, audit.equal, audit.different, audit.empty + audit.errors);
        }
        return Ok(());
    }
    if bz {
        #[cfg(not(target_os = "windows"))]
        ensure!(
            path.is_some(),
            "Bitte hinter --plan-bz den Pfad zur .kplan- oder .bp-plan.json-Datei angeben. / Dopo --plan-bz indicare il percorso del file .kplan o .bp-plan.json."
        );
        #[cfg(all(feature = "native", target_os = "windows"))]
        if path.is_none() {
            path = rfd::FileDialog::new()
                .set_title("KIONOV.plan · Analyse / Analisi")
                .add_filter("KIONOV.plan", &["kplan", "json"])
                .pick_file();
            if path.is_none() {
                return Ok(());
            }
        }
        ensure!(
            path.as_ref()
                .and_then(|f| f.extension())
                .is_some_and(|x| x.eq_ignore_ascii_case("json") || x.eq_ignore_ascii_case("kplan")),
            "Plan JSON"
        );
    }
    let mut s = if let Some(balcony)=example {
        ensure!(path.is_none()&&!bz,"Beispiel ohne Projektpfad / Esempio senza percorso");
        if balcony==3 {crate::engine::joint_hygro::installation_example()?} else if balcony==2 {crate::engine::joint_hygro::complete_example()?} else {crate::engine::joint_hygro::example(balcony==1)?}
    } else if let (Some(demo), Some(file)) = (house, &path) {
        let input = Study::from_envelope(&crate::store::read(file, 512)?)?;
        let weather = hourly_year
            .map(|(year, csv)| crate::weather::Weather::read_csv(&csv)?.select_year(year))
            .transpose()?;
        demo.from_study_with_weather(input, weather)?
    } else if let Some(file) = &path {
        Study::open(file)?
    } else {
        let mut s = Study::sample();
        s.preset()?;
        s
    };
    if bz {
        let p = &mut s.project;
        ensure!(
            p.plan_inputs.is_some() && !p.cases[0].model.stale,
            "Aktueller Analyseexport erforderlich / Esportazione aggiornata necessaria"
        );
        p.site.country = "IT".into();
        p.site.region = "Provincia autonoma di Bolzano".into();
        if !p.site.oriented {
            p.site.lat = 46.5;
            p.site.lon = 11.35;
        }
        p.site.city.clear();
        if p.name == "KIONOV.plan"
            && let Some(n) = path.as_ref().and_then(|f| f.file_stem())
        {
            p.name = n.to_string_lossy().to_string();
        }
    }
    if let Some((name,code,dir))=kh_work {
        ensure!(save.is_none() && !compute && !heat_only,"--kh-work-plan A KH-02-0 Ordner");
        crate::klimahaus::cad::handback::select(&mut s,&name)?;
        crate::klimahaus::cad::working(&s,code.to_str().context("KH")?,&dir,language.unwrap_or(s.lang))?;
        return Ok(());
    }
    if let Some((name,file,report))=kh_back {
        use crate::klimahaus::cad::handback;
        handback::select(&mut s,&name)?;
        let draft=handback::preview(&s,&file)?;
        if let Some(dest)=report {
            use std::io::Write;
            ensure!(save.is_none() && !compute && !heat_only,"--kh-plan-preview A Plan Bericht");
            let data=serde_json::to_vec_pretty(&draft.review)?;
            let mut out=std::fs::OpenOptions::new().create_new(true).write(true).open(dest)?;
            out.write_all(&data)?;
            out.sync_all()?;
            return Ok(());
        }
        ensure!(save.as_ref().is_some_and(|p| !p.exists() && p.extension().is_some_and(|x|x.eq_ignore_ascii_case("kionovbp"))),
            "--kh-plan-return A Plan --save Neu.kionovbp");
        draft.apply(&mut s)?;
    }
    if let Some(file)=kh_cad{
        ensure!(path.is_some() && (kh_static.is_some()||save.is_some()||plans.is_some()),"--kh-cad + --save / --kh-static / --kh-plans");
        crate::klimahaus::cad::attach_file(&mut s, &file)?;
    }
    if let Some(file)=kh_settings{
        ensure!(path.is_some() && (kh_static.is_some()||save.is_some()||plans.is_some()),"--kh-settings + --save / --kh-static / --kh-plans");
        crate::klimahaus::static137::apply(&mut s,&crate::store::read(&file,8)?)?;
    }
    for (name,file) in kh_pvgis {
        ensure!(path.is_some() && (kh_static.is_some()||save.is_some()),"--kh-pvgis + --save / --kh-static / --kh-dossier");
        crate::klimahaus::static137::solar::pvgis::attach(&mut s,&name,&file)?;
    }
    for (name, (file, row, code, kw)) in kh_networks {
        ensure!(path.is_some() && (kh_static.is_some() || save.is_some() || plans.is_some()),
            "--kh-network + --save / --kh-static / --kh-plans");
        crate::klimahaus::static137::district::select(&mut s, &name, &file, row, code, kw)?;
    }
    for ((name,device),(file,kind,row,position)) in kh_vmc {
        ensure!(path.is_some() && (kh_static.is_some()||save.is_some()||plans.is_some()),"--kh-vmc + --save / --kh-static / --kh-plans");
        crate::klimahaus::static137::review::mechanical::catalogue::select(&mut s,&name,device,&file,kind,row,position)?;
    }
    if requests {
        use crate::klimahaus::static137::application;
        application::apply(&mut s, kh_application.as_deref(), &kh_forms)?;
        application::attach(&mut s, &kh_attachments)?;
    }
    if !kh_photos.is_empty(){
        ensure!(path.is_some() && (kh_static.is_some()||save.is_some()),"--kh-photo + --kh-dossier / --kh-static / --save");
        crate::klimahaus::static137::review::photos::attach(&mut s,&kh_photos)?;
    }
    if !kh_exports.is_empty() || !kh_final.is_empty() {
        ensure!(path.is_some() && (kh_static.is_some()||save.is_some()),"--kh-xlsx + --kh-dossier / --kh-static / --save");
    }
    let incoming= station_hours || !kh_exports.is_empty() || !kh_final.is_empty();
    ensure!(!no_reference || (kh_references.is_empty() && path.is_some() && (kh_static.is_some()||save.is_some())),
        "--kh-no-reference + --kh-static / --kh-dossier / --save");
    let attach=move |s:&mut Study,t:&crate::klimahaus::static137::Template|->Result<()>{
        use crate::klimahaus::static137::exchange;
        if station_hours {crate::klimahaus::static137::climate::bind(s,t)?;}
        if !kh_exports.is_empty(){exchange::attach(s,t,&kh_exports,"doc-04")?;}
        if !kh_final.is_empty(){exchange::attach(s,t,&kh_final,"doc-20")?;}
        Ok(())
    };
    if let Some(dir)=kh_static{
        ensure!(path.is_some() && plans.is_none() && save.is_none() && !compute && batch.is_none() && !joints && !solve && !heat_only && kh_data.is_none(),"Projekt + --kh-static / Progetto + --kh-static");
        return std::thread::Builder::new().name("KH-1.3.7".into()).stack_size(96*1024*1024).spawn(move||{
            let t=crate::klimahaus::static137::Template::load(kh_template.as_deref())?;
            if incoming{attach(&mut s,&t)?;}
            if !no_reference {crate::klimahaus::static137::saved::references(&s,&t,&mut kh_references)?;}
            if kh_dossier {
                crate::klimahaus::static137::dossier::export(&s,&t,&dir,language.unwrap_or(s.lang),&kh_references)
            } else {
                crate::klimahaus::static137::export_checked(&s,&t,&dir,language.unwrap_or(s.lang),&kh_references)
            }
        })?.join().map_err(|_|anyhow::anyhow!("Statik / Calcolo statico"))?;
    }
    if no_reference {
        for c in &mut s.project.cases {
            if let Some(cfg)=&mut c.kh_static {cfg.reference=None;}
        }
    }
    let keep = !kh_references.is_empty();
    ensure!(!keep || path.is_some() && save.is_some(), "--kh-reference + --kh-static / --kh-dossier / --save");
    if incoming || keep {
        s=std::thread::Builder::new().name("KH-XLSX".into()).stack_size(96*1024*1024).spawn(move||->Result<Study>{
            let t=crate::klimahaus::static137::Template::load(kh_template.as_deref())?;
            if incoming{attach(&mut s,&t)?;}
            if keep{crate::klimahaus::static137::saved::attach(&mut s,&t,&kh_references)?;}
            Ok(s)
        })?.join().map_err(|_|anyhow::anyhow!("XLSX"))??;
    }else{
        ensure!(kh_template.is_none(),"--kh-template + --kh-static");
    }
    if let Some(l) = language {
        s.lang = l
    }
    if let Some(file)=kh_data{
        ensure!(path.is_some() && (plans.is_some()||save.is_some()),"--kh-input + --save / --kh-plans");
        if let Some(target)=&save{ensure!(!target.exists(),"Neue Projektdatei erforderlich / Nuovo file richiesto");}
        crate::klimahaus::apply(&mut s,&crate::store::read(&file,4)?)?;
    }
    if let Some(dir) = plans {
        ensure!(path.is_some() && save.is_none() && batch.is_none() && !compute && !joints && !solve && !heat_only, "Projekt + --kh-plans / Progetto + --kh-plans");
        if let Some(format) = working_set {
            return crate::klimahaus::cad::series::export(&s, &dir, s.lang, format).map(|_| ());
        }
        if planning_aid {
            return crate::klimahaus::aid::export(&s, &dir, s.lang);
        }
        if wb {
            return crate::klimahaus::details::wb::export(&s, &dir, s.lang);
        }
        return crate::klimahaus::export(&s, &dir, s.lang);
    }
    if only.is_some() || climate.is_some(){ensure!(joints && (save.is_some()||batch.is_some()),"--joint-hygro + --save / --export");}
    if let Some(file)=climate{
        let p=&mut s.project;
        p.weather=crate::weather::Weather::from_csv(&file.file_name().context("CSV")?.to_string_lossy(),&crate::store::read(&file,128)?)?;
        p.weather_site=p.weather_key();
        let m=&mut p.cases[s.selected].moisture;
        m.period_start=0;m.hours=p.weather.hours.len();m.output_hours=24.min(m.hours);
        m.step_min=60.;m.nx=10;
    }
    if batch.is_some() || save.is_some() {
        s.linked_ok()?;
        if path.is_some() && compute {
            s.preset()?
        }
        if heat_only && !compute {
            for i in 0..s.project.cases.len() {
                let record = crate::study::calculate(
                    &s.project,
                    i,
                    s.zone,
                    Method::Heat,
                    &crate::store::local(),
                    &Default::default(),
                )?;
                ensure!(s.insert(record), "Hülle / Involucro");
            }
        }
        if joints {
            let survey = crate::engine::joint_hygro::calculate_selected(&s.project,s.selected,&crate::store::local().join("Laeufe"),&Default::default(),s.joint_runs.iter().find(|q|q.case==s.selected),only,|_,_|{})?;
            s.accept_survey(survey)?;
        }
        if solve {
            let r = crate::study::calculate(
                &s.project,
                s.selected,
                s.zone,
                Method::Hygro,
                &crate::store::local().join("Laeufe"),
                &Default::default(),
            )?;
            ensure!(s.insert(r), "Hygro3D");
        }
        if let Some(dest) = save {
            ensure!(!dest.exists(), "Datei vorhanden / File esistente");
            if let Some(d) = dest.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(d)?
            }
            s.save(&dest)?
        }
        if let Some(dest) = batch {
            crate::report::export(&s, &dest, s.lang)?
        }
        return Ok(());
    }
    ensure!(
        !solve && !compute && !heat_only,
        "--calculate / --heat / --hygro + --export / --save"
    );
    let copy =
        s.project.sample && std::env::args_os().any(|a| a == "--components" || a == "--junctions" || a=="--joint-hygro");
    let path = path.filter(|p| {
        !copy && !detached
            && p.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("kionovbp"))
    });
    native(s, path, screen, software, None, bildgroesse)
}
pub fn launch() -> std::process::ExitCode {
    std::panic::set_hook(Box::new(|err| failure(&err.to_string())));
    if let Err(e) = start() {
        failure(&format!("{e:#}"));
        #[cfg(target_os = "windows")]
        if std::env::args_os().any(|s| s == "--plan-bz")
            && !std::env::args_os().any(|s| s == "--save" || s == "--export")
            || std::env::args_os()
                .skip(1)
                .all(|s| !s.to_string_lossy().starts_with("--"))
        {
            rfd::MessageDialog::new()
                .set_title("KIONOV.buildingphysics")
                .set_level(rfd::MessageLevel::Error)
                .set_description(format!("{e:#}"))
                .show();
        }
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}
