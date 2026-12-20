//! Nature §3 site plan. Reuse the same clipped polygons as Wkw.
use super::*;
use static137::{
    parcel::{Layout, Part, Role},
    review::water,
};

pub(crate) fn layer(p: &Part) -> &'static str {
    if p.role == Role::Excluded {
        return "KH-EXCLUDED";
    }
    if matches!(p.role, Role::Roof | Role::Projection) {
        return if p.spec.is_some_and(|s| (8..=12).contains(&s.kind)) {
            "KH-ROOFGREEN"
        } else {
            "KH-RAINROOF"
        };
    }
    match p.spec.map(|s| s.kind) {
        Some(13) => "KH-IRRIGATION",
        Some(14) => "KH-VEGETATION",
        Some(8..=12) => "KH-ROOFGREEN",
        Some(7) => "KH-RAINROOF",
        _ => "KH-PAVING",
    }
}

pub(super) fn draw(plan: &Layout, inv: &Inventory, l: Lang, s: &mut Sheet) {
    s.title = Subject::Parcel.title(l).into();
    let floor = s.floor;
    let n = |v| l.num(v, 4);
    let north = s.shapes.iter().find(|q| q.layer == "KH-NORTH").cloned();
    s.shapes.clear();
    s.shapes.push(Shape {
        floor,
        layer: "KH-PARCEL",
        points: plan.boundary.clone(),
        closed: true,
        anchor: plan.boundary[0],
        label: String::new(),
        key: "parcel/boundary".into(),
    });
    for p in &plan.parts {
        let shape = Shape {
            floor,
            layer: layer(p),
            points: p.geometry.outer.clone(),
            closed: true,
            anchor: p.geometry.center,
            label: p.id.clone(),
            key: format!("parcel/{}", p.id),
        };
        s.shapes.push(shape);
        for (i, h) in p.geometry.holes.iter().enumerate() {
            s.shapes.push(Shape {
                floor,
                layer: "KH-RAINHOLE",
                points: h.clone(),
                closed: true,
                anchor: h[0],
                label: String::new(),
                key: format!("parcel/{}/hole/{i}", p.id),
            });
        }
        let title = if p.name.trim().is_empty() {
            p.role.label(l)
        } else {
            p.name.as_str()
        };
        let cover;
        let mut route = "–".to_string();
        let mut factor = "–".to_string();
        if let Some(q) = p.spec {
            let ty = water::site_label(q.kind, l);
            cover = if p.role == Role::Remainder
                || title == ty
                || p.role == Role::Surface && p.name.is_empty()
            {
                ty.to_string()
            } else {
                format!("{title} · {ty}")
            };
            route = water::route_label(q.route, l).to_owned();
            factor = l.num(water::coefficient(q.kind).unwrap(), 2);
        } else {
            cover = format!("{} · {title}", p.role.label(l));
        }
        let id = if p.row == 0 {
            p.id.clone()
        } else {
            format!("{} / {}", p.id, p.row)
        };
        s.rows
            .push([id, cover, route, factor, n(p.geometry.area_m2)]);
    }
    let (lo, hi) = plan.boundary.iter().fold(
        (
            glam::DVec2::splat(f64::INFINITY),
            glam::DVec2::splat(f64::NEG_INFINITY),
        ),
        |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
    );
    let size = (hi - lo).max_element();
    if let Some(mut marker) = north {
        let mid = hi + glam::DVec2::new(0.085, -0.085) * size;
        let dir =
            (marker.points[1].v() - marker.points[0].v()).normalize_or_zero() * (size * 0.047);
        marker.points = vec![(mid - dir).into(), (mid + dir).into()];
        marker.anchor = (mid + dir * 1.6).into();
        s.shapes.push(marker);
    }
    // Larger outer polygons are painted before areas inside their holes.
    s.shapes.sort_by(|a, b| {
        let area = |sh: &Shape| {
            if sh.label.starts_with('W') {
                super::super::area(&sh.points)
            } else {
                0.
            }
        };
        area(b).total_cmp(&area(a))
    });
    if !plan.name.trim().is_empty() {
        s.info.push(plan.name.clone());
    }
    s.info.push(format!(
        "{} {} m²    ·    {} {} m²    ·    {} {} m²",
        l.t("Gesamt", "Totale"),
        n(plan.area_m2),
        l.t("Ausgegrenzt", "Esclusa"),
        n(plan.excluded_m2),
        l.t("Bezugsfläche", "Superficie di riferimento"),
        n(plan.reference_m2)
    ));
    s.info.push(format!(
        "{} {} m²    ·    {} {} m²    ·    {} {} m²",
        l.t("Gebäudeprojektion", "Proiezione edificio"),
        n(plan.projection_m2),
        l.t("Dächer", "Coperture"),
        n(plan.roofs_m2),
        l.t("Versiegelt", "Impermeabile"),
        n(plan.sealed_m2)
    ));
    if inv.north_deg.is_none() || inv.north_assumed {
        s.info.push(
            l.t(
                "Nordrichtung am Lageplan prüfen.",
                "Verificare il nord sulla planimetria.",
            )
            .into(),
        );
    }
}

/// Keep labels as native R12 TEXT in DXF. Draw only the short identifiers as
/// strokes in KIONOV.plan, where text entities are not available.
pub(super) fn write(dir: &Path, s: &Sheet) -> Result<()> {
    dxf_file(dir, s)?;
    let shapes = s.shapes.iter().collect::<Vec<_>>();
    let drawing = views::drawing(None, &s.code, &shapes, Default::default(), false)?;
    views::output(dir, &s.code, &drawing, None)
}

pub(in crate::klimahaus) fn dxf_file(dir: &Path, s: &Sheet) -> Result<()> {
    use std::fmt::Write as _;
    let raw = dxf(&s.shapes.iter().collect::<Vec<_>>());
    let mut out = raw
        .strip_suffix("0\nENDSEC\n0\nEOF\n")
        .context("DXF")?
        .to_owned();
    let mut x = f64::NEG_INFINITY;
    let mut top = f64::NEG_INFINITY;
    let mut bottom = f64::INFINITY;
    for pt in s.shapes.iter().flat_map(|p| &p.points) {
        x = x.max(pt.x);
        top = top.max(pt.y);
        bottom = bottom.min(pt.y);
    }
    let h = ((top - bottom) / 80.).clamp(0.10, 1.0);
    x += 5. * h;
    let mut y = top;
    let mut write = |v: &str, scale: f64| {
        // DXF R12 uses code page text. Keep the table ASCII on both platforms.
        let v = v
            .replace('ä', "ae")
            .replace('ö', "oe")
            .replace('ü', "ue")
            .replace('ß', "ss")
            .replace('Ä', "Ae")
            .replace('Ö', "Oe")
            .replace('Ü', "Ue")
            .replace('²', "2")
            .replace('ψ', "Psi")
            .replace('·', "-")
            .replace('–', "-")
            .replace('à', "a")
            .replace(['è', 'é'], "e")
            .replace('ì', "i")
            .replace('ò', "o")
            .replace('ù', "u")
            .replace('’', "'")
            .chars()
            .map(|c| {
                if c.is_ascii_graphic() || c == ' ' {
                    c
                } else {
                    '?'
                }
            })
            .collect::<String>();
        writeln!(
            out,
            "0\nTEXT\n8\nKH-ID\n10\n{x:.6}\n20\n{y:.6}\n40\n{:.6}\n1\n{v}",
            h * scale
        )
        .unwrap();
        y -= 2.2 * h * scale;
    };
    write(&format!("{}  {}", s.code, s.title), 1.4);
    for v in &s.info {
        write(v, 1.0);
    }
    write(&s.header.join("  |  "), 1.05);
    for row in &s.rows {
        write(&row.join("  |  "), 1.0);
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    fs::write(dir.join(format!("{}.dxf", s.code)), out)?;
    Ok(())
}
