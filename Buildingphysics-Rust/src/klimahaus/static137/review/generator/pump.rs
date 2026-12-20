use super::*;
use Outcome::{Missing, Review as Pending};
#[derive(Debug, PartialEq)]
struct Limits {
    source: f64,
    sink: f64,
    heat: Option<f64>,
    cold: Option<f64>,
    cool: Option<f64>,
}
fn levels(kind: Kind, medium: Medium, sink: Sink, rated: Option<f64>) -> Option<Limits> {
    let electrical = kind == Kind::Electric;
    let water = sink == Sink::Water;
    let source = match medium {
        Medium::Air => 7.,
        Medium::Brine => 0.,
        Medium::Water if electrical && !water => 15.,
        Medium::Water => 10.,
        _ => return None,
    };
    if sink == Sink::Unknown || !kind.pump() {
        return None;
    }
    let to = if !water {
        20.
    } else if kind == Kind::Absorption {
        40.
    } else {
        35.
    };
    let (heat, cool) = match (electrical, medium, water) {
        (true, Medium::Air, false) => (3.9, 3.1),
        (true, Medium::Air, true) => match rated {
            Some(p) if p > 0. && p < 35. => (3.8, 3.5),
            Some(p) if p > 35. => (3.1, 3.0),
            // Both language versions omit equality.
            _ => {
                return Some(Limits {
                    source,
                    sink: to,
                    heat: None,
                    cold: Some(2.7),
                    cool: None,
                });
            }
        },
        (true, Medium::Brine, _) => (4.3, 4.),
        (true, Medium::Water, false) => (4.7, 4.),
        (true, Medium::Water, true) => (5.1, 4.5),
        (false, Medium::Air, false) => (1.46, 0.6),
        (false, Medium::Air, true) => (1.38, 0.6),
        (false, Medium::Brine, false) => (1.59, 0.6),
        (false, Medium::Brine, true) => (1.47, 0.6),
        (false, Medium::Water, false) => (1.60, 0.6),
        (false, Medium::Water, true) => (1.56, 0.6),
        _ => return None,
    };
    Some(Limits {
        source,
        sink: to,
        heat: Some(heat),
        cold: (medium == Medium::Air).then_some(if electrical { 2.7 } else { 1.10 }),
        cool: Some(cool),
    })
}
fn same(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|x| (x - b).abs() < 1e-8)
}
fn performance(d: &Reading, q: &Choice, from: f64, to: f64, entered: Option<f64>) -> Option<f64> {
    d.points
        .iter()
        .filter(|v| same(v.source, from) && same(v.delivery, to))
        .filter_map(|v| v.effective)
        .reduce(f64::min)
        .or_else(|| entered.map(|v| v * read::factor(q.source)))
}
pub(super) fn check(d: &mut Reading, q: &Choice, s: &Summary) {
    let h = if s.new { "6.1 · T11" } else { "7.1.2 · T20" };
    let electric = d.kind == Kind::Electric;
    let unit = if electric { "COP" } else { "GUE" };
    let dhw_only = d.id == WATER;
    if electric {
        d.require(
            "fan",
            h,
            "Mindestens ein drehzahlgeregelter Ventilator",
            "Almeno un ventilatore a velocità variabile",
            q.fan,
        );
        d.note(
            "compressor",
            h,
            "Modulierender Verdichter",
            "Compressore modulante",
            match q.variable_compressor {
                Some(true) => "✓",
                Some(false) => "×",
                None => "–",
            }
            .into(),
            None,
        );
    } else {
        let form = if d.kind == Kind::Engine {
            "UNI EN 14511 · 0,4"
        } else {
            "UNI EN 12309-2 · PCI"
        };
        d.require(
            "gue",
            h,
            &format!("GUE geprüft · {form}"),
            &format!("GUE misurato · {form}"),
            q.tested,
        );
    }
    if q.source == Source::Unknown {
        d.note(
            "source",
            h,
            "Quelle der Leistungsdaten",
            "Origine dati prestazionali",
            "–".into(),
            Some(Missing),
        );
    } else if matches!(q.source, Source::Raw | Source::Adjusted) {
        d.note(
            "derating",
            h,
            "Leistungsdaten ohne akkreditierten Bericht prüfen",
            "Verificare prestazioni senza rapporto accreditato",
            if q.source == Source::Raw {
                "× 0,70"
            } else {
                "70 % · × 1,00"
            }
            .into(),
            Some(Pending),
        );
    }
    if d.sink == Sink::Unknown || d.medium == Medium::Unknown {
        d.note(
            "type",
            h,
            "Wärmequelle und Wärmeabgabe",
            "Sorgente e utenza",
            "–".into(),
            Some(Missing),
        );
    }
    if d.sink == Sink::Air && d.dhw == Some(true) {
        d.note(
            "water",
            h,
            "Luftabgabe mit Warmwasserbetrieb abgleichen",
            "Verificare utenza ad aria e servizio ACS",
            "–".into(),
            Some(Pending),
        );
    }
    // A data point in the energy model and a third-party declaration are
    // different checks. A low COP at design temperature cannot serve as
    // a nominal EN 14511 test at a different source temperature.
    if s.zone.trim().eq_ignore_ascii_case("F") && d.medium == Medium::Air && d.sink == Sink::Water {
        let low = d
            .points
            .iter()
            .any(|p| p.source.is_some_and(|t| t <= -7.) && p.effective.is_some_and(|v| v > 0.));
        d.require(
            "frost",
            h,
            &format!("Zone F · {unit} bei höchstens −7 °C im Rechenblatt"),
            &format!("Zona F · {unit} nel calcolo a −7 °C o meno"),
            (!d.points.is_empty()).then_some(low),
        );
    }
    if d.dhw == Some(true)
        || d.supply.is_some_and(|t| t >= 45.)
        || d.supply.is_none() && q.high == Some(true)
    {
        d.require(
            "hot",
            h,
            "Effizienz bei mindestens 55 °C von Dritten bescheinigt",
            "Efficienza a 55 °C o più certificata da terzi",
            q.hot_proof,
        );
    } else if d.dhw.is_none() || d.supply.is_none() && q.high.is_none() {
        d.note(
            "design",
            h,
            "Warmwasserbetrieb und Vorlauf abklären",
            "Chiarire ACS e mandata",
            "–".into(),
            Some(Missing),
        );
    }
    if dhw_only {
        d.limit(
            "water-cop",
            if s.new { "6.1 · T14" } else { "7.1.2 · T26" },
            "Warmwasser-Wärmepumpe nach EN 16147",
            "Pompa di calore ACS secondo EN 16147",
            q.water_cop,
            "≥",
            Some(2.6),
            "",
            false,
        );
        return;
    }
    if !s.repair {
        return;
    }
    let section = if electric {
        "7.1.2 · T23"
    } else {
        "7.1.2 · T24"
    };
    let Some(req) = levels(d.kind, d.medium, d.sink, d.rated) else {
        return;
    };
    if req.heat.is_none() {
        let boundary = d.rated == Some(35.);
        d.note(
            "power",
            section,
            if boundary {
                "Zuordnung bei genau 35 kW mit Agentur klären"
            } else {
                "Thermische Nennleistung erforderlich"
            },
            if boundary {
                "Chiarire con l’Agenzia il caso di esattamente 35 kW"
            } else {
                "Indicare potenza termica nominale"
            },
            format!("{} kW", val(d.rated)),
            Some(if boundary { Pending } else { Missing }),
        );
    }
    if electric {
        d.require(
            "test",
            section,
            "Prüfbedingungen nach EN 14511, EN 14825 bzw. EN 16147",
            "Condizioni di prova EN 14511, EN 14825 o EN 16147",
            q.tested,
        );
    }
    for (code, temperature, needed, given) in [
        ("nominal", req.source, req.heat, q.warm),
        ("cold", -7., req.cold, q.cold),
    ] {
        let Some(limit) = needed else { continue };
        let got = performance(d, q, temperature, req.sink, given);
        let point = format!("{unit} · {} / {} °C", num(temperature), num(req.sink));
        d.limit(
            code,
            section,
            &point,
            &point,
            got,
            "≥",
            Some(limit),
            "",
            true,
        );
    }
    if q.cools == Some(true) {
        if let Some(limit) = req.cool {
            let value = q.cooling.map(|v| v * read::factor(q.source));
            let (de, it) = if electric {
                ("EER im Kühlbetrieb", "EER in raffrescamento")
            } else {
                ("GUE im Kühlbetrieb", "GUE in raffrescamento")
            };
            d.limit(
                "cooling",
                section,
                de,
                it,
                value,
                "≥",
                Some(limit),
                "",
                true,
            );
        }
    } else if q.cools.is_none() {
        d.note(
            "cooling",
            section,
            "Kühlfunktion des Gerätes klären",
            "Precisare il servizio di raffrescamento",
            "–".into(),
            Some(Missing),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries_and_media() {
        use Kind::{Absorption as G, Electric as E, Engine};
        use Medium::*;
        for (kind, src, dst, kw, heat, cool) in [
            (E, Air, Sink::Air, 40., 3.9, 3.1),
            (E, Air, Sink::Water, 34.99, 3.8, 3.5),
            (E, Air, Sink::Water, 35.01, 3.1, 3.),
            (E, Brine, Sink::Air, 0., 4.3, 4.),
            (E, Brine, Sink::Water, 0., 4.3, 4.),
            (E, Water, Sink::Air, 0., 4.7, 4.),
            (E, Water, Sink::Water, 0., 5.1, 4.5),
            (G, Air, Sink::Air, 0., 1.46, 0.6),
            (G, Air, Sink::Water, 0., 1.38, 0.6),
            (G, Brine, Sink::Air, 0., 1.59, 0.6),
            (G, Brine, Sink::Water, 0., 1.47, 0.6),
            (G, Water, Sink::Air, 0., 1.6, 0.6),
            (Engine, Water, Sink::Water, 0., 1.56, 0.6),
        ] {
            let m = levels(kind, src, dst, Some(kw)).unwrap();
            assert_eq!(m.heat, Some(heat));
            assert_eq!(m.cool, Some(cool));
            assert_eq!(m.cold.is_some(), src == Air);
            if dst == Sink::Water {
                assert_eq!(m.sink, if kind == G { 40. } else { 35. })
            }
        }
        let edge = levels(E, Air, Sink::Water, Some(35.)).unwrap();
        assert_eq!((edge.heat, edge.cool, edge.cold), (None, None, Some(2.7)));
        assert_eq!(levels(E, Air, Sink::Water, None).unwrap(), edge);
    }
}
