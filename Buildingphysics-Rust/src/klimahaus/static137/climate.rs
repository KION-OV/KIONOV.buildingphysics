//! Yearly calculations using the station series installed with ProCasaClima.
use super::*;

/// Provenance only. The project contains neither a local path nor station data.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub station: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub source: Source,
    pub correction_m: f64,
}

const SHEET: &str = "Clima Provinz (h)";
const HOURS: usize = 8760;
const FIRST: u32 = 34;
const LOCATION: &str = "Klimastandort und Höhe prüfen / Verificare località e quota";
const MISMATCH: &str = "Klimadatei oder Station geändert / File climatico o stazione modificati";

pub(super) struct Series {
    profile: Profile,
    values: Vec<[f64; 2]>,
}

fn keys(book: &Book, hour: usize) -> Result<[Key; 2]> {
    let id = book.sheet_id(SHEET).context(SHEET)?;
    let row = FIRST + hour as u32;
    Ok([
        Key {
            sheet: id,
            row,
            col: 5,
        },
        Key {
            sheet: id,
            row,
            col: 6,
        },
    ])
}

fn filename(name: &str) -> Result<String> {
    ensure!(
        !name.is_empty()
            && name.len() <= 100
            && name.trim() == name
            && name
                .chars()
                .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\''))
            && !name.eq_ignore_ascii_case("User"),
        "{LOCATION}"
    );
    Ok(format!("clima_{name}.csv"))
}

fn read(t: &Template, station: &str) -> Result<Vec<u8>> {
    let name = filename(station)?;
    let dir = t.path.parent().context(TEMPLATE)?.join("clima");
    let file = dir.join(&name);
    let ok = std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir())
        && std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file());
    ensure!(
        ok,
        "Klimadatei prüfen / Verificare il file climatico · clima/{name}"
    );
    store::read(&file, 2).with_context(|| format!("clima/{name}"))
}

// The first column uses the day of a serial hour in the workbook's 1900
// calendar. It is an integrity check only. Never regroup or shift the rows.
fn month(hour: usize) -> usize {
    let day = hour / 24;
    1 + [31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335].partition_point(|&d| d <= day)
}

fn parse_row(line: &str, n: usize, delta: f64) -> Option<[f64; 2]> {
    let mut fields = line.split(';');
    if fields.next()?.parse::<usize>().ok()? != month(n)
        || fields.next()?.parse::<usize>().ok()? != n
    {
        return None;
    }
    let decimal = |s: &str| s.replace(',', ".").parse::<f64>().ok();
    let t = decimal(fields.next()?)?;
    let x = decimal(fields.next()?)?;
    // A few of the supplied records contain slightly negative values.
    // Preserve the actual literals used by Excel, including those signs.
    if !(-100.0..=100.0).contains(&t) || !(-0.01..=0.1).contains(&x) || fields.count() != 22 {
        return None;
    }
    Some([t - 0.0065 * delta, x])
}

fn parse(raw: &[u8], delta: f64) -> Result<Vec<[f64; 2]>> {
    let text = std::str::from_utf8(raw)?;
    let mut rows = Vec::with_capacity(HOURS);
    for (i, line) in text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .enumerate()
    {
        ensure!(i < HOURS, "8 760 h");
        rows.push(
            parse_row(line, i + 1, delta)
                .with_context(|| format!("Klimadatei · Zeile / File climatico · Riga {}", i + 1))?,
        );
    }
    ensure!(rows.len() == HOURS, "8 760 h");
    Ok(rows)
}

fn location(t: &Template, calc: &mut Calculation<'_>) -> Result<(String, f64)> {
    let mut get = |addr: &str| -> Result<Value> { Ok(calc.value(t.book.key(OBJECT, addr)?)) };
    let name = get("J17")?.to_string();
    let reference = get("F18")?.number().context(LOCATION)?;
    let offset = get("G18")?.number().context(LOCATION)?;
    ensure!((-9500.0..=9500.0).contains(&offset), "{LOCATION}");
    let station = get("AA37")?.to_string();
    let place = locality::resolve(t, calc, &name, Some(reference))
        .ok()
        .flatten()
        .context(LOCATION)?;
    // The national list references the capital's weather file. In both
    // regional lists, the height correction is just the entered G18.
    let correction = if let Some(idx) = place.province_index {
        let k = t
            .book
            .key("Klimadaten-dati clima Italiani", &format!("E{}", idx + 6))?;
        ensure!(
            !t.book.is_formula(k) && station == place.province,
            "{LOCATION}"
        );
        let altitude = t.book.stored(k).number().context(LOCATION)?;
        reference - altitude + offset
    } else {
        ensure!(
            match place.group {
                2 => matches!(station.as_str(), "Bolzano" | "Bozen"),
                3 => matches!(station.as_str(), "Tolmezzo" | "Udine" | "Trieste"),
                _ => false,
            },
            "{LOCATION}"
        );
        offset
    };
    ensure!(
        correction.is_finite() && correction.abs() <= 19000.,
        "{LOCATION}"
    );
    Ok((station, correction))
}

impl Series {
    fn load(t: &Template, calc: &mut Calculation<'_>, expected: Option<&Source>) -> Result<Self> {
        let (station, correction_m) = location(t, calc)?;
        let bytes = read(t, &station)?;
        let source = Source {
            station,
            sha256: store::hash(&bytes),
        };
        ensure!(expected.is_none_or(|s| *s == source), "{MISMATCH}");
        Ok(Self {
            profile: Profile {
                source,
                correction_m,
            },
            values: parse(&bytes, correction_m)?,
        })
    }

    fn apply(&self, t: &Template, calc: &mut Calculation<'_>) -> Result<()> {
        for (h, row) in self.values.iter().enumerate() {
            for (k, &v) in keys(&t.book, h)?.into_iter().zip(row) {
                ensure!(matches!(t.book.stored(k), Value::Number(_)), "{SHEET}");
                calc.set(k, Value::Number(v))?;
            }
        }
        Ok(())
    }
}

impl Profile {
    pub fn summary(&self, l: Lang) -> String {
        format!(
            "{} · {} · 8 760 h · {} {} m",
            l.t("Stationsdaten", "Dati della stazione"),
            self.source.station,
            l.t("Höhenkorrektur", "Correzione di quota"),
            l.num(self.correction_m, 2)
        )
    }

    /// Resolve from the selectors of the local blank template only.
    pub fn installed(t: &Template, fields: &Fields) -> Result<Self> {
        let mut calc = t.evaluate(fields)?;
        Ok(Series::load(t, &mut calc, None)?.profile)
    }
}

pub(super) fn apply(
    t: &Template,
    calc: &mut Calculation<'_>,
    source: Option<&Source>,
) -> Result<Option<Profile>> {
    let Some(source) = source else {
        return Ok(None);
    };
    let series = Series::load(t, calc, Some(source))?;
    series.apply(t, calc)?;
    Ok(Some(series.profile))
}

/// Bind all variants in a single explicit action. Never partially update a
/// study if any variant has an unresolved site or a missing file.
pub fn bind(study: &mut Study, t: &Template) -> Result<()> {
    let p = &study.project;
    let configs = p
        .cases
        .iter()
        .map(|case| -> Result<_> {
            let mut cfg = Settings::for_case(p, case);
            let inputs = plan(t, p, case, &cfg)?;
            let source = Profile::installed(t, &inputs.fields)
                .with_context(|| case.name.clone())?
                .source;
            cfg.weather = Some(source);
            Ok(cfg)
        })
        .collect::<Result<Vec<_>>>()?;
    for (case, cfg) in study.project.cases.iter_mut().zip(configs) {
        case.kh_static = Some(cfg);
    }
    Ok(())
}

/// Literal station values are not included in the comparison of formulas.
/// Count changed hours separately so even an unused hour cannot pass unnoticed.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Audit {
    pub profile: Option<Profile>,
    pub hours: usize,
    pub changed: usize,
    pub first_hour: Option<usize>,
}

impl Audit {
    pub fn matches(&self) -> bool {
        self.hours == HOURS && self.changed == 0 && self.first_hour.is_none()
    }

    pub fn first_difference(&self) -> Option<(usize, String)> {
        let hour = self.first_hour.filter(|h| (1..=HOURS).contains(h))?;
        let row = FIRST as usize + hour - 1;
        Some((hour, format!("E{row}:F{row}")))
    }

    pub fn detail(&self, l: Lang) -> String {
        let name = self
            .profile
            .as_ref()
            .map(|w| w.source.station.as_str())
            .unwrap_or_else(|| l.t("Vorlage", "Modello"));
        if self.matches() {
            return format!(
                "{} · {} · {}",
                l.t("Stundenklima", "Clima orario"),
                name,
                l.t("8.760 Stunden gleich", "8.760 ore uguali")
            );
        }
        let count = self.changed;
        let mut note = match l {
            Lang::De => format!("Stundenklima · {name} · {count} von 8.760 Stunden abweichend"),
            Lang::It => format!("Clima orario · {name} · {count} ore diverse su 8.760"),
        };
        if let Some((h, range)) = self.first_difference() {
            note.push_str(&format!(
                " · {} {h} · {range}",
                l.t("erste Abweichung in Stunde", "prima differenza all’ora")
            ));
        }
        note
    }
}

fn inspect(t: &Template, book: &Book, series: Option<&Series>) -> Result<Audit> {
    let mut result = Audit {
        profile: series.map(|s| s.profile.clone()),
        hours: HOURS,
        changed: 0,
        first_hour: None,
    };
    for h in 0..HOURS {
        let local = keys(&t.book, h)?;
        let other = keys(book, h)?;
        let same = (0..2).all(|j| {
            let expected = match series {
                None => t.book.stored(local[j]),
                Some(values) => Value::Number(values.values[h][j]),
            };
            let saved = book.stored(other[j]);
            !book.is_formula(other[j])
                && matches!((&expected, &saved), (Value::Number(_), Value::Number(_)))
                && expected.same(&saved, 1e-11, 1e-13)
        });
        if !same {
            result.changed += 1;
            result.first_hour.get_or_insert(h + 1);
        }
    }
    Ok(result)
}

/// Compare the selected series with the blank template using exactly the
/// hours installed into the local calculation. No external XLSM is read.
pub(super) fn apply_against_template(
    t: &Template,
    calc: &mut Calculation<'_>,
    source: &Source,
) -> Result<Audit> {
    let series = Series::load(t, calc, Some(source))?;
    let audit = inspect(t, &t.book, Some(&series))?;
    series.apply(t, calc)?;
    Ok(audit)
}

pub(super) fn check(t: &Template, run: &Run, book: &Book) -> Result<Option<Audit>> {
    compare_hours(t, &run.plan.fields, run.result.weather.as_ref(), book)
}

pub(super) fn compare_hours(
    t: &Template,
    fields: &Fields,
    weather: Option<&Profile>,
    book: &Book,
) -> Result<Option<Audit>> {
    let series = if let Some(p) = weather {
        let mut calc = t.evaluate(fields)?;
        let s = Series::load(t, &mut calc, Some(&p.source))?;
        ensure!(s.profile == *p, "{MISMATCH}");
        Some(s)
    } else {
        None
    };
    // Preserve the serialized form of earlier, unchanged template controls.
    returned(t, series.as_ref(), book)
}

/// With an external workbook, only accept the exact blank template series
/// or a complete match with the independently selected local station.
/// The values in the source workbook never feed the calculation.
fn verified(t: &Template, calc: &mut Calculation<'_>, book: &Book) -> Result<Option<Series>> {
    if inspect(t, book, None)?.matches() {
        return Ok(None);
    }
    let series = Series::load(t, calc, None)?;
    let audit = inspect(t, book, Some(&series))?;
    ensure!(
        audit.matches(),
        "Stundenwerte weichen ab / Dati orari diversi · {} / 8760 · {SHEET}!E{}:F{}",
        audit.changed,
        FIRST as usize + audit.first_hour.unwrap_or(1) - 1,
        FIRST as usize + audit.first_hour.unwrap_or(1) - 1,
    );
    Ok(Some(series))
}

pub(super) fn identify(
    t: &Template,
    calc: &mut Calculation<'_>,
    book: &Book,
) -> Result<Option<Profile>> {
    let Some(series) = verified(t, calc, book)? else {
        return Ok(None);
    };
    series.apply(t, calc)?;
    Ok(Some(series.profile))
}

/// Retain only the independently selected station. The original workbook
/// can then be released before loading the project returned by IMPORTA.
pub(super) fn original(t: &Template, book: &Book) -> Result<Option<Series>> {
    let mut calc = t.book.calculation();
    for key in t.book.inputs().filter(|k| t.allowed_input(*k)) {
        calc.copy_literal(book, key)?;
    }
    verified(t, &mut calc, book)
}

pub(super) fn returned(
    t: &Template,
    series: Option<&Series>,
    book: &Book,
) -> Result<Option<Audit>> {
    let audit = inspect(t, book, series)?;
    Ok((series.is_some() || !audit.matches()).then_some(audit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn station_format_preserves_every_serial_hour() -> Result<()> {
        let row = |n: usize| format!("{};{};-4,5;-0,0007{}\r\n", month(n), n, ";0".repeat(22));
        let body = (1..=HOURS).map(row).collect::<String>();
        let series = parse(body.as_bytes(), -100.)?;
        assert_eq!(series.len(), HOURS);
        assert_eq!(series[0], [-3.85, -0.0007]);
        assert_eq!(
            (month(743), month(744), month(1439), month(1440)),
            (1, 2, 2, 3)
        );
        assert_eq!(month(HOURS), 12);
        assert!(parse(body.trim_start_matches(&row(1)).as_bytes(), 0.).is_err());
        assert!(parse(body.trim_end_matches(&row(HOURS)).as_bytes(), 0.).is_err());
        assert!(parse(format!("{body}{}", row(HOURS)).as_bytes(), 0.).is_err());
        for v in [
            "2;1;-4,5;0",
            "1;2;-4,5;0",
            "1;1;NaN;0",
            "1;1;inf;0",
            "1;1;-4,5;NaN",
            "1;1;0;1",
            "1;1;12;=1",
        ] {
            assert!(parse_row(&format!("{}{}", v, ";0".repeat(22)), 1, 0.).is_none());
        }
        for v in [
            "", "..", "Bad/Path", "\\x", "User", "A:Test", "a\0b", " Milano", "A.csv",
        ] {
            assert!(filename(v).is_err());
        }
        assert_eq!(filename("L'Aquila")?, "clima_L'Aquila.csv");
        Ok(())
    }

    #[test]
    #[ignore = "Local 1.3.7 installation with the Italian weather files"]
    fn installed_files_and_station_selection() -> Result<()> {
        let t = Template::load(None)?;
        let mut count = 0;
        for i in 7..=116 {
            let k = t
                .book
                .key("Klimadaten-dati clima Italiani", &format!("D{i}"))?;
            let station = t.book.stored(k).to_string();
            let raw = read(&t, &station)?;
            ensure!(parse(&raw, 0.)?.len() == HOURS, "{station}");
            count += 1;
        }
        assert_eq!(count, 110);
        for (g, p, m, offset, expected, delta) in [
            (2, 0, 9, 0., "Bolzano", 0.),
            (2, 0, 1, 115.5, "Bolzano", 115.5),
            (3, 0, 4, 45.5, "Tolmezzo", 45.5),
            (3, 0, 57, 45.5, "Trieste", 45.5),
            (3, 0, 206, 0., "Udine", 0.),
            (1, 57, 1, 0., "Milano", -2.),
            (1, 85, 1, 0., "Roma", 652.),
            (1, 4, 3, -76.5, "Aosta", -38.5),
            (1, 99, 2, -76.5, "Trento", 382.5),
        ] {
            let mut cfg = Settings::default();
            cfg.station(g, p, m, Some(offset))?;
            let profile =
                Profile::installed(&t, &cfg.fields).with_context(|| format!("{g} {p} {m}"))?;
            assert_eq!(profile.correction_m, delta);
            assert!(
                profile.source.station == expected || (g == 2 && profile.source.station == "Bozen")
            );
        }
        let mut cfg = Settings::default();
        for (g, p, m, offset) in [(2, 0, 9, None), (4, 1, 1, Some(0.)), (2, 0, 117, Some(0.))] {
            cfg.station(g, p, m, offset)?;
            ensure!(Profile::installed(&t, &cfg.fields).is_err(), "{g}-{m}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "Local 1.3.7 station files and a matching recalculated Launcher workbook"]
    fn station_year_matches_the_registered_project() -> Result<()> {
        let t = Template::load(None)?;
        let study = Study::open(Path::new(&std::env::var("KIONOV_KH_REFERENCE")?))?;
        let source = PathBuf::from(std::env::var("KIONOV_KH_STATION_WORKBOOK")?);
        let variant = std::env::var("KIONOV_KH_STATION_VARIANT")?;
        let p = &study.project;
        ensure!(p.sample, "Beispiel / Esempio");
        let c = p
            .cases
            .iter()
            .find(|c| c.name == variant)
            .context("Variante")?;
        let mut cfg = Settings::for_case(p, c);
        let draft = plan(&t, p, c, &cfg)?;
        cfg.weather = Some(Profile::installed(&t, &draft.fields)?.source);
        ensure!(t.input("Clima Provinz (h)!E34").is_err(), "E34");
        let mut tampered = cfg.clone();
        tampered.weather.as_mut().unwrap().sha256 = "0".repeat(64);
        ensure!(calculate(&t, p, c, &tampered, false).is_err(), "SHA-256");
        let run = calculate(&t, p, c, &cfg, true)?;
        let proof = compare(&t, &run, &source)?;
        let audit = proof.cells.as_ref().context("Vergleich / Confronto")?;
        eprintln!(
            "{} · {} / {} · {} / {}",
            variant,
            proof.deviations,
            proof.results.len(),
            audit.total.changed,
            audit.total.evaluated
        );
        ensure!(
            proof.weather.as_ref().is_some_and(Audit::matches),
            "8 760 h"
        );
        ensure!(proof.matches(), "Jahresvergleich / Confronto annuale");
        let workbook = workbook::calculate(&t, &source)?;
        ensure!(
            workbook.weather == run.result.weather && workbook.matches_cache(),
            "XLSM"
        );
        Ok(())
    }
}
