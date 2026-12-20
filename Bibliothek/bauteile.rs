//! Versioned component library. No drawing or calculation-specific types.
use super::{Entry, HZ, Library, Material, label};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
pub type Check<T> = Result<T, String>;
pub const SCHEMA: &str = "KIONOV.library/2";
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Wall,
    Partition,
    Slab,
    Roof,
    Floor,
    Window,
    Door,
}
impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Wall,
        Self::Partition,
        Self::Slab,
        Self::Roof,
        Self::Floor,
        Self::Window,
        Self::Door,
    ];
    pub fn name(self, it: bool) -> &'static str {
        let (de, ita) = match self {
            Self::Wall => ("Außenwand", "Parete esterna"),
            Self::Partition => ("Innenwand", "Parete interna"),
            Self::Slab => ("Geschossdecke", "Solaio interpiano"),
            Self::Roof => ("Dach", "Copertura"),
            Self::Floor => ("Bodenplatte", "Pavimento a terra"),
            Self::Window => ("Fenster", "Finestra"),
            Self::Door => ("Tür", "Porta"),
        };
        if it { ita } else { de }
    }
    pub fn wall(self) -> bool {
        matches!(self, Self::Wall | Self::Partition)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub material: String,
    pub fraction: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ply {
    pub material: String,
    pub mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel: Option<Branch>,
}
/// A single rectangular vision area and the surrounding frame. Glazing
/// coefficients always refer to the transparent area, never to the full opening.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub ug: f64,
    pub uf: f64,
    pub edge_psi: f64,
    pub frame_mm: f64,
    pub g: f64,
    pub tau: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared_uw: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub uw: f64,
    pub clear: f64,
    pub glass_share: f64,
}
impl Window {
    pub fn check(&self) -> Check<()> {
        if !(0.05..=12.).contains(&self.ug)
            || !(0.05..=12.).contains(&self.uf)
            || !(0.0..=1.).contains(&self.edge_psi)
            || !(0.0..=500.).contains(&self.frame_mm)
            || !(0.0..=1.).contains(&self.g)
            || !(0.0..=1.).contains(&self.tau)
            || self.declared_uw.is_some_and(|x| !(0.05..=12.).contains(&x))
        {
            Err("Fensterkennwerte prüfen / Controlla i valori della finestra".into())
        } else {
            Ok(())
        }
    }
    pub fn pane(&self, width: f64, height: f64) -> Check<Pane> {
        self.check()?;
        let border = self.frame_mm / 1000.;
        let a = width * height;
        let (w, h) = (width - 2. * border, height - 2. * border);
        if !a.is_finite() || w <= 0. || h <= 0. || a <= 0. {
            return Err("Rahmen zu breit / Telaio troppo largo".into());
        }
        let clear = w * h;
        let uw = self.declared_uw.unwrap_or(
            (self.ug * clear + self.uf * (a - clear) + self.edge_psi * 2. * (w + h)) / a,
        );
        Ok(Pane {
            uw,
            clear,
            glass_share: clear / a,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub revision: u32,
    pub name: String,
    pub source: String,
    pub kind: Kind,
    #[serde(default)]
    pub layers: Vec<Ply>,
    #[serde(default)]
    pub rsi: f64,
    #[serde(default)]
    pub rse: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r_db: Option<[f64; 7]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ln_db: Option<[f64; 7]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acoustic_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "glass_alpha")]
    pub opening_alpha: Option<[f64; 7]>,
}
impl Part {
    pub fn key(&self) -> String {
        format!("{}@{}", self.id, self.revision)
    }
    pub fn width(&self) -> f64 {
        self.layers.iter().map(|l| l.mm).sum()
    }
    pub fn code(&self) -> String {
        format!("{} v{}", self.id, self.revision)
    }
    pub fn title(&self, it: bool) -> String {
        let (de, ita) = self
            .name
            .split_once(" / ")
            .unwrap_or((&self.name, &self.name));
        format!(
            "{} · v{} · {}",
            self.id,
            self.revision,
            if it { ita } else { de }
        )
    }
    fn referenced(&self) -> impl Iterator<Item = &String> {
        self.layers.iter().flat_map(|l| {
            std::iter::once(&l.material).chain(l.parallel.iter().map(|b| &b.material))
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub part: Part,
    pub materials: BTreeMap<String, Material>,
}
fn valid_alpha(a: &[f64; 7]) -> bool {
    a.iter().all(|v| (0.0..=1.).contains(v))
}
fn check_material(id: &str, m: &Material) -> Check<()> {
    if !label(id)
        || !label(&m.name)
        || !label(&m.source)
        || !label(&m.role)
        || !(0.0001..=500.).contains(&m.lambda)
        || !(0.1..=50000.).contains(&m.rho)
        || !(0.1..=100000.).contains(&m.cp)
        || !(0.01..=10000000.).contains(&m.mu)
        || m.alpha.as_ref().is_some_and(|a| !valid_alpha(a))
    {
        Err(format!("Material / Materiale · {id}"))
    } else {
        Ok(())
    }
}
/// Strips share a centreline. A cross-section at normalized distance x from
/// the centre only uses a parallel material where x is below that layer's
/// fraction. Split at every edge and integrate each distinct conduction path.
pub fn path_average(fractions: impl Iterator<Item = f64>, path: impl Fn(f64) -> f64) -> f64 {
    let mut edges = fractions.chain(std::iter::once(1.)).collect::<Vec<_>>();
    edges.sort_by(f64::total_cmp);
    let mut left = 0.;
    let mut sum = 0.;
    for right in edges {
        if right > left {
            sum += (right - left) * path((left + right) * 0.5);
            left = right;
        }
    }
    sum
}

impl Spec {
    pub fn old(e: &Entry) -> Self {
        Self {
            part: Part {
                id: e.wall.id.clone(),
                revision: e.wall.revision,
                name: e.wall.name.clone(),
                source: e.wall.source.clone(),
                kind: Kind::Wall,
                layers: e
                    .wall
                    .layers
                    .iter()
                    .zip(e.wall.mm)
                    .map(|(id, mm)| Ply {
                        material: id.clone(),
                        mm: mm as f64,
                        parallel: None,
                    })
                    .collect(),
                rsi: 0.13,
                rse: 0.04,
                window: None,
                ud: None,
                r_db: e.wall.r_db,
                ln_db: None,
                acoustic_source: e.wall.r_source.clone(),
                opening_alpha: None,
            },
            materials: e
                .wall
                .layers
                .iter()
                .cloned()
                .zip(e.materials.iter().cloned())
                .collect(),
        }
    }
    pub fn check(&self) -> Check<()> {
        let t = &self.part;
        let err = |why: &str| Err(format!("{} · {why}", t.id));
        if !label(&t.id) || !label(&t.name) || !label(&t.source) || t.revision == 0 {
            return err("ID, Version, Quelle / ID, versione, fonte");
        }
        if t.r_db
            .is_some_and(|a| a.iter().any(|v| !(-20.0..=150.).contains(v)))
            || t.ln_db.is_some_and(|a| {
                t.kind != Kind::Slab || a.iter().any(|v| !(-20.0..=180.).contains(v))
            })
            || t.opening_alpha
                .is_some_and(|a| !matches!(t.kind, Kind::Window | Kind::Door) || !valid_alpha(&a))
            || (t.r_db.is_some() || t.ln_db.is_some() || t.opening_alpha.is_some())
                != t.acoustic_source.is_some()
            || t.acoustic_source.as_ref().is_some_and(|s| !label(s))
        {
            return err("Akustik und Prüfquelle / Acustica e fonte");
        }
        if t.kind == Kind::Door || t.ud.is_some() {
            if t.kind != Kind::Door
                || t.ud.is_none_or(|v| !(0.05..=12.).contains(&v))
                || !t.layers.is_empty()
                || t.window.is_some()
                || !self.materials.is_empty()
                || t.rsi != 0.
                || t.rse != 0.
            {
                return err("Tür · Ud / Porta · Ud");
            }
            return Ok(());
        }
        if let Some(window) = &t.window {
            if t.kind != Kind::Window
                || !t.layers.is_empty()
                || !self.materials.is_empty()
                || t.rsi != 0.
                || t.rse != 0.
            {
                return err("Fenster / Finestra");
            }
            return window.check();
        }
        if t.kind == Kind::Window
            || !(1..=32).contains(&t.layers.len())
            || !(0.0..=2.).contains(&t.rsi)
            || !(0.0..=2.).contains(&t.rse)
            || (t.kind == Kind::Wall && (t.rsi <= 0. || t.rse <= 0.))
            || t.width() > 5000.
            || t.layers.iter().any(|l| !(0.1..=5000.).contains(&l.mm))
        {
            return err("Schichten oder Übergangswiderstände / Strati o resistenze superficiali");
        }
        if t.layers
            .iter()
            .filter_map(|l| l.parallel.as_ref())
            .any(|b| !(0.001..=0.999).contains(&b.fraction))
        {
            return err("Flächenanteil 0,1–99,9 % / Quota di superficie 0,1–99,9 %");
        }
        let refs: BTreeSet<_> = t.referenced().collect();
        if self.materials.len() != refs.len() {
            return err("Materialbezug / Riferimento materiale");
        }
        for key in refs {
            let m = self
                .materials
                .get(key)
                .ok_or_else(|| format!("{} · Material {key}", t.id))?;
            check_material(key, m)?;
        }
        Ok(())
    }
    pub fn opaque_u(&self) -> f64 {
        let p = &self.part;
        if let Some(ud) = p.ud {
            return ud;
        }
        let path = |position: f64| {
            1. / (p.rsi
                + p.rse
                + p.layers
                    .iter()
                    .map(|l| {
                        let id = l
                            .parallel
                            .as_ref()
                            .filter(|b| position < b.fraction)
                            .map_or(&l.material, |b| &b.material);
                        l.mm / 1000. / self.materials[id].lambda
                    })
                    .sum::<f64>())
        };
        path_average(
            p.layers
                .iter()
                .filter_map(|l| l.parallel.as_ref().map(|b| b.fraction)),
            path,
        )
    }
    pub fn surface(&self, first: bool) -> Option<[f64; 7]> {
        let l = if first {
            self.part.layers.first()
        } else {
            self.part.layers.last()
        }?;
        let a = self.materials.get(&l.material)?.alpha?;
        if let Some(p) = &l.parallel {
            let b = self.materials.get(&p.material)?.alpha?;
            Some(std::array::from_fn(|i| {
                a[i] * (1. - p.fraction) + b[i] * p.fraction
            }))
        } else {
            Some(a)
        }
    }
    pub fn u(&self, slot: &Slot) -> Check<f64> {
        if self.part.kind != slot.kind {
            return Err(format!("{} · Falsche Bauteilart / Tipo errato", slot.key));
        }
        if let Some(w) = &self.part.window {
            let (width, height) = slot.size.ok_or("Fenstermaß / Dimensioni")?;
            Ok(w.pane(width, height)?.uw)
        } else {
            if slot.mm == Some(-1.) {
                return Err(format!(
                    "{} · Unterschiedliche Wandstärken / Spessori discordanti",
                    slot.key
                ));
            }
            if slot
                .mm
                .is_some_and(|x| (x - self.part.width()).abs() >= 0.1)
            {
                return Err(format!(
                    "{} · Plan {:.1} mm ≠ {:.1} mm",
                    slot.display_id(),
                    slot.mm.unwrap(),
                    self.part.width()
                ));
            }
            Ok(self.opaque_u())
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub schema: String,
    pub hz: [i32; 7],
    pub materials: BTreeMap<String, Material>,
    pub components: Vec<Part>,
}
impl Catalogue {
    pub fn from_specs<'a>(items: impl IntoIterator<Item = &'a Spec>) -> Check<Self> {
        let mut out = Self {
            schema: SCHEMA.into(),
            hz: HZ,
            materials: BTreeMap::new(),
            components: vec![],
        };
        for s in items {
            s.check()?;
            for (id, m) in &s.materials {
                if out
                    .materials
                    .insert(id.clone(), m.clone())
                    .is_some_and(|prev| prev != *m)
                {
                    return Err(format!("Material-ID {id} · Datenkonflikt / Dati diversi"));
                }
            }
            out.components.push(s.part.clone());
        }
        Ok(out)
    }
    pub fn resolve(self) -> Check<Vec<Spec>> {
        if self.schema != SCHEMA
            || self.hz != HZ
            || !(1..=500).contains(&self.components.len())
            || self.materials.len() > 4096
        {
            return Err("KIONOV.library/2 · Hz, Anzahl / Numero".into());
        }
        for (id, m) in &self.materials {
            check_material(id, m)?;
        }
        let mut seen = BTreeSet::new();
        self.components
            .into_iter()
            .map(|part| {
                if !seen.insert(part.key()) {
                    return Err(format!(
                        "{} · Doppelte Version / Versione duplicata",
                        part.key()
                    ));
                }
                if part.layers.len() > 32 {
                    return Err("Max. 32".into());
                }
                let mut materials = BTreeMap::new();
                for id in part.referenced() {
                    materials.insert(
                        id.clone(),
                        self.materials
                            .get(id)
                            .ok_or_else(|| format!("Material {id}"))?
                            .clone(),
                    );
                }
                let spec = Spec { part, materials };
                spec.check()?;
                Ok(spec)
            })
            .collect()
    }
    pub fn parse(bytes: &[u8]) -> Check<Vec<Spec>> {
        if bytes.len() > MAX_BYTES {
            return Err("Max. 8 MiB".into());
        }
        #[derive(Deserialize)]
        struct Header {
            schema: String,
        }
        let h: Header = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if h.schema == "KIONOV.library/1" {
            return Library::parse(bytes)?
                .iter()
                .map(|e| {
                    let s = Spec::old(e);
                    s.check()?;
                    Ok(s)
                })
                .collect();
        }
        serde_json::from_slice::<Self>(bytes)
            .map_err(|e| e.to_string())?
            .resolve()
    }
    pub fn examples() -> Vec<Spec> {
        Self::parse(include_bytes!("Bauteile.json")).expect("KIONOV.library/2")
    }
    pub fn load(path: &Path) -> Check<Vec<Spec>> {
        use std::io::Read;
        local(path)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        Self::parse(&bytes)
    }
    pub fn save(&self, path: &Path) -> Check<()> {
        use std::io::Write;
        local(path)?;
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let expected = Self::parse(&data)?;
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        out.write_all(&data)
            .and_then(|_| out.sync_all())
            .map_err(|e| e.to_string())?;
        drop(out);
        if Self::load(path)? != expected {
            return Err("Lesetest / Verifica file".into());
        }
        Ok(())
    }
}
fn local(p: &Path) -> Check<()> {
    if !p.is_absolute()
        || p.to_string_lossy().starts_with(r"\\")
        || p.to_string_lossy().starts_with("//")
        || !p
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        return Err("Lokale JSON-Datei / File JSON locale".into());
    }
    Ok(())
}
pub fn wall(id: u32, exterior: bool) -> String {
    format!("{}-{id}", if exterior { "W" } else { "I" })
}
pub fn window(id: u32) -> String {
    format!("F-{id}")
}
pub fn door(id: u32) -> String {
    format!("T-{id}")
}
pub fn deck(zone: &str, other: Option<&str>, top: bool) -> String {
    match other {
        Some(z) => {
            let (below, above) = if top { (zone, z) } else { (z, zone) };
            format!("D-{}:{}{}", below.len(), below, above)
        }
        None => format!("{}-{zone}", if top { "R" } else { "B" }),
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub key: String,
    pub kind: Kind,
    pub label: String,
    pub floor: usize,
    pub area: f64,
    pub mm: Option<f64>,
    pub size: Option<(f64, f64)>,
}
impl Slot {
    /// Keep persisted IDs stable, use the same zero-padded drawing labels in both apps.
    pub fn display_id(&self) -> String {
        if self.kind.wall() || matches!(self.kind, Kind::Window | Kind::Door) {
            if let Some((prefix, number)) = self.key.split_once('-') {
                if let Ok(id) = number.parse::<u32>() {
                    return format!("{prefix}-{id:02}");
                }
            }
        }
        self.key.clone()
    }
}
#[derive(Clone, Debug, Default)]
pub struct Inventory(pub BTreeMap<String, Slot>);
impl Inventory {
    pub fn wall(
        &mut self,
        id: u32,
        outside: bool,
        level: usize,
        name: &str,
        area: f64,
        thickness: f64,
    ) {
        let key = wall(id, outside);
        let s = self.0.entry(key.clone()).or_insert_with(|| Slot {
            key,
            kind: if outside { Kind::Wall } else { Kind::Partition },
            label: name.into(),
            floor: level,
            area: 0.,
            mm: Some(thickness * 1000.),
            size: None,
        });
        if !s.label.split("  |  ").any(|n| n == name) {
            s.label.push_str("  |  ");
            s.label.push_str(name);
        }
        if s.mm.is_some_and(|t| (t - 1000. * thickness).abs() >= 0.1) {
            s.mm = Some(-1.);
        }
        s.area += area;
    }
    pub fn opening(
        &mut self,
        id: u32,
        level: usize,
        name: &str,
        area: f64,
        height: f64,
        glazed: bool,
    ) {
        let key = if glazed { window(id) } else { door(id) };
        let s = self.0.entry(key.clone()).or_insert_with(|| Slot {
            key,
            kind: if glazed { Kind::Window } else { Kind::Door },
            label: name.into(),
            floor: level,
            area: 0.,
            mm: None,
            size: None,
        });
        if !s.label.split("  |  ").any(|n| n == name) {
            s.label.push_str("  |  ");
            s.label.push_str(name);
        }
        s.area += area;
        s.size = Some((s.area / height, height));
    }
    pub fn slab(
        &mut self,
        zone: &str,
        other: Option<&str>,
        top: bool,
        level: usize,
        name: String,
        area: f64,
    ) {
        let key = deck(zone, other, top);
        self.0.entry(key.clone()).or_insert_with(|| Slot {
            key,
            kind: if other.is_some() {
                Kind::Slab
            } else if top {
                Kind::Roof
            } else {
                Kind::Floor
            },
            label: name,
            floor: level,
            area,
            mm: None,
            size: None,
        });
    }
}
/// An assignment points to one immutable product revision. Cloned faces of a wall
/// and both sides of an internal deck resolve to the same entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bindings {
    pub products: BTreeMap<String, Spec>,
    pub assignments: BTreeMap<String, String>,
}
impl Bindings {
    pub fn is_empty(&self) -> bool {
        self.assignments.is_empty() && self.products.is_empty()
    }
    pub fn get(&self, key: &str) -> Option<&Spec> {
        self.products.get(self.assignments.get(key)?)
    }
    pub fn prune(&mut self) {
        let used: BTreeSet<_> = self.assignments.values().collect();
        self.products.retain(|id, _| used.contains(id));
    }
    pub fn set(&mut self, key: &str, s: &Spec) -> Check<()> {
        let id = s.part.key();
        if let Some(old) = self.products.get(&id) {
            if old != s {
                return Err(format!("{id} · Versionskonflikt / Versione in conflitto"));
            }
        } else {
            s.check()?;
            self.products.insert(id.clone(), s.clone());
        }
        self.assignments.insert(key.to_owned(), id);
        Ok(())
    }
    pub fn apply(
        &mut self,
        inv: &Inventory,
        keys: &BTreeSet<String>,
        s: Option<&Spec>,
    ) -> Check<()> {
        if keys.is_empty() {
            return Err("Bauteil wählen / Seleziona un elemento".into());
        }
        let mut next = self.clone();
        for key in keys {
            if let Some(s) = s {
                let target = inv
                    .0
                    .get(key)
                    .ok_or_else(|| format!("{} · Zuordnung fehlt / Manca elemento", key))?;
                s.check()?;
                s.u(target)?;
                next.set(key, s)?;
            } else {
                next.assignments.remove(key);
            }
        }
        next.prune();
        next.check()?;
        *self = next;
        Ok(())
    }
    pub fn check(&self) -> Check<()> {
        if self.products.len() > 2048 || self.assignments.len() > 50000 {
            return Err("Zu viele Zuordnungen / Troppi elementi".into());
        }
        let used: BTreeSet<_> = self.assignments.values().collect();
        if used.len() != self.products.len()
            || self
                .assignments
                .iter()
                .any(|(k, id)| k.is_empty() || k.len() > 8192 || !self.products.contains_key(id))
        {
            return Err("Ungültige Bauteilzuordnung / Assegnazione non valida".into());
        }
        for (id, s) in &self.products {
            if *id != s.part.key() {
                return Err(format!("Version · {id}"));
            }
            s.check()?;
        }
        Ok(())
    }
    pub fn check_geometry(&self, inv: &Inventory) -> Check<()> {
        self.check()?;
        for (key, id) in &self.assignments {
            let target = inv
                .0
                .get(key)
                .ok_or_else(|| format!("{} · Bauteil fehlt / Elemento assente", key))?;
            self.products[id].u(target)?;
        }
        Ok(())
    }
    pub fn missing_walls<'a>(&self, inv: &'a Inventory) -> Vec<&'a Slot> {
        if !self.products.values().any(|s| s.part.kind == Kind::Wall) {
            return Vec::new();
        }
        inv.0
            .values()
            .filter(|s| s.kind == Kind::Wall && !self.assignments.contains_key(&s.key))
            .collect()
    }
}

/// Both applications build the same inventory from the same structural fields.
/// A wall segment occurs twice between two rooms. Multiple disjoint segments
/// on the same axis are added, but each physical segment contributes only once.
#[macro_export]
macro_rules! component_inventory {
    ($model:expr,$is_window:expr) => {{
        let m = $model;
        let mut inv = $crate::library::components::Inventory::default();
        let mut seen = std::collections::BTreeSet::new();
        for f in &m.faces {
            if let Some(other) = f.to {
                let key = (
                    f.wall,
                    f.from.min(other),
                    f.from.max(other),
                    f.a.x.min(f.b.x).to_bits(),
                    f.a.y.min(f.b.y).to_bits(),
                    f.a.x.max(f.b.x).to_bits(),
                    f.a.y.max(f.b.y).to_bits(),
                );
                if !seen.insert(key) {
                    continue;
                }
            }
            let z = &m.zones[f.from];
            let adjacent = f.to.map(|i| &m.zones[i]);
            let location = adjacent.map_or_else(
                || z.name.clone(),
                |other| {
                    if z.id < other.id {
                        format!("{} ↔ {}", z.name, other.name)
                    } else {
                        format!("{} ↔ {}", other.name, z.name)
                    }
                },
            );
            inv.wall(
                f.wall,
                f.to.is_none(),
                z.floor,
                &location,
                f.opaque,
                f.thickness,
            );
            for op in &f.openings {
                inv.opening(
                    op.id,
                    z.floor,
                    &location,
                    op.area,
                    op.height,
                    ($is_window)(op),
                );
            }
        }
        for d in m.horizontal.iter().filter(|d| !d.junction) {
            let z = &m.zones[d.from];
            let other = d.to.map(|j| &m.zones[j]);
            let (level, name) = match other {
                Some(b) if d.top => (z.floor, format!("{} ↔ {}", z.name, b.name)),
                Some(b) => (b.floor, format!("{} ↔ {}", b.name, z.name)),
                None => (z.floor, z.name.clone()),
            };
            inv.slab(
                &z.id,
                other.map(|z| z.id.as_str()),
                d.top,
                level,
                name,
                d.area,
            );
        }
        inv
    }};
}
