use super::*;
use glam::DVec2;
mod caps;
pub(super) mod lettering;
pub(super) mod native;

#[derive(Serialize)]
pub struct View {
    pub code: String,
    pub cut_y_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_axis: Option<Pt>,
    pub plan_angle_deg: Option<f64>,
    pub shapes: Vec<Shape>,
}
fn rect(
    z: &Zone,
    x0: f64,
    x1: f64,
    y: f64,
    h: f64,
    layer: &'static str,
    label: String,
    key: &str,
) -> Shape {
    let pos = |x, y| Pt { x, y };
    Shape {
        floor: z.floor,
        layer,
        points: vec![pos(x0, y), pos(x1, y), pos(x1, y + h), pos(x0, y + h)],
        closed: true,
        anchor: pos(
            (x0 + x1) / 2.,
            y + if layer == "KH-WALL" { h - 0.18 } else { h / 2. },
        ),
        label,
        key: key.into(),
    }
}

// A horizontal line through a concave room may yield several disjoint intervals.
pub(super) fn spans(poly: &[Pt], y: f64) -> Vec<(f64, f64)> {
    let mut hits = vec![];
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > y) != (b.y > y) {
            hits.push(a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y));
        }
    }
    hits.sort_by(f64::total_cmp);
    hits.chunks_exact(2)
        .filter(|p| p[1] - p[0] >= 0.001)
        .map(|p| (p[0], p[1]))
        .collect()
}
fn roof_shape(
    mut item: Shape,
    slope: Option<&geometry::roof::Slope>,
    a: DVec2,
    b: DVec2,
    inside: bool,
) -> Shape {
    if let Some(roof) = slope {
        let x = item.points[0].x;
        let delta = item.points[1].x - x;
        let offset = if inside { roof.top_shift_m } else { 0. };
        item.points.truncate(2);
        for (u, height) in roof.profile(a, b).into_iter().rev() {
            item.points.push(Pt {
                x: x + delta * u,
                y: height - offset,
            });
        }
        let top = roof.level((a + b) * 0.5) - offset;
        item.anchor.y = if item.layer == "KH-WALL" {
            top - 0.18
        } else {
            (item.points[0].y + top) * 0.5
        };
        if inside {
            item.label = item
                .label
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .into();
        }
    }
    item
}
fn section(m: &Model, ext: Option<&geometry::Exterior>, axis: DVec2, code: &str) -> Option<View> {
    let normal = axis.perp();
    let local = |p: &Pt| Pt {
        x: p.v().dot(axis),
        y: p.v().dot(normal),
    };
    let contours = m
        .zones
        .iter()
        .map(|z| z.outline().iter().map(local).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let mut cuts = contours.iter().flatten().map(|p| p.y).collect::<Vec<_>>();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut best = 0.;
    let mut section = None;
    let stride = cuts.len().div_ceil(128).max(1);
    for v in cuts.windows(2).step_by(stride) {
        let y = (v[0] + v[1]) * 0.5;
        let mut shapes = vec![];
        let mut score = 0.;
        for (i, z) in m.zones.iter().enumerate() {
            for (a, b) in spans(&contours[i], y) {
                let active = z.inside && !m.shell.boundary.unheated.contains(&z.id);
                if active {
                    score += (b - a) * z.height;
                }
                let roof = ext
                    .and_then(|e| e.roofs.values().find(|r| r.zone == i))
                    .map(|r| &r.slope);
                let pa = axis * a + normal * y;
                let pb = axis * b + normal * y;
                shapes.push(roof_shape(
                    rect(
                        z,
                        a,
                        b,
                        z.z,
                        z.height,
                        if active { "KH-ZONE" } else { "KH-COLD" },
                        format!("R{}  {:.2} m", i + 1, z.height),
                        &z.id,
                    ),
                    roof,
                    pa,
                    pb,
                    true,
                ));
                if let Some(r) = roof
                    && r.clear_area_m2 + 0.001 < r.footprint_m2
                {
                    let profile = r.profile(pa, pb);
                    let h = z.z + 1.5;
                    let mut ts = vec![];
                    for pair in profile.windows(2) {
                        let (u, d) = (pair[0].0, pair[0].1 - r.top_shift_m - h);
                        let (v, e) = (pair[1].0, pair[1].1 - r.top_shift_m - h);
                        if d >= 0. {
                            ts.push(u);
                        }
                        if d * e < 0. {
                            ts.push(u + (v - u) * d / (d - e));
                        }
                        if e >= 0. {
                            ts.push(v);
                        }
                    }
                    if let (Some(t0), Some(t1)) = (ts.first(), ts.last())
                        && t1 - t0 > 1e-6
                    {
                        let p = |v: f64| Pt {
                            x: a + v * (b - a),
                            y: h,
                        };
                        shapes.push(Shape {
                            floor: z.floor,
                            layer: "KH-CLEAR",
                            points: vec![p(*t0), p(*t1)],
                            closed: false,
                            anchor: p((t0 + t1) * 0.5),
                            label: "1.50 m".into(),
                            key: format!("clear/{}", z.id),
                        });
                    }
                }
            }
        }
        if score > best {
            best = score;
            section = Some(View {
                code: code.into(),
                cut_y_m: Some(y),
                cut_axis: Some(axis.into()),
                plan_angle_deg: None,
                shapes,
            });
        }
    }
    if let (Some(view), Some(ext)) = (&mut section, ext) {
        let y = view.cut_y_m.unwrap();
        for (&floor, band) in &ext.bands {
            let Some(z) = m.zones.iter().find(|z| z.floor == floor) else {
                continue;
            };
            let mut hits = band
                .outer
                .iter()
                .flat_map(|p| spans(&p.iter().map(local).collect::<Vec<_>>(), y))
                .flat_map(|(a, b)| [a, b])
                .collect::<Vec<_>>();
            hits.sort_by(f64::total_cmp);
            for (i, pair) in hits.chunks_exact(2).enumerate() {
                let roof = ext
                    .roofs
                    .values()
                    .find(|r| r.floor == floor)
                    .map(|r| &r.slope);
                view.shapes.push(roof_shape(
                    rect(
                        z,
                        pair[0],
                        pair[1],
                        band.base_m,
                        band.top_m - band.base_m,
                        "KH-OUTER",
                        String::new(),
                        &format!("gross/{floor}/{i}"),
                    ),
                    roof,
                    axis * pair[0] + normal * y,
                    axis * pair[1] + normal * y,
                    false,
                ));
            }
        }
    }
    section
}
/// Wall outline and openings on the plane facing away from the heated room.
/// Drawing plans and heat loss schedules must use the same height datum.
pub(super) fn elevations(
    m: &Model,
    ext: Option<&geometry::Exterior>,
    idx: usize,
    room: usize,
) -> Vec<Shape> {
    let f = &m.faces[idx];
    let z = &m.zones[room];
    let normal = f.outward.v().normalize_or_zero() * if f.from == room { 1. } else { -1. };
    if normal == DVec2::ZERO {
        return Vec::new();
    }
    let axis = DVec2::new(-normal.y, normal.x);
    let x = |p: Pt| p.v().dot(axis);
    let ([a, b], [base, upper]) = ext
        .and_then(|e| e.wall_span[idx].map(|s| (s, e.levels[room])))
        .unwrap_or(([f.a, f.b], [z.z, z.z + z.height]));
    let mut list = Vec::with_capacity(f.openings.len() + 1);
    let roof = ext
        .and_then(|e| e.roofs.values().find(|r| r.zone == room))
        .map(|r| &r.slope);
    list.push(roof_shape(
        rect(
            z,
            x(a),
            x(b),
            base,
            upper - base,
            "KH-WALL",
            format!("W-{}", f.wall),
            &f.token,
        ),
        roof,
        a.v(),
        b.v(),
        false,
    ));
    for o in &f.openings {
        let (layer, prefix) = if o.window() {
            ("KH-WINDOW", "F")
        } else {
            ("KH-DOOR", "T")
        };
        list.push(rect(
            z,
            x(o.a),
            x(o.b),
            m.zones[f.from].z + o.sill,
            o.height,
            layer,
            format!("{prefix}-{}", o.id),
            &o.token,
        ));
    }
    list
}
/// Complement the longitudinal section when the roof already provides no
/// separate transverse section. Use the same axis conventions as the plan.
pub(super) fn cross_section(m:&Model,ext:Option<&geometry::Exterior>,views:&mut Vec<View>){
    if views.iter().filter(|v|v.plan_angle_deg.is_none()).count()==1
        && let Some(view)=section(m,ext,DVec2::Y,"KH-04-B"){
        views.insert(1,view);
    }
}
pub fn views(m: &Model, ext: Option<&geometry::Exterior>) -> Vec<View> {
    let mut result = vec![];
    result.extend(section(m, ext, DVec2::X, "KH-04-A"));
    if let Some(roof) = ext.and_then(|e| e.roofs.values().next())
        && roof.slope.pitch_deg.abs() > 1e-8
        && roof.slope.normal[1].abs() > 1e-5
    {
        let mut axis = DVec2::from_array(roof.slope.normal);
        if axis.x < 0. || (axis.x == 0. && axis.y < 0.) {
            axis = -axis;
        }
        result.extend(section(m, ext, axis, "KH-04-B"));
    }
    // Keep parallel facades in different planes separate to avoid hiding recesses.
    let mut planes: BTreeMap<(i32, i64), Vec<Shape>> = BTreeMap::new();
    for (idx, f) in m.faces.iter().enumerate().filter(|(_, f)| f.to.is_none()) {
        let normal = f.outward.v().normalize_or_zero();
        if normal == DVec2::ZERO {
            continue;
        }
        let a = ext
            .and_then(|e| e.wall_span[idx].map(|s| s[0]))
            .unwrap_or(f.a);
        let group = (
            (f.plan_angle_deg.rem_euclid(360.) * 100.).round() as i32,
            (normal.dot(a.v()) * 1000.).round() as i64,
        );
        planes
            .entry(group)
            .or_default()
            .extend(elevations(m, ext, idx, f.from));
    }
    for (i, ((angle, _), shapes)) in planes.into_iter().enumerate() {
        result.push(View {
            code: format!("KH-05-{:02}", i + 1),
            cut_y_m: None,
            cut_axis: None,
            plan_angle_deg: Some(angle as f64 / 100.),
            shapes,
        });
    }
    result
}
pub fn files(sub: &Path, name: &str, shapes: &[&Shape]) -> Result<()> {
    let doc = drawing(Some(sub), name, shapes, native::Drawing::default(), false)?;
    output(sub, name, &doc, None)
}
pub(super) fn dimension(doc: &mut native::Drawing, s: &Shape, id: usize) {
    let (items, links) = (&mut doc.items, &mut doc.links);
    let plan = |p: Pt| Pt { x: p.x, y: -p.y };
    items.push(
        serde_json::json!({"id":id,"kind":"dim","a":plan(s.points[0]),"b":plan(s.points[1])}),
    );
    links.push(serde_json::json!({"item":id,"source":s.key,"label":s.label,"layer":s.layer}));
}
pub(super) fn drawing(
    sub: Option<&Path>,
    name: &str,
    shapes: &[&Shape],
    mut doc: native::Drawing,
    native_stairs: bool,
) -> Result<native::Drawing> {
    if let Some(sub) = sub {
        fs::write(sub.join(format!("{name}.dxf")), dxf(shapes))?;
    }
    let mut lines = BTreeMap::new();
    let caps = caps::join(name, shapes);
    for s in shapes {
        if matches!(s.layer, "KH-TICK" | "KH-MARK")
            || s.layer == "KH-CHAIN" && name.starts_with("KH-02-")
            || native_stairs && matches!(s.layer, "KH-STAIR" | "KH-STEP")
        {
            continue;
        }
        if matches!(s.layer, "KH-DIM" | "KH-SIZE" | "KH-CHAIN") && s.points.len() == 2 {
            let id = doc.items.len() + 1;
            dimension(&mut doc, s, id);
            continue;
        }
        let n = s.points.len() - usize::from(!s.closed);
        for (&a, &b) in s.points.iter().zip(s.points.iter().cycle().skip(1)).take(n) {
            let (a, b) = caps.get(&caps::key(a, b)).copied().unwrap_or((a, b));
            if a.v().distance(b.v()) < caps::MIN {
                continue;
            }
            if doc.mapped(s, a, b) {
                continue;
            }
            let (items, links) = (&mut doc.items, &mut doc.links);
            let k = caps::key(a, b);
            let id = *lines.entry(k).or_insert_with(|| {
                let id = items.len() + 1;
                let plan = |p: Pt| Pt { x: p.x, y: -p.y };
                items.push(serde_json::json!({"id":id,"kind":"line","a":plan(a),"b":plan(b)}));
                id
            });
            links.push(
                serde_json::json!({"item":id,"source":s.key,"label":s.label,"layer":s.layer}),
            );
        }
    }
    lettering::add(&mut doc, shapes, name);
    ensure!(doc.items.len() <= 20000, "KIONOV.plan · 20000");
    Ok(doc)
}
pub(super) fn output(
    sub: &Path,
    name: &str,
    doc: &native::Drawing,
    book: Option<serde_json::Value>,
) -> Result<()> {
    save_project(sub, name, doc, project(doc, book))
}

pub(super) fn project(doc: &native::Drawing, book: Option<serde_json::Value>) -> serde_json::Value {
    let mut project = serde_json::json!({"items":doc.items});
    if let Some(book) = book {
        project["cad_ng"] = book;
    } else if !doc.rooms.is_empty() {
        project["cad_ng"] = serde_json::json!({"rooms":{"records":doc.rooms}});
    }
    project
}

pub(super) fn save_project(
    sub: &Path,
    name: &str,
    doc: &native::Drawing,
    project: serde_json::Value,
) -> Result<()> {
    let plan = sub.join("KIONOV.plan");
    fs::create_dir_all(&plan)?;
    fs::write(
        plan.join(format!("{name}.json")),
        serde_json::to_vec(&project)?,
    )?;
    fs::write(
        sub.join(format!("{name}-IDs.json")),
        serde_json::to_vec_pretty(&doc.links)?,
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concave() {
        let poly = [
            (0., 0.),
            (4., 0.),
            (4., 4.),
            (3., 4.),
            (3., 1.),
            (1., 1.),
            (1., 4.),
            (0., 4.),
        ]
        .map(|(x, y)| Pt { x, y });
        assert_eq!(spans(&poly, 2.), vec![(0., 1.), (3., 4.)]);
        assert_eq!(spans(&poly, 0.), vec![(0., 4.)]);
        assert!(spans(&poly, 4.).is_empty());
    }
}
