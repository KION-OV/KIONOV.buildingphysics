//! Open a detached, reproducible Haus am Hof case from the project dialog.
//! Building the annual records and reading the local product list are worker tasks.
mod annual_weather;
use super::*;
use crate::klimahaus::static137::{HouseExample, review::mechanical::catalogue};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(in crate::ui) struct HousePicker {
    year: Option<i32>,
    use_year: bool,
    list: Option<PathBuf>,
    loading: Option<Receiver<Result<Study, String>>>,
    pick_list: bool,
    group: usize,
    station: bool,
    weather: annual_weather::YearPicker,
}

impl App {
    pub(super) fn house_examples(&mut self, ui: &mut Ui, fresh: bool) -> Result<()> {
        let l = self.lang();
        if fresh {
            let year = HouseExample::weather_year(&self.study.project);
            self.house_picker = HousePicker {
                year,
                use_year: year.is_some(),
                list: HouseExample::ventilation_list(),
                station: crate::klimahaus::static137::find_template()
                    .and_then(|f| f.parent().map(|p| p.join("clima/clima_Bolzano.csv")))
                    .is_some_and(|p| p.is_file()),
                ..Default::default()
            };
        }
        let picker = &mut self.house_picker;
        if let Some(rx) = &picker.loading {
            match rx.try_recv() {
                Ok(result) => {
                    picker.loading = None;
                    let study = result.map_err(anyhow::Error::msg)?;
                    self.replace_into(study, None, Page::Climate);
                }
                Err(TryRecvError::Disconnected) => {
                    picker.loading = None;
                    anyhow::bail!(
                        "{}",
                        l.t(
                            "Beispiel konnte nicht geladen werden.",
                            "Impossibile caricare l’esempio."
                        )
                    );
                }
                Err(TryRecvError::Empty) => {
                    text(
                        ui,
                        l.t(
                            "Varianten A und B werden berechnet …",
                            "Calcolo delle varianti A e B …",
                        ),
                    );
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                    if action(
                        ui,
                        "kh-sample-cancel",
                        l.t("Abbrechen", "Annulla"),
                        "X",
                        false,
                    ) {
                        self.show(Dialog::Project);
                    }
                }
            }
            return Ok(());
        }
        let mut selected = None;
        if picker.pick_list {
            text(ui,l.t(
                "Wähle die Geräteliste der Agentur vom 22.12.2026 oder 05.11.2026. Die App prüft die Datei und speichert eine lokale Kopie. Sie führt keine Makros aus.",
                "Scegli l’elenco VMC dell’Agenzia del 22.12.2026 o del 05.11.2026. L’app verifica il file e ne salva una copia locale senza attivare le macro."
            ));
            ui.hyperlink_to(l.t("Geräteliste der Agentur","Elenco dell’Agenzia"),l.t(catalogue::URL,"https://www.agenziacasaclima.it/it/elenco-ventilazione-meccanica--10-1181.html"));
            field(
                ui,
                l.t("Pfad zur Geräteliste", "Percorso elenco VMC"),
                &mut self.filename,
            );
            #[cfg(target_os = "windows")]
            if row(
                ui,
                "kh-list-browse",
                "Folder",
                l.t("Datei wählen", "Scegli file"),
            ) && let Some(file) = rfd::FileDialog::new()
                .add_filter(l.t("Geräteliste", "Elenco VMC"), &["xlsm", "xlsx"])
                .pick_file()
            {
                self.filename = file.display().to_string();
            }
            if action(
                ui,
                "kh-list-use",
                l.t(
                    "Liste prüfen und Beispiel öffnen",
                    "Verifica elenco e apri esempio",
                ),
                "wind",
                true,
            ) {
                selected = Some(HouseExample::Ventilation(local_path(&self.filename)?));
            }
            if action(
                ui,
                "kh-list-back",
                l.t("Zurück zu den Beispielen", "Torna agli esempi"),
                "back",
                false,
            ) {
                picker.pick_list = false;
                self.problem.clear();
                return Ok(());
            }
        } else {
            let previous = picker.group;
            if chip(
                ui,
                &[
                    l.t("Beispiele", "Esempi"),
                    l.t("Planungsstudien", "Studi di progetto"),
                    l.t("Wetterjahr", "Anno meteo"),
                ],
                &mut picker.group,
                "kh-house-group",
            ) {
                self.problem.clear();
                picker.weather.reset_preview();
                if picker.group == 2 {
                    picker.weather.previous = previous;
                    self.filename.clear();
                }
            }
            if picker.group == 2 {
                return picker.weather_ui(ui, l, &mut self.filename, &mut self.problem);
            }
            text(ui,l.t(
                "Haus am Hof · Bozen · Zwei Varianten für vier Personen. Alle Studien öffnen als Kopie.",
                "Casa al maso · Bolzano · Due varianti per quattro persone. Gli studi si aprono come copie."
            ));
            let original = [
                (
                    HouseExample::Residential,
                    "kh-sample-house",
                    "cube",
                    l.t("Wohnen · Neubau", "Abitazione · Nuova costruzione"),
                ),
                (
                    HouseExample::Renovation,
                    "kh-sample-phases",
                    "Layers",
                    l.t(
                        "Umbau · Bestand und Entwurf",
                        "Risanamento · Stato di fatto e progetto",
                    ),
                ),
                (
                    HouseExample::Nature,
                    "kh-sample-nature",
                    "sun",
                    l.t(
                        "Nature · Wasser und Solarenergie",
                        "Nature · Acqua ed energia solare",
                    ),
                ),
                (
                    HouseExample::CasaClimaR,
                    "kh-sample-r",
                    "insulation",
                    l.t(
                        "KlimaHaus R · Sanierung und Kosten",
                        "CasaClima R · Risanamento e costi",
                    ),
                ),
                (
                    HouseExample::CasaClimaRA11,
                    "kh-sample-r-a11",
                    "Layers",
                    l.t(
                        "KlimaHaus R · Sockel und Wärmebrücken",
                        "CasaClima R · Basamento e ponti termici",
                    ),
                ),
            ];
            let planning = [
                (
                    HouseExample::Exterior,
                    "kh-sample-exterior",
                    "Layers",
                    l.t("Außenmaße und Gebäudehülle", "Misure esterne e involucro"),
                ),
                (
                    HouseExample::Design,
                    "kh-sample-design",
                    "sun",
                    l.t("Entwurf mit Sonnenschutz", "Progetto con schermature"),
                ),
                (
                    HouseExample::Engineering,
                    "kh-sample-engineering",
                    "wind",
                    l.t(
                        "Fachplanung mit Anlagen und Kosten",
                        "Progetto con impianti e costi",
                    ),
                ),
                (
                    HouseExample::Balance,
                    "kh-sample-balance",
                    "ClipboardList",
                    l.t(
                        "Fachplanung mit Nature und Wasser",
                        "Progetto con Nature e acqua",
                    ),
                ),
                (
                    HouseExample::NatureSystems,
                    "kh-sample-nature-systems",
                    "wind",
                    l.t(
                        "Nature · PV, Lüftung und Kühlung",
                        "Nature · FV, ventilazione e raffrescamento",
                    ),
                ),
                (
                    HouseExample::NatureDetails,
                    "kh-sample-nature-details",
                    "Layers",
                    l.t(
                        "Nature · Sockel und Einbau A.11",
                        "Nature · Zoccolo e posa A.11",
                    ),
                ),
            ];
            let choices = if picker.group == 0 {
                &original[..]
            } else {
                &planning[..]
            };
            for (demo, id, icon, title) in choices {
                if row(ui, id, icon, title) {
                    selected = Some(demo.clone());
                }
            }
            if picker.group == 1 {
                heading(ui, l.t("Jahresbilanz", "Bilancio annuale"));
                ui.checkbox(
                    &mut picker.station,
                    l.t(
                        "Stationsdaten für Bozen aus ProCasaClima 1.3.7 laden",
                        "Carica i dati orari di Bolzano da ProCasaClima 1.3.7",
                    ),
                );
                if !picker.station {
                    text(ui,l.t(
                        "Ohne Klimadatei verwendet die Jahresbilanz die Werte der lokalen Vorlage.",
                        "Senza file climatico il bilancio annuale usa i dati del modello locale.",
                    ));
                }
            } else if row(
                ui,
                "kh-sample-air",
                "wind",
                l.t("Nature · Zentrale Lüftung", "Nature · VMC centralizzata"),
            ) {
                if let Some(path) = &picker.list {
                    selected = Some(HouseExample::Ventilation(path.clone()))
                } else {
                    picker.pick_list = true;
                    self.filename.clear();
                    self.problem.clear();
                    return Ok(());
                }
            }
            ui.add_space(7.);
            heading(
                ui,
                l.t("Separate Stundenrechnung", "Calcolo orario separato"),
            );
            if let Some((year, _)) = &picker.weather.imported {
                ui.checkbox(
                    &mut picker.use_year,
                    if l == Lang::De {
                        format!("Wetterjahr {year} aus CSV verwenden")
                    } else {
                        format!("Usa l’anno meteo {year} dal CSV")
                    },
                );
            } else if let Some(year) = picker.year {
                ui.checkbox(
                    &mut picker.use_year,
                    if l == Lang::De {
                        format!("Wetterjahr {year} aus dem geöffneten Beispiel übernehmen")
                    } else {
                        format!("Usa i dati meteo del {year} dell’esempio aperto")
                    },
                );
            }
            if !picker.use_year {
                text(ui,l.t(
                    "Das Beispiel umfasst 24 Stunden. Für den Jahresvergleich unter „Wetterjahr“ eine CSV auswählen.",
                    "L’esempio copre 24 ore. Per il confronto annuale scegli un CSV in «Anno meteo»."
                ));
            }
            if action(
                ui,
                "kh-sample-back",
                l.t("Zurück zu „Projekt öffnen“", "Torna ad «Apri progetto»"),
                "back",
                false,
            ) {
                self.show(Dialog::Project);
                return Ok(());
            }
        }
        if let Some(demo) = selected {
            ensure!(
                self.job.is_none(),
                "{}",
                l.t("Lauf zuerst beenden", "Terminare il calcolo")
            );
            let weather = picker.use_year.then(|| {
                picker
                    .weather
                    .imported
                    .as_ref()
                    .map(|(_, w)| w)
                    .unwrap_or(&self.study.project.weather)
                    .clone()
            });
            let use_station = picker.group == 1 && picker.station;
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            std::thread::Builder::new()
                .name("klimahaus-example".into())
                .stack_size(32 * 1024 * 1024)
                .spawn(move || {
                    let result = demo
                        .detached(weather)
                        .and_then(|mut study| {
                            study.lang = l;
                            if use_station {
                                use crate::klimahaus::static137::{Template, climate};
                                let t = Template::load(None)?;
                                climate::bind(&mut study, &t)?;
                            }
                            Ok(study)
                        })
                        .map_err(|e| format!("{e:#}"));
                    let _ = tx.send(result);
                    ctx.request_repaint();
                })?;
            picker.loading = Some(rx);
            self.problem.clear();
        }
        Ok(())
    }
}
