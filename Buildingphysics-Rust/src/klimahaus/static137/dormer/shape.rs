use super::*;
fn hosts(inv: &Envelope, m: &Model, s: &Settings) -> Vec<Candidate> {
    let mut list = vec![];
    let Some(ext) = &inv.exterior else {
        return list;
    };
    for (source, v) in &ext.roofs {
        let r = &v.slope;
        let z = &m.zones[v.zone];
        if r.pitch_deg.abs() < 1e-8 || !adjacent::heated(m, v.zone) || adjacent::enclosed(s, z) {
            continue;
        }
        let normal = DVec2::from_array(r.normal);
        for side in &r.sides {
            let d = side.plan_deg.to_radians();
            let sign = (normal.dot(DVec2::new(d.sin(), d.cos())) * r.pitch_deg.signum()).signum();
            list.push(Candidate {
                zone: v.zone,
                floor: v.floor,
                key: format!("{source}@{:.6}", side.plan_deg.rem_euclid(360.)),
                source: source.clone(),
                normal,
                ridge: r.ridge,
                sign,
                plan_deg: side.plan_deg,
                pitch: side.tilt_deg,
                roof_m2: side.area_m2,
            });
        }
    }
    list.sort_by(|x, y| x.zone.cmp(&y.zone).then(x.plan_deg.total_cmp(&y.plan_deg)));
    list
}
/// Compute slots without the pending dormers. A user can correct a broken
/// assignment even when the previous calculation no longer completes.
pub fn candidates(p: &Project, c: &Case, s: &Settings) -> Result<Vec<Candidate>> {
    if s.envelope_manual || c.model.shell.boundary.insulated_roof.is_none() {
        return Ok(vec![]);
    }
    let mut tmp = s.clone();
    tmp.dormers = Survey::default();
    let inv = crate::klimahaus::derive_with(p, c, &tmp)?;
    let v = adjacent::thermal(c, &tmp);
    Ok(hosts(&inv, &v.model, &tmp))
}
pub fn proposal(m: &Model, s: &Survey, q: &Candidate) -> Option<Entry> {
    let z = m.zones.get(q.zone)?;
    let (lo, hi) = z.bounds();
    let span = hi - lo;
    if !span.is_finite() || span.min_element() < 0.01 {
        return None;
    }
    let round = |x: DVec2| (x * 1000.).round() / 1000.;
    let normal = q.normal * q.sign;
    let x_axis = normal.perp();
    let mut ring = Vec::with_capacity(4);
    for (half_width, half_depth) in [(1., 0.8), (0.7, 0.6), (0.4, 0.35), (0.2, 0.2)] {
        let (w, h) = (x_axis * half_width, normal * half_depth);
        for y in [0.5, 0.27, 0.73, 0.15, 0.85] {
            for x in [0.5, 0.27, 0.73, 0.15, 0.85] {
                let mid = lo + span * DVec2::new(x, y);
                ring.clear();
                ring.extend(
                    [mid - w - h, mid + w - h, mid + w + h, mid - w + h]
                        .map(|v| Pt::from(round(v))),
                );
                if q.contains(m, &ring)
                    && !s
                        .items
                        .iter()
                        .any(|e| e.room == z.id && polygon::overlap(&e.points, &ring))
                {
                    return Some(Entry {
                        room: z.id.clone(),
                        points: ring,
                        sides: vec![None],
                        ..Default::default()
                    });
                }
            }
        }
    }
    None
}
pub(in crate::klimahaus) fn apply(inv: &mut Envelope, m: &Model, s: &Settings) -> Result<()> {
    let survey = &s.dormers;
    if survey.empty() {
        return Ok(());
    }
    survey.check()?;
    ensure!(
        !s.envelope_manual,
        "A.9 · Modellhülle / Involucro del modello"
    );
    let slots = hosts(inv, m, s);
    for (n, item) in survey.items.iter().enumerate() {
        let id = format!("DG-{:02}", n + 1);
        let mut matches = slots
            .iter()
            .filter(|v| m.zones[v.zone].id == item.room && v.contains(m, &item.points));
        let q=matches.next().filter(|_|matches.next().is_none()).with_context(||format!("{id} · A.9 · Kontur einer geneigten Dachfläche zuordnen / Assegnare il contorno a una sola falda inclinata"))?;
        ensure!(
            !inv.dormers
                .iter()
                .any(|v| v.floor == q.floor && polygon::overlap(&v.entry.points, &item.points)),
            "{id} · A.9 · Doppelte Fläche / Superficie sovrapposta"
        );
        let projected_m2 = area(&item.points);
        let patch_m2 = q.section_m2(&item.points);
        let existing = inv
            .dormers
            .iter()
            .filter(|r| r.key == q.key)
            .map(|p| p.patch_m2)
            .sum::<f64>();
        ensure!(
            patch_m2 > 0. && existing + patch_m2 <= q.roof_m2 + 1e-7,
            "{id} · A.9 · Dachfläche / Superficie di copertura"
        );
        inv.dormers.push(Projection {
            id,
            room: q.zone + 1,
            floor: q.floor,
            key: q.key.clone(),
            source: q.source.clone(),
            pitch: q.pitch,
            plan_deg: q.plan_deg,
            north: inv.north_deg.filter(|_| !inv.north_assumed),
            projected_m2,
            patch_m2,
            roof_m2: q.roof_m2,
            entry: item.clone(),
        });
    }
    Ok(())
}
