//! Separate synthetic studies for gable orientations, slabs or flat-roof designs.
#[path = "support/dach.rs"]
mod dach;
#[path = "support/planung.rs"]
mod planung;
#[path = "support/wohnen.rs"]
mod wohnen;
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics as bp;
use std::path::PathBuf;
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let source = PathBuf::from(args.next().context("Quelle / Origine")?);
    let dest = PathBuf::from(args.next().context("Neues Ziel / Nuovo file")?);
    let angle = args.next();
    if let Some(
        flag @ ("--wohnen" | "--entwurf" | "--planung" | "--einbau" | "--a11" | "--holzbau"
        | "--holzmenge" | "--sockelrand" | "--auflager"),
    ) = angle.as_deref().and_then(|s| s.to_str())
    {
        ensure!(
            !dest.exists() && args.next().is_none(),
            "Neues Ziel / Nuovo file"
        );
        let s = match flag {
            "--einbau" | "--a11" => planung::details(&source, flag == "--a11")?,
            "--sockelrand" => planung::flush_edge(&source)?,
            "--auflager" => planung::supports(&source)?,
            "--holzbau" => planung::timber(&source)?,
            "--holzmenge" => planung::timber_amounts(&source)?,
            "--planung" => planung::build(&source)?,
            _ => wohnen::build(&source, flag == "--entwurf")?,
        };
        return s.save(&dest);
    }
    if angle.as_deref() == Some(std::ffi::OsStr::new("--nur-decken")) {
        ensure!(
            !dest.exists() && args.next().is_none(),
            "Neues Ziel / Nuovo file"
        );
        let s = dach::slabs(&source)?;
        return s.save(&dest);
    }
    let pitch = angle
        .map(|s| s.to_string_lossy().parse::<f64>())
        .transpose()?
        .unwrap_or(35.);
    let aligned = match args.next() {
        Some(flag) if flag == "--abgestimmt" => true,
        Some(_) => anyhow::bail!("Option · --abgestimmt"),
        None => false,
    };
    ensure!(
        !dest.exists() && args.next().is_none(),
        "Neues Ziel / Nuovo file"
    );
    let study = if aligned {
        dach::build(&source, pitch, true)?
    } else {
        dach::gable(&source, pitch)?
    };
    study.save(&dest)
}
