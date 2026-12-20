//! Model-space sheets. Sizes are related to the plotted scale so linework can
//! be reused by Plan, PDF and DXF without changing the measured geometry.
use super::*;
use glam::DVec2;

pub(crate) mod chain;

/// Two edge lines with a common key describe each stair. The upper floor
/// has its own opening polygon, which may be shorter than the flight.
pub(super) fn room_anchors(inv: &mut Inventory, m: &Model) {
    let mut bounds = BTreeMap::new();
    for obj in inv.shapes.iter().filter(|v| {
        matches!(v.layer, "KH-STEP" | "KH-STAIR") && v.key.starts_with("stair/")
            || matches!(v.layer, "KH-ABOVE" | "KH-VOID")
    }) {
        let entry = bounds
            .entry((obj.floor, obj.key.clone()))
            .or_insert((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)));
        for p in &obj.points {
            entry.0 = entry.0.min(p.v());
            entry.1 = entry.1.max(p.v());
        }
    }
    let mut by_floor: BTreeMap<usize, Vec<_>> = BTreeMap::new();
    for ((floor, _), b) in bounds {
        by_floor.entry(floor).or_default().push(b);
    }
    for (sh, z) in inv
        .shapes
        .iter_mut()
        .filter(|s| matches!(s.layer, "KH-ZONE" | "KH-COLD"))
        .zip(&m.zones)
    {
        let obstacles = by_floor.get(&z.floor).map_or(&[][..], Vec::as_slice);
        sh.anchor = room_anchor(z, obstacles).into();
    }
}

/// Keep room numbers away from recesses and narrow corridors.
/// Scale the vertical clearance to represent a horizontal text block.
pub(super) fn room_anchor(z: &Zone, stair: &[(DVec2, DVec2)]) -> DVec2 {
    let (a, b) = z.bounds();
    let middle = (a + b) * 0.5;
    let cuts = stair
        .iter()
        .filter(|(lo, hi)| hi.x > a.x && hi.y > a.y && lo.x < b.x && lo.y < b.y)
        .collect::<Vec<_>>();
    if cuts.is_empty() && z.contains(middle) {
        return middle;
    }
    let poly = z.outline();
    let scale = DVec2::new(1., 2.8);
    let mut best = (0., z.center());
    for i in 1..16 {
        let y = a.y + (b.y - a.y) * i as f64 / 16.;
        let mut spans = super::views::spans(poly, y);
        for &&(lo, hi) in &cuts {
            if y >= lo.y && y <= hi.y {
                spans = spans
                    .into_iter()
                    .flat_map(|(x1, x2)| [(x1, x2.min(lo.x)), (x1.max(hi.x), x2)])
                    .filter(|(x1, x2)| x1 < x2)
                    .collect();
            }
        }
        for &(x1, x2) in spans.iter().take(48) {
            let p = DVec2::new((x1 + x2) * 0.5, y);
            let distance = poly
                .iter()
                .zip(poly.iter().cycle().skip(1))
                .map(|(x, y)| {
                    let v = (y.v() - x.v()) * scale;
                    let delta = (p - x.v()) * scale;
                    (delta - v * (v.dot(delta) / v.length_squared().max(1e-14)).clamp(0., 1.))
                        .length()
                })
                .fold(f64::INFINITY, f64::min);
            let distance = cuts
                .iter()
                .map(|&&(lo, hi)| ((p - p.clamp(lo, hi)) * scale).length())
                .fold(distance, f64::min);
            let score = distance - 0.01 * p.distance(middle);
            if score > best.0 {
                best = (score, p);
            }
        }
    }
    best.1
}

/// Intersection of the clear-height plane in A.3 with both roof halves.
/// At one level the heated rooms share the roof body. Use the gross contour
/// and odd/even intersections, so open courtyards stay clear.
pub(super) fn height_lines(inv: &mut Inventory, m: &Model) {
    let Some(ext) = &inv.exterior else { return };
    let mut seen = BTreeSet::new();
    for roof in ext.roofs.values() {
        let floor = roof.floor;
        let f = &roof.slope;
        let z = m.zones[roof.zone].z;
        if f.rise.abs() < 1e-10 || !seen.insert((floor, z.to_bits())) {
            continue;
        }
        let Some(band) = ext.bands.get(&floor) else {
            continue;
        };
        let normal = DVec2::from_array(f.normal);
        let tangent = DVec2::new(normal.y, -normal.x);
        let half = (f.ridge_z - z - 1.5) / f.rise;
        if half < 0. {
            continue;
        }
        let transform = |p: &Pt| Pt {
            x: p.v().dot(tangent),
            y: p.v().dot(normal),
        };
        let loops = band
            .outer
            .iter()
            .map(|q| q.iter().map(transform).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        for (i, d) in [f.ridge - half, f.ridge + half].into_iter().enumerate() {
            if i == 1 && half < 0.0005 {
                continue;
            }
            let mut hits = loops
                .iter()
                .flat_map(|poly| super::views::spans(poly, d))
                .flat_map(|(a, b)| [a, b])
                .collect::<Vec<_>>();
            hits.sort_by(f64::total_cmp);
            for (j, pair) in hits.chunks_exact(2).enumerate() {
                if pair[1] - pair[0] < 0.001 {
                    continue;
                }
                let a = normal * d + tangent * pair[0];
                let b = normal * d + tangent * pair[1];
                inv.shapes.push(Shape {
                    floor,
                    layer: "KH-HEAD",
                    points: vec![a.into(), b.into()],
                    closed: false,
                    anchor: ((a + b) * 0.5).into(),
                    label: "h = 1.50 m".into(),
                    key: format!("height/{floor}/{i}/{j}"),
                });
            }
        }
    }
}

impl Shape {
    pub fn annotation(&self) -> bool {
        matches!(
            self.layer,
            "KH-SIZE" | "KH-CUT" | "KH-NORTH" | "KH-EXTEND" | "KH-CHAIN" | "KH-MARK"
        )
    }
}
pub(crate) fn sheet(shapes: &[&Shape], gross: bool) -> (DVec2, DVec2, f64) {
    let (a, b) = shapes
        .iter()
        .filter(|s| !s.annotation())
        .flat_map(|s| &s.points)
        .fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
        );
    let need = ((b.x - a.x) / 344.).max((b.y - a.y) / 342.) * 72000. / 25.4;
    (a, b, scale(need, gross))
}

pub(crate) fn scale(need: f64, gross: bool) -> f64 {
    [25., 50., 75., 100., 125., 150., 200., 250., 500., 1000.]
        .into_iter()
        .find(|f| *f >= need && (!gross || *f >= 100.))
        .unwrap_or_else(|| need.ceil())
}
pub(super) fn ground_plans(inv: &mut Inventory, m: &Model) {
    for &floor in inv.floors.keys() {
        let base = inv
            .shapes
            .iter()
            .filter(|s| s.floor == floor)
            .collect::<Vec<_>>();
        let (lo, hi, scale) = sheet(&base, inv.exterior.is_some());
        // One point at the plotted scale in metres.
        let u = scale * 25.4 / 72000.;
        let (chain, incomplete) = chain::floor(inv, m, floor, lo, hi, u);
        if incomplete {
            inv.issues.push("plan-chain".to_owned());
        }
        let mut add =
            |layer: &'static str, points: Vec<DVec2>, p: DVec2, label: String, id: &str| {
                inv.shapes.push(Shape {
                    floor,
                    layer,
                    points: points.into_iter().map(Into::into).collect(),
                    closed: false,
                    anchor: p.into(),
                    label,
                    key: format!("plan/{floor}/{id}"),
                });
            };
        let x = DVec2::X;
        let y = DVec2::Y;
        let w = hi.x - lo.x;
        let h = hi.y - lo.y;
        for (dir, out, length, prefix, offset) in [(x, -y, w, "x", 54.), (y, -x, h, "y", 57.)] {
            let a = lo + out * (offset * u);
            let b = a + dir * length;
            add(
                "KH-SIZE",
                vec![a, b],
                (a + b) * 0.5 + out * if prefix == "x" { 10. * u } else { 14. * u },
                format!("{length:.2}"),
                prefix,
            );
            for end in [a, b] {
                add(
                    "KH-EXTEND",
                    vec![end - out * (12. * u), end + out * (5. * u)],
                    end,
                    String::new(),
                    prefix,
                );
                let d = (x + y) * (2.6 * u);
                add(
                    "KH-EXTEND",
                    vec![end - d, end + d],
                    end,
                    String::new(),
                    prefix,
                );
            }
        }
        if let Some(angle) = inv.north_deg {
            let r = angle.to_radians();
            let n = DVec2::new(r.sin(), r.cos());
            let e = DVec2::new(r.cos(), -r.sin());
            let center = hi + x * (38. * u) + y * (25. * u);
            let tip = center + n * (13. * u);
            let foot = center - n * (12. * u);
            add(
                "KH-NORTH",
                vec![foot, tip],
                center + n * (21. * u),
                "N".into(),
                "north",
            );
            add(
                "KH-NORTH",
                vec![
                    tip - (n * 10. + e * 4.) * u,
                    tip,
                    tip - (n * 10. - e * 4.) * u,
                ],
                tip,
                String::new(),
                "north",
            );
        }
        for view in inv.views.iter().filter(|v| v.cut_y_m.is_some()) {
            let x = view.cut_axis.map(|p| p.v()).unwrap_or(DVec2::X);
            let y = x.perp();
            let origin = y * view.cut_y_m.unwrap_or_default();
            let mut start = f64::NEG_INFINITY;
            let mut end = f64::INFINITY;
            for k in 0..2 {
                if x[k].abs() < 1e-10 {
                    if !(lo[k]..=hi[k]).contains(&origin[k]) {
                        start = f64::INFINITY;
                    }
                    continue;
                }
                let a = (lo[k] - origin[k]) / x[k];
                let b = (hi[k] - origin[k]) / x[k];
                start = start.max(a.min(b));
                end = end.min(a.max(b));
            }
            if end - start <= 0.001 {
                continue;
            }
            let a = origin + x * (start - 21. * u);
            let b = origin + x * (end + 21. * u);
            let id = view.code.as_str();
            let tag = id.rsplit('-').next().unwrap_or("A");
            add("KH-CUT", vec![a, b], a, String::new(), id);
            for end in [a, b] {
                add(
                    "KH-CUT",
                    vec![end + y * (11. * u), end],
                    end + y * (18. * u),
                    tag.into(),
                    id,
                );
                add(
                    "KH-CUT",
                    vec![
                        end + (y * 6. - x * 2.5) * u,
                        end,
                        end + (y * 6. + x * 2.5) * u,
                    ],
                    end,
                    String::new(),
                    id,
                );
            }
        }
        inv.shapes.extend(chain);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stair_not_covered_by_stamp() -> Result<()> {
        let p = Project::new_room("D", 9., 4., 3.)?;
        let z = &p.cases[0].model.zones[0];
        let (lo, hi) = z.bounds();
        let mid = (lo + hi) * 0.5;
        let pos = room_anchor(
            z,
            &[(DVec2::new(mid.x - 0.8, lo.y), DVec2::new(mid.x + 0.8, hi.y))],
        );
        assert!(z.contains(pos) && (pos.x - mid.x).abs() > 2.);
        Ok(())
    }
    #[test]
    fn low_attic_area_and_headroom_lines() -> Result<()> {
        use crate::library::joints::{Body, Storey};
        let mut p = Project::new_room("D", 9., 4., 3.)?;
        let m = &mut p.cases[0].model;
        let ring = vec![[-0.36, -0.36], [9.36, -0.36], [9.36, 4.36], [-0.36, 4.36]];
        let pitch = 0.5f64.atan().to_degrees();
        m.shell.levels.push(Storey {
            id: "base".into(),
            name: "0".into(),
            z: 0.,
            clear: 3.,
            slab: 0.33,
            outline: ring.clone(),
        });
        m.shell.boundary.insulated_roof = Some("attic".into());
        m.shell.bodies.push(Body {
            id: "attic".into(),
            name: "Roof".into(),
            kind: "roof".into(),
            floor: Some(0),
            z: 0.8,
            depth: 0.36,
            pitch,
            normal: [1., 0.],
            ridge: 4.5,
            ring,
            holes: vec![],
            area: 9.72 * 4.72 / pitch.to_radians().cos(),
        });
        let inv = derive(&p, &p.cases[0])?;
        let lines = inv
            .shapes
            .iter()
            .filter(|s| s.layer == "KH-HEAD")
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 2);
        for (i, s) in lines.iter().enumerate() {
            let a = s.points[0].v();
            let b = s.points[1].v();
            assert!((a.x - [1.04, 7.96][i]).abs() < 1e-6);
            assert!((a.distance(b) - 4.72).abs() < 1e-6);
        }
        let sheet = crate::klimahaus::takeoff::Floor::make(&inv, 0, true);
        assert!(sheet.exterior && sheet.equal);
        assert!((sheet.projection_m2.unwrap() - 9.72 * 4.72).abs() < 1e-6);
        assert_eq!(sheet.deductions.len(), 1);
        assert!(matches!(
            sheet.deductions[0].reason,
            crate::klimahaus::takeoff::Reason::Height
        ));
        assert!((sheet.deductions[0].m2 - 2. * 1.4 * 4.72).abs() < 1e-6);
        assert!((sheet.calculated_m2.unwrap() - 6.92 * 4.72).abs() < 1e-6);
        let ext = inv.exterior.unwrap();
        assert!((ext.space_m2[0] - 6.92 * 4.72).abs() < 1e-6);
        assert!(ext.issues.contains("attic-height"));
        p.cases[0].model.shell.bodies[0].z = 0.2;
        assert!(derive(&p, &p.cases[0]).is_err());
        Ok(())
    }
    #[test]
    fn drawing_orientation_and_dimensions() -> Result<()> {
        let mut p = Project::new_room("D", 9., 4., 3.)?;
        p.site.north = 90.;
        p.site.oriented = false;
        let c = &p.cases[0];
        let unknown = derive(&p, c)?;
        assert!(unknown.issues.iter().any(|q| q == "north"));
        assert!(!unknown.shapes.iter().any(|s| s.layer == "KH-NORTH"));
        let inv = derive_with(
            &p,
            c,
            &static137::Settings {
                north_confirmed: true,
                ..Default::default()
            },
        )?;
        let arrow = inv
            .shapes
            .iter()
            .find(|s| s.layer == "KH-NORTH" && s.label == "N")
            .unwrap();
        let d = arrow.points[1].v() - arrow.points[0].v();
        assert!(d.x > 0. && d.y.abs() < 1e-8);
        let dims: Vec<_> = inv.shapes.iter().filter(|s| s.layer == "KH-SIZE").collect();
        assert_eq!(dims.len(), 2);
        let gross = inv.exterior.as_ref().unwrap();
        for (i, s) in dims.iter().enumerate() {
            let len = s.points[0].v().distance(s.points[1].v());
            assert!((len - [9.72, 4.72][i]).abs() < 1e-6);
        }
        assert!((gross.space_m2[0] - 9.72 * 4.72).abs() < 1e-6);
        assert!(
            inv.shapes
                .iter()
                .any(|s| s.layer == "KH-CUT" && s.label == "A")
        );
        Ok(())
    }
}
