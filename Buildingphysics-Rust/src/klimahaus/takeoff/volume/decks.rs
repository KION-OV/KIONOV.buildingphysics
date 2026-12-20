//! Horizontal envelope rows in the same order as the transfer. Reconstruct
//! each projection from its room and attributed exterior strips, before any
//! deduction for low headroom, double heights or enclosed ancillary rooms.
use super::*;
use envelope::{Kind, Row};

#[derive(Serialize)]
pub(crate) struct Panel {
    pub id: String,
    pub source: String,
    pub boundary: String,
    pub room: Option<usize>,
    pub azimuth: Option<f64>,
    pub share: Option<f64>,
    pub shaft_m2: f64,
    pub projection_m2: Option<f64>,
    pub slope_deg: f64,
    pub calculated_m2: Option<f64>,
    pub model_m2: f64,
    pub equal: bool,
}

fn roof(inv: &Inventory, row: &Row, b: &Base<'_>) -> Option<(f64, bool)> {
    let found = inv.exterior.as_ref()?.roofs.get(&row.source)?;
    if found.zone != b.cell.index || found.floor != row.floor {
        return None;
    }
    let p = b.profile;
    let mut parts = vec![];
    section(&b.rings, p, None, &mut parts)?;
    let mut sums = [0.; 2];
    for part in parts {
        let i = usize::from(part.strip.centre().x > p.ridge_m);
        sums[i] += part.projection_m2;
    }
    let (_, suffix) = row.id.rsplit_once('-')?;
    let index = suffix.parse::<usize>().ok()?.checked_sub(1)?;
    let (side, a) = sums
        .into_iter()
        .enumerate()
        .filter(|(_, a)| *a >= 1e-8)
        .nth(index)?;
    let raw = found.slope.sides.get(index)?;
    let sign = if (side == 0) ^ (p.pitch_deg < 0.) {
        -1.
    } else {
        1.
    };
    let [x, y] = p.normal;
    let plan = (sign * x).atan2(sign * y).to_degrees().rem_euclid(360.);
    let angle = |v: f64, w: f64| ((v - w + 180.).rem_euclid(360.) - 180.).abs() < 1e-6;
    let direction = match (inv.north_deg, row.azimuth) {
        (Some(n), Some(a)) => angle(plan - n, a),
        (None, None) => true,
        _ => false,
    };
    Some((
        a,
        direction
            && angle(plan, raw.plan_deg)
            && close(p.pitch_deg.abs(), row.tilt_deg)
            && close(a, raw.projected_m2),
    ))
}

fn slab(inv: &Inventory, key: &str, b: &Base<'_>) -> Option<(f64, Option<f64>)> {
    if let Some(ext) = &inv.exterior {
        let fraction = ext
            .prisms
            .get(b.cell.index)?
            .deck_shares
            .get(key)
            .copied()?;
        if fraction <= 0. || fraction > 1. + 1e-8 {
            return None;
        }
        Some((b.footprint_m2 * fraction, Some(fraction)))
    } else {
        Some((*inv.axis_decks.get(key)?, None))
    }
}
fn shaft(inv: &Inventory, r: &static137::shaft::Projection, b: &Base<'_>) -> Option<f64> {
    if r.entry.whole {
        Some(slab(inv, &r.key, b)?.0)
    } else {
        Some(area(&r.points))
    }
}
fn horizontal(inv: &Inventory, row: &Row, b: &Base<'_>) -> Option<(f64, Option<f64>, f64, bool)> {
    if matches!(row.kind, Kind::Shaft) {
        let r = inv.shafts.iter().find(|r| {
            r.open()
                && r.floor == row.floor
                && r.id == row.id
                && row.source == format!("A5/{}/{}", r.id, r.key)
        })?;
        let amount = shaft(inv, r, b)?;
        return Some((amount, None, amount, close(amount, r.area)));
    }
    if row.tilt_deg > 1e-8 && row.tilt_deg < 180. - 1e-8 {
        let (a, equal) = roof(inv, row, b)?;
        return Some((a, None, 0., equal));
    }
    let (a, share) = slab(inv, &row.source, b)?;
    let removed = inv
        .shafts
        .iter()
        .filter(|r| r.open() && r.key == row.source)
        .map(|r| shaft(inv, r, b))
        .sum::<Option<f64>>()?;
    Some((a - removed, share, removed, removed <= a + 1e-8))
}

pub(super) fn derive(
    inv: &Inventory,
    floor: usize,
    base: &[Base<'_>],
    shell: &envelope::Schedule,
) -> Vec<Panel> {
    let rooms: BTreeMap<_, _> = base.iter().map(|b| (b.cell.key.as_str(), b)).collect();
    shell
        .rows
        .iter()
        .filter(|r| r.floor == floor && !r.vertical())
        .map(|r| {
            let b = rooms.get(r.zone.as_str()).copied();
            let data = b.and_then(|z| horizontal(inv, r, z));
            let slope_deg = if r.tilt_deg <= 90. {
                r.tilt_deg
            } else {
                180. - r.tilt_deg
            };
            let projection_m2 = data.map(|(a, _, _, _)| a);
            let calculated_m2 = projection_m2
                .filter(|a| *a >= 0. && (0.0..89.).contains(&slope_deg))
                .map(|a| a / slope_deg.to_radians().cos());
            Panel {
                id: r.id.clone(),
                source: r.source.clone(),
                boundary: r.boundary.clone(),
                room: b.map(|b| b.cell.index + 1),
                azimuth: r.azimuth,
                share: data.and_then(|d| d.1),
                shaft_m2: data.map_or(0., |d| d.2),
                projection_m2,
                slope_deg,
                calculated_m2,
                model_m2: r.area_m2,
                equal: data.is_some_and(|d| d.3)
                    && calculated_m2.is_some_and(|a| close(a, r.area_m2)),
            }
        })
        .collect()
}

pub(super) fn check_roof(inv: &Inventory, floor: usize, parts: &[Part], panels: &[Panel]) -> bool {
    let Some(ext) = &inv.exterior else {
        return true;
    };
    if !ext.roofs.values().any(|r| r.floor == floor) {
        return true;
    }
    let projection: f64 = parts.iter().map(|p| p.projection_m2).sum();
    let area: f64 = parts
        .iter()
        .map(|p| p.projection_m2 / p.profile.pitch_deg.to_radians().cos())
        .sum();
    let roof: Vec<_> = panels.iter().filter(|p| p.boundary == "roof").collect();
    !roof.is_empty()
        && projection > 0.
        && close(
            roof.iter().filter_map(|p| p.projection_m2).sum(),
            projection,
        )
        && close(roof.iter().map(|p| p.model_m2).sum(), area)
}
