//! Choose one complete year for the local hourly model, independently of
//! the station profile used in the ProCasaClima balance.
use super::*;

struct Series {
    weather: Weather,
    years: Vec<i32>,
}

#[derive(Default)]
pub(super) struct YearPicker {
    pub(super) previous: usize,
    pub(super) imported: Option<(i32, Weather)>,
    pending: Option<Receiver<Result<Series, String>>>,
    preview: Option<Series>,
}

impl YearPicker {
    pub(super) fn reset_preview(&mut self) {
        self.pending = None;
        self.preview = None;
    }

    fn check(&mut self, ui: &Ui, l: Lang, path: PathBuf) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        let ctx = ui.ctx().clone();
        std::thread::Builder::new()
            .name("klimahaus-weather".into())
            .spawn(move || {
                let read = || -> Result<Series> {
                    let weather = Weather::read_csv(&path)?;
                    let years = weather.complete_years()?;
                    ensure!(
                        !years.is_empty(),
                        "{}",
                        l.t(
                            "Kein vollständiges UTC-Jahr. Benötigt werden 8.760 oder 8.784 fortlaufende Stunden ab 1. Januar, 01:00 Uhr.",
                            "Nessun anno UTC completo. Servono 8.760 o 8.784 ore consecutive dal 1° gennaio alle 01:00."
                        )
                    );
                    Ok(Series { weather, years })
                };
                let _ = tx.send(read().map_err(|e| format!("{e:#}")));
                ctx.request_repaint();
            })?;
        self.pending = Some(rx);
        Ok(())
    }

    fn poll(&mut self, ui: &mut Ui, l: Lang) -> Result<bool> {
        let Some(rx) = &self.pending else {
            return Ok(false);
        };
        match rx.try_recv() {
            Ok(result) => {
                self.pending = None;
                self.preview = Some(result.map_err(anyhow::Error::msg)?);
                Ok(false)
            }
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                anyhow::bail!(
                    "{}",
                    l.t("CSV-Prüfung abgebrochen.", "Verifica CSV interrotta.")
                )
            }
            Err(TryRecvError::Empty) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
                text(
                    ui,
                    l.t(
                        "Prüfe die Stundenfolge …",
                        "Verifica della sequenza oraria …",
                    ),
                );
                Ok(true)
            }
        }
    }
}

impl HousePicker {
    fn return_from_weather(&mut self, problem: &mut String) {
        self.group = self.weather.previous;
        self.weather.reset_preview();
        problem.clear();
    }

    pub(super) fn weather_ui(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        filename: &mut String,
        problem: &mut String,
    ) -> Result<()> {
        heading(
            ui,
            l.t("Stundenrechnung für Bozen", "Calcolo orario per Bolzano"),
        );
        text(ui,l.t(
            "Wähle eine Wetterdatei für Bozen. Die CSV enthält keinen Ortsnachweis. Die Klimastation der Jahresbilanz bleibt unverändert.",
            "Scegli una serie meteo per Bolzano. Il CSV non identifica la località. La stazione del bilancio annuale resta invariata."
        ));
        text(ui,l.t(
            "Jede Zeitmarke steht für das Stundenende in UTC. Das Jahr beginnt am 1. Januar um 01:00 und endet am 1. Januar des Folgejahres um 00:00.",
            "Ogni orario indica la fine dell’ora in UTC. L’anno va dalle 01:00 del 1° gennaio alle 00:00 del 1° gennaio successivo."
        ));
        if !self.weather.poll(ui, l)? {
            if field(
                ui,
                l.t("Pfad zur Wetter-CSV", "Percorso CSV meteo"),
                filename,
            ) {
                self.weather.reset_preview();
                problem.clear();
            }
            #[cfg(target_os = "windows")]
            if row(
                ui,
                "kh-year-browse",
                "Folder",
                l.t("Datei wählen", "Scegli file"),
            ) && let Some(file) = rfd::FileDialog::new()
                .add_filter("CSV", &["csv"])
                .pick_file()
            {
                *filename = file.display().to_string();
                self.weather.reset_preview();
                problem.clear();
            }
            if action(
                ui,
                "kh-year-check",
                l.t("CSV prüfen", "Verifica CSV"),
                "Layers",
                true,
            ) {
                self.weather.reset_preview();
                problem.clear();
                self.weather.check(ui, l, local_path(filename)?)?;
            }
            if let Some(series) = &self.weather.preview {
                heading(ui, l.t("Vollständige Jahre", "Anni completi"));
                text(ui, &series.weather.source);
                for &year in &series.years {
                    let n = if chrono::NaiveDate::from_ymd_opt(year, 2, 29).is_some() {
                        8784
                    } else {
                        8760
                    };
                    if row(
                        ui,
                        &format!("kh-year-{year}"),
                        "sun",
                        &format!("{year} · {n} h"),
                    ) {
                        let chosen = series.weather.select_year(year)?;
                        self.weather.imported = Some((year, chosen));
                        self.use_year = true;
                        self.return_from_weather(problem);
                        return Ok(());
                    }
                }
            }
        }
        if let Some(year) = self.year
            && row(
                ui,
                "kh-year-old",
                "Layers",
                &if l == Lang::De {
                    format!("Geöffnetes Projekt · {year} übernehmen")
                } else {
                    format!("Usa il {year} del progetto aperto")
                },
            )
        {
            self.weather.imported = None;
            self.use_year = true;
            self.return_from_weather(problem);
        } else if action(
            ui,
            "kh-year-back",
            l.t("Zurück zur Auswahl", "Torna alla selezione"),
            "back",
            false,
        ) {
            self.return_from_weather(problem);
        }
        Ok(())
    }
}
