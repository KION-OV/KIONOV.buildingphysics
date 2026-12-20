use super::*;
use Outcome::{Exception, Missing, Review as Pending};
pub(in super::super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    _plan: &Plan,
    calc: &mut Calculation<'_>,
    get: &impl Fn(&str, &str) -> Option<f64>,
    new: bool,
    repair: bool,
    residence: bool,
    units: Option<f64>,
    legal: bool,
) {
    let cfg = &a.cfg.supply;
    let num = |sh: &str, addr: &str| {
        get(sh, addr)
            .filter(|v| v.fract() == 0. && *v >= 0. && *v <= 255.)
            .map(|v| v as u8)
    };
    let mut s = Summary {
        new,
        repair,
        residence,
        units: units
            .filter(|n| *n > 0. && n.fract() == 0.)
            .map(|v| v as usize),
        detailed: num(SHEET, "L5") == Some(2),
        circulation: num(DHW, "L14") == Some(2),
        regulation: num(HEAT, "L9"),
        emitter: num(HEAT, "L7"),
        ..Default::default()
    };
    let slot = |sheet: &str, a: &str| {
        num(sheet, a).and_then(|v| match v {
            2 => Some(Site::Heated),
            3 => Some(Site::Unheated),
            4 => Some(Site::Outside),
            _ => None,
        })
    };
    for (use_, sh, addr) in [(Use::Heat, HEAT, "L10"), (Use::Water, DHW, "L15")] {
        if let Some(v) = slot(sh, addr) {
            s.sites.insert(use_, v);
            let d = if use_ == Use::Heat { "F12" } else { "F17" };
            if let Some(cm) = get(sh, d).filter(|v| *v >= 0.) {
                s.thickness.insert(use_, cm * 10.);
            }
        }
    }
    for (_, address) in indicators() {
        if let Some(n) = t
            .book
            .key(SHEET, &address)
            .ok()
            .filter(|k| t.book.is_formula(*k))
            .and_then(|k| calc.value(k).number())
        {
            s.indicators.insert(address, n);
        }
    }
    if !legal {
        a.report.supply = Some(s);
        return;
    }
    let mut air = s.emitter == Some(6);
    let mut humidity = false;
    for row in (21..=57).step_by(4) {
        let Some(key) = t.book.key(HEAT, &format!("J{row}")).ok() else {
            continue;
        };
        if !calc.value(key).number().is_some_and(|v| v > 0.) {
            continue;
        }
        let duty = num(HEAT, &format!("L{}", row + 1));
        air |= matches!(duty, Some(3 | 4));
        humidity |= duty != Some(1) && matches!(num(HEAT, &format!("L{}", row + 2)), Some(2 | 3));
    }
    s.air = air || cfg.air == Some(true);
    s.humidity = humidity || cfg.humidity == Some(true);
    let existing = a
        .report
        .generators
        .iter()
        .flat_map(|v| v.units.iter())
        .filter(|v| v.id != "R" && !matches!(v.id.as_str(), "K-W" | "WP-W" | "EL-W"))
        .map(|v| v.stage)
        .collect::<Vec<_>>();
    s.replaced = if new || existing.contains(&Stage::Installed) {
        Some(true)
    } else if !existing.is_empty() && existing.iter().all(|v| *v == Stage::Retained) {
        Some(false)
    } else {
        None
    };
    if !new && s.replaced.is_some() && cfg.replacement.is_some() && s.replaced != cfg.replacement {
        s.record(
            "replacement",
            "7.3",
            (
                "Gerätedaten und Austausch abgleichen",
                "Confrontare dati dei generatori e sostituzione",
            ),
            "–".into(),
            Some(Pending),
        );
    }
    s.replaced = s.replaced.or(cfg.replacement);
    controls(&mut s, cfg);
    pipes(&mut s, cfg);
    tanks(&mut s, cfg);
    devices::read(&mut s, cfg, get);
    if !new && repair && cfg.documented_exception {
        s.record(
            "exemption",
            "7.3–7.6",
            (
                "Technische Umsetzbarkeit im Bestand klären",
                "Chiarire fattibilità tecnica nell’esistente",
            ),
            cfg.reference.clone(),
            Some(Exception),
        );
        a.doc(
            "services-feasible",
            "7.3–7.6",
            "Fachbericht zur Umsetzbarkeit",
            "Relazione sulla fattibilità",
        );
    }
    for f in &s.checks {
        if let Some(state) = f.outcome {
            a.test(&f.id, &f.section, &f.de, &f.it, f.value.clone(), state);
        }
    }
    a.report.supply = Some(s);
}
pub(super) fn controls(s: &mut Summary, q: &Survey) {
    let section = if s.new { "6.2 · T15" } else { "7.3 · T28" };
    let building = q.scope == Scope::Building;
    let autonomous = q.scope == Scope::Unit;
    let central = match q.scope {
        Scope::CentralUnit => Some(true),
        Scope::Unit => Some(false),
        _ => q.central,
    };
    if !s.new && !s.repair && s.replaced == Some(false) {
        return;
    }
    if (!s.new && q.scope == Scope::Unknown)
        || (s.residence && central.is_none())
        || s.replaced.is_none()
    {
        s.record(
            "control-scope",
            section,
            (
                "Umfang, Zentralheizung und Austausch bestimmen",
                "Precisare ambito, impianto centralizzato e sostituzione",
            ),
            "–".into(),
            Some(Missing),
        );
    }
    if central == Some(true) && s.residence && (s.new || building) {
        let req = s.new || s.units.is_some_and(|v| v > 1);
        let radiator = !s.new && q.allocators == Some(true);
        if req || s.units.is_none() {
            let status = if radiator {
                Some(true)
            } else {
                q.meter_count.zip(s.units).map(|(n, u)| n >= u)
            };
            let reading = if radiator {
                "✓".to_owned()
            } else {
                format!(
                    "{} / {}",
                    val(q.meter_count.map(|v| v as f64)),
                    val(s.units.map(|v| v as f64))
                )
            };
            s.record(
                "meter",
                section,
                if s.new {
                    ("Wärmemengenzähler je Einheit", "Contatore per unità")
                } else {
                    (
                        "Zähler je Einheit oder Verteiler je Heizkörper",
                        "Contatori per unità o ripartitori su ogni radiatore",
                    )
                },
                reading,
                Some(observed(status)),
            );
        }
    }
    if s.new {
        s.flag(
            "load",
            section,
            (
                "Lastabhängige Vorlaufregelung je Erzeuger",
                "Mandata secondo il carico per generatore",
            ),
            q.load_control,
            true,
        );
    }
    if s.new || s.replaced == Some(true) && (autonomous || building) {
        s.flag(
            "outside",
            section,
            (
                "Witterungs- oder rücklaufgeführte Regelung mit Außenfühler",
                "Regolazione climatica o sul ritorno con sonda esterna",
            ),
            q.sensor_north,
            !s.new,
        );
    }
    let direct = !s.new && !autonomous && q.direct == Some(true) && s.replaced == Some(true);
    if s.new || autonomous || s.replaced == Some(true) {
        if direct {
            s.record(
                "risers",
                section,
                (
                    "Direkter Anschluss an Steigleitungen, Ausnahme belegen",
                    "Allaccio diretto alle colonne, documentare deroga",
                ),
                q.reference.clone(),
                Some(Exception),
            );
        } else {
            s.flag(
                "daily",
                section,
                (
                    "Raumfühler und zwei Temperaturstufen in 24 h",
                    "Sonda ambiente e due livelli in 24 ore",
                ),
                q.schedule,
                true,
            );
            s.flag(
                "weekly",
                section,
                (
                    "Wochen- oder Monatsprogramm",
                    "Programmazione settimanale o mensile",
                ),
                q.weekly,
                !s.new,
            );
        }
    }
    let low = q.inertia_low.or(match s.emitter {
        Some(1..=5) => Some(true),
        Some(7..=11) => Some(false),
        _ => None,
    });
    if s.new || direct || low == Some(true) {
        s.flag(
            "zones",
            section,
            if direct {
                (
                    "Einzelraumregelung an Steigleitungen",
                    "Regolazione per locale sulle colonne",
                )
            } else {
                (
                    "Automatische Regelung je Raum oder gleichartiger Zone",
                    "Controllo automatico per locale o zona omogenea",
                )
            },
            q.local,
            !s.new,
        );
    } else if low.is_none() {
        s.record(
            "low",
            section,
            (
                "Trägheit der Wärmeabgabe klären",
                "Verificare inerzia dei terminali",
            ),
            "–".into(),
            Some(Missing),
        );
    }
}
pub(super) fn pipes(s: &mut Summary, q: &Survey) {
    let section = if s.new { "6.3 · T16" } else { "7.4 · T29" };
    for use_ in Use::ALL {
        let item = q.pipes.get(&use_).cloned().unwrap_or_default();
        let stage = if s.new { Stage::Installed } else { item.stage };
        if item.present == Some(false) {
            continue;
        }
        let title = |de: &str, it: &str| {
            (
                format!("{} · {de}", use_.name(Lang::De)),
                format!("{} · {it}", use_.name(Lang::It)),
            )
        };
        let id = format!("pipes-{}", use_.code());
        if item.present.is_none() || stage == Stage::Unknown {
            let (de, it) = title(
                "Vorhandene Leitungen und Umfang klären",
                "Verificare esistenza e intervento sulle tubazioni",
            );
            s.record(&id, section, (&de, &it), "–".into(), Some(Missing));
            continue;
        }
        let retained = stage == Stage::Retained;
        if retained && !s.repair {
            continue;
        }
        let (de, it) = if retained {
            title(
                "Zugängliche Leitungen gedämmt",
                "Condotte accessibili isolate",
            )
        } else {
            title("Alle Leitungen gedämmt", "Tutte le condotte isolate")
        };
        let all = item.all_pipes;
        s.flag(
            &id,
            section,
            (&de, &it),
            if retained && all != Some(true) {
                item.accessible
            } else {
                all
            },
            true,
        );
        if q.central == Some(true) || q.scope == Scope::CentralUnit {
            let (de, it) = title(
                "Hydraulischer Abgleich geprüft",
                "Bilanciamento idraulico verificato",
            );
            s.flag(
                &format!("{id}-balance"),
                section,
                (&de, &it),
                item.balanced,
                false,
            );
        }
    }
}
pub(super) fn tanks(s: &mut Summary, q: &Survey) {
    let section = if s.new { "6.4 · T17" } else { "7.5 · T30" };
    for u in [Use::Heat, Use::Water] {
        let id = format!("tank-{}", u.code());
        let Some(site) = s.sites.get(&u).copied() else {
            if q.tanks.contains_key(&u) {
                s.record(
                    &id,
                    section,
                    (
                        "Speicher im Rechenblatt nicht aktiv",
                        "Accumulo non attivo nel foglio",
                    ),
                    u.code().into(),
                    Some(Pending),
                );
            }
            continue;
        };
        let mut t = q.tanks.get(&u).cloned().unwrap_or_default();
        let mm = s.thickness.get(&u).copied();
        let conflict = mm.zip(t.mm).is_some_and(|(x, y)| (x - y).abs() > 1e-6);
        t.mm = mm.or(t.mm);
        let stage = if s.new { Stage::Installed } else { t.stage };
        if stage == Stage::Unknown {
            s.record(
                &id,
                section,
                (
                    "Speicher im Bestand oder ausgetauscht",
                    "Accumulo esistente o sostituito",
                ),
                u.code().into(),
                Some(Missing),
            );
            continue;
        }
        let old = stage == Stage::Retained;
        if old && (!s.repair || site == Site::Heated) {
            continue;
        }
        let (de, it) = (u.name(Lang::De), u.name(Lang::It));
        if !old {
            let indoor = site != Site::Outside;
            let good = if indoor {
                Some(true)
            } else if s.new {
                Some(false)
            } else {
                t.solar
            };
            s.flag(
                &format!("{id}-site"),
                section,
                (
                    &format!("{de} · Zulässiger Aufstellort"),
                    &format!("{it} · Collocazione ammessa"),
                ),
                good,
                true,
            );
        }
        let limit = if old || site == Site::Heated {
            0.8
        } else {
            1.6
        };
        let measured = t.value();
        let inconsistent = conflict
            || t.resistance
                .zip(t.from_layer())
                .is_some_and(|(x, y)| (x - y).abs() > 1e-6);
        let status = if inconsistent {
            Pending
        } else {
            observed(measured.map(|v| v + 1e-12 >= limit))
        };
        s.record(
            &id,
            section,
            (
                &format!("{de} · Dämmung des Speichers"),
                &format!("{it} · Isolamento accumulo"),
            ),
            format!(
                "{} / ≥ {} m²K/W · {} mm",
                val(measured),
                num(limit),
                val(t.mm)
            ),
            Some(status),
        );
    }
}
