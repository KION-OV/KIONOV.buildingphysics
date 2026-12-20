//! Roof-mounted groups share their horizontal projection, centres and
//! module counts with the calculation. Every module remains editable.
use super::*;
use static137::solar::Kind;

pub(super) fn draw(c: &Case, inv: &Inventory, l: Lang, s: &mut Sheet) {
    let Some(layout) = inv.solar.as_ref().filter(|v| v.roof.floor == s.floor) else {
        return;
    };
    s.shapes.retain(|v| v.layer == "KH-NORTH");
    for (i, p) in layout.roof.rings.iter().enumerate() {
        s.shapes.push(Shape {
            floor: s.floor,
            layer: "KH-OUTER",
            points: p.clone(),
            closed: true,
            anchor: p[0],
            label: String::new(),
            key: format!("roof/{}/{i}", s.floor),
        });
    }
    if let Some(b) = c.model.shell.roof(s.floor) {
        dormer::ridge(b, s)
    }
    let floor = s.floor;
    for d in inv.dormers.iter().filter(|d| d.floor == floor) {
        dormer::projection(d, s)
    }
    for f in &layout.fields {
        let a = &f.module;
        let tag = (a.rows as usize / 2) * (a.columns as usize) + a.columns as usize / 2;
        for (i, p) in f.modules(layout.roof.pitched()).into_iter().enumerate() {
            s.shapes.push(Shape {
                floor: s.floor,
                layer: if f.kind == Kind::Pv { "KH-PV" } else { "KH-ST" },
                anchor: ((p[0].v() + p[2].v()) * 0.5).into(),
                points: p,
                closed: true,
                label: if i == tag {
                    f.id.clone()
                } else {
                    String::new()
                },
                key: format!("solar/{}/{:04}", f.id, i + 1),
            });
        }
        s.rows.push([
            f.id.clone(),
            format!("{} × {} · {}", a.rows, a.columns, f.count),
            format!("{}° / {}°", l.num(a.azimuth, 1), l.num(a.tilt, 1)),
            format!("{} / {}", l.num(f.surface, 3), l.num(f.projected_m2, 3)),
            f.kw.map(|v| l.num(v, 3)).unwrap_or_else(|| "–".into()),
        ]);
    }
    if let Some(v) = layout.footprint {
        s.info.push(format!(
            "{}   {} m²",
            l.t(
                "Horizontale Gebäudeprojektion",
                "Proiezione orizzontale dell’edificio"
            ),
            l.num(v, 4)
        ));
    }
    s.info.push(l.t("Azimut ab Süd, positiv nach Westen. Randabstände, Wartungswege und Verschattung im Fachplan prüfen.","Azimut da sud, positivo verso ovest. Verificare distanze, passaggi e ombre nel progetto tecnico.").into());
}
