//! Open a detached comparison or a local calculation. No document is
//! attached to the study. Commands that write to a project stay separate.
use super::{Lang, PathBuf, Result, Study, ensure};
use crate::klimahaus::static137::exchange::imported::reconcile::Files;
use std::ffi::OsString;

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Comparison,
    Two,
    Pair,
    Source,
    Exports,
}
impl Mode {
    pub fn from_flag(flag: &std::ffi::OsStr) -> Option<Self> {
        match flag.to_str()? {
            "--kh-open-roundtrip" => Some(Self::Comparison),
            "--kh-open-roundtrip-pair" => Some(Self::Two),
            "--kh-open-xlsx" => Some(Self::Pair),
            "--kh-open-import-source" => Some(Self::Source),
            "--kh-open-exports" => Some(Self::Exports),
            _ => None,
        }
    }
}

pub(crate) enum ReturnSources {
    Source(PathBuf),
    Exports { first: PathBuf, second: PathBuf },
    Comparison(Files),
    Two { a: Files, b: Files },
    Paired { export: PathBuf, companion: PathBuf },
}

pub(crate) struct ReturnView {
    pub files: ReturnSources,
    pub template: Option<PathBuf>,
}

struct Command {
    view: ReturnView,
    study: Option<PathBuf>,
    language: Option<Lang>,
    software: bool,
    capture: Option<PathBuf>,
}

fn read(args: &mut impl Iterator<Item = OsString>, extension: &str) -> Result<PathBuf> {
    let path = PathBuf::from(
        args.next()
            .ok_or_else(|| anyhow::anyhow!("Datei / File · .{extension}"))?,
    );
    let s = path.to_string_lossy();
    ensure!(
        !s.starts_with("--")
            && !s.starts_with("//")
            && !s.starts_with(r"\\")
            && !s.contains("://")
            && path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(extension)),
        "Lokale Datei / File locale · .{extension}"
    );
    Ok(path)
}

fn triple(args: &mut impl Iterator<Item = OsString>) -> Result<Files> {
    let f = Files {
        original: read(args, "xlsm")?,
        export: read(args, "xlsx")?,
        imported: read(args, "xlsm")?,
    };
    ensure!(
        f.original != f.imported,
        "Verschiedene Projektdateien wählen / Scegliere due file di progetto diversi"
    );
    Ok(f)
}

fn two(args: &mut std::iter::Peekable<impl Iterator<Item = OsString>>) -> Result<(Files, Files)> {
    let a = triple(args)?;
    let file = read(args, "xlsm")?;
    let b = if args.peek().is_some_and(|s| {
        std::path::Path::new(s)
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("xlsx"))
    }) {
        Files {
            original: file,
            export: read(args, "xlsx")?,
            imported: read(args, "xlsm")?,
        }
    } else {
        Files {
            imported: file,
            ..a.clone()
        }
    };
    ensure!(
        a.imported != b.imported
            && b.imported != b.original
            && a.original != b.imported
            && a.imported != b.original,
        "Zwei verschiedene Importe wählen / Scegliere due importazioni diverse"
    );
    Ok((a, b))
}

struct Batch {
    a: Files,
    b: Files,
    dir: PathBuf,
    template: Option<PathBuf>,
    lang: Lang,
}

fn parse_batch(args: impl Iterator<Item = OsString>) -> Result<Batch> {
    let mut args = args.peekable();
    let mut files = None;
    let mut template = None;
    let mut lang = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--kh-check-roundtrip-pair") if files.is_none() => {
                let (a, b) = two(&mut args)?;
                let dest = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("Zielordner / Cartella di destinazione"))?;
                let s = dest.to_string_lossy();
                ensure!(
                    !s.is_empty()
                        && !s.starts_with("--")
                        && !s.starts_with("//")
                        && !s.starts_with(r"\\")
                        && !s.contains("://"),
                    "Lokaler Zielordner / Cartella di destinazione locale"
                );
                files = Some((a, b, PathBuf::from(dest)));
            }
            Some("--kh-template") if template.is_none() => {
                template = Some(read(&mut args, "xlsm")?)
            }
            Some("--de") if lang.is_none() => lang = Some(Lang::De),
            Some("--it") if lang.is_none() => lang = Some(Lang::It),
            _ => anyhow::bail!(
                "--kh-check-roundtrip-pair XLSM XLSX XLSM [XLSM XLSX] XLSM Ordner/Cartella [--kh-template XLSM] [--de / --it]"
            ),
        }
    }
    let (a, b, dir) = files.ok_or_else(|| anyhow::anyhow!("--kh-check-roundtrip-pair"))?;
    Ok(Batch {
        a,
        b,
        dir,
        template,
        lang: lang.unwrap_or(Lang::De),
    })
}

pub(super) fn batch(args: impl Iterator<Item = OsString>) -> Result<()> {
    use crate::klimahaus::static137::{Template, exchange::imported::variants::Comparison};
    let cmd = parse_batch(args)?;
    ensure!(
        !cmd.dir.try_exists()? && std::fs::symlink_metadata(&cmd.dir).is_err(),
        "Neuen Ordner angeben / Indicare una nuova cartella"
    );
    let t = Template::load(cmd.template.as_deref())?;
    let pair = Comparison::read(&t, cmd.a, cmd.b)?;
    pair.write(&t, &cmd.dir, cmd.lang)?;
    println!("{}\n{}", pair.headline(cmd.lang), cmd.dir.display());
    Ok(())
}

fn parse(args: impl Iterator<Item = OsString>, mode: Mode) -> Result<Command> {
    let mut args = args.peekable();
    let files = if matches!(mode, Mode::Source) {
        ReturnSources::Source(read(&mut args, "xlsx")?)
    } else if matches!(mode, Mode::Exports) {
        let first = read(&mut args, "xlsx")?;
        let second = read(&mut args, "xlsx")?;
        ensure!(
            first != second,
            "Zwei Exporte wählen / Scegliere due esportazioni"
        );
        ReturnSources::Exports { first, second }
    } else if matches!(mode, Mode::Pair) {
        ReturnSources::Paired {
            export: read(&mut args, "xlsx")?,
            companion: read(&mut args, "json")?,
        }
    } else if matches!(mode, Mode::Two) {
        let (a, b) = two(&mut args)?;
        ReturnSources::Two { a, b }
    } else {
        ReturnSources::Comparison(triple(&mut args)?)
    };
    let mut command = Command {
        view: ReturnView {
            files,
            template: None,
        },
        study: None,
        language: None,
        software: false,
        capture: None,
    };
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--kh-template") if command.view.template.is_none() => {
                command.view.template = Some(read(&mut args, "xlsm")?)
            }
            Some("--study") if command.study.is_none() => {
                command.study = Some(read(&mut args, "kionovbp")?)
            }
            Some("--de") if command.language.is_none() => command.language = Some(Lang::De),
            Some("--it") if command.language.is_none() => command.language = Some(Lang::It),
            Some("--software") if !command.software => command.software = true,
            Some("--native-probe") if command.capture.is_none() => {
                command.capture = Some(read(&mut args, "png")?)
            }
            _ => anyhow::bail!(
                "--kh-open-roundtrip / --kh-open-roundtrip-pair / --kh-open-xlsx / --kh-open-import-source / --kh-open-exports · --kh-template / --study / --de / --it / --software / --native-probe"
            ),
        }
    }
    Ok(command)
}

pub(super) fn open(args: impl Iterator<Item = OsString>, mode: Mode) -> Result<()> {
    let command = parse(args, mode)?;
    if let Some(p) = &command.capture {
        ensure!(
            !p.try_exists()? && std::fs::symlink_metadata(p).is_err(),
            "Datei vorhanden / File esistente"
        );
    }
    let mut study = if let Some(f) = &command.study {
        Study::open(f)?
    } else {
        let mut sample = Study::sample();
        sample.preset()?;
        sample
    };
    if let Some(language) = command.language {
        study.lang = language;
    }
    super::native(
        study,
        command.study,
        command.capture,
        command.software,
        Some(command.view),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> impl Iterator<Item = OsString> + '_ {
        s.split_whitespace().map(OsString::from)
    }
    #[test]
    fn two_roundtrips_require_four_or_six_local_files_and_no_project_write() {
        let flag = std::ffi::OsStr::new("--kh-open-roundtrip-pair");
        let mode = Mode::from_flag(flag).unwrap();
        let c = parse(
            args("X.xlsm X.xlsx A.xlsm B.xlsm --it --study W.kionovbp"),
            mode,
        )
        .unwrap();
        let ReturnSources::Two { a, b } = c.view.files else {
            panic!("pair")
        };
        assert_eq!(a.original, b.original);
        assert_eq!(a.export, b.export);
        assert_eq!(b.imported, PathBuf::from("B.xlsm"));
        let c = parse(
            args("X.xlsm X.xlsx A.xlsm Y.xlsm Y.xlsx B.xlsm --kh-template T.xlsm"),
            mode,
        )
        .unwrap();
        let ReturnSources::Two { a, b } = c.view.files else {
            panic!("pair")
        };
        assert_ne!(a.original, b.original);
        assert_eq!(b.export, PathBuf::from("Y.xlsx"));
        for s in [
            "X.xlsm X.xlsx A.xlsm",
            "X.xlsm X.xlsx A.xlsm A.xlsm",
            "X.xlsm X.xlsx A.xlsm //host/B.xlsm",
            "X.xlsm X.xlsx A.xlsm X.xlsm",
            "X.xlsm X.xlsx A.xlsm B.xlsm --save file.kionovbp",
            "X.xlsm X.xlsx A.xlsm Y.xlsm Y.xlsx X.xlsm",
            "X.xlsm X.xlsx A.xlsm Y.xlsm Y.xlsx",
            "X.xlsm X.xlsx A.xlsm B.xlsm --kh-check-in-excel",
        ] {
            assert!(parse(args(s), mode).is_err(), "{s}");
        }
    }

    #[test]
    fn two_roundtrip_reports_require_one_local_destination() {
        let valid = "--kh-check-roundtrip-pair X.xlsm X.xlsx A.xlsm B.xlsm";
        assert!(parse_batch(args(&format!("--it {valid} out --kh-template T.xlsm"))).is_ok());
        for suffix in [
            "",
            " //host/f",
            " dir --save x",
            " dir --it --de",
            " dir --study w.kionovbp",
            " dir --kh-check-open-excel",
            " dir other",
            " dir --kh-template T.xlsm --kh-template U.xlsm",
        ] {
            assert!(
                parse_batch(args(&format!("{valid}{suffix}"))).is_err(),
                "{suffix}"
            );
        }
    }
    #[test]
    fn two_exports_are_bound_to_two_distinct_local_files() {
        let item = parse(
            args("a.xlsx b.xlsx --it --study Test.kionovbp"),
            Mode::Exports,
        )
        .unwrap();
        assert!(
            matches!(item.view.files,ReturnSources::Exports { first, second }
            if first==PathBuf::from("a.xlsx") && second==PathBuf::from("b.xlsx"))
        );
        for arg in [
            "a.xlsx",
            "a.xlsx a.xlsx",
            "a.xlsm b.xlsx",
            "a.xlsx https://example.invalid/b.xlsx",
            "a.xlsx b.xlsx --save c.kionovbp",
        ] {
            assert!(parse(args(arg), Mode::Exports).is_err());
        }
    }

    #[test]
    fn preflight_never_takes_an_excel_target_or_executes_an_import() {
        let c = parse(args("A.XLSX --it --kh-template V.xlsm"), Mode::Source).unwrap();
        assert!(
            matches!(c.view.files,ReturnSources::Source(path) if path==PathBuf::from("A.XLSX"))
        );
        for s in [
            "",
            "A.xlsm",
            "A.xlsx B.xlsm",
            "A.xlsx --kh-check-in-excel",
            "A.xlsx --kh-check-open-excel",
            "//host/A.xlsx",
            "A.xlsx --save x",
            "A.xlsx --de --it",
        ] {
            assert!(parse(args(s), Mode::Source).is_err());
        }
    }

    #[test]
    fn local_xlsx_has_its_own_entry_without_project_files() {
        let c = parse(
            args("Export.XLSX Daten.JSON --de --kh-template Muster.xlsm"),
            Mode::Pair,
        )
        .unwrap();
        let ReturnSources::Paired { export, companion } = c.view.files else {
            panic!("xlsx")
        };
        assert_eq!(export, PathBuf::from("Export.XLSX"));
        assert_eq!(companion, PathBuf::from("Daten.JSON"));
        assert!(c.study.is_none());
        for command in [
            "x.xlsm d.json",
            "x.xlsx d.xlsm",
            "d.json x.xlsx",
            "x.xlsx",
            "x.xlsx //host/f/d.json",
            r"x.xlsx \\host\f\d.json",
            "x.xlsx https://other.example/d.json",
            "x.xlsx d.json --de --it",
            "x.xlsx d.json --kh-create-return-copy",
            "x.xlsx d.json --save a.kionovbp",
            "x.xlsx d.json --kh-template a.xlsm --kh-template b.xlsm",
            "x.xlsx d.json --kh-check-in-excel",
            "x.xlsx d.json --kh-check-open-excel",
            "x.xlsx d.json a.xlsm",
        ] {
            assert!(parse(args(command), Mode::Pair).is_err(), "{command}");
        }
    }
    #[test]
    fn read_only_entry_keeps_the_three_roles_distinct() {
        let c = parse(
            args("Original.XLSM 17.XLSX Import.xlsm --study A.kionovbp --kh-template V.xlsm --it"),
            Mode::Comparison,
        )
        .unwrap();
        let ReturnSources::Comparison(f) = c.view.files else {
            panic!("comparison")
        };
        assert_eq!(f.original, PathBuf::from("Original.XLSM"));
        assert_eq!(f.export, PathBuf::from("17.XLSX"));
        assert_eq!(f.imported, PathBuf::from("Import.xlsm"));
        assert_eq!(c.study, Some(PathBuf::from("A.kionovbp")));
        assert!(matches!(c.language, Some(Lang::It)));
        assert_eq!(c.view.template, Some(PathBuf::from("V.xlsm")));
        for s in [
            "A.xlsm B.xlsx",
            "A.xlsm B.xlsx A.xlsm",
            "A.xlsm B.xlsm C.xlsx",
            "A.xlsm B.xlsx //host/C.xlsm",
            r"A.xlsm \\host\B.xlsx C.xlsm",
            "A.xlsm B.xlsx https://host/C.xlsm",
            "A.xlsm B.xlsx C.xlsm --save Out.kionovbp",
            "A.xlsm B.xlsx C.xlsm --kh-create-return-copy",
            "A.xlsm B.xlsx C.xlsm --de --it",
            "A.xlsm B.xlsx C.xlsm --native-probe C.xlsm",
            "A.xlsm B.xlsx C.xlsm --study C.xlsm",
            "A.xlsm B.xlsx C.xlsm --kh-template",
        ] {
            assert!(parse(args(s), Mode::Comparison).is_err(), "{s}");
        }
    }
}
