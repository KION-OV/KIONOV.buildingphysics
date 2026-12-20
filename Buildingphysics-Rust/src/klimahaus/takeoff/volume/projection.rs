//! Project the measured deck panels in plan, preserving the same splits at
//! the ridge as the area check. A fraction alone has no known XY boundary.
use super::*;

pub(crate) struct Projection {
    pub parts: Vec<Vec<Pt>>,
    pub holes: Vec<Vec<Pt>>,
    pub interior: bool,
}

fn project(inv: &Inventory, b: &Base<'_>, d: &decks::Panel) -> Option<Projection> {
    let mut holes = Vec::new();
    if let Some(shaft) = inv
        .shafts
        .iter()
        .find(|r| r.open() && r.id == d.id && r.floor == b.cell.floor)
    {
        if !shaft.entry.whole {
            return Some(Projection {
                parts: vec![shaft.points.clone()],
                interior: false,
                holes,
            });
        }
    } else {
        if d.share.is_some_and(|x| (x - 1.).abs() > 1e-8) {
            return None;
        }
        for r in inv.shafts.iter().filter(|r| r.open() && r.key == d.source) {
            if r.entry.whole {
                return None;
            }
            holes.push(r.points.clone());
        }
    }
    if inv.exterior.is_none()
        && d.slope_deg.abs() < 1e-8
        && holes.is_empty()
        && !close(b.footprint_m2, d.projection_m2?)
        && let Some(ring) = &b.cell.net_ring
        && close(area(ring), d.projection_m2?)
    {
        return Some(Projection {
            parts: vec![ring.clone()],
            holes,
            interior: true,
        });
    }
    let mut parts = vec![];
    section(&b.rings, b.profile, None, &mut parts)?;
    if d.slope_deg > 1e-8 {
        let side =
            d.id.rsplit_once('-')?
                .1
                .parse::<usize>()
                .ok()?
                .checked_sub(1)?;
        let right = |p: &Part| p.strip.centre().x > b.profile.ridge_m;
        let selected = [false, true]
            .into_iter()
            .filter(|&v| parts.iter().any(|p| right(p) == v))
            .nth(side)?;
        parts.retain(|p| right(p) == selected);
    }
    let n = DVec2::from_array(b.profile.normal);
    let parts = parts
        .into_iter()
        .map(|p| {
            p.strip
                .outline()
                .into_iter()
                .map(|v| (n * v.x + n.perp() * v.y).into())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    Some(Projection {
        parts,
        holes,
        interior: false,
    })
}

pub(crate) fn projections(inv: &Inventory, v: &Sheet) -> BTreeMap<String, Projection> {
    let Some(base) = sources(inv, v.floor) else {
        return BTreeMap::new();
    };
    let by_room = base
        .iter()
        .map(|b| (b.cell.index + 1, b))
        .collect::<BTreeMap<_, _>>();
    v.decks
        .iter()
        .filter_map(|d| {
            let p = project(inv, by_room.get(&d.room?)?, d)?;
            let a = p.parts.iter().map(|s| area(s)).sum::<f64>()
                - p.holes.iter().map(|s| area(s)).sum::<f64>();
            (a > 0. && close(a, d.projection_m2?)).then(|| (d.id.clone(), p))
        })
        .collect()
}
