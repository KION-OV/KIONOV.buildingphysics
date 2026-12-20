//! Same-scale plan and outside height profile. No invented vertical plane is
//! drawn when one floor uses several different slab reference heights.
use super::*;

pub(super) fn make(f: &Floor, parts: &[Part]) -> (f64, Vec<Shape>) {
    let floor = f.floor;
    let Some(first) = parts.first() else {
        return (
            f.scale,
            f.shapes
                .iter()
                .filter(|s| s.layer == "KH-OUTER")
                .cloned()
                .collect(),
        );
    };
    let mut shapes: Vec<_> = parts
        .iter()
        .map(|p| Shape {
            floor,
            layer: "KH-AREA",
            closed: true,
            points: p.strip.outline(),
            anchor: p.strip.centre(),
            label: p.id.clone(),
            key: format!("volume/{floor}/{}", p.id),
        })
        .collect();
    let mut sections = vec![];
    if first.room.is_none() {
        let p = first.profile;
        let mut spans: Vec<_> = parts.iter().map(|e| (e.strip.x0, e.strip.x1)).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut runs = Vec::<(f64, f64)>::new();
        for (start, end) in spans {
            if let Some(last) = runs.last_mut()
                && last.1 >= start - 1e-8
            {
                last.1 = last.1.max(end);
            } else {
                runs.push((start, end));
            }
        }
        let top = parts
            .iter()
            .flat_map(|q| q.strip.top)
            .fold(f64::NEG_INFINITY, f64::max);
        let y = top;
        for (i, (a, b)) in runs.into_iter().enumerate() {
            let mut points = vec![
                Pt { x: a, y },
                Pt { x: b, y },
                Pt {
                    x: b,
                    y: y + p.height(b),
                },
            ];
            if p.pitch_deg != 0. && p.ridge_m > a + 1e-8 && p.ridge_m < b - 1e-8 {
                points.push(Pt {
                    x: p.ridge_m,
                    y: y + p.height(p.ridge_m),
                });
            }
            points.push(Pt {
                x: a,
                y: y + p.height(a),
            });
            let x = (a + b) * 0.5;
            sections.push(Shape {
                floor,
                layer: "KH-WALL",
                closed: true,
                points,
                anchor: Pt {
                    x,
                    y: y + p.height(x) * 0.5,
                },
                label: String::new(),
                key: format!("volume/{floor}/section/{}", i + 1),
            });
        }
    }
    // Reserve room on paper for the total width chain and its label.
    // Re-evaluate the scale when the spacing itself changes the sheet size.
    let measure =
        |s: &[Shape]| annotations::sheet(&shapes.iter().chain(s).collect::<Vec<_>>(), f.exterior).2;
    let mut scale = measure(&sections);
    let mut gap = 0.;
    for _ in 0..15 {
        if sections.is_empty() {
            break;
        }
        let next = 64. * scale * 25.4 / 72000.;
        for q in &mut sections {
            for pt in q.points.iter_mut().chain(std::iter::once(&mut q.anchor)) {
                pt.y += next - gap;
            }
        }
        gap = next;
        let updated = measure(&sections);
        if updated <= scale {
            break;
        }
        scale = updated;
    }
    annotations::chain::outline(&mut shapes, floor, scale);
    let u = scale * 25.4 / 72000.;
    for s in &sections {
        let base = s.points[0].y;
        for (i, &pt) in s.points[2..].iter().enumerate() {
            let v = pt.y - base;
            let anchor = Pt {
                x: pt.x,
                y: pt.y + 10. * u,
            };
            if v < 0.0001
                || shapes.iter().any(|q| {
                    q.layer == "KH-SIZE"
                        && (q.anchor.x - anchor.x).abs() < 35. * u
                        && (q.anchor.y - anchor.y).abs() < 16. * u
                })
            {
                continue;
            }
            shapes.push(Shape {
                floor,
                layer: "KH-SIZE",
                closed: false,
                points: vec![Pt { x: pt.x, y: base }, pt],
                anchor,
                label: format!("{v:.3}"),
                key: format!("{}/height/{}", s.key, i + 1),
            });
        }
    }
    shapes.extend(sections);
    (scale, shapes)
}
