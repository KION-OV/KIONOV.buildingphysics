use super::*;
use chrono::NaiveDate;

// Table 19 uses the nominal useful output in kW and base-10 logarithms.
// At exactly the date left uncovered in the air-heater row no interval is inferred.
fn minimum(kind: Kind, date: NaiveDate, rated: f64) -> Option<f64> {
    if rated <= 0. || !rated.is_finite() {
        return None;
    }
    let log = rated.min(400.).log10();
    let start = NaiveDate::from_ymd_opt(1993, 10, 29)?;
    let era = NaiveDate::from_ymd_opt(1998, 1, 1)?;
    let recent = NaiveDate::from_ymd_opt(2005, 10, 8)?;
    Some(if kind == Kind::AirHeater {
        if date == start {
            return None;
        }
        (if date < start { 77. } else { 80. }) + 2. * log
    } else if date < start {
        82. + 2. * log
    } else if date < era {
        84. + 2. * log
    } else if date < recent {
        match kind {
            Kind::Low => 87.5 + 1.5 * log,
            Kind::GasCondensing => 91. + log,
            Kind::Standard => 84. + 2. * log,
            _ => return None,
        }
    } else if kind == Kind::GasCondensing {
        89. + 2. * log
    } else {
        87. + 2. * log
    })
}

pub(super) fn existing(d: &mut Reading, q: &Choice) {
    let h = "7.1.1 · T19";
    let mut min = q
        .date()
        .zip(d.rated)
        .and_then(|(date, p)| minimum(d.kind, date, p));
    if d.kind == Kind::Standard
        && q.low_temp.is_none()
        && !extra(&d.id)
        && q.date().is_some_and(|date| {
            (1998, 1, 1) <= (date.year(), date.month(), date.day())
                && (date.year(), date.month(), date.day()) < (2005, 10, 8)
        })
    {
        min = None;
    }
    if min.is_none() {
        d.note(
            "combustion",
            h,
            "Einbau, Bauart und Nennleistung für den Grenzwert klären",
            "Verificare data, tipo e potenza per il limite",
            format!("{} · {} kW", q.installed, val(d.rated)),
            Some(if q.date().is_some() && d.rated.is_some() {
                Outcome::Review
            } else {
                Outcome::Missing
            }),
        );
    } else {
        d.limit(
            "combustion",
            h,
            "Gemessener Verbrennungswirkungsgrad",
            "Rendimento di combustione misurato",
            q.combustion,
            ">",
            min,
            "%",
            true,
        );
    }
}
pub(super) fn boiler(d: &mut Reading, q: &Choice) {
    let h = "7.1.2 · T21";
    let high = d.supply.map(|v| v >= 45.).or(q.high);
    let log = d.rated.filter(|p| *p > 0.).map(|p| p.min(400.).log10());
    d.require(
        "condensing",
        h,
        "Brennwertgerät",
        "Generatore a condensazione",
        Some(matches!(d.kind, Kind::Condensing | Kind::GasCondensing)),
    );
    let test = if d.dhw == Some(true) || high == Some(true) {
        "80/60 °C"
    } else if high == Some(false) && d.dhw == Some(false) {
        "50/30 °C"
    } else {
        "?"
    };
    d.limit(
        "full",
        h,
        &format!("Wirkungsgrad bei Nennleistung · {test}"),
        &format!("Rendimento a potenza nominale · {test}"),
        q.full,
        ">",
        log.map(|v| 93. + 2. * v),
        "%",
        true,
    );
    d.limit(
        "part",
        h,
        &format!("Wirkungsgrad bei 30 % · {test}"),
        &format!("Rendimento al 30 % · {test}"),
        q.part,
        ">",
        log.map(|v| 88. + 3. * v),
        "%",
        true,
    );
    if test == "?" {
        d.note(
            "test",
            h,
            "Prüftemperaturen klären",
            "Precisare le temperature di prova",
            "–".into(),
            Some(Outcome::Missing),
        );
    }
    let control = if d.mono == Some(true) {
        Some(false)
    } else {
        q.modulating
    };
    d.require(
        "control",
        h,
        "Mehrstufige modulierende Luft- und Gasregelung",
        "Regolazione modulante multistadio aria e gas",
        control,
    );
    d.require(
        "shutter",
        h,
        "Verbrennungsluftabschluss bei Stillstand",
        "Chiusura dell’aria comburente allo spegnimento",
        d.shutter,
    );
    if d.id != "K-W" {
        d.limit(
            "return",
            h,
            "Rücklauftemperatur Heizung",
            "Temperatura di ritorno riscaldamento",
            d.back,
            "≤",
            high.map(|v| if v { 45. } else { 35. }),
            "°C",
            false,
        );
    }
}
pub(super) fn biomass(d: &mut Reading, q: &Choice, new: bool, repair: bool) {
    if !new && !repair {
        return;
    }
    let h = if new { "6.1 · T13" } else { "7.1.2 · T22" };
    let stove = d.kind == Kind::Stove;
    let limit = if stove {
        Some(85.)
    } else {
        d.rated
            .filter(|p| *p > 0.)
            .map(|p| if p <= 500. { 87. + p.log10() } else { 89. })
    };
    d.limit(
        "full",
        h,
        "Nutzungsgrad Biomasse",
        "Rendimento utile a biomassa",
        q.full,
        "≥",
        limit,
        "%",
        true,
    );
    d.require(
        "control",
        h,
        "Leistungsregelung",
        "Regolazione della potenza",
        q.modulating,
    );
    d.require("fan", h, "Ventilator", "Ventilatore", q.fan);
    d.require(
        "buffer",
        h,
        "Pufferspeicher vorhanden",
        "Accumulo inerziale presente",
        q.buffer.map(|v| v > 0.),
    );
    if !stove {
        d.require(
            "class",
            h,
            "Klasse 5 nach UNI EN 303-5 belegt",
            "Classe 5 UNI EN 303-5 documentata",
            q.class_five,
        );
        if q.automatic == Some(true) {
            d.limit(
                "storage",
                h,
                "Puffervolumen bei automatischer Zufuhr",
                "Accumulo con caricamento automatico",
                q.buffer,
                "≥",
                d.rated.map(|p| 20. * p),
                "l",
                false,
            );
        } else {
            d.note(
                "storage",
                h,
                "Bei Handbeschickung nach UNI EN 303-5 auslegen",
                "In caso di caricamento manuale dimensionare secondo UNI EN 303-5",
                "".into(),
                None,
            );
        }
    }
    d.limit(
        "bunker",
        h,
        "Lagervolumen über 0,9 m³/kW",
        "Deposito oltre 0,9 m³/kW",
        q.bunker,
        ">",
        d.rated.map(|p| 0.9 * p),
        "m³",
        new,
    );
    for (id, de, it, v) in [
        (
            "vent",
            "Zusätzliche Lüftungsöffnungen des Lagers",
            "Aerazione aggiuntiva del deposito",
            q.vent,
        ),
        (
            "fuel",
            "Zulässiger Brennstoff und Qualitätsklasse",
            "Combustibile ammesso e classe qualitativa",
            q.fuel,
        ),
    ] {
        if new {
            d.require(id, h, de, it, v);
        } else {
            d.note(
                id,
                h,
                de,
                it,
                match v {
                    Some(true) => "✓",
                    Some(false) => "×",
                    None => "–",
                }
                .into(),
                None,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_and_cap() {
        for (kind, date, expected) in [
            (Kind::Standard, "1993-10-28", Some(86.)),
            (Kind::Low, "1993-10-29", Some(88.)),
            (Kind::GasCondensing, "1997-12-31", Some(88.)),
            (Kind::Low, "1998-01-01", Some(90.5)),
            (Kind::Standard, "2005-10-07", Some(88.)),
            (Kind::GasCondensing, "2005-10-07", Some(93.)),
            (Kind::GasCondensing, "2005-10-08", Some(93.)),
            (Kind::Low, "2005-10-08", Some(91.)),
            (Kind::AirHeater, "1993-10-28", Some(81.)),
            (Kind::AirHeater, "1993-10-29", None),
            (Kind::AirHeater, "1993-10-30", Some(84.)),
            (Kind::Biomass, "1999-01-01", None),
        ] {
            assert_eq!(minimum(kind, date.parse().unwrap(), 100.), expected);
        }
        let date = "2020-06-30".parse().unwrap();
        assert_eq!(
            minimum(Kind::GasCondensing, date, 500.),
            minimum(Kind::GasCondensing, date, 400.)
        );
        assert_eq!(minimum(Kind::GasCondensing, date, 0.), None);
    }
}
