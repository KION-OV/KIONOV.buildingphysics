//! User climate records. The selector for the name and the selector for
//! the weather data are separate. A match is required before calculation.
use super::*;
use services::{Form, Item, Kind::*};
pub const SHEET: &str = "Klimadaten-Dati climatici User";
pub const COUNT: u32 = 20;
const GROUPS: &[(&str, &str, &str, u32)] = &[
    ("Ort und Station", "Comune e stazione", "", 0),
    ("Temperatur und Wind", "Temperatura e vento", "", 0),
    ("Außentemperatur", "Temperatura esterna", "°C", 16),
    (
        "Strahlung horizontal",
        "Radiazione orizzontale",
        "MJ/m²",
        28,
    ),
    ("Strahlung Süd", "Radiazione sud", "MJ/m²", 40),
    ("Strahlung Südwest", "Radiazione sudovest", "MJ/m²", 52),
    ("Strahlung West", "Radiazione ovest", "MJ/m²", 64),
    ("Strahlung Nordwest", "Radiazione nordovest", "MJ/m²", 76),
    ("Strahlung Nord", "Radiazione nord", "MJ/m²", 88),
    ("Strahlung Nordost", "Radiazione nordest", "MJ/m²", 100),
    ("Strahlung Ost", "Radiazione est", "MJ/m²", 112),
    ("Strahlung Südost", "Radiazione sudest", "MJ/m²", 124),
    ("Dampfdruck", "Pressione del vapore", "Pa", 136),
    ("Heiztage", "Giorni di riscaldamento", "d", 181),
];
pub(super) const MONTHS: [(&str, &str); 12] = [
    ("Januar", "Gennaio"),
    ("Februar", "Febbraio"),
    ("März", "Marzo"),
    ("April", "Aprile"),
    ("Mai", "Maggio"),
    ("Juni", "Giugno"),
    ("Juli", "Luglio"),
    ("August", "Agosto"),
    ("September", "Settembre"),
    ("Oktober", "Ottobre"),
    ("November", "Novembre"),
    ("Dezember", "Dicembre"),
];
pub(super) fn groups(l: Lang) -> Vec<Form> {
    GROUPS
        .iter()
        .map(|(de, it, _, _)| Form {
            title: l.t(de, it).to_string(),
            items: vec![],
        })
        .collect()
}
pub(super) fn append(f: &mut Form, l: Lang, i: usize, n: u32) {
    let row = n + 5;
    let mut add = |col: &str, de: &str, it: &str, unit: &'static str, kind| {
        f.items.push(Item {
            sheet: SHEET,
            cell: format!("{col}{row}"),
            name: l.t(de, it).to_string(),
            unit,
            kind,
        });
    };
    match i {
        0 => {
            add("B", "Provinzkürzel", "Sigla provincia", "", Text);
            add("C", "Wetterstation", "Stazione meteo", "", Text);
            add("D", "Gemeinde", "Comune", "", Text);
            add("E", "Höhe der Wetterstation", "Quota stazione", "m", Number);
            add("F", "Höhe der Gemeinde", "Quota comune", "m", Number);
            add(
                "G",
                "Breitengrad der Station",
                "Latitudine stazione",
                "°",
                Number,
            );
            add(
                "H",
                "Breitenminuten der Station",
                "Latitudine stazione",
                "′",
                Positive,
            );
            add(
                "I",
                "Längengrad der Station",
                "Longitudine stazione",
                "°",
                Number,
            );
            add(
                "J",
                "Längenminuten der Station",
                "Longitudine stazione",
                "′",
                Positive,
            );
            add(
                "K",
                "Breitengrad des Orts",
                "Latitudine comune",
                "°",
                Number,
            );
            add(
                "L",
                "Breitenminuten des Orts",
                "Latitudine comune",
                "′",
                Positive,
            );
            add(
                "M",
                "Längengrad des Orts",
                "Longitudine comune",
                "°",
                Number,
            );
            add(
                "N",
                "Längenminuten des Orts",
                "Longitudine comune",
                "′",
                Positive,
            );
            add(
                "O",
                "Temperaturgradient",
                "Gradiente di temperatura",
                "K/m",
                Number,
            );
            add(
                "GK",
                "Heizgradtage der Station",
                "Gradi giorno stazione",
                "Kd",
                Positive,
            );
            add(
                "GL",
                "Heizgradtage des Orts",
                "Gradi giorno comune",
                "Kd",
                Positive,
            );
            add(
                "GM",
                "Maximum der Provinz",
                "Massimo della provincia",
                "Kd",
                Positive,
            );
        }
        1 => {
            add("ER", "Windzone", "Zona vento", "", Count);
            add(
                "ES",
                "Mittlere Windgeschwindigkeit",
                "Velocità media annua",
                "m/s",
                Positive,
            );
            add("ET", "Windrichtung", "Direzione del vento", "", Text);
            add("EU", "Auslegung Winter", "Progetto invernale", "°C", Number);
            add("EV", "Auslegung Sommer", "Progetto estivo", "°C", Number);
            add(
                "EW",
                "Temperaturamplitude im Sommer",
                "Escursione termica estiva",
                "K",
                Positive,
            );
            add(
                "EX",
                "Relative Feuchte im Sommer",
                "Umidità relativa estiva",
                "%",
                Percent,
            );
            add("EY", "Klimazonencode", "Codice zona climatica", "", Count);
        }
        _ => {
            let (_, _, unit, start) = GROUPS[i];
            for (j, (de, it)) in MONTHS.iter().enumerate() {
                let cell = Key {
                    sheet: 0,
                    row,
                    col: start + j as u32,
                }
                .address();
                let kind = match start {
                    16 => Number,
                    181 => Count,
                    _ => Positive,
                };
                f.items.push(Item {
                    sheet: SHEET,
                    cell,
                    name: l.t(de, it).to_string(),
                    unit,
                    kind,
                });
            }
        }
    }
}
pub fn items(l: Lang, n: u32) -> Vec<Item> {
    groups(l)
        .into_iter()
        .enumerate()
        .flat_map(|(i, mut form)| {
            append(&mut form, l, i, n);
            form.items
        })
        .collect()
}
fn validate(x: &Item, v: &Input) -> Result<()> {
    let key = x.id();
    let fail = || format!("Klimadaten prüfen / Dati climatici da verificare · {key}");
    match v {
        Input::Text(s) if x.kind == Text && !s.trim().is_empty() => v.check()?,
        Input::Number(n) if x.kind != Text => {
            x.parse(&n.to_string()).with_context(fail)?;
            let col = x.cell.trim_end_matches(|c: char| c.is_ascii_digit());
            let ok = match col {
                "G" | "K" => n.abs() <= 90.,
                "I" | "M" => n.abs() <= 180.,
                "H" | "J" | "L" | "N" => *n < 60.,
                "FY" | "GA" | "GC" | "GE" | "GF" | "GH" | "GJ" => *n <= 31.,
                "GB" | "GD" | "GG" | "GI" => *n <= 30.,
                "FZ" => *n <= 29.,
                _ => true,
            };
            ensure!(ok, "{}", fail());
        }
        _ => bail!("{}", fail()),
    }
    Ok(())
}
pub(super) fn check(t: &Template, fields: &Fields) -> Result<()> {
    let num = |s: &str| fields.get(&format!("{OBJECT}!{s}")).and_then(Input::number);
    let slot = num("I17").context("Klimastandort / Località · I17")?;
    ensure!(
        (1.0..=COUNT as f64).contains(&slot) && slot.fract() == 0. && num("I16") == Some(slot),
        "Eigene Klimadaten / Dati climatici utente · I16 = I17 · 1–{COUNT}"
    );
    let n = slot as u32;
    let get = |key: &str| -> Result<Input> {
        if let Some(value) = fields.get(key) {
            return Ok(value.clone());
        }
        let k = t.input(key)?;
        Input::from_value(t.book.stored(k))
    };
    ensure!(
        get(&format!("{SHEET}!A{}", n + 5))?.number() == Some(slot),
        "Stationsnummer / Numero stazione · {n}"
    );
    for x in items(Lang::De, n) {
        validate(&x, &get(&x.id())?)?;
    }
    Ok(())
}
