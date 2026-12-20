//! Clear glazing for Nature §6.1. Declarations are accepted for the part
//! of the opening inside this room, never for a whole shared window twice.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Declaration {
    pub leaves: u16,
    pub glass_m2: Option<f64>,
    pub source: String,
}
impl Default for Declaration {
    fn default() -> Self {
        Self {
            leaves: 1,
            glass_m2: None,
            source: String::new(),
        }
    }
}
impl Declaration {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=128).contains(&self.leaves)
                && self.source.chars().count() <= 96
                && !self.source.chars().any(char::is_control),
            "Flügel und Quelle / Ante e fonte"
        );
        ensure!(
            self.glass_m2
                .is_none_or(|v| v > 0. && v.is_finite() && !self.source.trim().is_empty()),
            "Glasfläche und Belegnummer / Superficie vetrata e riferimento"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowArea {
    pub window: u32,
    pub width_m: f64,
    pub height_m: f64,
    pub sill_m: f64,
    pub frame_mm: Option<f64>,
    pub leaves: u16,
    pub geometric_m2: Option<f64>,
    pub declared_m2: Option<f64>,
    pub applied_m2: Option<f64>,
    pub source: String,
}

/// Nature 2026 daylight sheet. Two horizontal frame rails and one more
/// vertical member than leaves. A shared opening needs the actual area
/// per room, since the total leaf count does not locate the mullions.
pub(crate) fn clear_area(width: f64, height: f64, frame_mm: f64, leaves: u16) -> Option<f64> {
    if leaves == 0 || !frame_mm.is_finite() || frame_mm <= 0. {
        return None;
    }
    let f = frame_mm / 1000.;
    let clear = width - (1. + f64::from(leaves)) * f;
    let h = height - 2. * f;
    let area = clear * h;
    (clear > 0. && h > 0. && area.is_finite()).then_some(area)
}

fn single_room_glass(
    gross_width: f64,
    h: f64,
    frame: Option<f64>,
    leaves: u16,
    shared: bool,
    one_leaf: Option<f64>,
) -> Option<f64> {
    if leaves == 1 {
        return one_leaf;
    }
    if shared || one_leaf.is_none() {
        return None;
    }
    clear_area(gross_width, h, frame?, leaves)
}
impl WindowArea {
    pub(super) fn from_segment(
        c: &Case,
        i: usize,
        id: u32,
        decl: Option<&Declaration>,
        geom: Option<f64>,
    ) -> Option<Self> {
        let mut segments = c
            .model
            .faces
            .iter()
            .filter(|f| {
                f.from == i && f.outside() && !c.model.shell.boundary.buried.contains(&f.wall)
            })
            .flat_map(|f| &f.openings)
            .filter(|o| o.window() && o.id == id);
        let first = segments.next()?;
        let width = first.width() + segments.map(|q| q.width()).sum::<f64>();
        let frame = c
            .parts
            .get(&window(id))
            .and_then(|v| v.part.window.as_ref())
            .filter(|g| g.check().is_ok())
            .map(|g| g.frame_mm);
        let proof = decl.cloned().unwrap_or_default();
        let shared = proof.leaves > 1
            && c.model
                .faces
                .iter()
                .filter(|f| f.from != i && f.outside())
                .flat_map(|f| &f.openings)
                .any(|o| o.id == id && o.window());
        let geom = single_room_glass(width, first.height, frame, proof.leaves, shared, geom);
        let gross = first.height * width;
        let area = match proof.glass_m2 {
            Some(declared) if proof.validate().is_ok() && declared <= gross + 1e-8 => {
                Some(declared)
            }
            Some(_) => None,
            None => geom.filter(|q| *q > 0. && *q <= gross + 1e-8),
        };
        Some(Self {
            window: id,
            width_m: width,
            height_m: first.height,
            sill_m: first.sill,
            frame_mm: frame,
            leaves: proof.leaves,
            geometric_m2: geom,
            declared_m2: proof.glass_m2,
            applied_m2: area,
            source: proof.source,
        })
    }
}
pub(super) fn export(dir: &Path, report: &Review, l: Lang) -> Result<()> {
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Tageslichtfenster.csv"))?;
    list.write_record([
        l.t("Geschoss", "Piano"),
        l.t("Raum", "Locale"),
        l.t("Fenster", "Finestra"),
        l.t("Breite m", "Larghezza m"),
        l.t("Höhe m", "Altezza m"),
        l.t("Brüstung m", "Davanzale m"),
        l.t("Flügel", "Ante"),
        l.t("Rahmen mm", "Telaio mm"),
        l.t("Modell m²", "Modello m²"),
        "DoP m²",
        l.t("Angesetzt m²", "Applicata m²"),
        l.t("Quelle", "Fonte"),
    ])?;
    let format = |n: Option<f64>| n.map(|v| l.num(v, 6)).unwrap_or_default();
    for space in &report.light_rooms {
        for w in &space.dormers {
            let mut reference = w.source().to_owned();
            if reference.trim_start().starts_with(['=', '+', '-', '@']) {
                reference.insert(0, '\'');
            }
            list.write_record([
                space.floor.to_string(),
                space.room.clone(),
                w.id.clone(),
                format(w.window.width),
                format(w.window.height),
                String::new(),
                w.leaves().map(|v| v.to_string()).unwrap_or_default(),
                String::new(),
                String::new(),
                format(w.window.declaration.as_ref().and_then(|v| v.glass_m2)),
                format(w.applied_m2),
                reference,
            ])?;
        }
        for w in &space.windows {
            list.write_record([
                space.floor.to_string(),
                space.room.clone(),
                format!("F-{}", w.window),
                format(Some(w.width_m)),
                format(Some(w.height_m)),
                format(Some(w.sill_m)),
                w.leaves.to_string(),
                format(w.frame_mm),
                format(w.geometric_m2),
                format(w.declared_m2),
                format(w.applied_m2),
                w.source.clone(),
            ])?;
        }
    }
    list.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nature_2026_frame_members_and_partial_windows() {
        for (w, h, frame, leaves, v) in [
            (2., 2.2, 70., 2, 3.6874),
            (1.2, 1.3, 70., 2, 1.1484),
            (2.15, 1.45, 110., 1, 2.3739),
        ] {
            let area = clear_area(w, h, frame, leaves).unwrap();
            assert!((area - v).abs() < 1e-12);
            let one = clear_area(w, h, frame, 1);
            assert_eq!(
                single_room_glass(w, h, Some(frame), leaves, false, one),
                Some(area)
            );
        }
        assert_eq!(
            single_room_glass(1., 1., Some(70.), 1, true, Some(0.44)),
            Some(0.44)
        );
        assert_eq!(
            single_room_glass(1., 1., Some(70.), 2, true, Some(0.44)),
            None
        );
        assert_eq!(single_room_glass(1., 1., Some(70.), 2, false, None), None);
        for (w, h, f, n) in [
            (0.01, 0.01, 50., 2),
            (2., 1., 0., 1),
            (2., 1., 80., 0),
            (f64::NAN, 1., 80., 2),
        ] {
            assert_eq!(clear_area(w, h, f, n), None);
        }
    }
}
