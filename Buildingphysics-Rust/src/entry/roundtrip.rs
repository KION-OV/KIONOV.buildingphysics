//! Open a detached comparison or a local calculation. No document is
//! attached to the study. Commands that write to a project stay separate.
use super::{Lang, PathBuf, Result, Study, ensure};
use crate::klimahaus::static137::exchange::imported::reconcile::Files;
use std::ffi::OsString;

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Comparison,
    Pair,
    Source,
    Exports,
}
impl Mode {
    pub fn from_flag(flag: &std::ffi::OsStr) -> Option<Self> {
        match flag.to_str()? {
            "--kh-open-roundtrip" => Some(Self::Comparison),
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

fn parse(mut args: impl Iterator<Item = OsString>, mode: Mode) -> Result<Command> {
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
    } else {
        let f = Files {
            original: read(&mut args, "xlsm")?,
            export: read(&mut args, "xlsx")?,
            imported: read(&mut args, "xlsm")?,
        };
        ensure!(
            f.original != f.imported,
            "Verschiedene Projektdateien wählen / Scegliere due file di progetto diversi"
        );
        ReturnSources::Comparison(f)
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
                "--kh-open-roundtrip / --kh-open-xlsx / --kh-open-import-source / --kh-open-exports · --kh-template / --study / --de / --it / --software / --native-probe"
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
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> impl Iterator<Item = OsString> + '_ {
        s.split_whitespace().map(OsString::from)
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
