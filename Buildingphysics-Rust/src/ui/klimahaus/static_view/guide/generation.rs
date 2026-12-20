//! Show the controls of the selected chiller. The active indices are still
//! evaluated against the installed 1.3.7 document before any value is saved.
use super::*;

pub(super) fn available(addr: &str, get: impl Fn(&str) -> Option<f64>) -> bool {
    if addr == "L7" {
        return true;
    }
    if get("L7") == Some(6.) {
        return false;
    }
    if matches!(addr, "L6" | "L38") {
        return true;
    }
    let Some(mode) = get("L38") else { return false };
    match addr {
        "L41" | "J42" => mode == 1.,
        "L49" | "L50" | "J51" => mode == 2.,
        "J58" | "L59" | "L60" | "J61" | "J62" | "J63" => mode == 3.,
        "L64" | "L65" | "L66" | "J67" | "H70" => {
            mode == 3.
                && get("J58") != Some(1.)
                && match addr {
                    "L65" => matches!(get("L64"), Some(5. | 6.)),
                    "L66" => get("L64") == Some(5.),
                    "H70" => get("L64") == Some(6.),
                    _ => true,
                }
        }
        "J78" | "L79" | "J80" => mode == 4.,
        "L81" | "L82" | "L83" | "J84" => {
            mode == 4.
                && match addr {
                    "L82" | "L83" => get("L81") == Some(5.),
                    _ => true,
                }
        }
        "J93" | "L94" | "J95" | "J96" => mode == 5.,
        _ => true,
    }
}

pub(super) fn caption(l: Lang, item: &Item, value: &Input) -> Option<&'static str> {
    let x = value.number()?;
    if x.fract() != 0. {
        return None;
    }
    let idx = x as usize;
    if idx == 0 {
        return None;
    }
    let pick = |a: &[(&'static str, &'static str)]| a.get(idx - 1).map(|&(de, it)| l.t(de, it));
    let fuel = [
        ("Heizöl extra leicht", "Gasolio extraleggero"),
        ("Heizöl leicht", "Gasolio leggero"),
        ("Flüssiggas", "GPL"),
        ("Rapsöl", "Olio di colza"),
        ("Erdgas", "Metano"),
        ("Hackschnitzel", "Cippato"),
        ("Scheitholz oder Briketts", "Legna o bricchette"),
        ("Pellets", "Pellet"),
        ("Strom", "Elettricità"),
    ];
    let cooling = [
        ("Luft", "Aria"),
        ("Wasser mit Kühlturm", "Acqua con torre di raffreddamento"),
        ("Grundwasser", "Acqua di falda"),
        ("Erdwärmetauscher", "Scambiatore geotermico"),
    ];
    let chiller = [
        ("Wasser-Luft", "Acqua-aria"),
        (
            "Wasser-Wasser mit Kühlturm",
            "Acqua-acqua con torre di raffreddamento",
        ),
        (
            "Wasser-Wasser mit Grundwasser",
            "Acqua-acqua con acqua di falda",
        ),
        (
            "Wasser-Wasser mit Erdwärmetauscher",
            "Acqua-acqua con scambiatore geotermico",
        ),
        (
            "Direkt befeuerte Absorption",
            "Assorbimento a fiamma diretta",
        ),
        (
            "Kombination oder andere Anlagen",
            "Altri impianti o combinazioni",
        ),
    ];
    match (item.sheet, item.cell.as_str()) {
        (kh::LIGHT, "M7") => kh::production::profile_label(idx, l),
        (kh::LIGHT, "M8") => pick(&[("Manuell", "Manuale"), ("Automatisch", "Automatico")]),
        (kh::HEAT, "L87") | (kh::COOL, "L49" | "L59" | "L65" | "L82" | "L94") => pick(&fuel),
        (kh::COOL, "L50" | "L60" | "L66" | "L79" | "L81" | "L83") => pick(&cooling),
        (kh::COOL, "L41" | "L64") => pick(&chiller),
        (kh::COOL, "L7") => pick(&[
            ("Gebläsekonvektoren", "Ventilconvettori"),
            (
                "Flächenkühlung mit Entfeuchtung über Konvektoren",
                "Pannelli con deumidificazione a ventilconvettori",
            ),
            (
                "Flächenkühlung mit Entfeuchtung über Primärluft",
                "Pannelli con deumidificazione ad aria primaria",
            ),
            (
                "Flächenkühlung ohne Entfeuchtung",
                "Pannelli senza deumidificazione",
            ),
            ("Luftkühlung", "Raffrescamento a tutt’aria"),
            ("Keine Kühlung", "Nessun raffrescamento"),
        ]),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_the_cooling_source_does_not_activate_unrelated_fields() {
        let show = |mode, cover, backup, key| {
            available(key, |addr| match addr {
                "L7" => Some(1.),
                "L38" => Some(mode),
                "L64" => Some(backup),
                "J58" => Some(cover),
                _ => None,
            })
        };
        assert!(show(3., 0.6, 1., "J62"));
        assert!(!show(3., 0.6, 1., "J42"));
        assert!(show(3., 0.6, 5., "L65"));
        assert!(!show(3., 1., 5., "L65"));
        assert!(show(3., 0.6, 6., "H70"));
        assert!(!show(3., 0.6, 6., "L66"));
        assert!(show(3., 0.6, 6., "L65"));
        assert!(show(4., 1., 1., "L81"));
        assert!(show(2., 0.6, 5., "L50"));
        assert!(show(5., 0.6, 1., "J96"));
        assert!(!show(4., 0.6, 1., "J96"));
        assert!(!available("L38", |_| Some(6.)));
    }
}
