//! Controlled sensitivity check on the two synthetic cases, in memory only.
//! Shift dry-bulb temperatures to the monthly static means. Do not adjust
//! radiation, humidity, profiles, or any building parameters for this first run.
//! Then test ventilation and shading in separate copies, in the stated order.
use anyhow::{Context, Result, ensure};
use chrono::Datelike;
use kionov_buildingphysics::{
    engine::{Cancel, energy},
    klimahaus::static137::{
        self as kh,
        methods::{self, months::Basis},
    },
    study::Study,
    weather::Weather,
};
use std::path::Path;

fn compare(file: &Path, t: &kh::Template) -> Result<()> {
    let study = Study::open(file)?;
    let p = &study.project;
    ensure!(
        p.sample && p.uid == "DEMO-HUELLE-6" && p.cases.len() == 2,
        "Haus am Hof"
    );
    let case_name = file.file_stem().context("Datei")?.to_string_lossy();
    for (i, c) in p.cases.iter().enumerate() {
        let cfg = kh::Settings::for_case(p, c);
        let run = kh::calculate(t, p, c, &cfg, false)?;
        let check = cfg
            .reference
            .as_ref()
            .context("XLSM-Abgleich fehlt")?
            .verify(t, &run)?;
        ensure!(check.matches(), "Vergleichsmappe prüfen");
        let profile = methods::months::profile(&study, i, &run.result, Some(&check), false);
        ensure!(
            profile.basis == Some(Basis::Excel),
            "Stundenjahr und Standort prüfen"
        );
        let mut shifts = [0.; 12];
        for (k, m) in profile.lines.iter().enumerate() {
            let climate = m.static_temperature.context("Außentemperatur Statik")?;
            ensure!(
                check.results.iter().any(|q| q.id
                    == format!("climate-month-{}-temperature", k + 1)
                    && q.equal
                    && q.reference
                        .number()
                        .is_some_and(|x| (x - climate).abs() < 1e-6)),
                "Klimaabgleich"
            );
            shifts[k] = climate - m.weather_temperature.context("Wetterjahr")?;
        }
        let mut csv = csv::Writer::from_writer(Vec::new());
        for mut h in p.weather.hours.iter().copied() {
            h.t += shifts[h.middle().month0() as usize];
            csv.serialize(h)?;
        }
        let mut aligned = p.clone();
        aligned.weather = Weather::from_csv("Temperaturtest.csv", &csv.into_inner()?)?;
        aligned.weather_site = aligned.weather_key();
        let mut sums = [0.; 12];
        for (a, b) in p.weather.hours.iter().zip(&aligned.weather.hours) {
            ensure!(
                a.time == b.time
                    && a.ghi == b.ghi
                    && a.dhi == b.dhi
                    && a.dni == b.dni
                    && a.rh == b.rh
                    && a.wind == b.wind
            );
            sums[b.middle().month0() as usize] += b.t;
        }
        for (m, sum) in profile.lines.iter().zip(sums) {
            ensure!(
                (sum / f64::from(m.hours.unwrap()) - m.static_temperature.unwrap()).abs() < 1e-8,
                "Monatsmittel"
            );
        }
        let before = energy::calculate(p, c, &Cancel::default())?;
        let after = energy::calculate(&aligned, &aligned.cases[i], &Cancel::default())?;
        let recorded = methods::hourly(&study, i).context("Messzeitraum")?;
        ensure!(
            (before.heat - recorded.heat).abs() < 1e-5
                && (before.cool - recorded.cool).abs() < 1e-5,
            "Stundenrechnung erneuern"
        );
        ensure!(
            c.per_zone.is_empty(),
            "Einheitliches Beispielsprofil erforderlich"
        );
        let volume = c.model.zones.iter().map(|z| z.volume).sum::<f64>();
        ensure!(
            volume > 0. && c.usage.recovery == 0.,
            "Profil für Luftwechsel prüfen"
        );
        let hv = 0.335 * volume * c.usage.air_change;
        let mut no_night = aligned.cases[i].clone();
        no_night.usage.night_air = 0.;
        let steady = energy::calculate(&aligned, &no_night, &Cancel::default())?;
        for (k, metric) in methods::rows(&run.result, Some(&check), Some(recorded))
            .iter()
            .enumerate()
        {
            let reference = metric.excel.context("Jahresbedarf")?;
            let actual = metric.hourly.unwrap();
            let adjusted = [after.heat, after.cool][k];
            // For a sensitivity test only. Convert the *season-specific*
            // ventilation coefficient to an equivalent constant conductance.
            // These are two separate runs and never a combined design profile.
            let code = ["hv_heat", "hv_cool"][k];
            let conductance = run.result.num(code).context("Lüftungswärmeverlust")?;
            ensure!(check.results.iter().any(|q| q.id == code && q.equal));
            let mut probe = no_night.clone();
            probe.usage.air_change = conductance / (0.335 * volume);
            let ventilation = energy::calculate(&aligned, &probe, &Cancel::default())?;
            probe.usage.shade = 0.;
            let sun = energy::calculate(&aligned, &probe, &Cancel::default())?;
            let load = |e: &energy::Energy| if k == 0 { e.heat } else { e.cool };
            println!(
                "{case_name};{};{};{reference:.6};{actual:.6};{adjusted:.6};{:.6};{:.6};{:.6};{hv:.6};{conductance:.6};{:.6};{:.6};{:.6}",
                c.name,
                metric.id,
                actual - reference,
                adjusted - actual,
                adjusted - reference,
                load(&steady),
                load(&ventilation),
                load(&sun)
            );
        }
    }
    Ok(())
}
fn run() -> Result<()> {
    let t = kh::Template::load(None)?;
    let mut args = std::env::args_os().skip(1).peekable();
    ensure!(args.peek().is_some(), "Haus-am-Hof.kionovbp");
    println!(
        "Beispiel;Variante;Bedarf;Excel_kWh;Stunden_kWh;Temperaturtest_kWh;Stunden_minus_Excel;Test_minus_Stunden;Test_minus_Excel;Hv_Grund_W_K;Hv_Saison_W_K;ohne_Nacht_kWh;mit_Hv_kWh;ohne_Verschattung_kWh"
    );
    for path in args {
        compare(Path::new(&path), &t)?;
    }
    Ok(())
}
fn main() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(run)?
        .join()
        .map_err(|_| anyhow::anyhow!("Temperaturtest"))?
}
