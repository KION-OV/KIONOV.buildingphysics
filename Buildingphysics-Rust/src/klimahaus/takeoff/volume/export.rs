use super::*;

pub(crate) fn write(dir: &Path, inv: &Inventory, volumes: &[Sheet]) -> Result<()> {
    let sub = dir.join("Flaechenplaene");
    let csv = |name: &str| {
        csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(sub.join(name))
    };
    let mut parts = csv("Volumen.csv")?;
    let mut decks = csv("Decken.csv")?;
    let mut air = csv("Luftvolumen.csv")?;
    parts.write_record([
        "sheet",
        "floor",
        "id",
        "room",
        "x0_m",
        "x1_m",
        "width_m",
        "depth_0_m",
        "depth_1_m",
        "base_m",
        "height_0_m",
        "height_1_m",
        "projection_m2",
        "volume_m3",
    ])?;
    decks.write_record([
        "sheet",
        "floor",
        "id",
        "room",
        "boundary",
        "source",
        "share",
        "shaft_m2",
        "projection_m2",
        "slope_deg",
        "azimuth",
        "calculated_m2",
        "model_m2",
        "equal",
    ])?;
    air.write_record([
        "sheet",
        "floor",
        "id",
        "kind",
        "projection_m2",
        "height_m",
        "model_m3",
        "counted_m3",
    ])?;
    for v in volumes {
        if !v.shapes.is_empty() {
            v.drawing(&sub)?;
        }
        for p in &v.parts {
            let strip = p.strip;
            parts.serialize((
                &v.code,
                v.floor,
                &p.id,
                p.room,
                strip.x0,
                strip.x1,
                strip.width(),
                strip.height(0),
                strip.height(1),
                p.profile.base_m,
                p.height_m[0],
                p.height_m[1],
                p.projection_m2,
                p.volume_m3,
            ))?;
        }
        for d in &v.decks {
            decks.serialize((
                &v.code,
                v.floor,
                &d.id,
                d.room,
                &d.boundary,
                &d.source,
                d.share,
                d.shaft_m2,
                d.projection_m2,
                d.slope_deg,
                d.azimuth,
                d.calculated_m2,
                d.model_m2,
                d.equal,
            ))?;
        }
        for r in &v.rooms {
            air.serialize((
                &v.code,
                v.floor,
                format!("R{}", r.room),
                if r.enclosed { "excluded" } else { "room" },
                "",
                "",
                r.volume_m3,
                if r.enclosed { 0. } else { r.volume_m3 },
            ))?;
        }
        for g in &v.gaps {
            air.serialize((
                &v.code,
                v.floor,
                &g.id,
                "gap",
                g.projection_m2,
                g.gap_m,
                "",
                g.addition_m3,
            ))?;
        }
    }
    parts.flush()?;
    decks.flush()?;
    air.flush()?;
    let calculated_m3: Option<f64> = volumes.iter().map(|v| v.calculated_m3).sum();
    let horizontal_m2: Option<f64> = volumes.iter().map(|v| v.horizontal_m2).sum();
    let net_m3: f64 = volumes.iter().map(|v| v.net_m3).sum();
    let equal = !volumes.is_empty()
        && volumes.iter().all(|v| v.equal)
        && calculated_m3.is_some_and(|v| close(v, inv.totals.contour_m3))
        && horizontal_m2.is_some_and(|v| close(v, inv.totals.horizontal_m2))
        && close(net_m3, inv.totals.net_m3);
    let doc = serde_json::json!({
        "schema":"kionov.klimahaus.volume/1","project":inv.project,"case":inv.case,"model":inv.fingerprint,
        "floors":volumes,"equal":equal,"gross_m3":calculated_m3,"net_m3":net_m3,"horizontal_m2":horizontal_m2,
        "object_sheet":static137::OBJECT,"model_values":{"F11":inv.totals.contour_m3,"F12":inv.totals.net_m3},
    });
    fs::write(sub.join("Volumen.json"), serde_json::to_vec_pretty(&doc)?)?;
    Ok(())
}
