//! Import of octave-band data. A blank column explicitly means "missing".
//! Partial columns cannot be interpolated without an engineering decision.
use crate::model::{Acoustics, BANDS};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
#[derive(Deserialize)]
struct ProductRow {
    hz: i32,
    wall_alpha: f64,
    ceiling_alpha: f64,
    floor_alpha: f64,
    glass_r_db: Option<f64>,
    wall_r_db: Option<f64>,
    impact_ln_db: Option<f64>,
    plant_lw_db: Option<f64>,
    outdoor_db: Option<f64>,
    flank_r_db: Option<f64>,
    structure_loss_db: Option<f64>,
    source: String,
}
impl Acoustics {
    pub fn import_bands(&mut self, bytes: &[u8]) -> Result<()> {
        ensure!(bytes.len() <= 256 * 1024, "CSV > 256 KiB");
        let mut csv = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(bytes);
        let rows: Vec<ProductRow> = csv.deserialize().collect::<Result<_, _>>()?;
        ensure!(
            rows.len() == BANDS.len() && rows.iter().zip(BANDS).all(|(r, h)| r.hz == h),
            "63, 125, 250, 500, 1000, 2000, 4000 Hz"
        );
        let source = rows[0].source.clone();
        ensure!(
            !source.is_empty() && rows.iter().all(|r| r.source == source),
            "Datenquelle fehlt oder wechselt / Fonte assente o diversa"
        );
        let mut new = self.clone();
        new.provenance = source;
        new.data_hash = crate::store::hash(bytes);
        new.changed = false;
        for (i, r) in rows.iter().enumerate() {
            ensure!(
                [r.wall_alpha, r.ceiling_alpha, r.floor_alpha]
                    .iter()
                    .all(|v| (0.0..=1.0).contains(v)),
                "α · {} Hz",
                r.hz
            );
            new.absorption[i] = r.wall_alpha;
            new.ceiling[i] = r.ceiling_alpha;
            new.floor[i] = r.floor_alpha;
        }
        let read =
            |field: fn(&ProductRow) -> Option<f64>, label: &str| -> Result<Option<[f64; 7]>> {
                if rows.iter().all(|r| field(r).is_none()) {
                    return Ok(None);
                }
                let mut band = [0.; 7];
                for (i, r) in rows.iter().enumerate() {
                    let v = field(r).with_context(|| format!("{label} · {} Hz", r.hz))?;
                    ensure!((-120.0..=250.).contains(&v), "{label} · {} Hz", r.hz);
                    band[i] = v
                }
                Ok(Some(band))
            };
        let glass = read(|r| r.glass_r_db, "R glass")?;
        let wall = read(|r| r.wall_r_db, "R wall")?;
        let impact = read(|r| r.impact_ln_db, "Ln")?;
        let power = read(|r| r.plant_lw_db, "Lw")?;
        let outdoor = read(|r| r.outdoor_db, "L outdoor")?;
        let flank = read(|r| r.flank_r_db, "flank")?;
        let structure = read(|r| r.structure_loss_db, "structure")?;
        new.present = [
            glass.is_some(),
            wall.is_some(),
            impact.is_some(),
            power.is_some(),
            outdoor.is_some(),
            flank.is_some(),
            structure.is_some(),
        ];
        new.glazing = glass.unwrap_or_default();
        new.partition = wall.unwrap_or_default();
        new.impact = impact.unwrap_or_default();
        new.power = power.unwrap_or_default();
        new.outside = outdoor.unwrap_or_default();
        new.flank = flank;
        new.structure = structure.unwrap_or_default();
        new.path_delta = [0.; 4];
        new.glass_db = 0.;
        new.flooring_db = 0.;
        new.lining_db = 0.;
        new.silencer_db = 0.;
        *self = new;
        Ok(())
    }
    pub fn source_present(&self, topic: usize) -> bool {
        let [g, w, i, p, o, f, s] = self.present;
        [true, w && f, i, p && s, w && o && f && g, g][topic.min(5)]
    }
}
