//! Room-specific Nature 6.1 checks. Glazed area uses the clear pane,
//! counting the two jambs once even if a wall splits at room boundaries.
use super::*;
use crate::{
    engine::{Cancel, light},
    library::components::window,
};
use glam::DVec2;
mod glazing;
pub(crate) use glazing::clear_area;
pub use glazing::{Declaration, WindowArea};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    #[default]
    Living,
    Kitchen,
    Workplace,
    Guest,
}
impl Use {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Living => l.t("Hauptwohnraum", "Soggiorno principale"),
            Self::Kitchen => l.t("Offene Wohnküche", "Soggiorno con cucina a vista"),
            Self::Workplace => l.t("Fester Arbeitsplatz", "Postazione fissa"),
            Self::Guest => l.t(
                "Gästezimmer oder Appartement",
                "Camera o appartamento per ospiti",
            ),
        }
    }
    pub fn ratio(self) -> Option<f64> {
        match self {
            Self::Living => Some(20.),
            Self::Kitchen => Some(100. / 7.),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub usage: Use,
    pub simulate: bool,
    pub external_mean: Option<f64>,
    pub en17037: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub glazing: BTreeMap<u32, Declaration>,
}
impl Choice {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.external_mean
                .is_none_or(|x| x.is_finite() && (0. ..=100.).contains(&x)),
            "FLDm · 0–100 %"
        );
        for proof in self.glazing.values() {
            proof.validate()?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub origin_m: [f64; 3],
    pub span_m: [f64; 2],
    pub mean: f64,
    pub low: f64,
    pub high: f64,
    pub workplane_m: f64,
    pub points: usize,
    pub rays: usize,
    pub bounces: usize,
    pub shade: f64,
    pub reflectance: [f64; 3],
    pub map: light::Map,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DormerPane {
    pub id: String,
    pub window: dormer::Glazing,
    pub applied_m2: Option<f64>,
}
impl DormerPane {
    pub fn source(&self) -> &str {
        self.window
            .declaration
            .as_ref()
            .map(|q| q.source.as_str())
            .unwrap_or_default()
    }
    pub fn leaves(&self) -> Option<u16> {
        self.window.declaration.as_ref().map(|q| q.leaves)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Space {
    pub id: String,
    pub room: String,
    pub floor: usize,
    pub role: Use,
    pub net_m2: f64,
    pub wall_m2: Option<f64>,
    pub glass_m2: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<WindowArea>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dormers: Vec<DormerPane>,
    pub over_floor: Option<f64>,
    pub over_wall: Option<f64>,
    pub external_mean: Option<f64>,
    pub grid: Option<Grid>,
    pub notes: Vec<String>,
    pub outcome: Outcome,
}
impl Space {
    pub fn method(&self, l: Lang) -> String {
        let opt = |num: Option<f64>| {
            num.map(|x| format!("{} %", l.num(x, 2)))
                .unwrap_or_else(|| "–".into())
        };
        let mut line = vec![format!("FLDm {}", opt(self.external_mean))];
        if let Some(g) = &self.grid {
            line.push(format!("KIONOV {} %", l.num(g.mean, 2)));
        }
        if let Some(min) = self.role.ratio() {
            let cmp = |n: Option<f64>, limit: f64| match n {
                Some(x) if x + 1e-8 >= limit => "≥",
                Some(_) => "<",
                None => " / ",
            };
            line.push(format!(
                "{} {} {} %",
                opt(self.over_floor),
                cmp(self.over_floor, min),
                l.num(min, 2)
            ));
            line.push(format!(
                "{} {} 70 %",
                opt(self.over_wall),
                cmp(self.over_wall, 70.)
            ));
        }
        line.join("   /   ")
    }
}
pub fn message(id: &str, l: Lang) -> &'static str {
    match id {
        "glass-proof"=>l.t("Rahmen und Flügel prüfen. Für ein geteiltes mehrflügeliges Fenster den Glasanteil laut DoP eintragen.","Verificare telaio e ante. Per una finestra a più ante condivisa inserire la quota di vetro da DoP."),
        "glass-limit"=>l.t("Glasfläche liegt außerhalb der Öffnung oder der Beleg fehlt.","Superficie vetrata oltre l’apertura o riferimento assente."),
        "glass-lost"=>l.t("Fensterzuordnung des Raums prüfen.","Verificare il collegamento tra finestra e locale."),
        "dormer-glass"=>l.t("Gaubenfenster, transparente Fläche laut Leistungserklärung und Zuordnung prüfen.","Verificare finestre degli abbaini, vetro trasparente da dichiarazione di prestazione e assegnazione."),
        "void-grid"=>l.t("Für die doppelte Raumhöhe den Tageslichtfaktor gesondert nachweisen.","Documentare a parte il fattore di luce diurna per il locale a doppia altezza."),
        "glass-grid"=>l.t("Das Lichtmodell nutzt die Modellverglasung. Abweichende Glasflächen getrennt nachweisen.","La simulazione usa i vetri del modello. Documentare separatamente le superfici diverse."),
        "frame" => l.t("Fenster und Rahmen prüfen", "Verificare finestre e telai"),
        "slope" => l.t(
            "Dachneigung im Raum gesondert nachweisen",
            "Verificare separatamente il tetto inclinato",
        ),
        "geometry" => l.t(
            "Geometrie der Verglasung prüfen",
            "Verificare la geometria dei vetri",
        ),
        "buried" => l.t(
            "Erdberührte Wand mit Öffnung klären",
            "Verificare apertura su parete interrata",
        ),
        "calc" => l.t(
            "Lichtmodell prüfen",
            "Verificare il modello di illuminazione",
        ),
        "role" => l.t(
            "Nutzung des Raums prüfen",
            "Verificare la destinazione del locale",
        ),
        "en" => l.t(
            "Beleg nach UNI EN 17037 prüfen",
            "Verificare il documento UNI EN 17037",
        ),
        _ => l.t("Raum prüfen", "Verificare il locale"),
    }
}
struct Pane {
    axis: DVec2,
    origin: DVec2,
    sill: f64,
    height: f64,
    segments: Vec<(f64, f64, usize)>,
    frame: f64,
}
impl Pane {
    fn glass(&mut self, room: usize) -> Option<f64> {
        self.segments.sort_by(|a, b| a.0.total_cmp(&b.0));
        let low = self.segments.first()?.0 + self.frame;
        let high = self.segments.last()?.1 - self.frame;
        let height = self.height - 2. * self.frame;
        if high <= low
            || height <= 0.
            || self
                .segments
                .windows(2)
                .any(|p| (p[1].0 - p[0].1).abs() > 1e-5)
        {
            return None;
        }
        Some(
            height
                * self
                    .segments
                    .iter()
                    .filter(|x| x.2 == room)
                    .map(|(a, b, _)| (b.min(high) - a.max(low)).max(0.))
                    .sum::<f64>(),
        )
    }
}
pub fn heated(c: &Case, i: usize) -> bool {
    let z = &c.model.zones[i];
    z.inside && !c.model.shell.boundary.unheated.contains(&z.id)
}
pub fn geometry(c: &Case, i: usize, choice: &Choice) -> Space {
    let z = &c.model.zones[i];
    let mut notes = BTreeSet::<String>::new();
    let mut wall = 0.;
    let mut panes = BTreeMap::<u32, Pane>::new();
    let mut selected = BTreeSet::new();
    for f in &c.model.faces {
        if !f.outside() {
            continue;
        }
        let buried = c.model.shell.boundary.buried.contains(&f.wall);
        if f.from == i {
            if buried {
                if f.openings.iter().any(|o| o.window()) {
                    notes.insert("buried".into());
                }
                continue;
            }
            wall += f.gross;
        }
        for o in f.openings.iter().filter(|o| o.window()) {
            if f.from == i {
                selected.insert(o.id);
            }
            let Some(frame) = c
                .parts
                .get(&window(o.id))
                .and_then(|v| v.part.window.as_ref())
                .filter(|w| w.check().is_ok())
                .map(|g| g.frame_mm / 1000.)
            else {
                continue;
            };
            let p = panes.entry(o.id).or_insert_with(|| Pane {
                axis: (o.b.v() - o.a.v()).normalize_or_zero(),
                origin: o.a.v(),
                sill: o.sill,
                height: o.height,
                frame,
                segments: vec![],
            });
            let a = o.a.v() - p.origin;
            let b = o.b.v() - p.origin;
            if p.axis.length_squared() < 0.99
                || a.perp_dot(p.axis).abs() > 1e-5
                || b.perp_dot(p.axis).abs() > 1e-5
                || (p.sill - o.sill).abs() > 1e-5
                || (p.height - o.height).abs() > 1e-5
            {
                p.height = -1.;
            }
            let a = a.dot(p.axis);
            let b = b.dot(p.axis);
            p.segments.push((a.min(b), a.max(b), f.from));
        }
    }
    let mut sum = 0.;
    let mut windows = Vec::new();
    if choice.glazing.keys().any(|id| !selected.contains(id)) {
        notes.insert("glass-lost".into());
    }
    for id in selected {
        let geom = panes.get_mut(&id).and_then(|p| p.glass(i));
        let Some(glass) = WindowArea::from_segment(c, i, id, choice.glazing.get(&id), geom) else {
            notes.insert("geometry".into());
            continue;
        };
        match glass.applied_m2 {
            Some(area) => sum += area,
            None => {
                let issue = if glass.declared_m2.is_some() {
                    "glass-limit"
                } else if glass.leaves > 1 {
                    "glass-proof"
                } else if glass.frame_mm.is_none() {
                    "frame"
                } else {
                    "geometry"
                };
                notes.insert(issue.into());
            }
        }
        windows.push(glass);
    }
    if !sum.is_finite() || sum > wall + 1e-6 || z.area <= 0. {
        notes.insert("geometry".into());
    }
    let glass_m2 = notes.is_empty().then_some(sum);
    let sloping = c.model.shell.roof(z.floor).is_some();
    if sloping {
        notes.insert("slope".into());
    }
    let wall_m2 = (!sloping && wall > 0.).then_some(wall);
    let over_wall = wall_m2.zip(glass_m2).map(|(wall, g)| 100. * g / wall);
    let over_floor = glass_m2.map(|g| 100. * g / z.area);
    Space {
        id: z.id.clone(),
        room: z.name.clone(),
        floor: z.floor,
        role: choice.usage,
        net_m2: z.area,
        wall_m2,
        glass_m2,
        windows,
        dormers: vec![],
        over_floor,
        over_wall,
        external_mean: choice.external_mean,
        grid: None,
        notes: notes.into_iter().collect(),
        outcome: Outcome::Missing,
    }
}

/// A.9 only simplifies the energy balance. Nature 6.1 counts the actual
/// transparent glazing. External frame dimensions alone are insufficient.
pub fn with_dormers(c: &Case, i: usize, choice: &Choice, roof: &dormer::Survey) -> Space {
    let mut s = geometry(c, i, choice);
    let mut complete = true;
    let mut matched = false;
    let mut additional = 0.;
    for (n, item) in roof
        .items
        .iter()
        .enumerate()
        .filter(|(_, r)| r.room == s.id)
    {
        matched = true;
        complete &= item.confirmed && (item.unglazed || !item.windows.is_empty());
        for (k, g) in item.windows.iter().enumerate() {
            let applied_m2 = g
                .declaration
                .as_ref()
                .and_then(|d| d.glass_m2)
                .filter(|_| item.confirmed && g.check().is_ok());
            if let Some(x) = applied_m2 {
                additional += x;
            } else {
                complete = false;
            }
            s.dormers.push(DormerPane {
                id: format!("DG-{:02}-F{:02}", n + 1, k + 1),
                window: g.clone(),
                applied_m2,
            });
        }
    }
    if matched {
        if !complete || !roof.all_confirmed || roof.total != Some(roof.items.len()) {
            s.notes.push("dormer-glass".into());
            s.glass_m2 = None;
        } else {
            s.glass_m2 = s.glass_m2.map(|x| x + additional);
        }
        s.over_floor = s.glass_m2.map(|x| 100. * x / s.net_m2);
        // Vertical envelope area of the unsimplified dormer is unknown.
        s.wall_m2 = None;
        s.over_wall = None;
    }
    s
}
fn evaluate(
    p: &Project,
    c: &Case,
    i: usize,
    choice: &Choice,
    usage: usize,
    void: bool,
    roof: &dormer::Survey,
) -> Space {
    let mut s = with_dormers(c, i, choice, roof);
    let role = choice.usage;
    let valid = match role {
        Use::Living | Use::Kitchen => matches!(usage, 2..=4),
        Use::Guest => usage == 6,
        Use::Workplace => usage > 0 && !matches!(usage, 2 | 3),
    };
    if !valid {
        s.notes.push("role".into());
    }
    if choice.simulate && void {
        s.notes.push("void-grid".into());
    }
    if choice.simulate
        && s.windows.iter().any(|w| {
            w.leaves > 1
                || w.declared_m2
                    .is_some_and(|v| w.geometric_m2.is_none_or(|t| (t - v).abs() > 1e-6))
        })
    {
        s.notes.push("glass-grid".into());
    }
    if choice.simulate && s.notes.is_empty() {
        match light::overcast(p, c, i, &Cancel::default()) {
            Ok(data) => {
                let (low, mean, high) = data.total.stats();
                let opt = c.optical_input();
                let zone = &c.model.zones[i];
                let (lo, hi) = zone.bounds();
                s.grid = Some(Grid {
                    origin_m: [lo.x, lo.y, zone.z],
                    span_m: [hi.x - lo.x, hi.y - lo.y],
                    mean,
                    low,
                    high,
                    workplane_m: opt.workplane,
                    points: data.points,
                    rays: data.rays,
                    bounces: data.bounces,
                    shade: c.usage_for(&c.model.zones[i]).shade,
                    reflectance: [opt.floor, opt.wall, opt.ceiling],
                    map: data.total,
                });
            }
            Err(_) => s.notes.push("calc".into()),
        }
    }
    let geometry_pass = role.ratio().is_some_and(|min| {
        s.over_floor.is_some_and(|f| f + 1e-8 >= min)
            || s.over_wall.is_some_and(|w| w + 1e-8 >= 70.)
    });
    let factor = s.external_mean.or_else(|| s.grid.as_ref().map(|g| g.mean));
    let other = choice.en17037 && role.ratio().is_none();
    if other {
        s.notes.push("en".into());
    }
    s.outcome = if !valid {
        Outcome::Review
    } else if geometry_pass || s.external_mean.is_some_and(|df| df >= 2.) {
        Outcome::Met
    } else if other || s.grid.is_some() && s.external_mean.is_none() {
        // This estimate uses only modelled obstructions. Keep the formal
        // demonstration separate from the local daylight estimate.
        Outcome::Review
    } else if factor.is_some()
        && (role.ratio().is_none() || s.over_floor.is_some() && s.over_wall.is_some())
    {
        Outcome::Failed
    } else {
        Outcome::Missing
    };
    s
}
pub(super) fn audit(
    a: &mut Assess<'_>,
    p: &Project,
    c: &Case,
    usage: usize,
    openings: &crate::klimahaus::geometry::atria::Schedule,
    roof: &dormer::Survey,
) {
    let cfg = a.cfg;
    let mut matched = BTreeSet::new();
    for (i, z) in c.model.zones.iter().enumerate() {
        let Some(choice) = cfg.light_rooms.get(&z.id).filter(|_| heated(c, i)) else {
            continue;
        };
        if !matched.insert(&z.id) {
            continue;
        }
        let s = evaluate(p, c, i, choice, usage, openings.affected(i), roof);
        a.test(
            &format!("light-{}", i + 1),
            "6.1",
            &format!("Tageslicht · R{} · {}", i + 1, s.room),
            &format!("Luce naturale · R{} · {}", i + 1, s.room),
            s.method(Lang::De),
            s.outcome,
        );
        for window in &s.dormers {
            let label = format!("R{} · {} · {}", i + 1, window.id, window.source());
            a.doc(
                &format!("light-{}-{}-dop", i + 1, window.id.to_ascii_lowercase()),
                "6.1",
                &format!("Leistungserklärung · {label}"),
                &format!("Dichiarazione di prestazione · {label}"),
            );
        }
        for window in &s.windows {
            if window.leaves > 1 || window.declared_m2.is_some() {
                let id = window.window;
                let label = format!("R{} · F-{id} · {}", i + 1, window.source);
                a.doc(
                    &format!("light-{}-{id}-dop", i + 1),
                    "6.1",
                    &format!("{label} · Leistungserklärung"),
                    &format!("{label} · Dichiarazione di prestazione"),
                );
            }
        }
        a.report.light_rooms.push(s);
    }
    let missing = cfg.light_rooms.len() - matched.len();
    if missing > 0 {
        a.test(
            "light-missing",
            "6.1",
            "Raumzuordnung prüfen",
            "Verificare i locali",
            missing.to_string(),
            Outcome::Missing,
        );
    }
    if matches!(usage, 2..=4) {
        let living = a
            .report
            .light_rooms
            .iter()
            .filter(|s| s.role.ratio().is_some())
            .count();
        for u in &cfg.indoor.units {
            let count = a
                .report
                .light_rooms
                .iter()
                .filter(|s| s.role.ratio().is_some() && u.zones.contains(&s.id))
                .count();
            a.test(
                &format!("light-u{}", u.id),
                "6.1",
                &format!("U{} · Hauptwohnraum", u.id),
                &format!("U{} · Soggiorno", u.id),
                count.to_string(),
                match count {
                    0 => Outcome::Missing,
                    1 => Outcome::Met,
                    _ => Outcome::Review,
                },
            );
        }
        let homes = cfg.value("apartments");
        let state = if living == 0 || homes.is_none() {
            Outcome::Missing
        } else if homes == Some(living as f64) {
            Outcome::Review
        } else {
            Outcome::Missing
        };
        a.test(
            "light-count",
            "6.1",
            "Hauptwohnraum je Wohneinheit",
            "Soggiorno per unità abitativa",
            format!("{living} / {}", val(homes)),
            state,
        );
    }
}
pub(super) fn export(dir: &Path, report: &Review, l: Lang) -> Result<()> {
    if report.light_rooms.is_empty() {
        return Ok(());
    }
    glazing::export(dir, report, l)?;
    let mut file = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Tageslicht.csv"))?;
    file.write_record([
        l.t("Geschoss", "Piano"),
        l.t("Raum", "Locale"),
        l.t("Nutzung", "Uso"),
        l.t("Netto m²", "Netta m²"),
        l.t(
            "Vertikale Außenfläche m²",
            "Superficie verticale esterna m²",
        ),
        l.t("Klarglas m²", "Vetro trasparente m²"),
        l.t("Glas je Raum %", "Vetro per locale %"),
        l.t("Glas vertikal %", "Vetro verticale %"),
        "FLDm KIONOV %",
        "FLDm ext. %",
        l.t("Beurteilung", "Esito"),
        l.t("Hinweise", "Avvisi"),
        l.t("Messpunkte", "Punti"),
        l.t("Arbeitsebene m", "Piano di lavoro m"),
        l.t("Strahlen je Punkt", "Raggi per punto"),
        l.t("Reflexionen", "Riflessioni"),
        l.t("Reflexionsgrad Boden", "Riflessione pavimento"),
        l.t("Reflexionsgrad Wand", "Riflessione parete"),
        l.t("Reflexionsgrad Decke", "Riflessione soffitto"),
        l.t("Verschattung", "Ombreggiamento"),
    ])?;
    let mut samples = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Tageslichtpunkte.csv"))?;
    samples.write_record([l.t("Raum", "Locale"), "x [m]", "y [m]", "z [m]", "FLD [%]"])?;
    for s in &report.light_rooms {
        let opt = |num: Option<f64>| num.map(|x| l.num(x, 5)).unwrap_or_default();
        let grid = s.grid.as_ref();
        let mut name = s.room.clone();
        if name.trim_start().starts_with(['=', '+', '-', '@']) {
            name.insert(0, '\'');
        }
        if let Some(g) = grid {
            for (i, sample) in g.map.values.iter().enumerate() {
                let Some(v) = sample else { continue };
                let x = g.origin_m[0]
                    + (0.5 + (i % g.map.cols) as f64) * g.span_m[0] / g.map.cols as f64;
                let y = g.origin_m[1]
                    + (0.5 + (i / g.map.cols) as f64) * g.span_m[1] / g.map.rows as f64;
                samples.write_record([
                    &name,
                    &l.num(x, 5),
                    &l.num(y, 5),
                    &l.num(g.origin_m[2] + g.workplane_m, 5),
                    &l.num(*v, 6),
                ])?;
            }
        }
        file.write_record([
            s.floor.to_string(),
            name,
            s.role.label(l).to_string(),
            opt(Some(s.net_m2)),
            opt(s.wall_m2),
            opt(s.glass_m2),
            opt(s.over_floor),
            opt(s.over_wall),
            opt(grid.map(|g| g.mean)),
            opt(s.external_mean),
            s.outcome.label(l).to_string(),
            s.notes
                .iter()
                .map(|n| message(n, l))
                .collect::<Vec<_>>()
                .join(" · "),
            grid.map(|g| g.points.to_string()).unwrap_or_default(),
            opt(grid.map(|g| g.workplane_m)),
            grid.map(|g| g.rays.to_string()).unwrap_or_default(),
            grid.map(|g| g.bounces.to_string()).unwrap_or_default(),
            opt(grid.map(|g| g.reflectance[0])),
            opt(grid.map(|g| g.reflectance[1])),
            opt(grid.map(|g| g.reflectance[2])),
            opt(grid.map(|g| g.shade)),
        ])?;
    }
    samples.flush()?;
    file.flush()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_frame_over_split_wall() {
        let mut p = Pane {
            axis: DVec2::X,
            origin: DVec2::ZERO,
            sill: 0.9,
            height: 1.5,
            frame: 0.1,
            segments: vec![(0.8, 2., 1), (0., 0.8, 0)],
        };
        assert!((p.glass(0).unwrap() + p.glass(1).unwrap() - 1.8 * 1.3).abs() < 1e-8);
        p.segments.push((1.5, 2.1, 2));
        assert!(p.glass(2).is_none());
    }
    #[test]
    fn use_declared_clear_area_only_with_explicit_reference() {
        let p = Project::new_room("D", 9., 4., 3.).unwrap();
        let c = &p.cases[0];
        let id = c.model.openings().find(|(_, v)| v.window()).unwrap().1.id;
        let mut choice = Choice::default();
        let mut proof = Declaration {
            leaves: 2,
            glass_m2: Some(0.5),
            source: String::new(),
        };
        assert!(proof.validate().is_err());
        proof.source = "F-101".into();
        choice.glazing.insert(id, proof);
        let s = geometry(c, 0, &choice);
        let w = s.windows.iter().find(|w| w.window == id).unwrap();
        assert_eq!(w.applied_m2, Some(0.5));
        choice.glazing.get_mut(&id).unwrap().glass_m2 = Some(500.);
        assert!(
            geometry(c, 0, &choice)
                .notes
                .iter()
                .any(|k| k == "glass-limit")
        );
        choice.glazing.get_mut(&id).unwrap().glass_m2 = None;
        assert!(
            geometry(c, 0, &choice)
                .notes
                .iter()
                .any(|k| k == "glass-proof")
        );
        choice.glazing.insert(u32::MAX, Declaration::default());
        assert!(
            geometry(c, 0, &choice)
                .notes
                .iter()
                .any(|k| k == "glass-lost")
        );
    }
    #[test]
    fn clear_pane_is_required_for_area() {
        let p = Project::new_room("Licht", 5., 6., 3.).unwrap();
        let c = &p.cases[0];
        let mut choice = Choice::default();
        let s = evaluate(&p, c, 0, &choice, 2, false, &dormer::Survey::default());
        assert!(s.glass_m2.is_none());
        assert_eq!(s.net_m2, 30.);
        assert_eq!(s.wall_m2, Some(66.));
        assert_eq!(s.outcome, Outcome::Missing);
        choice.simulate = true;
        let open = evaluate(&p, c, 0, &choice, 2, true, &dormer::Survey::default());
        assert!(open.grid.is_none() && open.notes.iter().any(|q| q == "void-grid"));
        choice.simulate = false;
        choice.external_mean = Some(2.);
        assert_eq!(
            evaluate(&p, c, 0, &choice, 2, false, &dormer::Survey::default()).outcome,
            Outcome::Met
        );
        assert_eq!(
            evaluate(&p, c, 0, &choice, 6, false, &dormer::Survey::default()).outcome,
            Outcome::Review
        );
    }
}
