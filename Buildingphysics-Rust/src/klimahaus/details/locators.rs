//! Positions of measured joints. Leaders and tags remain in model coordinates
//! for DXF and editable plan views. Coincident projections use separate sheets.
use super::*;

#[derive(Serialize)]
pub struct Locator {
    pub code: String,
    pub floor: usize,
    pub name: String,
    pub scale: f64,
    pub centre: Pt,
    pub ids: Vec<String>,
    pub shapes: Vec<Shape>,
}

fn midpoint(item: &Occurrence) -> DVec2 {
    let [a, b] = [item.line.a, item.line.b];
    DVec2::new((a[0] + b[0]) / 2., (a[1] + b[1]) / 2.)
}
fn class(k: Kind) -> usize {
    match k {
        Kind::Corner | Kind::Reentrant | Kind::Seam | Kind::Partition => 0,
        Kind::Ground => 1,
        Kind::Slab | Kind::Exposed | Kind::Step | Kind::Balcony => 2,
        Kind::Roof => 3,
        Kind::Head | Kind::DoorHead => 4,
        Kind::Sill | Kind::Threshold => 5,
        Kind::Jamb | Kind::DoorJamb => 6,
    }
}
fn title(group: usize, l: Lang) -> &'static str {
    [
        l.t("Wandanschlüsse", "Nodi fra pareti"),
        l.t("Sockel", "Basamento"),
        l.t("Geschossdecken", "Solai"),
        l.t("Dachrand", "Bordo del tetto"),
        l.t("Stürze", "Architravi"),
        l.t("Brüstungen und Schwellen", "Davanzali e soglie"),
        l.t("Laibungen", "Spallette"),
    ][group]
}
fn place(values: &[f64], limit: f64, gap: f64) -> Vec<f64> {
    let mut res = vec![];
    let mut lo = -limit;
    for (i, &v) in values.iter().enumerate() {
        let hi = limit - gap * (values.len() - i - 1) as f64;
        let x = v.min(hi).max(lo);
        res.push(x);
        lo = x + gap;
    }
    res
}
pub(super) fn sheets(inv: &Inventory, d: &Schedule, l: Lang) -> Vec<Locator> {
    let mut sheets = vec![];
    let mut by = BTreeMap::<(usize, usize), Vec<&Occurrence>>::new();
    for x in &d.lines {
        by.entry((x.line.floor, class(x.line.kind)))
            .or_default()
            .push(x);
    }
    for ((floor, group), occurs) in by {
        let base = inv
            .shapes
            .iter()
            .filter(|s| s.floor == floor && !s.annotation())
            .collect::<Vec<_>>();
        let mut points = base
            .iter()
            .flat_map(|s| s.points.iter().map(|p| p.v()))
            .collect::<Vec<_>>();
        points.extend(
            occurs
                .iter()
                .flat_map(|p| [p.line.a, p.line.b])
                .map(|v| DVec2::new(v[0], v[1])),
        );
        let (lo, hi) = points.into_iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
        let centre = (lo + hi) * 0.5;
        let span = (hi - lo).max(DVec2::splat(1.));
        let need = (span.x / 350.).max(span.y / 305.) * 72000. / 25.4;
        let scale = [25., 50., 75., 100., 125., 150., 200., 250., 500., 1000.]
            .into_iter()
            .find(|f| *f >= need)
            .unwrap_or_else(|| need.ceil());
        let u = scale * 25.4 / 72000.;
        let mut bins: [Vec<&Occurrence>; 4] = std::array::from_fn(|_| vec![]);
        for x in occurs {
            let p = (midpoint(x) - centre) / span;
            let side = if p.y.abs() > p.x.abs() {
                usize::from(p.y > 0.)
            } else {
                2 + usize::from(p.x > 0.)
            };
            bins[side].push(x);
        }
        let mut batches: Vec<[Vec<&Occurrence>; 4]> = Vec::new();
        for (side, list) in bins.iter_mut().enumerate() {
            list.sort_by(|a, b| {
                let axis = usize::from(side >= 2);
                midpoint(a)[axis]
                    .total_cmp(&midpoint(b)[axis])
                    .then(a.id.cmp(&b.id))
            });
            for &item in list.iter() {
                let index = batches
                    .iter()
                    .position(|g| {
                        g[side].len() < 7
                            && g.iter().map(Vec::len).sum::<usize>() < 14
                            && g.iter()
                                .flatten()
                                .all(|other| midpoint(other).distance(midpoint(item)) > 7. * u)
                    })
                    .unwrap_or(batches.len());
                if index == batches.len() {
                    batches.push(std::array::from_fn(|_| vec![]));
                }
                batches[index][side].push(item);
            }
        }
        for (seq, bins) in batches.into_iter().enumerate() {
            let mut view = Locator {
                code: format!("KH-08-{floor:02}-{}-{:02}", group + 1, seq + 1),
                floor,
                scale,
                centre: centre.into(),
                name: title(group, l).into(),
                ids: vec![],
                shapes: vec![],
            };
            for s in &base {
                let mut shape = (*s).clone();
                shape.label.clear();
                view.shapes.push(shape);
            }
            for (side, list) in bins.iter().enumerate() {
                let axis = if side < 2 { DVec2::X } else { DVec2::Y };
                let normal = [-DVec2::Y, DVec2::Y, -DVec2::X, DVec2::X][side];
                let coords: Vec<_> = list
                    .iter()
                    .map(|item| (midpoint(item) - centre).dot(axis) / u)
                    .collect();
                let slots = if side < 2 {
                    place(&coords, 166., 53.)
                } else {
                    place(&coords, 146., 26.)
                };
                for (&event, t) in list.iter().zip(slots) {
                    let pos = midpoint(event);
                    let edge = span.dot(normal.abs()) * 0.5;
                    let shift = if side < 2 { 26. } else { 47. };
                    let anchor = centre + axis * (t * u) + normal * (edge + shift * u);
                    let end = anchor - normal * (if side < 2 { 11. } else { 25. } * u);
                    let elbow = pos + normal * ((centre - pos).dot(normal) + edge + 5. * u);
                    let mut add =
                        |layer: &'static str, points: Vec<DVec2>, closed: bool, label: String| {
                            view.shapes.push(Shape {
                                floor,
                                layer,
                                points: points.into_iter().map(Into::into).collect(),
                                closed,
                                anchor: anchor.into(),
                                label,
                                key: event.id.clone(),
                            })
                        };
                    let [a, b] = [event.line.a, event.line.b].map(|v| DVec2::new(v[0], v[1]));
                    if a.distance(b) > 0.001 {
                        add("KH-EDGE", vec![a, b], false, String::new());
                    }
                    let ring = (0..8)
                        .map(|k| {
                            pos + DVec2::from_angle(std::f64::consts::FRAC_PI_4 * (k as f64))
                                * 3.2
                                * u
                        })
                        .collect();
                    add("KH-POINT", ring, true, String::new());
                    add(
                        "KH-LEADER",
                        vec![pos + normal * (3.2 * u), elbow, end],
                        false,
                        String::new(),
                    );
                    let x = DVec2::X * 25. * u;
                    let y = DVec2::Y * 11. * u;
                    add(
                        "KH-TAG",
                        vec![
                            anchor - x - y,
                            anchor + x - y,
                            anchor + x + y,
                            anchor - x + y,
                        ],
                        true,
                        format!("{} / {}", event.id, event.detail),
                    );
                    view.ids.push(event.id.clone());
                }
            }
            sheets.push(view);
        }
    }
    sheets
}
#[cfg(test)]
mod tests {
    #[test]
    fn anchors() {
        let marks = super::place(&[-190., -170., -150., -132., 0., 47., 202.], 166., 53.);
        assert!(marks[0] >= -166. && marks[6] <= 166.);
        assert!(marks.windows(2).all(|w| w[1] - w[0] >= 53.));
    }
}
