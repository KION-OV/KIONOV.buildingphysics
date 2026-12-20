//! Cross-check current model inputs. The fourteen historical B4 values
//! describe a different calculation and must never be replaced here.
use super::*;
use Outcome::{Failed, Met, Review as Recheck};

pub(super) fn check(v: &mut Review, s: &Sheet, plan: &Fields) {
    let b3 = v.kind == Kind::B3;
    let field = |tab: &str, addr: &str| plan.get(&format!("{tab}!{addr}"));
    let num = |tab: &str, addr: &str| field(tab, addr).and_then(Input::number);
    let selected = |tab: &str, addr: &str| match field(tab, addr) {
        Some(Input::Flag(x)) => Some(*x),
        Some(Input::Number(x)) => Some(*x > 0.),
        _ => None,
    };
    if let Some(q) = num(OBJECT, "J8") {
        v.add(
            "model-kind",
            "Gebäudebestand in den Objektdaten",
            "Edificio esistente nei dati dell’oggetto",
            &format!("J8 · {q}"),
            if q == 5. { Met } else { Failed },
        );
    }
    let mut delta = |id: &str,
                     addr: &str,
                     de: &str,
                     it: &str,
                     unit: &str,
                     actual: Option<f64>,
                     declared: Option<f64>| {
        if let Some((x, y)) = actual.zip(declared) {
            v.add(
                id,
                de,
                it,
                &format!("{addr} · {x:.3} / {y:.3} {unit}"),
                if (x - y).abs() <= 0.005000001 {
                    Met
                } else {
                    Recheck
                },
            );
        }
    };
    if b3 {
        delta(
            "model-net",
            "F10",
            "Beheizte Nettogeschossfläche in Modell und B3",
            "Superficie netta riscaldata nel modello e in B3",
            "m²",
            num(OBJECT, "F10"),
            s.number("net"),
        );
    }
    if selected(HEAT, "L136") == Some(true) {
        delta(
            "model-power",
            "J141",
            "Kessel 1 und angegebene Heizleistung",
            "Caldaia 1 e potenza dichiarata",
            "kW",
            num(HEAT, "J141"),
            s.number("heating_kw"),
        );
    }
    if selected(SOLAR, "L6") == Some(true) {
        delta(
            "model-thermal",
            "G7 × G8",
            "Kollektorfläche in Modell und Formular",
            "Superficie collettori nel modello e nel modulo",
            "m²",
            num(SOLAR, "G7").zip(num(SOLAR, "G8")).map(|(x, n)| x * n),
            s.number("thermal"),
        );
    }
    if selected(SOLAR, "L35") == Some(true) {
        delta(
            "model-pv",
            "G42",
            "PV-Leistung in Modell und Formular",
            "Potenza FV nel modello e nel modulo",
            "kWp",
            num(SOLAR, "G42"),
            s.number(if b3 { "pv_power" } else { "pv" }),
        );
        if b3 {
            delta(
                "model-pv-area",
                "G40",
                "PV-Fläche in Modell und Formular",
                "Superficie FV nel modello e nel modulo",
                "m²",
                num(SOLAR, "G40"),
                s.number("pv_area"),
            );
        }
    }
    let vents = ["D12", "D24", "D36", "D53", "D71", "D89"];
    let vent = vents.iter().any(|k| num(AIR, k).is_some_and(|x| x > 0.));
    let known = vents.iter().any(|k| field(AIR, k).is_some());
    if s.marked("ventilation") && known {
        v.add(
            "model-air",
            "Mechanische Lüftung in Modell und Formular",
            "Ventilazione meccanica nel modello e nel modulo",
            "",
            if vent == s.yes("ventilation") {
                Met
            } else {
                Recheck
            },
        );
    }
    for (id, key, cell, de, it) in [
        (
            "model-thermal-present",
            "thermal",
            "L6",
            "Solarthermie in Modell und Formular",
            "Solare termico nel modello e nel modulo",
        ),
        (
            "model-pv-present",
            "pv",
            "L35",
            "PV in Modell und Formular",
            "Fotovoltaico nel modello e nel modulo",
        ),
    ] {
        let declared = if b3 {
            if s.yes(&format!("no_{key}")) {
                Some(false)
            } else if s.marked(if key == "pv" { "pv_power" } else { "thermal" }) {
                Some(true)
            } else {
                None
            }
        } else {
            match s.get(&format!("has_{key}")) {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            }
        };
        if let Some((x, y)) = selected(SOLAR, cell).zip(declared) {
            v.add(id, de, it, cell, if x == y { Met } else { Recheck });
        }
    }
}
