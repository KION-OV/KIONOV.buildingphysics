//! Compare separate observations with current acoustic results. No sign-off.
use anyhow::{Context, Result, bail, ensure};
use kionov_buildingphysics::{
    store,
    study::{Method, Output, Study},
};
use serde::Deserialize;
use std::{collections::BTreeSet, fs::OpenOptions, io::Write, path::PathBuf};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    kind: String,
    source: String,
    setup: String,
    project_sha256: String,
    case: String,
    zone: String,
    hz: i32,
    quantity: String,
    unit: String,
    value: f64,
    uncertainty: f64,
}
fn main() -> Result<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    ensure!(
        args.len() == 3,
        "Projekt.kionovbp Messungen.csv Vergleich.csv"
    );
    let input = store::file_hash(&args[0])?;
    let study = Study::open(&args[0])?;
    ensure!(store::file_hash(&args[0])? == input, "Projekt geändert");
    let raw = store::read(&args[1], 16)?;
    let digest = store::hash(&raw);
    let mut data = csv::Reader::from_reader(raw.as_slice());
    let mut result = csv::Writer::from_writer(Vec::new());
    result.write_record([
        "kind",
        "source",
        "setup",
        "project_sha256",
        "observations_sha256",
        "case",
        "zone",
        "hz",
        "quantity",
        "unit",
        "observed",
        "uncertainty",
        "model",
        "model_minus_observed",
        "approved",
    ])?;
    let mut seen = BTreeSet::new();
    for record in data.deserialize::<Row>() {
        let r = record?;
        ensure!(
            r.project_sha256 == input && !r.source.trim().is_empty() && !r.setup.trim().is_empty(),
            "Projektbezug, Messanordnung oder Quelle fehlt"
        );
        ensure!(
            matches!(r.kind.as_str(), "synthetic" | "measurement")
                && r.value.is_finite()
                && r.uncertainty.is_finite()
                && r.uncertainty >= 0.,
            "Ungültige Eingabe"
        );
        ensure!(
            !study.project.sample || r.kind == "synthetic",
            "Beispielprojekt nur für synthetische Tests"
        );
        ensure!(
            seen.insert((
                r.source.clone(),
                r.setup.clone(),
                r.case.clone(),
                r.zone.clone(),
                r.hz,
                r.quantity.clone()
            )),
            "Doppelter Messpunkt"
        );
        let mut cases = study
            .project
            .cases
            .iter()
            .enumerate()
            .filter(|(_, c)| c.name == r.case);
        let (ci, c) = cases.next().context("Variante")?;
        ensure!(cases.next().is_none(), "Variante mehrdeutig");
        let z = c
            .model
            .zones
            .iter()
            .position(|v| v.id == r.zone)
            .context("Raum-ID")?;
        let Output::Sound(sound) = &study
            .active(Method::Sound, ci, z)
            .context("Aktueller Rechenlauf fehlt")?
            .result
        else {
            bail!("Akustik")
        };
        let b = sound
            .bands
            .iter()
            .find(|b| b.hz == r.hz)
            .context("Oktavband")?;
        let val = match r.quantity.as_str() {
            "T30" => b.rt,
            "D" => b.air,
            "L_impact" => b.impact,
            "L_plant" => b.plant,
            "L_air" => b.plant_air,
            "L_solid" => b.plant_solid,
            "L_indoor" => b.outdoor,
            "R_glass" => b.glass,
            "R_facade" => b.composite,
            _ => bail!("Unbekannte Größe"),
        }
        .context("Rechenwert fehlt")?;
        ensure!(
            if r.quantity == "T30" {
                r.unit == "s" && r.value > 0.
            } else {
                r.unit == "dB"
            },
            "Einheit oder Wertebereich"
        );
        let safe = |s: String| {
            if s.trim_start().starts_with(['=', '+', '-', '@']) {
                format!("'{s}")
            } else {
                s
            }
        };
        result.serialize((
            r.kind,
            safe(r.source),
            safe(r.setup),
            &input,
            &digest,
            safe(r.case),
            safe(r.zone),
            r.hz,
            r.quantity,
            r.unit,
            r.value,
            r.uncertainty,
            val,
            val - r.value,
            false,
        ))?;
    }
    ensure!(!seen.is_empty(), "Keine Messpunkte");
    let bytes = result.into_inner()?;
    let mut out = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&args[2])?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    println!("{} Vergleichswerte. Keine Freigabe.", seen.len());
    Ok(())
}
