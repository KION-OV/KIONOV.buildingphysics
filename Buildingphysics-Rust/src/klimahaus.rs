//! Derived quantities use model contours, not a certified survey.
use crate::{model::*, store, study::Study};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
pub mod balance;
pub mod documents;
pub mod details;
pub mod geometry;
pub mod static137;
pub mod views;
pub mod aid;
pub mod cad;
pub mod nature;
mod offline;
pub mod phase;
pub(crate) mod annotations;
pub(crate) mod assemblies;
pub(crate) mod submission;
pub(crate) mod takeoff;

#[derive(Default, Serialize, Clone)]
pub struct Quantities {
    pub net_m2: f64,
    pub contour_m2: f64,
    pub net_m3: f64,
    pub contour_m3: f64,
    pub wall_m2: f64,
    pub opaque_m2: f64,
    pub windows_m2: f64,
    pub doors_m2: f64,
    pub horizontal_m2: f64,
    pub ua_w_k: f64,
}
impl Quantities {
    pub fn surface(&self) -> f64 {
        self.wall_m2 + self.horizontal_m2
    }
    pub fn ratio(&self) -> f64 {
        self.surface() / self.contour_m3
    }
}
#[derive(Serialize)]
pub struct Surface {
    pub id: String,
    pub zone: String,
    pub floor: usize,
    pub boundary: &'static str,
    pub area_m2: f64,
    pub u: f64,
    pub azimuth: Option<f64>,
    pub tilt_deg:f64,
    pub source: String,
}
#[derive(Serialize,Clone)]
pub struct Shape {
    pub floor: usize,
    pub layer: &'static str,
    pub points: Vec<Pt>,
    pub closed: bool,
    pub anchor: Pt,
    pub label: String,
    pub key: String,
}
#[derive(Serialize)]
pub struct Inventory {
    pub schema: &'static str,
    pub project: String,
    pub case: String,
    pub revision: String,
    pub fingerprint: String,
    pub north_deg: Option<f64>,
    pub north_assumed: bool,
    #[serde(skip_serializing_if="Option::is_none")]
    pub cad_source: Option<String>,
    pub totals: Quantities,
    pub openings: geometry::atria::Schedule,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub adjacent: Vec<static137::adjacent::Room>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub shafts: Vec<static137::shaft::Projection>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub dormers: Vec<static137::dormer::Projection>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub solar: Option<static137::solar::Layout>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub parcel: Option<static137::parcel::Layout>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub exterior:Option<geometry::Exterior>,
    pub floors: BTreeMap<usize, Quantities>,
    pub surfaces: Vec<Surface>,
    #[serde(skip)]
    pub(crate) facets: Vec<takeoff::envelope::Facet>,
    #[serde(skip)]
    pub(crate) cells: Vec<takeoff::volume::Cell>,
    #[serde(skip)]
    pub(crate) axis_decks: BTreeMap<String, f64>,
    pub shapes: Vec<Shape>,
    pub views: Vec<views::View>,
    pub issues: Vec<String>,
}
impl Inventory {
    /// Use the same explanations for the envelope panel and the drawing set.
    pub(crate) fn issue_text(&self, id: &str, l: Lang) -> String {
        if self
            .exterior
            .as_ref()
            .is_some_and(|e| e.issues.contains(id))
        {
            return geometry::warning(id, l).to_owned();
        }
        let message = match id {
            "check-contour-and-deck-reference" => l.t(
                "Achsen und Deckenbezug prüfen.",
                "Verificare assi e riferimenti dei solai.",
            ),
            "plan-chain" => l.t(
                "Teilmaße der Kontur nicht überall eindeutig. Einzelmaße an den Fassaden und im Ausgangsplan prüfen.",
                "Quote parziali del perimetro non sempre univoche. Verificare le misure nei prospetti e nel disegno di partenza.",
            ),
            "plan-story-source" => l.t(
                "Geschossbezug der Plan-Datei unvollständig. Einzelpläne prüfen.",
                "Riferimenti di piano incompleti. Verificare le tavole singole.",
            ),
            "plan-stair" => l.t(
                "Treppenöffnung aus dem Modell. Für den verknüpften Treppenlauf die Plan-JSON ergänzen.",
                "Foro scala dal modello. Per collegare la scala allegare il JSON di Plan.",
            ),
            "plan-roof" => l.t(
                "Dachkörper außerhalb der unterstützten Form. Kontur und Schnitte prüfen.",
                "Corpo del tetto fuori dai formati supportati. Verificare perimetro e sezioni.",
            ),
            "plan-lines" => l.t(
                "KIONOV.plan · Einzelne Wandabschnitte als Linien, Lage und Höhen prüfen.",
                "KIONOV.plan · Alcuni tratti di parete come linee, verificare posizione e altezze.",
            ),
            "plan-hinge" => l.t(
                "KIONOV.plan · Türanschläge sind Annahmen. Öffnungsrichtung prüfen.",
                "KIONOV.plan · Cerniere ipotizzate. Verificare il verso di apertura.",
            ),
            _ => return static137::issue(l, id),
        };
        message.to_owned()
    }
}

pub(crate) fn area(poly: &[Pt]) -> f64 {
    poly.iter()
        .zip(poly.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .abs()
        * 0.5
}
fn add_surface(q: &mut Quantities, s: &Surface) {
    q.ua_w_k += s.area_m2 * s.u;
    if s.id.starts_with("F-") {
        q.windows_m2 += s.area_m2;
        q.wall_m2 += s.area_m2
    } else if s.id.starts_with("T-") {
        q.doors_m2 += s.area_m2;
        q.wall_m2 += s.area_m2
    } else if s.id.starts_with("W-") {
        q.wall_m2 += s.area_m2;
        q.opaque_m2 += s.area_m2
    } else {
        q.horizontal_m2 += s.area_m2
    }
}
pub fn derive(p: &Project, c: &Case) -> Result<Inventory> {
    derive_with(p,c,&static137::Settings::for_case(p,c))
}
pub fn derive_with(p:&Project,c:&Case,settings:&static137::Settings)->Result<Inventory>{
    static137::adjacent::validate(c,settings)?;
    let source=c;
    let thermal=static137::adjacent::thermal(c,settings);
    let c=thermal.as_ref();
    let m = &c.model;
    ensure!(
        !m.stale && !p.component,
        "Aktuelles Gebäudemodell erforderlich / Modello edificio aggiornato richiesto"
    );
    m.ready()?;
    let gauge=settings.exterior().or_else(||m.shell.boundary.insulated_roof.is_some().then(Default::default));
    let other=if gauge.is_some(){geometry::measured_model(c)?}else{None};
    let m=other.as_ref().unwrap_or(m);
    c.fabric.validate()?;
    let panes = c.window_data()?;
    let mut inv = Inventory {
        schema: "kionov.klimahaus.geometry/1",
        project: p.uid.clone(),
        case: c.name.clone(),
        revision: m.revision.clone(),
        fingerprint: store::fingerprint(&(p.site.clone(), source)),
        north_deg: settings.north(p,c),
        north_assumed:settings.example && !settings.north_confirmed,
        cad_source:None,
        totals: Default::default(),
        openings: Default::default(),
        adjacent: vec![],
        shafts: vec![],
        dormers: vec![],
        solar: None,
        parcel: None,
        exterior: gauge.map(|g|geometry::derive(c,m,g)).transpose()?,
        floors: BTreeMap::new(),
        surfaces: vec![],
        facets: vec![],
        cells: vec![],
        axis_decks: BTreeMap::new(),
        shapes: vec![],
        views: vec![],
        issues: m.questions.clone(),
    };
    inv.views=views::views(m,inv.exterior.as_ref());
    if static137::review::timber::active(settings){
        views::cross_section(m,inv.exterior.as_ref(),&mut inv.views);
    }
    inv.issues.retain(|q|match q.as_str(){
        "north"|"materials"=>false,
        "use"=> !settings.example && !["I6","I7"].iter().all(|cell| settings.fields.get(&format!("{}!{cell}",static137::OBJECT)).and_then(static137::Input::number).is_some_and(|x|x>0.)),
        _=>true,
    });
    if inv.north_deg.is_none() {
        inv.issues.push("north".into());
    }
    if !m.gaps.is_empty() {
        inv.issues.push("gaps".into());
    }
    if c.require_envelope().is_err() {
        inv.issues.push("materials".into());
    }
    if let Some(ext)=&inv.exterior{
        inv.issues.extend(ext.issues.iter().cloned());
        for (&floor,band) in &ext.bands{
            for (j,points) in band.outer.iter().enumerate(){
                inv.shapes.push(Shape{floor,layer:"KH-OUTER",points:points.clone(),closed:true,anchor:points[0],label:format!("BGF-{}-{}",floor,j+1),key:format!("gross/{floor}/{j}")});
            }
        }
    }else{
        inv.issues.push("check-contour-and-deck-reference".into());
    }
    let heated =
        |i: usize| m.zones[i].inside && !m.shell.boundary.unheated.contains(&m.zones[i].id);
    for (i, z) in m.zones.iter().enumerate() {
        let a = area(z.outline());
        ensure!(a > 0. && z.height > 0., "Kontur / Contorno {}", z.id);
        let active = heated(i);
        inv.shapes.push(Shape {
            floor: z.floor,
            layer: if active { "KH-ZONE" } else { "KH-COLD" },
            points: z.outline().to_vec(),
            closed: true,
            anchor: z.center().into(),
            label: format!("R{}  {:.2} m2", i + 1, z.area),
            key: z.id.clone(),
        });
        if !active {
            continue;
        }
        inv.cells.push(takeoff::volume::Cell {
            index: i,
            key: z.id.clone(),
            floor: z.floor,
            base_m: z.z,
            height_m: z.height,
            net_m3: z.volume,
            net_ring: if inv.exterior.is_none() { takeoff::volume::net_contour(m, i) } else { None },
        });
        for q in [&mut inv.totals, inv.floors.entry(z.floor).or_default()] {
            q.net_m2 += z.area;
            q.net_m3 += z.volume;
            q.contour_m2 += inv.exterior.as_ref().map_or(a,|ext|ext.space_m2[i]);
            q.contour_m3 += inv.exterior.as_ref().map_or(a*z.height,|ext|ext.space_m3[i]);
        }
    }
    ensure!(
        inv.totals.net_m2 > 0. && inv.totals.contour_m3 > 0.,
        "Keine beheizte Zone / Nessuna zona riscaldata"
    );
    let mut seen = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for (face_index,f) in m.faces.iter().enumerate() {
        let outside = f.to.is_none();
        let other = f.to.is_some_and(heated);
        if heated(f.from) == other {
            continue;
        }
        let reverse = other;
        let i = if reverse { f.to.unwrap() } else { f.from };
        let z = &m.zones[i];
        let key = |a: Pt| (a.x.to_bits(), a.y.to_bits());
        let (a, b) = (key(f.a), key(f.b));
        if !seen.insert((f.wall, i, a.min(b), a.max(b))) {
            continue;
        }
        let boundary = if !outside {
            "unheated"
        } else if m.shell.boundary.buried.contains(&f.wall) {
            "ground"
        } else {
            "outside"
        };
        let azimuth = inv.north_deg.map(|north| (f.bearing(north) + if reverse { 180. } else { 0. }).rem_euclid(360.));
        let id = format!("W-{}", f.wall);
        let op: f64 = f.openings.iter().map(|o| o.area).sum();
        ensure!(
            (f.opaque + op - f.gross).abs() < 1e-5 && f.opaque >= -1e-8,
            "Flächensaldo / Bilancio superfici {id}"
        );
        let gross=inv.exterior.as_ref().and_then(|e|e.wall_m2[face_index]).unwrap_or(f.gross);
        ensure!(gross+1e-8>=op,"Außenmaß kleiner als Öffnung / Parete minore dell’apertura · {id}");
        inv.facets.push(takeoff::envelope::Facet::new(
            m, face_index, i, inv.exterior.as_ref(), settings, inv.surfaces.len(),
        ));
        let mut push = |id: String, source: &str, a: Pt, b: Pt, layer, area_m2: f64, u: f64| {
            inv.shapes.push(Shape {
                floor: z.floor,
                layer,
                points: vec![a, b],
                closed: false,
                anchor: ((a.v() + b.v()) * 0.5).into(),
                label: id.clone(),
                key: source.into(),
            });
            inv.surfaces.push(Surface {
                id,
                zone: z.id.clone(),
                floor: z.floor,
                boundary,
                area_m2,
                u,
                azimuth,
                tilt_deg:90.,
                source: source.into(),
            });
        };
        push(
            id,
            &f.token,
            f.a,
            f.b,
            "KH-WALL",
            (gross-op).max(0.),
            c.wall_part(f)
                .map_or_else(|| c.fabric.u(), |x| x.opaque_u()),
        );
        for o in &f.openings {
            ensure!(
                ids.insert(o.id),
                "Doppelte Öffnung / Apertura duplicata {}",
                o.id
            );
            let (prefix, layer, u) = if o.window() {
                (
                    "F",
                    "KH-WINDOW",
                    panes.get(&o.id).map_or(c.fabric.uw, |w| w.uw),
                )
            } else {
                ("T", "KH-DOOR", c.door_u(o.id))
            };
            push(
                format!("{prefix}-{}", o.id),
                &o.token,
                o.a,
                o.b,
                layer,
                o.area,
                u,
            );
        }
    }
    let labels = m.deck_labels();
    for d in m.deck_rows() {
        let other = d.to.is_some_and(heated);
        if heated(d.from) == other {
            continue;
        }
        let z = &m.zones[if other { d.to.unwrap() } else { d.from }];
        let key = m.slab_key(d);
        inv.axis_decks.insert(key.clone(), d.area);
        let boundary = if d.to.is_some() {
            "unheated"
        } else if d.top {
            "roof"
        } else if z.floor > m.shell.ground {
            "overhang"
        } else {
            "ground"
        };
        let u = c.parts.get(&key).map_or(
            if d.top {
                c.fabric.roof_u
            } else {
                c.fabric.floor_u
            },
            |v| v.opaque_u(),
        );
        if let Some(roof)=inv.exterior.as_ref().and_then(|e|e.roofs.get(&key)).filter(|r|r.slope.pitch_deg.abs()>1e-8){
            for (i,panel) in roof.slope.sides.iter().enumerate(){
                inv.surfaces.push(Surface{id:format!("{}-{}",labels[&key],i+1),zone:z.id.clone(),floor:z.floor,boundary,area_m2:panel.area_m2,u,
                    azimuth:inv.north_deg.map(|n|(panel.plan_deg-n).rem_euclid(360.)),tilt_deg:panel.tilt_deg,source:key.clone()});
            }
            continue;
        }
        inv.surfaces.push(Surface {
            id: labels[&key].clone(),
            zone: z.id.clone(),
            floor: z.floor,
            boundary,
            area_m2: inv.exterior.as_ref().and_then(|e|e.deck_m2.get(&key)).copied().unwrap_or(d.area),
            u,
            azimuth: None,
            tilt_deg: if d.top && !other || !d.top && other {0.}else{180.},
            source: key,
        });
    }
    for s in &inv.surfaces {
        ensure!(
            s.u.is_finite() && s.u >= 0. && s.area_m2.is_finite() && s.area_m2 >= 0.,
            "{} · U / m²",
            s.id
        );
        add_surface(&mut inv.totals, s);
        add_surface(inv.floors.get_mut(&s.floor).context("Geschoss / Piano")?, s);
    }
    cad::annotate(&mut inv,p,c,settings)?;
    geometry::atria::apply(&mut inv,m,settings)?;
    static137::adjacent::measure(&mut inv,m,settings)?;
    static137::shaft::apply(&mut inv,p,c,m,settings)?;
    static137::dormer::apply(&mut inv,m,settings)?;
    inv.solar=static137::solar::derive(&inv,m.shell.ground,settings)?;
    inv.parcel=static137::parcel::derive(&inv,m.shell.ground,settings)?;
    annotations::room_anchors(&mut inv,m);
    annotations::height_lines(&mut inv,m);
    annotations::ground_plans(&mut inv,m);
    if annotations::chain::elevation::draw(&mut inv.views, inv.exterior.is_some()) {
        inv.issues.push("plan-chain".to_owned());
    }
    inv.issues.sort();
    inv.issues.dedup();
    Ok(inv)
}

fn csv_text(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r', '\n']) {
        format!("'{s}")
    } else {
        s.into()
    }
}

fn new_directory(dir: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    ensure!(
        !dir.try_exists()? && !dir.is_symlink(),
        "Neuer Ordner erforderlich / Serve una nuova cartella"
    );
    let parent = dir.parent().context("Ausgabe / Output")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".kh-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    fs::create_dir(&tmp)?;
    let result = (|| -> Result<()> {
        write(&tmp)?;
        ensure!(!dir.try_exists()? && !dir.is_symlink(), "Ausgabe existiert / Cartella esistente");
        fs::rename(&tmp, dir)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result
}

pub fn export(s: &Study, dir: &Path, l: Lang) -> Result<()> {
    export_indexed(s, dir, l, false).map(drop)
}

fn export_indexed(s: &Study, dir: &Path, l: Lang, with_guides: bool) -> Result<Vec<cad::series::Catalog>> {
    s.linked_ok()?;
    let mut catalogs = Vec::new();
    new_directory(dir, |tmp| {
        documents::export(tmp, l)?;
        for (index, c) in s.project.cases.iter().enumerate() {
            let mut inv = derive(&s.project, c)?;
            let sub = tmp.join(format!("V{:02}", index + 1));
            fs::create_dir(&sub)?;
            let result = match balance::calculate(&s.project, c) {
                Ok(values) => {
                    serde_json::json!({"model":inv.fingerprint,"weather":store::fingerprint(&s.project.weather),"input":c.kh,"estimate":values})
                }
                Err(e) => serde_json::json!({"model":inv.fingerprint,"unavailable":e.to_string()}),
            };
            fs::write(
                sub.join("Monatsbilanz.json"),
                serde_json::to_vec_pretty(&result)?,
            )?;
            let mut out = csv::WriterBuilder::new()
                .delimiter(b';')
                .from_path(sub.join("Flaechen.csv"))?;
            for v in &inv.surfaces {
                out.serialize(v)?
            }
            out.flush()?;
            let measured = if inv.exterior.is_some(){geometry::measured_model(c)?}else{None};
            let model = measured.as_ref().unwrap_or(&c.model);
            cad::floors(&sub,&s.project,c,model,&mut inv)?;
            annotations::chain::ledger(&sub,&inv)?;
            let settings=static137::Settings::for_case(&s.project,c);
            let takeoff=takeoff::Sheets::new(&inv,settings.surfaces_confirmed)?;
            let mut catalog = cad::series::Catalog::default();
            let aids = aid::Aid::derive(&s.project, c, &settings, &inv, &takeoff, l);
            aids.write(&sub.join("Zeichenhilfe"))?;
            if with_guides && !aids.pages.is_empty() {
                let guides = crate::pdf::plans::guides(&aids)?;
                fs::write(sub.join("Zeichenhilfe/Zeichenhilfe.pdf"), guides.bytes)?;
                catalog.add("Zeichenhilfe/Zeichenhilfe.pdf", guides.pages)?;
            }
            takeoff::export(&sub,&inv,&takeoff.floors)?;
            takeoff::volume::write(&sub,&inv,&takeoff.volumes)?;
            takeoff.shell.export(&sub, &takeoff.pages)?;
            let nature=nature::derive(&s.project,c,&inv,l)?;
            let set = submission::Set::new(&inv, &takeoff, &s.project.name, l, &settings, c, &nature);
            set.export(&sub, l)?;
            catalog.add("Einreichplan.pdf", set.pages.iter().enumerate()
                .map(|(i, page)| (page.code.clone(), vec![i + 1])))?;
            let occupied=static137::adjacent::occupied(c,&static137::Settings::for_case(&s.project,c));
            geometry::atria::write(&sub,&inv.openings,&occupied.model,l)?;
            fs::write(sub.join("Modell.json"), serde_json::to_vec_pretty(&inv)?)?;
            for view in &inv.views {
                views::files(&sub, &view.code, &view.shapes.iter().collect::<Vec<_>>())?;
            }
            nature::export(&sub,&nature)?;
            if let Some(sheet)=nature.iter().find(|q|q.subject==nature::Subject::Parcel){
                fs::write(sub.join("Grundstueck/Grundstueck.pdf"),crate::pdf::plans::parcel(s,index,&inv,sheet,l)?)?;
            }
            phase::export(&sub,&s.project,c)?;
            let plans = crate::pdf::plans::render_areas(s, index, &inv, &nature, &takeoff, l)?;
            fs::write(sub.join("KlimaHaus.pdf"), plans.bytes)?;
            catalog.add("KlimaHaus.pdf", plans.pages)?;
            catalog.add("Anschluesse.pdf", details::export_indexed(&sub, s, index, &inv, l)?)?;
            catalogs.push(catalog);
        }
        Ok(())
    })?;
    Ok(catalogs)
}
fn dxf(shapes: &[&Shape]) -> String {
    use std::fmt::Write;
    let header=
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n";
    let layers=[
        ("KH-ZONE", 8),
        ("KH-AREA", 4),
        ("KH-COLD", 9),
        ("KH-WALL", 7),
        ("KH-OUTER", 1),
        ("KH-WINDOW", 4),
        ("KH-DOOR", 1),
        ("KH-ID", 3),
        ("KH-DIM", 8),
        ("KH-EXTEND", 8),
        ("KH-NORTH", 7),
        ("KH-CUT", 3),
        ("KH-SIZE", 7),
        ("KH-CHAIN", 7),
        ("KH-MARK", 8),
        ("KH-EDGE", 1),
        ("KH-POINT", 1),
        ("KH-LEADER", 3),
        ("KH-TAG", 3),
        ("KH-CLEAR", 3),
        ("KH-TICK", 8),
        ("KH-CORE", 7),
        ("KH-INSULATION", 2),
        ("KH-CLADDING", 151),
        ("KH-THERMAL", 1),
        ("KH-RETURN", 1),
        ("KH-LIGHT", 32),
        ("KH-FRAME", 5),
        ("KH-JOINT", 4),
        ("KH-OPEN", 1),
        ("KH-STAIR", 6),
        ("KH-VOID", 30),
        ("KH-ABOVE", 4),
        ("KH-ADJ", 30),
        ("KH-INCL", 4),
        ("KH-TR", 4),
        ("KH-DORMER", 4),
        ("KH-PARCEL", 7),
        ("KH-VEGETATION", 94),
        ("KH-IRRIGATION", 3),
        ("KH-PAVING", 30),
        ("KH-RAINROOF", 4),
        ("KH-ROOFGREEN", 84),
        ("KH-EXCLUDED", 8),
        ("KH-RAINHOLE", 8),
        ("KH-PV", 4),
        ("KH-ST", 30),
        ("KH-RIDGE", 30),
        ("KH-FLIGHT", 30),
        ("KH-STCUT", 7),
        ("KH-STEP", 8),
        ("KH-HEAD", 6),
        ("KH-DAY", 4),
        ("KH-AIR", 3),
        ("KH-SOIL", 30),
        ("KH-SOUND", 5),
        ("KH-BDT", 3),
        ("KH-BDT-IN", 30),
        ("KH-SUN", 30),
        ("KH-FIN", 30),
        ("KH-BURIED", 30),
        ("KH-PERIM", 4),
        ("KH-KEEP",7),
        ("KH-DEMO",2),
        ("KH-NEW",1),
    ];
    let ltypes="0\nTABLE\n2\nLTYPE\n70\n2\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid\n72\n65\n73\n0\n40\n0.0\n0\nLTYPE\n2\nKH-DASH\n70\n0\n3\nOverhead\n72\n65\n73\n2\n40\n0.30\n49\n0.20\n49\n-0.10\n0\nENDTAB\n";
    let header=header.replace("TABLES\n",&format!("TABLES\n{ltypes}"));
    let span=shapes.iter().any(|s|s.layer=="KH-SPAN").then_some(("KH-SPAN",4));
    let mut out=format!("{header}{}\n",layers.len()+usize::from(span.is_some()));
    for (name,color)in layers.into_iter().chain(span){
        let kind=if matches!(name,"KH-ABOVE"|"KH-STCUT"|"KH-RIDGE"){"KH-DASH"}else{"CONTINUOUS"};
        writeln!(
            out,
            "0\nLAYER\n2\n{name}\n70\n0\n62\n{color}\n6\n{kind}"
        )
        .unwrap();
    }
    out.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for s in shapes {
        let layer = s.layer;
        writeln!(
            out,
            "0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n{}",
            u8::from(s.closed)
        )
        .unwrap();
        for p in &s.points {
            writeln!(
                out,
                "0\nVERTEX\n8\n{layer}\n10\n{:.6}\n20\n{:.6}\n30\n0",
                p.x, p.y
            )
            .unwrap();
        }
        writeln!(out,"0\nSEQEND\n8\n{layer}").unwrap();
        if s.label.is_empty(){continue}
        if layer=="KH-TAG" && let Some((id,detail))=s.label.split_once(" / "){
            let h=(s.points[1].x-s.points[0].x).abs()/50.;
            for (dy,label) in [(4.8,id),(-4.8,detail)]{
                let x=s.anchor.x;
                let y=s.anchor.y+dy*h;
                let size=6.9*h;
                writeln!(out,"0\nTEXT\n8\nKH-ID\n10\n{x:.6}\n20\n{y:.6}\n40\n{size:.6}\n1\n{label}\n72\n1\n73\n2\n11\n{x:.6}\n21\n{y:.6}").unwrap();
            }
            continue;
        }
        if s.annotation() || matches!(layer,"KH-VOID"|"KH-ABOVE"|"KH-SPAN") {
            let text=s.label.replace(['\n','\r']," ");
            let x=s.anchor.x;
            let y=s.anchor.y;
            let h = if layer == "KH-SPAN" {
                details::HEIGHT_TEXT_M
            } else if layer == "KH-CHAIN" {
                let (a, b) = (s.points[0].v(), s.points[1].v());
                let ratio = if (a.x - b.x).abs() > (a.y - b.y).abs() { 8. } else { 14. };
                ((a + b) * 0.5).distance(s.anchor.v()) * 7. / ratio
            } else {
                0.22
            };
            writeln!(out,"0\nTEXT\n8\nKH-ID\n10\n{x:.6}\n20\n{y:.6}\n40\n{h:.6}\n1\n{text}\n72\n1\n73\n2\n11\n{x:.6}\n21\n{y:.6}").unwrap();
            continue;
        }
        let detail=matches!(layer,"KH-DIM"|"KH-CLADDING"|"KH-CORE"|"KH-INSULATION"|"KH-LIGHT"|"KH-FRAME"|"KH-JOINT"|"KH-OPEN");
        if detail{
            let vertical=!s.closed&&(s.points[1].y-s.points[0].y).abs()>(s.points[1].x-s.points[0].x).abs();
            let x=s.anchor.x+if !s.closed&&vertical{0.018}else{-0.012};
            let y=s.anchor.y+if !s.closed{0.012}else{-0.006};
            writeln!(out,"0\nTEXT\n8\nKH-ID\n10\n{x:.6}\n20\n{y:.6}\n40\n0.014\n1\n{}",s.label.replace(['\n','\r']," ")).unwrap();
            continue;
        }
        let vertical = !s.closed
            && (s.points[1].y - s.points[0].y).abs() > (s.points[1].x - s.points[0].x).abs();
        let offset = if s.closed || vertical {
            0.
        } else if layer == "KH-WALL" {
            -0.24
        } else {
            0.12
        };
        writeln!(
            out,
            "0\nTEXT\n8\nKH-ID\n10\n{:.6}\n20\n{:.6}\n40\n0.18\n1\n{}",
            s.anchor.x
                + if vertical {
                    if layer == "KH-WALL" { 0.14 } else { -0.75 }
                } else {
                    0.
                },
            s.anchor.y + offset,
            s.label
        )
        .unwrap();
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    project: String,
    variants: BTreeMap<String, balance::Input>,
}
pub fn apply(s: &mut Study, bytes: &[u8]) -> Result<()> {
    let mut input: Settings = serde_json::from_slice(bytes)?;
    ensure!(
        input.project == s.project.uid && !input.variants.is_empty(),
        "Projekt / Progetto"
    );
    let mut candidate = s.project.clone();
    for c in &mut candidate.cases {
        if let Some(settings) = input.variants.remove(&c.name) {
            ensure!(
                s.project.cases.iter().filter(|v| v.name == c.name).count() == 1,
                "Variante {}",
                c.name
            );
            c.kh = Some(settings);
            balance::calculate(&s.project, c)?;
        }
    }
    ensure!(
        input.variants.is_empty(),
        "Variante unbekannt / Variante sconosciuta"
    );
    s.project = candidate;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn energy_conservation() -> Result<()> {
        let data: Settings =
            serde_json::from_str(include_str!("../Beispiel/KlimaHaus-Monatsbilanz.json"))?;
        let mut settings = data.variants["A"].clone();
        let m = balance::Month {
            month: 1,
            heating_kwh: 351.5,
            ..Default::default()
        };
        let r = settings.supply(&m)?;
        assert!((r.generators_kwh[0] - 100.).abs() < 1e-8);
        assert!((r.electric_kwh - r.pv_used_kwh - r.grid_kwh).abs() < 1e-8);
        assert_eq!(r.pv_used_kwh + r.pv_excess_kwh, 125.);
        settings.generators[0].share = 0.9;
        assert!(settings.supply(&m).is_err());
        settings.generators[0].share = 1.;
        settings.generators[1].efficiency[0] = 0.;
        assert!(settings.supply(&m).is_err());
        Ok(())
    }
    #[test]
    fn annual_geometry() -> Result<()> {
        let p = Project::new_room("Check", 8., 6., 3.)?;
        let c = &p.cases[0];
        let inv = derive(&p, c)?;
        let q = &inv.totals;
        assert!((q.net_m2-48.).abs()<1e-7 && (q.net_m3-144.).abs()<1e-7);
        let gross=(8.+2.*0.36)*(6.+2.*0.36);
        assert!((q.contour_m2-gross).abs()<1e-7);
        assert!((q.contour_m3-gross*3.).abs()<1e-7);
        assert!(inv.issues.iter().any(|id|id=="cap-thickness"));
        let gauge=geometry::Gauge{foundation:geometry::Foundation::Raft,floor_depth_mm:Some(410.),roof_depth_mm:Some(330.)};
        let measured=derive_with(&p,c,&static137::Settings{gauge:Some(gauge),..Default::default()})?;
        assert!((measured.totals.contour_m3-gross*3.74).abs()<1e-7);
        let block=Project::new_block("B",4.,6.,3.,2,2)?;
        let b=derive(&block,&block.cases[0])?;
        assert!((b.totals.contour_m2-2.*(8.+0.18+0.72)*6.72).abs()<1e-7);
        let mut cad=p.clone();
        cad.cases[0].model.free_depth=false;
        let cad=derive(&cad,&cad.cases[0])?;
        assert!((cad.totals.contour_m2-(8.+0.36)*(6.+0.36)).abs()<1e-7);
        assert!((q.wall_m2 - q.opaque_m2 - q.windows_m2 - q.doors_m2).abs() < 1e-7);
        assert!(dxf(&inv.shapes.iter().collect::<Vec<_>>()).ends_with("0\nEOF\n"));
        assert!(balance::calculate(&p, c).is_err());
        Ok(())
    }
}
