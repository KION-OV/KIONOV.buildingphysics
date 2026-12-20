use super::*;
use Outcome::{Exception, Failed, Met, Missing};

fn all(values: impl IntoIterator<Item = Outcome>) -> Outcome {
    let mut result = Met;
    for x in values {
        match x {
            Failed => return Failed,
            Met | Exception => (),
            _ => result = Missing,
        }
    }
    result
}
fn expect(value: Option<bool>) -> Outcome {
    match value {
        None => Missing,
        Some(false) => Failed,
        Some(true) => Met,
    }
}
pub(super) fn glazing(pos: &Projection, g: &Glazing, i: usize, zone: &str) -> Window {
    let azimuth = pos
        .north
        .map(|n| (g.plan_deg.unwrap_or(pos.plan_deg) - n).rem_euclid(360.));
    let direction = azimuth.map(sun::direction);
    let exception = if zone == "F" {
        Some("F".into())
    } else if direction == Some(0) {
        Some("N".into())
    } else {
        None
    };
    let shade = if exception.is_some() {
        Exception
    } else if direction.is_none() && g.protected != Some(true) {
        Missing
    } else {
        expect(g.protected)
    };
    Window {
        id: format!("{}-F{:02}", pos.id, i + 1),
        input: g.clone(),
        azimuth,
        direction,
        area: g.width.zip(g.height).map(|(a, b)| a * b),
        exception,
        shade,
    }
}
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8
}
pub(super) fn compare(u: Option<f64>, sides: &[Option<f64>]) -> Outcome {
    if sides.is_empty() {
        return Missing;
    }
    all(sides
        .iter()
        .map(|&v| expect(u.zip(v).map(|(x, y)| same(x, y)))))
}
fn assess(pos: &Projection, roof: Option<&opaque::Summary>, zone: &str) -> Row {
    let q = &pos.entry;
    let host = roof.and_then(|s| {
        s.rows
            .iter()
            .find(|r| r.key == pos.key && r.source == pos.source)
    });
    let a = host.and_then(|q| roof?.assembly(q));
    let roof_u = a.and_then(|r| r.u).filter(|v| *v > 0.);
    let area_ok = host.is_some_and(|r| {
        r.area.is_some_and(|x| same(x, pos.roof_m2))
            && r.inclination.is_some_and(|x| same(x, pos.pitch))
            && pos
                .north
                .is_none_or(|n| r.direction == Some(sun::direction(pos.plan_deg - n)))
            && a.is_some_and(|v| matches!(v.code, 7 | 8))
    });
    let match_u = compare(roof_u, &q.sides);
    let windows = q
        .windows
        .iter()
        .enumerate()
        .map(|(i, g)| glazing(pos, g, i, zone))
        .collect::<Vec<_>>();
    let shelter = if q.unglazed {
        Exception
    } else if windows.is_empty() {
        Missing
    } else if windows.iter().all(|w| w.shade == Exception) {
        Exception
    } else {
        all(windows.iter().map(|w| w.shade))
    };
    let outcome = all([
        if q.confirmed { Met } else { Missing },
        expect(Some(area_ok)),
        match_u,
        expect(q.junction),
        shelter,
    ]);
    Row {
        position: pos.clone(),
        row: host.map(|v| v.row),
        sheet: a.map(|r| r.sheet),
        roof_u,
        area_ok,
        match_u,
        shelter,
        windows,
        outcome,
    }
}
pub fn read(
    survey: &Survey,
    positions: &[Projection],
    roof: Option<&opaque::Summary>,
) -> Option<Summary> {
    if survey.empty() {
        return None;
    }
    let zone = roof.map(|s| s.zone.clone()).unwrap_or_default();
    let climate = match zone.as_str() {
        "E" | "F" => Met,
        "A" | "B" | "C" | "D" => Failed,
        _ => Missing,
    };
    let count = if positions.is_empty()
        || positions.len() != survey.items.len()
        || survey.total.is_some_and(|n| n != positions.len())
    {
        Failed
    } else if !survey.all_confirmed || survey.total.is_none() {
        Missing
    } else {
        Met
    };
    let rows = positions
        .iter()
        .map(|v| assess(v, roof, &zone))
        .collect::<Vec<_>>();
    let outcome = all([climate, count]
        .into_iter()
        .chain(rows.iter().map(|q| q.outcome)));
    Some(Summary {
        total: survey.total,
        all_confirmed: survey.all_confirmed,
        zone,
        climate,
        count,
        outcome,
        rows,
    })
}
