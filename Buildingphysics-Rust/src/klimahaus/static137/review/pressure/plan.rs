//! Independent, per-storey cross-check for the envelope of a test unit.
//! See the agency's BDT criteria 2.1, section 2.1. The prisms include inner
//! partitions and omit slab thicknesses. Service cavities, stairs and actual
//! test boundaries still need a technician. Never feed these numbers to n50.
use super::*;
use crate::{
    klimahaus::{area, takeoff::volume},
    model::Pt,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Floor {
    pub floor: usize,
    pub rooms: Vec<usize>,
    pub outline: Vec<Pt>,
    pub area_m2: f64,
    pub height_m: f64,
    pub volume_m3: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Drawing {
    pub floors: Vec<Floor>,
    pub total_m3: f64,
    /// Measurement report minus geometric quantity. No regulatory tolerance.
    pub difference_m3: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Rooms,
    Model,
    Contour,
    Height,
}
impl Reason {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Rooms => l.t(
                "Räume der Messeinheit auswählen oder Zuordnung prüfen.",
                "Scegliere i locali dell’unità o verificarne l’assegnazione.",
            ),
            Self::Model => l.t(
                "Planstand und Wandachsen für das Innenmaß prüfen.",
                "Verificare il disegno e gli assi dei muri per le misure interne.",
            ),
            Self::Contour => l.t(
                "Die Innenkontur muss je Geschoss geschlossen und eindeutig sein.",
                "Il perimetro interno di ogni piano deve essere chiuso e univoco.",
            ),
            Self::Height => l.t(
                "Raumhöhen, Ebenen oder Schrägen gesondert aufmessen.",
                "Rilevare separatamente altezze, livelli o falde inclinate.",
            ),
        }
    }
}

pub fn caution(l: Lang) -> &'static str {
    l.t("Innenmaß einschließlich Zwischenwänden. Installationsebenen, Treppenöffnungen und Messgrenze vor Ort prüfen.",
        "Misure interne con tramezzi. Verificare in sito cavedi, vani scala e confine di prova.")
}

pub fn derive(c: &Case, q: &Measurement) -> std::result::Result<Drawing, Reason> {
    let m = &c.model;
    if q.zones.is_empty() {
        return Err(Reason::Rooms);
    }
    if m.free_depth || m.stale || !m.gaps.is_empty() {
        return Err(Reason::Model);
    }
    let mut groups = BTreeMap::<usize, BTreeSet<usize>>::new();
    let mut found = BTreeSet::new();
    for (i, z) in m
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| q.zones.contains(&z.id))
    {
        if !daylight::heated(c, i) || !found.insert(z.id.as_str()) {
            return Err(Reason::Rooms);
        }
        groups.entry(z.floor).or_default().insert(i);
    }
    if found.len() != q.zones.len() {
        return Err(Reason::Rooms);
    }
    let mut floors = Vec::new();
    let mut total_m3 = 0.;
    let mut ranges: Vec<(f64, f64)> = Vec::new();
    for (floor, rooms) in groups {
        let z = &m.zones[*rooms.first().ok_or(Reason::Rooms)?];
        let height_m = z.height;
        let low = z.z;
        let high = low + height_m;
        if !low.is_finite()
            || !high.is_finite()
            || height_m <= 0.
            || ranges.iter().any(|&(a, b)| b.min(high) - a.max(low) > 1e-6)
            || m.shell
                .roof(floor)
                .is_some_and(|roof| !roof.pitch.is_finite() || roof.pitch.abs() > 1e-8)
            || rooms.iter().any(|&i| {
                let r = &m.zones[i];
                !r.z.is_finite()
                    || !r.height.is_finite()
                    || (r.z - low).abs() > 1e-6
                    || (r.height - height_m).abs() > 1e-6
            })
        {
            return Err(Reason::Height);
        }
        ranges.push((low, high));
        let outline = volume::inside_group(m, &rooms).ok_or(Reason::Contour)?;
        let area_m2 = area(&outline);
        let volume_m3 = area_m2 * height_m;
        if !volume_m3.is_finite() || volume_m3 <= 0. {
            return Err(Reason::Contour);
        }
        total_m3 += volume_m3;
        floors.push(Floor {
            floor,
            rooms: rooms.into_iter().map(|i| i + 1).collect(),
            outline,
            area_m2,
            height_m,
            volume_m3,
        });
    }
    if !total_m3.is_finite() {
        return Err(Reason::Height);
    }
    Ok(Drawing {
        floors,
        total_m3,
        difference_m3: q.internal_m3.map(|meter| meter - total_m3),
    })
}

#[cfg(test)]
mod tests;
