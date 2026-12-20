//! Annex A.2 / A.3. Stair projections count on each heated floor. Only
//! additional upper floor openings remove floor area. They never change the
//! external volume, the roof area or the reference wall axes.
use super::*;
use std::borrow::Cow;
mod export;
pub(in crate::klimahaus) mod polygon;
#[cfg(test)]
mod tests;
pub use export::write;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Cut {
    pub lower: String,
    pub upper: String,
    pub points: Vec<Pt>,
    pub note: String,
}
impl Cut {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            polygon::simple(&self.points),
            "Luftraum · geschlossene Kontur prüfen / Doppia altezza · verificare perimetro"
        );
        ensure!(
            [&self.note, &self.lower, &self.upper]
                .iter()
                .all(|v| v.len() <= 1024 && !v.chars().any(|c| c.is_control()))
                && !self.lower.is_empty()
                && !self.upper.is_empty()
                && self.lower != self.upper,
            "Luftraum · Raumbezug / Doppia altezza · locali"
        );
        Ok(())
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Schedule {
    pub rows: Vec<Opening>,
    pub deductions: BTreeMap<String, f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Opening {
    pub id: String,
    pub stair: bool,
    pub floor: usize,
    /// One-based room numbers, matching the floor plan labels.
    pub lower: Option<usize>,
    pub upper: Option<usize>,
    pub points: Vec<Pt>,
    pub projection_m2: f64,
    pub gross_deduction_m2: f64,
    pub net_deduction_m2: f64,
    pub gap_m: f64,
    pub air_added_m3: f64,
    pub deck: String,
    pub note: String,
}
impl Opening {
    pub fn label(&self, l: Lang) -> &'static str {
        if self.stair {
            l.t("Treppenöffnung", "Foro scala")
        } else {
            l.t("Luftraum", "Doppia altezza")
        }
    }
    pub fn rooms(&self) -> String {
        let id = |i: Option<usize>| i.map(|n| format!("R{n}")).unwrap_or("–".into());
        format!("{} / {}", id(self.lower), id(self.upper))
    }
}
impl Schedule {
    pub fn active(&self) -> bool {
        !self.deductions.is_empty()
    }
    pub fn affected(&self, i: usize) -> bool {
        self.rows
            .iter()
            .any(|e| !e.stair && (e.lower == Some(i + 1) || e.upper == Some(i + 1)))
    }
    pub fn room_area(&self, i: usize, original: f64) -> f64 {
        original
            - self
                .rows
                .iter()
                .filter(|e| e.upper == Some(i + 1))
                .map(|e| e.net_deduction_m2)
                .sum::<f64>()
    }
    pub fn room_volume(&self, i: usize, original: f64) -> f64 {
        original
            + self
                .rows
                .iter()
                .filter(|e| e.lower == Some(i + 1))
                .map(|e| e.air_added_m3)
                .sum::<f64>()
    }
    pub fn adjust<'a>(&self, c: &'a Case) -> Cow<'a, Case> {
        if !self.active() {
            return Cow::Borrowed(c);
        }
        let mut copy = c.clone();
        for (i, z) in copy.model.zones.iter_mut().enumerate() {
            z.area = self.room_area(i, z.area);
            z.volume = self.room_volume(i, z.volume);
        }
        Cow::Owned(copy)
    }
}
/// First free rectangle for a new draft. The final validation still checks
/// the actual clear height, thicknesses, areas and project source.
pub fn rectangle(m: &Model, a: usize, b: usize, s: &Schedule, other: &[Cut]) -> Option<Cut> {
    let lower = m.zones.get(a)?;
    let upper = m.zones.get(b)?;
    let (l0, h0) = lower.bounds();
    let (l1, h1) = upper.bounds();
    let lo = l0.max(l1);
    let hi = h0.min(h1);
    let span = hi - lo;
    if !span.is_finite() || span.min_element() <= 0.01 {
        return None;
    }
    let round = |x: DVec2| (x * 1000.).round() / 1000.;
    for size in [0.48, 0.28, 0.12] {
        let r = round((span * size).min(DVec2::new(2., 1.5)) * 0.5);
        for y in [0.5, 0.28, 0.72, 0.14, 0.86] {
            for x in [0.5, 0.28, 0.72, 0.14, 0.86] {
                let mid = round(lo + span * DVec2::new(x, y));
                let u = mid - r;
                let v = mid + r;
                let points = vec![
                    u.into(),
                    Pt { x: v.x, y: u.y },
                    v.into(),
                    Pt { x: u.x, y: v.y },
                ];
                if polygon::simple(&points)
                    && polygon::clear(m, a, &points)
                    && polygon::clear(m, b, &points)
                    && !s.rows.iter().any(|e| {
                        e.floor == upper.floor && e.stair && polygon::overlap(&e.points, &points)
                    })
                    && !other
                        .iter()
                        .any(|e| e.upper == upper.id && polygon::overlap(&e.points, &points))
                {
                    return Some(Cut {
                        lower: lower.id.clone(),
                        upper: upper.id.clone(),
                        points,
                        note: String::new(),
                    });
                }
            }
        }
    }
    None
}
pub fn pairs(m: &Model) -> Vec<(usize, usize)> {
    m.deck_rows()
        .into_iter()
        .filter_map(|d| {
            let to = d.to?;
            let (a, b) = if d.top { (d.from, to) } else { (to, d.from) };
            let valid = |i: usize| {
                m.zones
                    .get(i)
                    .is_some_and(|z| z.inside && !m.shell.boundary.unheated.contains(&z.id))
            };
            if !valid(a) || !valid(b) || m.zones[a].floor + 1 != m.zones[b].floor {
                return None;
            }
            Some((a, b))
        })
        .collect()
}
fn stair(m: &Model, shape: &Shape) -> Opening {
    let locate = |floor: usize| {
        let mid = polygon::point(&shape.points).v();
        let mut candidates = m
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.floor == floor && polygon::inside_or_on(mid, z.outline()));
        let (i, _) = candidates.next()?;
        if candidates.next().is_some() {
            None
        } else {
            Some(i + 1)
        }
    };
    Opening {
        id: shape.label.clone(),
        stair: true,
        floor: shape.floor,
        lower: shape.floor.checked_sub(1).and_then(locate),
        upper: locate(shape.floor),
        points: shape.points.clone(),
        projection_m2: area(&shape.points),
        gross_deduction_m2: 0.,
        net_deduction_m2: 0.,
        gap_m: 0.,
        air_added_m3: 0.,
        deck: String::new(),
        note: String::new(),
    }
}
fn link(m: &Model, cut: &Cut) -> Result<(usize, usize)> {
    let ids = pairs(m)
        .into_iter()
        .filter(|&(a, b)| m.zones[a].id == cut.lower && m.zones[b].id == cut.upper)
        .collect::<Vec<_>>();
    ensure!(
        ids.len() == 1,
        "Geschosse und beheizte Räume prüfen / Verificare piani e locali riscaldati"
    );
    Ok(ids[0])
}
fn add(inv: &mut Inventory, m: &Model, cut: &Cut, n: usize) -> Result<()> {
    cut.validate()?;
    let (a, b) = link(m, cut)?;
    let lower = &m.zones[a];
    let upper = &m.zones[b];
    let floor = upper.floor;
    let p = &cut.points;
    let projected = area(p);
    for i in [a, b] {
        ensure!(
            polygon::clear(m, i, p),
            "Luftraum außerhalb der lichten Fläche / Foro fuori dall’area utile · R{}",
            i + 1
        );
    }
    ensure!(
        !inv.openings
            .rows
            .iter()
            .any(|e| e.floor == floor && polygon::overlap(p, &e.points)),
        "Öffnungen berühren oder überschneiden sich / Fori a contatto o sovrapposti"
    );
    let d = m
        .deck_rows()
        .into_iter()
        .find(|d| d.from == a && d.to == Some(b) || d.from == b && d.to == Some(a))
        .context("Zwischendecke / Solaio")?;
    let key = m.slab_key(d);
    let remaining = d.area
        - inv
            .openings
            .deductions
            .get(&key)
            .copied()
            .unwrap_or_default()
        - projected;
    ensure!(
        remaining >= 0.0001 && inv.openings.room_area(b, upper.area) - projected >= 0.0001,
        "Restfläche der Decke prüfen / Controllare superficie residua del solaio"
    );
    let ext = inv
        .exterior
        .as_mut()
        .context("Außenmaß erforderlich / Misura esterna necessaria")?;
    let gross = if let Some(ro) = ext.roofs.values().find(|r| r.zone == b) {
        ro.slope.eligible_area(p, upper.z).clamp(0., projected)
    } else {
        projected
    };
    let gap = upper.z - (lower.z + lower.height);
    ensure!(
        gap >= -0.001 && gap <= 10.,
        "Höhenbezug der Decke / Quota del solaio"
    );
    let gap = gap.max(0.);
    // The rooms already account for the air above and below the former
    // deck, but the portion previously occupied by the slab was solid.
    let additional = gap * projected;
    let band = ext.bands.get_mut(&floor).context("Geschoss / Piano")?;
    ensure!(
        ext.space_m2[b] + 1e-6 >= gross && band.gross_m2 > gross,
        "Bruttofläche / Superficie lorda"
    );
    band.gross_m2 -= gross;
    ext.space_m2[b] = (ext.space_m2[b] - gross).max(0.);
    *inv.openings.deductions.entry(key.clone()).or_default() += projected;
    let id = format!("LU-{n:02}");
    let record = Opening {
        id: id.clone(),
        stair: false,
        floor,
        upper: Some(b + 1),
        lower: Some(a + 1),
        points: p.clone(),
        projection_m2: projected,
        gross_deduction_m2: gross,
        net_deduction_m2: projected,
        gap_m: gap,
        air_added_m3: additional,
        deck: key,
        note: cut.note.clone(),
    };
    inv.openings.rows.push(record);
    let top = inv
        .floors
        .get_mut(&floor)
        .context("Obergeschoss / Piano superiore")?;
    top.contour_m2 -= gross;
    top.net_m2 -= projected;
    inv.floors
        .get_mut(&lower.floor)
        .context("Unteres Geschoss / Piano inferiore")?
        .net_m3 += additional;
    inv.totals.contour_m2 -= gross;
    inv.totals.net_m2 -= projected;
    inv.totals.net_m3 += additional;
    let key = format!("void/{floor}/{n}");
    let anchor = polygon::point(p);
    for (level, layer) in [(floor, "KH-VOID"), (lower.floor, "KH-ABOVE")] {
        inv.shapes.push(Shape {
            floor: level,
            layer,
            points: p.clone(),
            closed: true,
            anchor,
            label: id.clone(),
            key: key.clone(),
        });
    }
    Ok(())
}
pub(in crate::klimahaus) fn apply(
    inv: &mut Inventory,
    m: &Model,
    cfg: &static137::Settings,
) -> Result<()> {
    for shape in inv
        .shapes
        .iter()
        .filter(|s| s.layer == "KH-STAIR" && s.closed)
    {
        inv.openings.rows.push(stair(m, shape));
    }
    if cfg.voids.is_empty() {
        return Ok(());
    }
    ensure!(
        !cfg.envelope_manual
            && cfg.voids.len() <= 128
            && cfg.voids.iter().map(|r| r.points.len()).sum::<usize>() <= 4096,
        "Lufträume · Gebäudemodell oder Anzahl prüfen / Doppie altezze · verificare modello o numero"
    );
    for (n, item) in cfg.voids.iter().enumerate() {
        add(inv, m, item, n + 1).with_context(|| format!("LU-{:02}", n + 1))?;
    }
    for (i, (s, z)) in inv
        .shapes
        .iter_mut()
        .filter(|s| matches!(s.layer, "KH-ZONE" | "KH-COLD"))
        .zip(&m.zones)
        .enumerate()
    {
        if inv.openings.affected(i) {
            s.label = format!("R{}  {:.2} m2", i + 1, inv.openings.room_area(i, z.area));
        }
    }
    Ok(())
}
