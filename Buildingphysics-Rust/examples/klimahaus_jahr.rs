//! Annual Haus am Hof comparison with a local UTC weather series for Bolzano.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::{report, study::Study, weather::Weather};
use std::path::Path;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let output = args
        .next()
        .context("Zielordner / Cartella di destinazione")?;
    let dir = Path::new(&output);
    ensure!(
        !dir.exists() && !dir.is_symlink(),
        "Neuer Ordner / Nuova cartella"
    );
    let mut study = Study::open(Path::new("Beispiel/Bauteile.kionovbp"))?;
    let (year, name, weather) = if let Some(option) = args.next() {
        const USAGE: &str = "--kh-weather-year YYYY CSV";
        ensure!(option == "--kh-weather-year", "{USAGE}");
        let year = args
            .next()
            .and_then(|v| v.to_str()?.parse::<i32>().ok())
            .context(USAGE)?;
        let file = args.next().context(USAGE)?;
        ensure!(args.next().is_none(), "{USAGE}");
        (
            year,
            format!("Bozen-{year}-UTC.csv"),
            Weather::read_csv(Path::new(&file))?,
        )
    } else {
        let path = Path::new("Beispiel/Details12/Bozen.kionovbp");
        let source = Study::open(path).context(
            "Wetterjahr für Bozen angeben / Indicare l’anno meteo di Bolzano · --kh-weather-year YYYY CSV"
        )?;
        ensure!(source.project.site.city == study.project.site.city);
        let mut weather = source.project.weather;
        let name = String::from("Bozen-ERA5-2022-UTC.csv");
        weather.source = name.clone();
        (2022, name, weather)
    };
    study.project.weather = weather.select_year(year)?;
    let bytes = study
        .project
        .weather
        .csv(0, study.project.weather.hours.len())?;
    study.project.weather_site = study.project.weather_key();
    study.records.clear();
    study.preset()?;
    std::fs::create_dir(dir)?;
    std::fs::write(dir.join(name), bytes)?;
    study.save(&dir.join("Haus-am-Hof.kionovbp"))?;
    report::export(&study, &dir.join("Bilanz"), study.lang)?;
    Ok(())
}
