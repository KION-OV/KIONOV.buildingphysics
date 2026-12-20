//! A.10 geometry and U-values are available without the workbook.
use super::*;
use crate::library::components::wall;
use static137::{Settings, boundary::Boundary};
pub(super) fn draw(c: &Case, cfg: &Settings, l: Lang, s: &mut Sheet) -> Result<()> {
    let mut keys = BTreeSet::new();
    let mut ids = Vec::new();
    for f in &c.model.faces {
        let Some((kind, room)) = Boundary::face(c, f, false) else {
            continue;
        };
        if c.model.zones[room].floor != s.floor {
            continue;
        }
        let host = wall(f.wall, f.outside());
        let buffer = kind.buffer(c, &host, cfg);
        for o in &f.openings {
            if !keys.insert(o.id) {
                continue;
            }
            let key = format!("{}-{}", if o.window() { "F" } else { "T" }, o.id);
            let mut method = l.t("Prüfen", "Verificare").to_owned();
            let mut value = "–".to_owned();
            if (buffer || kind == Boundary::Wall)
                && let Some(spec) = c.parts.get(&key)
            {
                let link = static137::transfer::Link::new(o, &host, room, 0, buffer, spec)?;
                method = format!(
                    "{}{}",
                    if buffer { "P · " } else { "" },
                    if link.declared {
                        "Uw DoP"
                    } else if link.window {
                        "Uw"
                    } else {
                        "Ud"
                    }
                );
                value = l.num(link.u, 3);
            }
            ids.push((
                o.id,
                [
                    key,
                    format!("R{} · {host}", room + 1),
                    format!("{} × {}", l.num(o.width(), 3), l.num(o.height, 3)),
                    method,
                    value,
                ],
            ));
        }
    }
    ids.sort_by_key(|r| r.0);
    s.rows.extend(ids.into_iter().map(|(_, row)| row));
    Ok(())
}
