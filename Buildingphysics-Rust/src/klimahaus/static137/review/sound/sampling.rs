use super::*;

// A low result can be a valid measurement. Do not lose that fact by
// equating compliance with spatial coverage.
pub(super) fn coverage(a: &mut Assess<'_>, c: &Case, cat: Category) {
    let survey = &a.cfg.sound;
    let readings = &a.report.sound;
    let mut groups = BTreeSet::new();
    let mut common = BTreeSet::new();
    let mut units: BTreeMap<(usize, String), BTreeSet<Kind>> = BTreeMap::new();
    for q in readings.iter().filter(|q| q.counted()) {
        if q.kind == Kind::Facade {
            groups.insert(q.source.clone());
        } else if q.common {
            common.insert((q.source.clone(), q.kind));
        } else if let Some(floor) = q.floor {
            units
                .entry((floor, q.unit.clone()))
                .or_default()
                .insert(q.kind);
        }
    }
    let detached = survey.detached_for(cat);
    let s = cat.section();
    a.test(
        "sound-inventory",
        s,
        "Aufbauten und Anlagenquellen vollständig erfasst",
        "Tipologie e sorgenti censite integralmente",
        if detached {
            format!("{} ×", survey.facades.len())
        } else {
            format!("{} + {}", survey.facades.len(), survey.sources.len())
        },
        if survey.complete && !survey.facades.is_empty() {
            Outcome::Review
        } else {
            Outcome::Missing
        },
    );
    let required = if detached {
        1
    } else {
        survey.facades.len().max(1)
    };
    a.test(
        "sound-facades",
        s,
        if detached {
            "Fassadenmessung im Schlafbereich"
        } else {
            "Messung je Fassadentyp"
        },
        if detached {
            "Misura di facciata in zona notte"
        } else {
            "Misura per tipo di facciata"
        },
        format!("{} / {required}", groups.len()),
        coverage_status(groups.len(), required),
    );
    if detached {
        return;
    }
    for (i, key) in survey.facades.iter().enumerate() {
        if !groups.contains(key.trim()) {
            a.test(
                &format!("sound-type-{}", i + 1),
                s,
                "Fassadenmessung fehlt",
                "Misura di facciata mancante",
                key.clone(),
                Outcome::Missing,
            );
        }
    }
    for (i, src) in survey.sources.iter().enumerate() {
        let found = common.contains(&(src.name.trim().into(), src.kind));
        a.test(
            &format!("sound-source-{}", i + 1),
            s,
            "Außen- oder Gemeinschaftsanlage",
            "Impianto esterno o comune",
            src.name.clone(),
            coverage_status(found as usize, 1),
        );
    }
    let floors = c
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(i, _)| daylight::heated(c, *i))
        .map(|(_, z)| z.floor)
        .collect::<BTreeSet<_>>();
    let mut floor_kinds = KINDS[1..].to_vec();
    // A common plant only needs a building-wide reading for each source.
    // If any local installation is being documented keep its floor checks.
    for kind in [Kind::Continuous, Kind::Periodic] {
        if survey.complete
            && survey.sources.iter().any(|q| q.kind == kind)
            && !survey.samples.iter().any(|q| q.kind == kind && !q.common)
        {
            floor_kinds.retain(|q| *q != kind);
        }
    }
    for f in floors {
        let best = units
            .iter()
            .filter(|((floor, _), _)| *floor == f)
            .max_by_key(|(_, k)| floor_kinds.iter().filter(|q| k.contains(*q)).count());
        let present = |k: &Kind| best.is_some_and(|(_, set)| set.contains(k));
        let list = floor_kinds
            .iter()
            .copied()
            .filter(|q| !present(q))
            .collect::<Vec<_>>();
        let count = floor_kinds.len() - list.len();
        let receiver = best.map(|((_, q), _)| q.as_str()).unwrap_or("–");
        let text = |l: Lang| {
            let name = format!(
                "{} {f} · {}",
                l.t("Geschoss", "Piano"),
                l.t("Messreihe je Einheit", "Serie per unità")
            );
            if list.is_empty() {
                name
            } else {
                format!(
                    "{} · {}",
                    name,
                    list.iter()
                        .map(|q| q.label(l))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        };
        a.test(
            &format!("sound-floor-{f}"),
            s,
            &text(Lang::De),
            &text(Lang::It),
            format!("{receiver} · {count} / {}", floor_kinds.len()),
            coverage_status(count, floor_kinds.len()),
        );
    }
}
fn coverage_status(actual: usize, required: usize) -> Outcome {
    if actual >= required && required > 0 {
        Outcome::Met
    } else {
        Outcome::Missing
    }
}
