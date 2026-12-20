use super::*;
use Outcome::{Missing, Review as Pending};
fn eligible_existing(q: &Survey, s: &Summary, item: &Label) -> Option<bool> {
    let central = match q.scope {
        Scope::Unit => Some(false),
        Scope::CentralUnit => Some(true),
        _ => q.central,
    };
    if central == Some(false) || item.riser == Some(false) {
        return Some(false);
    }
    let large = match (s.units, q.floors) {
        (Some(5..), _) | (_, Some(3..)) => Some(true),
        (Some(_), Some(_)) => Some(false),
        _ => None,
    };
    if large == Some(false) {
        return Some(false);
    }
    Some(central? && item.riser? && large?)
}
fn pump(s: &mut Summary, cfg: &Survey, item: &Label, d: &Machine, h: &str) {
    let id = format!("E{}", d.row);
    let old = d.stage == Stage::Retained;
    if old {
        if !s.repair {
            return;
        }
        match eligible_existing(cfg, s, item) {
            Some(false) => return,
            None => {
                s.record(
                    &format!("{id}-riser"),
                    h,
                    (
                        &format!("{id} · Hauptsteigleitung, Geschosse und Wohnungen klären"),
                        &format!("{id} · Verificare montante principale, piani e unità"),
                    ),
                    "–".into(),
                    Some(Missing),
                );
                return;
            }
            _ => {}
        }
    }
    let class_ok = !s.new && item.class_a == Some(true);
    let status = if class_ok {
        Some(true)
    } else {
        item.eei.map(|n| n < 0.23)
    };
    let desc = if class_ok {
        "A".into()
    } else {
        format!("{} / < 0,23", val(item.eei))
    };
    s.record(
        &format!("{id}-eei"),
        h,
        (
            &format!("{id} · Effizienz der Pumpe"),
            &format!("{id} · Efficienza pompa"),
        ),
        desc,
        Some(observed(status)),
    );
    if !class_ok {
        s.flag(
            &format!("{id}-mark"),
            h,
            (
                &format!("{id} · Kennzeichnung 622/2012"),
                &format!("{id} · Marcatura 622/2012"),
            ),
            item.marked,
            true,
        );
    }
    if !s.new && !old && matches!(d.row, 91..=93) {
        let interrupt = match d.hours {
            Some(x) if x <= 0. || x >= 24. => Some(false),
            _ => item.timer,
        };
        s.flag(
            &format!("{id}-timer"),
            h,
            (
                &format!("{id} · Tägliche Unterbrechung der Zirkulation"),
                &format!("{id} · Interruzione giornaliera del ricircolo"),
            ),
            interrupt,
            true,
        );
    }
}
pub(super) fn read(s: &mut Summary, q: &Survey, get: &impl Fn(&str, &str) -> Option<f64>) {
    let h = if s.new { "6.5 · T18" } else { "7.6 · T31" };
    let mut recirc = false;
    let mut fan = false;
    for row in 18..=99 {
        let Some((service, vent)) = Machine::role(row) else {
            continue;
        };
        let field = |c: char| get(SHEET, &format!("{c}{row}"));
        let power = field('E').filter(|v| *v > 0.);
        let active = s.detailed && power.is_some();
        if !active && !q.machines.contains_key(&row) {
            continue;
        }
        let item = q.machines.get(&row).cloned().unwrap_or_default();
        let stage = if s.new { Stage::Installed } else { item.stage };
        let toggle = |c| match field(c) {
            Some(1.) => Some(false),
            Some(2.) => Some(true),
            _ => None,
        };
        let id = format!("E{row}");
        let circulation = matches!(row, 91..=93);
        let d = Machine {
            row,
            service,
            fan: vent,
            watts: if active { power } else { None },
            automatic: if active { toggle('L') } else { item.modulated },
            intermittent: if !circulation && active {
                toggle('M')
            } else {
                None
            },
            hours: if circulation && active {
                field('J')
            } else {
                None
            },
            active,
            stage,
        };
        if !active && s.detailed {
            s.record(
                &format!("{id}-inactive"),
                h,
                (
                    &format!("{id} · Leistungsangabe im Rechenblatt fehlt"),
                    &format!("{id} · Potenza assente nel foglio"),
                ),
                "–".into(),
                Some(Pending),
            );
        }
        if circulation {
            recirc = true;
            if !s.circulation {
                s.record(
                    &format!("{id}-mode"),
                    h,
                    (
                        &format!("{id} · Zirkulation bei Warmwasser ausgeschaltet"),
                        &format!("{id} · Ricircolo disattivato nel servizio ACS"),
                    ),
                    "–".into(),
                    Some(Pending),
                );
            }
            if active {
                s.record(
                    &format!("{id}-hours"),
                    h,
                    (
                        &format!("{id} · Wirksame Betriebszeit"),
                        &format!("{id} · Ore effettive"),
                    ),
                    format!("{} h", val(d.hours)),
                    Some(observed(d.hours.map(|n| n > 0. && n <= 24.))),
                );
            }
        }
        fan |= vent && service == Use::Heat;
        if stage == Stage::Unknown {
            s.record(
                &format!("{id}-stage"),
                h,
                (
                    &format!("{id} · Bestand oder Austausch"),
                    &format!("{id} · Esistente o sostituito"),
                ),
                "–".into(),
                Some(Missing),
            );
        } else if vent {
            if service == Use::Heat && stage == Stage::Installed && s.air {
                s.flag(
                    &format!("{id}-rpm"),
                    h,
                    (
                        &format!("{id} · Modulierender Ventilator"),
                        &format!("{id} · Ventilatore modulante"),
                    ),
                    d.automatic,
                    true,
                );
            }
        } else {
            pump(s, q, &item, &d, h);
        }
        s.machines.push(d);
    }
    let changed = q
        .pipes
        .values()
        .any(|v| v.present == Some(true) && v.stage == Stage::Installed);
    let due = s.new || changed || s.replaced == Some(true);
    if s.air && !fan && due {
        s.record(
            "fan",
            h,
            (
                "Drehzahlregelung der Luftheizung nachweisen",
                "Documentare modulazione del riscaldamento ad aria",
            ),
            "–".into(),
            Some(Missing),
        );
    }
    if s.humidity && due {
        s.flag(
            "humidity",
            h,
            (
                "Abschaltung über Feuchtefühler",
                "Arresto mediante sensore di umidità",
            ),
            q.humidistat,
            true,
        );
    }
    if !s.new && s.circulation && !recirc && (changed || s.repair || s.replaced == Some(true)) {
        s.record(
            "circulation",
            h,
            (
                "Warmwasserzirkulation und Gerätestand klären",
                "Specificare il circolatore ACS e l’intervento",
            ),
            "–".into(),
            Some(Missing),
        );
    }
    if (due || s.repair) && q.complete != Some(true) {
        s.record(
            "inventory",
            h,
            (
                "Vollständigkeit der Hilfsgeräte prüfen",
                "Verificare completezza degli ausiliari",
            ),
            s.machines.len().to_string(),
            Some(Pending),
        );
    }
}
