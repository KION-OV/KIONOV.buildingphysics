//! Air change and fan capacity for each design air stream in the form.
use super::*;

pub const UNITS: usize = services::VENT_ROWS.len();
pub fn name(base: &str, i: usize) -> String {
    if i == 0 {
        base.to_string()
    } else {
        format!("{base}_{}", i + 1)
    }
}
pub fn active(plan: &Plan, i: usize) -> bool {
    let start = services::VENT_ROWS[i];
    [
        ("D", start),
        ("G", start + 1),
        ("G", start + if services::thermo(i) { 11 } else { 6 }),
    ]
    .iter()
    .any(|(col, r)| {
        plan.fields
            .get(&format!("{AIR}!{col}{r}"))
            .and_then(Input::number)
            .is_some_and(|x| x > 0.)
    })
}
pub(super) fn capacity_id(id: &str) -> Option<&str> {
    let (base, num) = id.rsplit_once('_')?;
    let n = num.parse::<usize>().ok()?;
    ((2..=UNITS).contains(&n) && matches!(base, "vent_ref" | "vent_max") && num == n.to_string())
        .then_some(base)
}
fn capacity(reference: Option<f64>, maximum: Option<f64>) -> Option<f64> {
    reference
        .zip(maximum)
        .filter(|(r, m)| *m > 0. && *r > 0.)
        .map(|(r, m)| 100. * r / m)
}
pub(super) fn audit(
    a: &mut Assess<'_>,
    dwelling: bool,
    get: &impl Fn(&str, &str) -> Option<f64>,
) -> usize {
    let m = a.cfg;
    let min = if dwelling {
        flow::RESIDENTIAL_RATE
    } else {
        1.5_f64.max(m.value("air_minimum").unwrap_or_default())
    };
    let mut count = 0usize;
    for (i, &start) in services::VENT_ROWS.iter().enumerate() {
        let offset = |n: u32| get(AIR, &format!("G{}", start + n));
        let overall = get(AIR, &format!("D{start}"));
        let thermo = services::thermo(i);
        let vol = offset(if thermo { 11 } else { 6 }).filter(|v| *v > 0.);
        let design = offset(1).filter(|v| *v > 0.);
        if design.is_none() && vol.is_none() && !overall.is_some_and(|n| n > 0.) {
            continue;
        }
        count += 1;
        let number = i + 1;
        let row = start + 1;
        if dwelling
            && let Some(group) = &mut a.report.mechanical
            && let Some(device) = group.rows.iter_mut().find(|r| r.number as usize == number)
        {
            device.nature = device.nature_flow();
        }
        a.limit(
            &format!("vent-{row}"),
            "4.1",
            &format!("Luftwechsel · Gerät {number}"),
            &format!("Ricambio · unità {number}"),
            design.zip(vol).map(|(q, v)| q / v),
            "≥",
            min,
            "1/h",
        );
        let recovery = offset(if thermo { 4 } else { 2 });
        a.test(
            &format!("hr-{row}"),
            "4.1",
            &format!("Rückgewinnung oder CO₂-Regelung · Gerät {number}"),
            &format!("Recupero o regolazione CO₂ · unità {number}"),
            format!("{} %", val(recovery)),
            if recovery.is_some_and(|x| x > 0. && x <= 100.) {
                Outcome::Met
            } else if dwelling && m.has("co2_control") {
                Outcome::Review
            } else {
                observed(recovery.map(|_| false))
            },
        );
        let reference = m.capacity(i, false);
        let effective = flow::available(m, i, overall);
        let alternating = m.alternating(i);
        if alternating || overall.is_some_and(|n| n > 1.) {
            let previous = a.ref_id;
            a.ref_id = "1223";
            let factor = if alternating { "0.5" } else { "1" };
            a.test(
                &format!("nature-vent-reference-{number}"),
                "Nature · 4.1",
                &format!("Gerätezeile {number} · wirksamer Referenzluftstrom"),
                &format!("Riga {number} · portata di riferimento effettiva"),
                format!(
                    "{} × {} × {factor} = {} m³/h",
                    val(overall),
                    val(reference),
                    val(effective)
                ),
                if effective.is_some() {
                    Outcome::Review
                } else {
                    Outcome::Missing
                },
            );
            a.ref_id = previous;
        }
        a.test(
            &name("vent-ref", i),
            "4.1",
            &format!("Referenzluftstrom · Gerät {number}"),
            &format!("Portata di riferimento · unità {number}"),
            format!("{}   /   ≥ {} m³/h", val(effective), val(design)),
            observed(effective.zip(design).map(|(r, q)| r >= q)),
        );
        if dwelling {
            a.limit(
                &name("vent-max", i),
                "4.1",
                &format!("Referenz zu Maximalstrom · Gerät {number}"),
                &format!("Riferimento rispetto al massimo · unità {number}"),
                capacity(reference, m.capacity(i, true)),
                "≤",
                70.,
                "%",
            );
        }
        if overall.is_some_and(|q| q > 1.) || thermo {
            a.test(
                &format!("vent-group-{row}"),
                "4.1",
                "Volumenströme je Betriebsart und Gerät",
                "Portate per modalità e unità",
                format!("{} · {} m³/h", val(overall), val(design)),
                Outcome::Review,
            );
        }
    }
    if m.has("no_vent") && dwelling {
        if count > 0 {
            a.test(
                "vent-conflict",
                "4.1",
                "Geräte trotz Angabe ohne Lüftung",
                "Unità presenti con ventilazione dichiarata assente",
                count.to_string(),
                Outcome::Review,
            );
        }
    }
    if count == 0
        && dwelling
        && (m.has("no_vent")
            || !m.indoor.units.is_empty()
                && m.indoor
                    .units
                    .iter()
                    .all(|u| matches!(u.route, air::Route::Products | air::Route::Measurement)))
    {
        return count;
    }
    if count == 0 {
        a.test(
            "vent",
            "4.1",
            "Auslegung Lüftung",
            "Dimensionamento ventilazione",
            "–".into(),
            Outcome::Missing,
        );
    }
    a.doc(
        "vent-report",
        "4.1",
        "Luftwechsel pro Einheit und Datenblätter",
        "Ricambio per unità e schede tecniche",
    );
    count
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_units_and_limits() {
        assert_eq!(capacity_id("vent_max_13"), Some("vent_max"));
        for k in [
            "vent_ref_0",
            "vent_ref_01",
            "vent_ref_14",
            "vent_ref_+1",
            "vent_2",
        ] {
            assert_eq!(capacity_id(k), None);
        }
        assert_eq!(capacity(Some(140.), Some(200.)), Some(70.));
        assert_eq!(capacity(Some(141.), Some(200.)), Some(70.5));
        assert_eq!(capacity(None, Some(200.)), None);
        let mut cfg = Audit::default();
        for (k, v) in [
            ("vent_ref", 141.),
            ("vent_max", 200.),
            ("vent_ref_4", 210.),
            ("vent_max_4", 300.),
        ] {
            cfg.measures.insert(k.to_owned(), v);
        }
        cfg.validate().unwrap();
        let mut a = Assess {
            cfg: &cfg,
            report: Review::default(),
            ref_id: "1367",
        };
        audit(&mut a, true, &|_, addr| match addr {
            "G13" => Some(140.),
            "G18" => Some(400.),
            "G14" | "G57" => Some(80.),
            "G54" => Some(210.),
            "G64" => Some(500.),
            "G180" => Some(75.),
            _ => None,
        });
        let result = |id: &str| {
            a.report
                .checks
                .iter()
                .find(|c| c.id == format!("nature-{id}"))
                .unwrap()
                .outcome
        };
        assert_eq!(result("vent-13"), Outcome::Failed);
        assert_eq!(result("vent-54"), Outcome::Met);
        assert_eq!(result("vent-max"), Outcome::Failed);
        assert_eq!(result("vent-max_4"), Outcome::Met);
        assert_eq!(result("vent-180"), Outcome::Missing);
        assert_eq!(result("vent-ref_13"), Outcome::Missing);
    }
}
