//! Test a roof extension without changing an input file or carrying forward
//! an Excel comparison that belongs to the original array.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::{
    klimahaus::static137::{self as kh, solar::Kind},
    study::Study,
};
use std::path::PathBuf;

fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let source = PathBuf::from(args.next().context("Haus-Nature.kionovbp")?);
    let dest = PathBuf::from(args.next().context("Ziel.kionovbp")?);
    let nature = match args.next().as_deref().and_then(|v| v.to_str()) {
        Some("--nature") => true,
        Some("--art4") => false,
        _ => anyhow::bail!("--nature / --art4"),
    };
    ensure!(
        args.next().is_none() && !dest.try_exists()?,
        "Neues Ziel wählen"
    );
    let mut study = Study::open(&source)?;
    let p = &study.project;
    ensure!(
        p.sample && p.uid == "DEMO-HUELLE-6" && p.cases.len() == 2,
        "Haus am Hof"
    );
    let t = kh::Template::load(None)?;
    let mut changed = vec![];
    for c in &p.cases {
        let mut cfg = kh::Settings::for_case(p, c);
        let run = kh::calculate(&t, p, c, &cfg, false)?;
        if let Some(link) = &cfg.reference {
            ensure!(link.verify(&t, &run)?.matches(), "Referenz prüfen");
        }
        let b = run.result.review.solar.as_ref().context("PV")?;
        let limit = b
            .limits
            .iter()
            .position(|v| v.nature == nature)
            .context("Ziel")?;
        let index = cfg
            .solar
            .arrays
            .iter()
            .position(|v| v.kind == Kind::Pv)
            .context("PV")?;
        let add = b
            .extend(&cfg.solar, limit, index, true)
            .with_context(|| c.name.clone())?;
        let target = if nature { "Zubau" } else { "Artikel4" };
        cfg.fields.insert(
            format!("{}!E13", kh::GENERAL),
            kh::Input::Text(format!("KIONOV Hof {target} Solar {}", c.name)),
        );
        cfg.solar = add.survey;
        cfg.reference = None;
        cfg.notes.push_str(
            " PV-Entwurf. Montage und Kosten offen. / Bozza FV. Montaggio e costi da verificare.",
        );
        let next = kh::calculate(&t, p, c, &cfg, false)?;
        let result = next.result.review.solar.as_ref().context("PV")?;
        ensure!(
            result.verified()
                && !result.confirmed
                && result
                    .limits
                    .iter()
                    .any(|a| a.nature == nature && a.outcome == kh::review::Outcome::Met),
            "Ziel nicht erreicht"
        );
        println!(
            "{}  +{}  rotated {}  {:.6} / {:.6} kWp",
            c.name, add.added, add.turned, add.kw, add.required
        );
        changed.push(cfg);
    }
    for (c, cfg) in study.project.cases.iter_mut().zip(changed) {
        c.kh_static = Some(cfg);
    }
    study.save(&dest)
}
fn main() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(run)?
        .join()
        .map_err(|_| anyhow::anyhow!("Solar"))?
}
