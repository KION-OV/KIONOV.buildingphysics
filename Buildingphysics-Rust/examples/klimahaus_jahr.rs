//! Reproducible 2022 UTC weather year for the synthetic envelope comparison.
use anyhow::{Result, ensure};
use kionov_buildingphysics::{report, study::Study, weather::Weather};
use std::path::Path;

fn main() -> Result<()> {
    let dir = std::env::args_os().nth(1).expect("Zielordner");
    let dir = Path::new(&dir);
    std::fs::create_dir(dir)?;
    let mut study = Study::open(Path::new("Beispiel/Bauteile.kionovbp"))?;
    let source = Study::open(Path::new("Beispiel/Details12/Bozen.kionovbp"))?;
    ensure!(source.project.site.city == study.project.site.city);
    let mut csv = csv::Writer::from_writer(Vec::new());
    for h in &source.project.weather.hours {
        if h.middle().format("%Y").to_string() == "2022" {
            csv.serialize(h)?;
        }
    }
    let bytes = csv.into_inner()?;
    let name = "Bozen-ERA5-2022-UTC.csv";
    std::fs::write(dir.join(name), &bytes)?;
    study.project.weather = Weather::from_csv(name, &bytes)?;
    ensure!(study.project.weather.hours.len() == 8760);
    study.project.weather_site = study.project.weather_key();
    study.records.clear();
    study.preset()?;
    study.save(&dir.join("Haus-am-Hof.kionovbp"))?;
    report::export(&study, &dir.join("Bilanz"), study.lang)?;
    Ok(())
}
