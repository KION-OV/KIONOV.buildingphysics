use crate::project::{MAX_CELLS, Project, cell_index, uniform};
use acadrust::{DwgReader, DxfReader, entities::EntityType};
use anyhow::{Context, Result, bail, ensure};
use ifc_lite_processing::{Features, ModelStructure, ProcessingRequest, ProcessingSink, process};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

pub type Point = [f64; 3];
pub type Triangle = [Point; 3];
#[derive(Clone, Default)]
pub struct Part {
    pub name: String,
    pub triangles: Vec<Triangle>,
    pub outline: Vec<[f64; 2]>,
    pub lines: Vec<[Point; 2]>,
    pub layers: Vec<(String, f64)>,
}
pub struct Import {
    pub source: String,
    pub parts: Vec<Part>,
    pub messages: Vec<String>,
}

#[derive(Default)]
struct IfcStructure(Option<ModelStructure>);
impl ProcessingSink for IfcStructure {
    fn on_model_structure(&mut self, structure: ModelStructure) {
        self.0 = Some(structure);
    }
}

fn read_ifc(path: &Path) -> Result<Import> {
    let source = path.display().to_string();
    let raw = std::fs::read(path)?;
    let mut sink = IfcStructure::default();
    let request = ProcessingRequest::full_pass()
        .features(Features::default().model_structure(true))
        .layer_slicing(true);
    let result = process(&raw, &request, &mut sink);
    let mut parts: BTreeMap<(u32, Option<u32>), Part> = BTreeMap::new();
    let materials = sink.0.map(|s| s.materials).unwrap_or_default();
    for mesh in &result.meshes {
        if mesh.indices.is_empty()
            || ["ifcspace", "ifcopeningelement", "ifcopeningstandardcase"]
                .iter()
                .any(|name| mesh.ifc_type.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let entry = parts
            .entry((mesh.express_id, mesh.material_id))
            .or_insert_with(|| {
                let association = materials
                    .iter()
                    .filter(|l| l.element_id == mesh.express_id && l.kind == "IfcMaterialLayerSet")
                    .map(|l| {
                        (
                            l.association_id,
                            l.layer_index,
                            l.material_name.clone(),
                            l.thickness,
                        )
                    })
                    .min_by_key(|l| l.0)
                    .map(|l| l.0);
                let mut layers = materials
                    .iter()
                    .filter(|l| {
                        Some(l.association_id) == association && l.element_id == mesh.express_id
                    })
                    .filter_map(|l| {
                        l.thickness
                            .map(|t| (l.layer_index, l.material_name.clone(), t))
                    })
                    .collect::<Vec<_>>();
                layers.sort_by_key(|l| l.0);
                Part {
                    name: format!(
                        "#{} · {}{}{}",
                        mesh.express_id,
                        mesh.name.as_deref().unwrap_or(&mesh.ifc_type),
                        if mesh.material_id.is_some() {
                            " · "
                        } else {
                            ""
                        },
                        if mesh.material_id.is_some() {
                            mesh.material_name.as_deref().unwrap_or("Materialschicht")
                        } else {
                            ""
                        }
                    ),
                    layers: layers.into_iter().map(|(_, n, t)| (n, t)).collect(),
                    ..Default::default()
                }
            });
        let vertices = mesh
            .positions
            .chunks_exact(3)
            .map(|p| {
                [
                    p[0] as f64 + mesh.origin[0],
                    p[2] as f64 + mesh.origin[2],
                    -(p[1] as f64 + mesh.origin[1]),
                ]
            })
            .collect::<Vec<_>>();
        for t in mesh.indices.chunks_exact(3) {
            if let (Some(a), Some(b), Some(c)) = (
                vertices.get(t[0] as usize),
                vertices.get(t[1] as usize),
                vertices.get(t[2] as usize),
            ) {
                entry.triangles.push([*a, *b, *c]);
            }
        }
    }
    ensure!(
        !parts.is_empty(),
        "IFC enthält keine übernehmbaren triangulierten Bauteile."
    );
    Ok(Import {
        source,
        parts: parts.into_values().collect(),
        messages: vec![format!(
            "IFC · {} Meshes · Koordinaten in Metern. Öffnungen und Schichtfolge im Modell prüfen.",
            result.meshes.len()
        )],
    })
}

fn metres(code: i16) -> Option<f64> {
    Some(match code {
        1 => 0.0254,
        2 => 0.3048,
        3 => 1609.344,
        4 => 0.001,
        5 => 0.01,
        6 => 1.,
        7 => 1000.,
        8 => 2.54e-8,
        9 => 2.54e-5,
        10 => 0.9144,
        11 => 1e-10,
        12 => 1e-9,
        13 => 1e-6,
        14 => 0.1,
        15 => 10.,
        16 => 100.,
        17 => 1e9,
        18 => 149_597_870_700.,
        19 => 9.460_730_472_581e15,
        20 => 3.085_677_581e16,
        21 => 1200. / 3937.,
        _ => return None,
    })
}

fn read_cad(path: &Path, scale_override: f64, z_up: bool, dwg: bool) -> Result<Import> {
    let outcome = if dwg {
        DwgReader::from_file(path)?.read_with_stats()?
    } else {
        DxfReader::from_file(path)?.read_with_stats()?
    };
    let doc = outcome.document;
    let scale = if scale_override > 0. {
        scale_override
    } else {
        metres(doc.header.insertion_units).context(
            "Zeichnung hat keine verwendbare Einheit. Einheit m pro Zeichnungseinheit angeben.",
        )?
    };
    ensure!(scale.is_finite(), "Ungültige Einheitenumrechnung.");
    let mut parts = Vec::new();
    let mut by_layer = BTreeMap::<String, Part>::new();
    let mut skipped = 0;
    let v = |p: acadrust::types::Vector3| {
        if z_up {
            [p.x * scale, p.z * scale, -p.y * scale]
        } else {
            [p.x * scale, p.y * scale, p.z * scale]
        }
    };
    for entity in doc.entities() {
        let common = entity.common();
        let name = format!("{} · {}", common.layer, parts.len() + 1);
        let mut profile = |outline: Vec<[f64; 2]>, closed: bool| {
            if closed && outline.len() >= 3 {
                parts.push(Part {
                    name: name.clone(),
                    outline,
                    ..Default::default()
                });
            } else {
                let wire = by_layer.entry(common.layer.clone()).or_default();
                wire.name = format!("{} · Linien", common.layer);
                for p in outline.windows(2) {
                    wire.lines
                        .push([[p[0][0], p[0][1], 0.], [p[1][0], p[1][1], 0.]]);
                }
            }
        };
        match entity {
            EntityType::LwPolyline(p) if p.normal.z > 0.99999 => {
                let vertices = p
                    .vertices
                    .iter()
                    .map(|v| ([v.location.x * scale, v.location.y * scale], v.bulge))
                    .collect::<Vec<_>>();
                profile(polyline(&vertices, p.is_closed), p.is_closed);
            }
            EntityType::Polyline2D(p) if p.normal.z > 0.99999 => {
                let vertices = p
                    .vertices
                    .iter()
                    .map(|v| ([v.location.x * scale, v.location.y * scale], v.bulge))
                    .collect::<Vec<_>>();
                profile(polyline(&vertices, p.is_closed()), p.is_closed());
            }
            EntityType::Line(line) => {
                let part = by_layer.entry(common.layer.clone()).or_default();
                part.name = format!("{} · Linien und Flächen", common.layer);
                part.lines.push([v(line.start), v(line.end)]);
            }
            EntityType::Face3D(f) => {
                let part = by_layer.entry(common.layer.clone()).or_default();
                part.name = format!("{} · 3DFACE", common.layer);
                let a = v(f.first_corner);
                let b = v(f.second_corner);
                let c = v(f.third_corner);
                let d = v(f.fourth_corner);
                for tri in [[a, b, c], [a, c, d]] {
                    if norm(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]))) > 1e-14 {
                        part.triangles.push(tri);
                    }
                }
            }
            EntityType::Mesh(mesh) => {
                let mut part = Part {
                    name,
                    ..Default::default()
                };
                for face in &mesh.faces {
                    for i in 1..face.vertices.len().saturating_sub(1) {
                        let ids = [face.vertices[0], face.vertices[i], face.vertices[i + 1]];
                        if let [Some(a), Some(b), Some(c)] = ids.map(|j| mesh.vertices.get(j)) {
                            part.triangles.push([v(*a), v(*b), v(*c)]);
                        }
                    }
                }
                if !part.triangles.is_empty() {
                    parts.push(part);
                }
            }
            _ => skipped += 1,
        }
    }
    parts.extend(by_layer.into_values());
    ensure!(
        !parts.is_empty(),
        "Zeichnung enthält keine unterstützten Konturen, Linien oder Netze. ACIS-Volumenkörper als Obergitter oder IFC exportieren."
    );
    Ok(Import {
        source: path.display().to_string(),
        parts,
        messages: vec![format!(
            "{} · Maßstab {scale} m/ZE · {skipped} Objekte nicht übernommen · {} Parserhinweise",
            if dwg { "DWG" } else { "DXF" },
            outcome.stats.diagnostics.len()
        )],
    })
}

pub fn read(path: &Path, scale: f64, z_up: bool) -> Result<Import> {
    ensure!(
        path.metadata()?.len() < 128 * 1024 * 1024,
        "CAD-Datei über 128 MB. Bauteilausschnitt exportieren."
    );
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "ifc" => read_ifc(path),
        "dwg" => read_cad(path, scale, z_up, true),
        "dxf" => read_cad(path, scale, z_up, false),
        _ => bail!("IFC, DWG oder DXF auswählen."),
    }
}

fn polyline(points: &[([f64; 2], f64)], closed: bool) -> Vec<[f64; 2]> {
    let n = points.len();
    let mut result = Vec::new();
    for (i, &(p, bulge)) in points.iter().enumerate() {
        result.push(p);
        if (!closed && i + 1 == n) || bulge.abs() < 1e-9 {
            continue;
        }
        let q = points[(i + 1) % n].0;
        let dx = q[0] - p[0];
        let dy = q[1] - p[1];
        let offset = (1. - bulge * bulge) / (4. * bulge);
        let center = [
            (p[0] + q[0]) / 2. - dy * offset,
            (p[1] + q[1]) / 2. + dx * offset,
        ];
        let angle = (p[1] - center[1]).atan2(p[0] - center[0]);
        let sweep = 4. * bulge.atan();
        let radius = (p[0] - center[0]).hypot(p[1] - center[1]);
        let segments = (sweep.abs() / 0.12).ceil() as usize;
        for i in 1..segments {
            let a = angle + sweep * i as f64 / segments as f64;
            result.push([center[0] + radius * a.cos(), center[1] + radius * a.sin()]);
        }
    }
    result
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: Point) -> f64 {
    dot(a, a).sqrt()
}
pub fn bounds(points: impl Iterator<Item = Point>) -> Option<[Point; 2]> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in points {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    min.iter()
        .chain(&max)
        .all(|v| v.is_finite())
        .then_some([min, max])
}
impl Part {
    pub fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.triangles
            .iter()
            .flatten()
            .copied()
            .chain(self.lines.iter().flatten().copied())
            .chain(self.outline.iter().map(|p| [p[0], p[1], 0.]))
    }
    fn closed(&self) -> bool {
        let Some([origin, _]) = bounds(self.points()) else {
            return false;
        };
        let quantize = |p: Point| sub(p, origin).map(|c| (c * 1e7).round() as i64);
        let mut seen = HashMap::new();
        for tri in &self.triangles {
            for i in 0..3 {
                let a = quantize(tri[i]);
                let b = quantize(tri[(i + 1) % 3]);
                if a != b {
                    *seen
                        .entry(if a < b { (a, b) } else { (b, a) })
                        .or_insert(0_u32) += 1;
                }
            }
        }
        !seen.is_empty() && seen.values().all(|n| *n == 2)
    }
    fn inside(&self, p: Point) -> bool {
        if !self.outline.is_empty() {
            let mut inside = false;
            for (i, a) in self.outline.iter().enumerate() {
                let b = self.outline[(i + 1) % self.outline.len()];
                if (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
                {
                    inside = !inside;
                }
            }
            return inside;
        }
        let ray = [1., 0.0184913, 0.04173219];
        let mut distances = Vec::new();
        for &t in &self.triangles {
            let e = sub(t[1], t[0]);
            let f = sub(t[2], t[0]);
            let h = cross(ray, f);
            let det = dot(e, h);
            if det.abs() < 1e-14 {
                continue;
            }
            let s = sub(p, t[0]);
            let u = dot(s, h) / det;
            let q = cross(s, e);
            let v = dot(ray, q) / det;
            let distance = dot(f, q) / det;
            if u >= -1e-10 && v >= -1e-10 && u + v <= 1. + 1e-10 && distance > 1e-10 {
                distances.push(distance);
            }
        }
        distances.sort_by(f64::total_cmp);
        distances.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
        distances.len() % 2 == 1
    }
}

#[derive(Clone, Copy)]
pub struct Region {
    pub fractions: [Point; 2],
    pub normal: usize,
    pub slice: f64,
}
impl Default for Region {
    fn default() -> Self {
        Self {
            fractions: [[0.; 3], [1.; 3]],
            normal: 2,
            slice: 0.5,
        }
    }
}
impl Region {
    pub fn order(&self, volume: bool) -> [usize; 3] {
        match (volume, self.normal) {
            (false, 0) => [2, 1, 0],
            (false, 1) => [0, 2, 1],
            _ => [0, 1, 2],
        }
    }
    pub fn limits(&self, [lo, hi]: [Point; 2], volume: bool) -> [Point; 2] {
        self.fractions.map(|f| {
            std::array::from_fn(|a| {
                lo[a]
                    + (hi[a] - lo[a])
                        * if !volume && a == self.normal {
                            self.slice
                        } else {
                            f[a]
                        }
            })
        })
    }
}
pub fn selected(import: &Import, map: &[Option<usize>]) -> Option<[Point; 2]> {
    bounds(
        import
            .parts
            .iter()
            .zip(map)
            .filter(|(_, m)| m.is_some())
            .flat_map(|(p, _)| p.points()),
    )
}
pub fn voxelize(
    p: &mut Project,
    import: &Import,
    mapping: &[Option<usize>],
    shape: [usize; 3],
    length: f64,
    volume: bool,
    slice: f64,
) -> Result<usize> {
    region_mesh(
        p,
        import,
        mapping,
        shape,
        length,
        volume,
        Region {
            slice,
            ..Default::default()
        },
    )
}
pub fn region_mesh(
    p: &mut Project,
    import: &Import,
    mapping: &[Option<usize>],
    shape: [usize; 3],
    length: f64,
    volume: bool,
    region: Region,
) -> Result<usize> {
    let objects = import
        .parts
        .iter()
        .zip(mapping)
        .filter_map(|(part, m)| m.map(|m| (part, m)))
        .collect::<Vec<_>>();
    ensure!(
        !objects.is_empty() && objects.iter().all(|(_, i)| *i < p.materials.len()),
        "Mindestens ein Objekt einem Material zuweisen."
    );
    for (part, _) in &objects {
        ensure!(
            !part.outline.is_empty() || part.closed(),
            "{} ist kein geschlossenes Netz oder Profil.",
            part.name
        );
    }
    let [min, max] = bounds(objects.iter().flat_map(|(part, _)| part.points()))
        .context("Kein Geometriebereich")?;
    let order = region.order(volume);
    ensure!(
        region.normal < 3
            && (0.0..=1.).contains(&region.slice)
            && (0..3).all(|a| region.fractions[0][a] >= 0.
                && region.fractions[1][a] <= 1.
                && region.fractions[0][a] < region.fractions[1][a]),
        "Ungültige Schnittgrenzen"
    );
    let [min, max] = region.limits([min, max], volume);
    let ranges = order.map(|a| max[a] - min[a]);
    let is_planar = objects.iter().all(|(p, _)| !p.outline.is_empty());
    ensure!(
        is_planar || objects.iter().all(|(p, _)| p.outline.is_empty()),
        "Profile und Volumenkörper in getrennten Importen vernetzen."
    );
    ensure!(!is_planar || region.normal == 2, "2D-Profile liegen in XY.");
    let shape = [shape[0], shape[1], if volume { shape[2] } else { 1 }];
    ensure!(
        shape.iter().all(|n| (1..=MAX_CELLS).contains(n))
            && shape[0].saturating_mul(shape[1]).saturating_mul(shape[2]) <= MAX_CELLS,
        "Importnetz überschreitet das Zelllimit."
    );
    let dz = if volume {
        if is_planar { length } else { ranges[2] }
    } else {
        1.
    };
    let axes = [
        uniform(ranges[0], shape[0]),
        uniform(ranges[1], shape[1]),
        uniform(dz, shape[2]),
    ];
    ensure!(
        axes.iter()
            .all(|a| a[1] - a[0] >= 0.00001 && *a.last().unwrap() <= 100.),
        "Importausdehnung ungeeignet. Einheiten, Schnittrichtung und Auswahl prüfen."
    );
    let triangles = objects
        .iter()
        .map(|(p, _)| p.triangles.len())
        .sum::<usize>();
    ensure!(
        triangles.saturating_mul(shape.iter().product()) <= 60_000_000,
        "Zu viele Dreiecks-Zell-Tests. Einen kleineren Ausschnitt oder ein gröberes Netz wählen."
    );
    let objects = objects
        .into_iter()
        .map(|(p, m)| (p, m, bounds(p.points()).unwrap()))
        .collect::<Vec<_>>();
    let mut cells = vec![None; shape.iter().product()];
    let mut overlap = 0;
    for z in 0..shape[2] {
        for y in 0..shape[1] {
            for x in 0..shape[0] {
                let mut point = min;
                for (a, i) in [x, y, z]
                    .into_iter()
                    .enumerate()
                    .take(if volume { 3 } else { 2 })
                {
                    point[order[a]] += (axes[a][i] + axes[a][i + 1]) / 2.;
                }
                let mut hits = objects
                    .iter()
                    .filter(|(p, _, [lo, hi])| {
                        (0..if p.outline.is_empty() { 3 } else { 2 })
                            .all(|i| lo[i] <= point[i] && point[i] <= hi[i])
                            && p.inside(point)
                    })
                    .map(|(_, m, _)| *m);
                cells[cell_index(shape, [x, y, z])] = hits.next();
                if hits.next().is_some() {
                    overlap += 1;
                }
            }
        }
    }
    ensure!(
        cells.iter().any(Option::is_some),
        "Kein Zellmittelpunkt im Körper. Schnittlage und Zellgröße prüfen."
    );
    ensure!(
        overlap == 0,
        "{overlap} Zellen liegen in überlappenden Importkörpern. Auswahl, Einheiten oder Netzauflösung prüfen."
    );
    p.provenance.push(format!(
        "Ausschnitt m {min:?} bis {max:?}, lokale Achsen {:?}, Materialien {:?}",
        order,
        objects
            .iter()
            .map(|(o, m, _)| (&o.name, m))
            .collect::<Vec<_>>()
    ));
    p.name = format!(
        "{} · {}",
        std::path::Path::new(&import.source)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy(),
        if volume {
            "3D-Ausschnitt"
        } else {
            ["ZY-Schnitt", "XZ-Schnitt", "XY-Schnitt"][region.normal]
        }
    );
    p.zones.clear();
    p.is_3d = volume;
    p.gravity = false;
    p.boundaries =
        std::array::from_fn(|_| crate::project::Boundary::new(crate::project::Kind::Sealed));
    p.axes = axes;
    p.cells = cells;
    p.overrides.clear();
    p.layers.clear();
    p.provenance.push(format!(
        "{} · {} Materialzuweisungen · {}×{}×{}",
        import.source,
        objects.len(),
        shape[0],
        shape[1],
        shape[2]
    ));
    Ok(p.cells.iter().flatten().count())
}
