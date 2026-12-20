//! Airflow balance by dwelling or guest suite. G on the device row is
//! already the total design supply. Only *reference capacity* uses the
//! device count and the reduction for alternating single-stream units.
use super::*;
use air::{Route, Unit};

pub(super) const RESIDENTIAL_RATE: f64 = 0.4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ZoneFlow {
    pub unit: u32,
    pub name: String,
    pub zones: Vec<usize>,
    pub area_m2: f64,
    pub volume_m3: f64,
    pub demand_m3h: f64,
    pub devices: BTreeMap<u8, f64>,
    pub design_m3h: Option<f64>,
    pub air_change: Option<f64>,
    pub valid: bool,
    pub outcome: Outcome,
}
pub fn unit_flow(c: &Case, u: &Unit) -> ZoneFlow {
    let mut list = ZoneFlow {
        unit: u.id,
        name: u.name.clone(),
        zones: vec![],
        area_m2: 0.,
        volume_m3: 0.,
        demand_m3h: 0.,
        devices: u.supply.clone(),
        design_m3h: None,
        air_change: None,
        valid: false,
        outcome: Outcome::Missing,
    };
    for (i, z) in c.model.zones.iter().enumerate() {
        if daylight::heated(c, i) && u.zones.contains(&z.id) {
            list.zones.push(i + 1);
            list.area_m2 += z.area;
            list.volume_m3 += z.volume;
        }
    }
    list.valid = !list.zones.is_empty()
        && list.zones.len() == u.zones.len()
        && list.volume_m3 > 0.
        && list.volume_m3.is_finite();
    list.demand_m3h = list.volume_m3 * RESIDENTIAL_RATE;
    if list.valid && u.route == Route::Mechanical && !u.supply.is_empty() {
        let q = u.supply.values().sum::<f64>();
        list.design_m3h = Some(q);
        list.air_change = Some(q / list.volume_m3);
        list.outcome = observed(Some(q + 1e-8 >= list.demand_m3h));
    }
    list
}
pub(super) fn available(m: &Audit, index: usize, number: Option<f64>) -> Option<f64> {
    let factor = if m.alternating(index) { 0.5 } else { 1. };
    effective(number, m.capacity(index, false), factor)
}

pub(super) fn effective(number: Option<f64>, reference: Option<f64>, factor: f64) -> Option<f64> {
    let capacity = reference?;
    number
        .filter(|n| n.is_finite() && *n > 0. && n.fract() == 0.)
        .map(|n| n * factor * capacity)
        .filter(|v| v.is_finite())
}
fn concise(values: &[usize]) -> String {
    values
        .iter()
        .map(|n| format!("R{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}
pub(super) fn audit(a: &mut Assess<'_>, c: &Case, get: &impl Fn(&str, &str) -> Option<f64>) {
    let m = a.cfg;
    let list = &m.indoor;
    if list.units.is_empty() {
        return;
    }
    let mut known = BTreeSet::new();
    let mut assigned = BTreeMap::<u8, f64>::new();
    let mut any = false;
    for unit in &list.units {
        let mut f = unit_flow(c, unit);
        let tag = format!("air-u{}", unit.id);
        let label = format!("U{} · {}", unit.id, unit.name);
        for id in &unit.zones {
            known.insert(id);
        }
        a.test(
            &format!("{tag}-zones"),
            "4.1",
            &format!("{label} · Beheizte Räume"),
            &format!("{label} · Locali riscaldati"),
            if f.valid {
                format!("{} · {} m³", concise(&f.zones), num(f.volume_m3))
            } else {
                "–".into()
            },
            if f.valid {
                Outcome::Review
            } else {
                Outcome::Missing
            },
        );
        if unit.route != Route::Mechanical {
            continue;
        }
        any = true;
        let mut connected = !unit.supply.is_empty();
        for (&number, &q) in &unit.supply {
            *assigned.entry(number).or_default() += q;
            let index = number as usize - 1;
            let start = services::VENT_ROWS[index];
            connected &= get(AIR, &format!("G{}", start + 1)).is_some_and(|v| v > 0.);
        }
        if !connected && f.outcome == Outcome::Met {
            f.outcome = Outcome::Review;
        }
        a.test(
            &format!("{tag}-q"),
            "4.1",
            &format!("{label} · Außenluft je Einheit"),
            &format!("{label} · Aria esterna per unità"),
            if f.valid {
                format!("{}   /   ≥ {} m³/h", val(f.design_m3h), num(f.demand_m3h))
            } else {
                "–".into()
            },
            f.outcome,
        );
        a.test(
            &format!("{tag}-n"),
            "4.1",
            &format!("{label} · Luftwechsel"),
            &format!("{label} · Ricambio"),
            format!("{}   /   ≥ 0.4 1/h", val(f.air_change)),
            f.outcome,
        );
        a.report.flows.push(f);
    }
    let missing = c
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(i, z)| daylight::heated(c, *i) && !known.contains(&z.id))
        .map(|(i, _)| i + 1)
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        a.test(
            "air-common",
            "4.1",
            "Nicht zugeordnete beheizte Räume abgrenzen",
            "Verificare locali riscaldati non assegnati",
            concise(&missing),
            Outcome::Review,
        );
    }
    if !any {
        return;
    }
    for (index, &start) in services::VENT_ROWS.iter().enumerate() {
        let group = (index + 1) as u8;
        let sum = assigned.get(&group).copied();
        let q = get(AIR, &format!("G{}", start + 1)).filter(|n| *n > 0.);
        if q.is_none() && sum.is_none() {
            continue;
        }
        let contributors = a
            .report
            .flows
            .iter()
            .filter(|v| v.devices.contains_key(&group))
            .collect::<Vec<_>>();
        if !contributors.is_empty() && contributors.iter().all(|v| v.valid && v.devices.len() == 1)
        {
            let volume = contributors.iter().map(|v| v.volume_m3).sum::<f64>();
            let offset = if services::thermo(index) { 11 } else { 6 };
            let entered = get(AIR, &format!("G{}", start + offset)).filter(|n| *n > 0.);
            a.test(
                &format!("vent-volume-{group}"),
                "4.1",
                &format!("Gerätezeile {group} · Raumvolumen und Formulareingabe"),
                &format!("Riga {group} · volume dei locali e dato del modulo"),
                format!("{}   /   {} m³", num(volume), val(entered)),
                match entered {
                    Some(v) if (v - volume).abs() < 0.005 => Outcome::Met,
                    Some(_) => Outcome::Review,
                    None => Outcome::Missing,
                },
            );
        }
        let state = match (sum, q) {
            (Some(actual), Some(cap)) if (actual - cap).abs() <= 1e-7 => Outcome::Met,
            (Some(actual), Some(cap)) if actual > cap => Outcome::Failed,
            (Some(_), None) => Outcome::Failed,
            _ => Outcome::Review,
        };
        a.test(
            &format!("vent-allocation-{group}"),
            "4.1",
            &format!("Gerätezeile {group} · Verteilung und Auslegung"),
            &format!("Riga {group} · Distribuzione e progetto"),
            format!("{}   /   {} m³/h", val(sum), val(q)),
            state,
        );
    }
}

pub(super) fn export(dir: &Path, r: &Review, l: Lang) -> Result<()> {
    if r.flows.is_empty() {
        return Ok(());
    }
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Luftwechsel.csv"))?;
    w.write_record([
        l.t("Einheit", "Unità"),
        l.t("Bezeichnung", "Nome"),
        l.t("Räume", "Locali"),
        l.t("Netto m²", "Netta m²"),
        l.t("Volumen m³", "Volume m³"),
        l.t("Erforderlich m³/h", "Richiesta m³/h"),
        l.t(
            "Zuordnung je Gerätezeile m³/h",
            "Assegnazione per riga m³/h",
        ),
        l.t("Auslegung m³/h", "Progetto m³/h"),
        "n 1/h",
        l.t("Luftwechsel", "Ricambio"),
    ])?;
    for f in &r.flows {
        let value = |x: Option<f64>| x.map(|v| l.num(v, 6)).unwrap_or_default();
        let devices = f
            .devices
            .iter()
            .map(|(n, q)| format!("{n} · {}", l.num(*q, 3)))
            .collect::<Vec<_>>()
            .join(" / ");
        w.write_record([
            format!("U{}", f.unit),
            f.name.clone(),
            concise(&f.zones),
            value(f.valid.then_some(f.area_m2)),
            value(f.valid.then_some(f.volume_m3)),
            value(f.valid.then_some(f.demand_m3h)),
            devices,
            value(f.design_m3h),
            value(f.air_change),
            f.outcome.label(l).to_owned(),
        ])?;
    }
    w.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alternating_capacity_and_assignment() -> Result<()> {
        let mut m = Audit::default();
        m.measures.insert("vent_ref".into(), 60.);
        assert_eq!(available(&m, 0, Some(3.)), Some(180.));
        m.indoor.alternating.insert(1);
        assert_eq!(available(&m, 0, Some(3.)), Some(90.));
        assert_eq!(available(&m, 0, Some(0.5)), None);
        let p = Project::new_room("D", 9., 4., 3.)?;
        let c = &p.cases[0];
        let room = &c.model.zones[0];
        let mut u = Unit {
            id: 1,
            name: "W1".into(),
            route: Route::Mechanical,
            zones: BTreeSet::from([room.id.clone()]),
            supply: BTreeMap::from([(1, room.volume * 0.4)]),
            ..Default::default()
        };
        assert_eq!(unit_flow(c, &u).outcome, Outcome::Met);
        u.supply.insert(1, room.volume * 0.39);
        assert_eq!(unit_flow(c, &u).outcome, Outcome::Failed);
        m.indoor.units.push(u.clone());
        m.indoor.validate()?;
        u.id = 2;
        m.indoor.units.push(u);
        assert!(m.indoor.validate().is_err());
        m.indoor.units.truncate(1);
        let mut a = Assess {
            cfg: &m,
            ref_id: "1367",
            report: Default::default(),
        };
        audit(&mut a, c, &|_, addr| (addr == "G13").then_some(1.));
        assert!(
            a.report
                .checks
                .iter()
                .any(|q| q.id == "nature-vent-allocation-1" && q.outcome == Outcome::Failed)
        );
        Ok(())
    }
}
