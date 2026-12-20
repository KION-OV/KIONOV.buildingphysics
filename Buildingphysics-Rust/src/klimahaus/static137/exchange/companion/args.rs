use super::*;
use std::ffi::OsString;

const USAGE: &str = "--kh-compare-exports Erste.xlsx Zweite.xlsx Ordner | --kh-check-import-source Export.xlsx Ordner | --kh-prepare-xlsx Original.xlsm Export.xlsx Ordner | --kh-recalculate-xlsx Export.xlsx Begleitdatei.json Ordner | --kh-match-xlsx Studie.kionovbp Export.xlsx Begleitdatei.json Ordner | --kh-check-paired-import Export.xlsx Begleitdatei.json Import.xlsm Ordner [--kh-template Vorlage.xlsm] [--de | --it]";
struct Command {
    source: Option<Source>,
    study: Option<PathBuf>,
    imported: Option<PathBuf>,
    second: Option<PathBuf>,
    xlsx: PathBuf,
    directory: PathBuf,
    template: Option<PathBuf>,
    lang: Lang,
}
fn path(args: &mut impl Iterator<Item = OsString>) -> Result<PathBuf> {
    let s = args.next().context(USAGE)?;
    ensure!(
        !s.is_empty() && !s.to_string_lossy().starts_with("--"),
        "{USAGE}"
    );
    Ok(s.into())
}
fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Command> {
    let mut study = None;
    let mut imported = None;
    let mut second = None;
    let (xlsx, source) = match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("--kh-check-import-source") => (path(&mut args)?, None),
        Some("--kh-compare-exports") => {
            let first = path(&mut args)?;
            second = Some(path(&mut args)?);
            (first, None)
        }
        Some("--kh-prepare-xlsx") => {
            let file = path(&mut args)?;
            (path(&mut args)?, Some(Source::Prepare(file)))
        }
        Some("--kh-check-paired-import") => {
            let xlsx = path(&mut args)?;
            let companion = path(&mut args)?;
            imported = Some(path(&mut args)?);
            (xlsx, Some(Source::Recalculate(companion)))
        }
        Some("--kh-match-xlsx") => {
            study = Some(path(&mut args)?);
            (
                path(&mut args)?,
                Some(Source::Recalculate(path(&mut args)?)),
            )
        }
        Some("--kh-recalculate-xlsx") => (
            path(&mut args)?,
            Some(Source::Recalculate(path(&mut args)?)),
        ),
        _ => bail!("{USAGE}"),
    };
    let directory = path(&mut args)?;
    let mut lang = None;
    let mut template = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--kh-template") if template.is_none() => template = Some(path(&mut args)?),
            Some("--de") if lang.is_none() => lang = Some(Lang::De),
            Some("--it") if lang.is_none() => lang = Some(Lang::It),
            _ => bail!("{USAGE}"),
        }
    }
    Ok(Command {
        xlsx,
        source,
        study,
        imported,
        second,
        directory,
        template,
        lang: lang.unwrap_or(Lang::De),
    })
}

pub fn batch(args: impl Iterator<Item = OsString>) -> Result<()> {
    let command = parse(args)?;
    let l = command.lang;
    ensure!(
        !command.directory.try_exists()?,
        "Neuer Ordner / Nuova cartella"
    );
    let message = std::thread::Builder::new()
        .name("XLSX".into())
        .stack_size(96 * 1024 * 1024)
        .spawn(move || -> Result<String> {
            let t = Template::load(command.template.as_deref())?;
            if let Some(second) = command.second {
                let r = reexport::check(&t, &command.xlsx, &second, None, &command.directory, l)?;
                return Ok(format!("{}\n{}", r.summary(l), r.scope(l)));
            }
            let Some(source) = command.source else {
                let report = route::check(&t, &command.xlsx)?;
                report.write(&command.directory, l)?;
                return Ok(format!("{}\n{}", report.summary(l), report.guide(l)));
            };
            if let Some(imported) = command.imported {
                let Source::Recalculate(c) = source else {
                    bail!("{USAGE}")
                };
                let r = returned::check(
                    &t,
                    &command.xlsx,
                    &c,
                    &imported,
                    None,
                    &command.directory,
                    l,
                )?;
                Ok(format!("{}\n{}\n{}", r.status(l), r.summary(l), r.scope(l)))
            } else if let Some(study) = command.study {
                let Source::Recalculate(c) = source else {
                    bail!("{USAGE}")
                };
                let r =
                    matching::check(&t, &study, &command.xlsx, &c, None, &command.directory, l)?;
                Ok(format!("{}\n{}\n{}", r.status(l), r.summary(l), r.scope(l)))
            } else {
                let report = run(&t, &command.xlsx, &source, &command.directory, l)?;
                Ok(format!("{} · {}", report.summary(l), report.scope(l)))
            }
        })?
        .join()
        .map_err(|_| anyhow::anyhow!("Berechnung / Calcolo"))??;
    println!("{message}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> impl Iterator<Item = OsString> + '_ {
        s.split_whitespace().map(OsString::from)
    }
    #[test]
    fn separate_exports_require_two_paths_and_a_new_folder() {
        let c = parse(args("--kh-compare-exports A.xlsx B.xlsx dir --de")).unwrap();
        assert_eq!(c.xlsx, Path::new("A.xlsx"));
        assert_eq!(c.second.as_deref(), Some(Path::new("B.xlsx")));
        assert!(c.source.is_none() && c.imported.is_none() && c.study.is_none());
        for cmd in [
            "--kh-compare-exports A.xlsx dir",
            "--kh-compare-exports A.xlsx B.xlsx C.xlsx dir",
            "--kh-compare-exports A.xlsx B.xlsx dir --save",
            "--kh-compare-exports A.xlsx B.xlsx dir --de --it",
        ] {
            assert!(parse(args(cmd)).is_err());
        }
    }

    #[test]
    fn preflight_reads_only_the_source() {
        let c = parse(args("--kh-check-import-source A.xlsx dir --it")).unwrap();
        assert_eq!(c.xlsx, Path::new("A.xlsx"));
        assert!(c.source.is_none() && c.imported.is_none() && c.study.is_none());
        for cmd in [
            "--kh-check-import-source",
            "--kh-check-import-source A.xlsx",
            "--kh-check-import-source A.xlsx A.xlsm dir",
            "--kh-check-import-source A.xlsx dir --save",
        ] {
            assert!(parse(args(cmd)).is_err());
        }
    }

    #[test]
    fn only_a_detached_exchange_and_one_target_are_valid() {
        let a = parse(args(
            "--kh-prepare-xlsx A.xlsm A.xlsx dir --kh-template t.xlsm --de",
        ))
        .unwrap();
        assert_eq!(a.xlsx, Path::new("A.xlsx"));
        assert!(matches!(a.source,Some(Source::Prepare(p)) if p==Path::new("A.xlsm")));
        let study = parse(args(
            "--kh-match-xlsx Haus.kionovbp A.xlsx data.json out --kh-template t.xlsm --de",
        ))
        .unwrap();
        assert_eq!(study.study.as_deref(), Some(Path::new("Haus.kionovbp")));
        assert!(matches!(study.source,Some(Source::Recalculate(p)) if p==Path::new("data.json")));
        for arg in [
            "--kh-match-xlsx A.xlsx data.json out",
            "--kh-match-xlsx s.kionovbp e.xlsx j.json out --save a",
            "--kh-match-xlsx s.kionovbp e.xlsx j.json out --it --de",
        ] {
            assert!(parse(args(arg)).is_err());
        }
        let cmd = "--kh-check-paired-import A.xlsx data.json returned.xlsm out";
        let a = parse(args(cmd)).unwrap();
        assert_eq!(a.imported.as_deref(), Some(Path::new("returned.xlsm")));
        assert!(a.study.is_none());
        assert_eq!(a.xlsx, Path::new("A.xlsx"));
        assert!(matches!(a.source, Some(Source::Recalculate(p))if p==Path::new("data.json")));
        for arg in [
            "--de --it",
            "--study p.kionovbp",
            "x.xlsm",
            "--kh-template --it",
            "--save",
            "--kh-prepare-xlsx",
        ] {
            assert!(parse(args(&format!("{cmd} {arg}"))).is_err());
        }
        assert!(parse(args("--kh-check-paired-import A.xlsx data.json out")).is_err());
        let cmd = "--kh-recalculate-xlsx A.xlsx data.json out --it";
        let b = parse(args(cmd)).unwrap();
        assert!(matches!(b.lang, Lang::It));
        assert!(matches!(b.source,Some(Source::Recalculate(p)) if p==Path::new("data.json")));
        for arg in [
            "--save doc",
            "--kh-prepare-xlsx",
            "--de",
            "study.kionovbp",
            "--kh-template a --kh-template b",
            "--kh-template --it",
        ] {
            assert!(parse(args(&format!("{cmd} {arg}"))).is_err());
        }
        assert!(parse(args("--kh-prepare-xlsx A.xlsm A.xlsx --de")).is_err());
    }
}
