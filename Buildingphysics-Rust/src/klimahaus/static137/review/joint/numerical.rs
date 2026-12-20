//! Two stationary P1 calculations on the same connection. Surface risk
//! uses the films from Annex 8, table 5. Heat loss uses the respective
//! plane-element films and **external** reference lengths. Results do not
//! change the declared linear loss or count as approval of the detail.
use super::{Case, Face, Kind, Line, Row, Summary, details};
use crate::{
    engine::{
        Cancel,
        fem::{self, Boundary, Point, Region, Section, Side},
    },
    klimahaus::static137::{Settings, cladding::Placements},
    model::Lang,
    store,
};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use super::{placement, plinth};
use crate::klimahaus::static137::ground;
#[cfg(test)]
mod control;
mod geometry;
pub mod map;
pub mod output;
pub mod series;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Corner,
    DividedCorner,
    Reentrant,
    Partition,
    Slab,
    Seam,
    Raft,
    Threshold,
    Roof,
    PitchedRoof,
    Exposed,
    Jamb,
    Head,
    Sill,
}
impl Form {
    pub fn note(self, l: Lang) -> &'static str {
        match self {
            Self::DividedCorner => l.t(
                "Einspringende Ecke mit Innenwand. Der gemeinsame ψ-Wert gilt für beide Positionen zusammen.",
                "Angolo rientrante con tramezzo. Il valore ψ comune riguarda entrambe le posizioni insieme.",
            ),
            Self::Raft=>l.t(
                "Gründungsplatte F2 mit Erdreich. Wärmeverlust und Oberflächentemperatur haben unterschiedliche Randbedingungen.",
                "Platea F2 su terreno. Condizioni distinte per flusso termico e temperatura superficiale.",
            ),
            Self::Threshold=>l.t(
                "Schwelle auf Gründungsplatte F2. Ersatzprofil aus Uf und wärmedämmende Auflagerfuge. Befestigung gesondert prüfen.",
                "Soglia su platea F2. Profilo equivalente da Uf e giunto isolante. Verificare a parte i fissaggi.",
            ),
            Self::Corner | Self::Reentrant => l.t(
                "Eckaufbauten auf Gehrung. Die Verbindung der beiden Winkelpunkte trennt die Schichten.",
                "Strati raccordati lungo la linea tra il vertice interno e quello esterno.",
            ),
            Self::Partition => l.t(
                "Die Innenwand stößt innen an die durchgehende Außenwand.",
                "Il tramezzo si attesta sul lato interno della parete esterna continua.",
            ),
            Self::Slab => l.t(
                "Die Decke endet an der inneren Wandfläche. Einbindung prüfen.",
                "Il solaio termina sul lato interno della parete. Verificare l’innesto.",
            ),
            Self::Seam => l.t(
                "Die Außenflächen der beiden Aufbauten sind bündig.",
                "Le superfici esterne delle due stratigrafie sono a filo.",
            ),
            Self::PitchedRoof => l.t(
                "Schnitt senkrecht zur Anschlusslinie. Dachrand außen bündig angenommen.",
                "Sezione normale alla linea del nodo. Bordo del tetto ipotizzato a filo esterno.",
            ),
            Self::Roof => l.t(
                "Flachdach über der Wand. Der Dachrand schließt außen bündig ab.",
                "Tetto piano sopra la parete. Bordo esterno a filo.",
            ),
            Self::Jamb=>l.t("Laibung mit Ersatzprofil aus Uf. Schnitt am Glas- oder Füllungsrand, dort kein Wärmestrom.",
                "Spalletta con telaio equivalente da Uf. Taglio adiabatico al bordo del vetro o del pannello."),
            Self::Head=>l.t("Sturz ohne Kasten. Ersatzprofil aus Uf mit adiabatischem Schnitt am Glas- oder Füllungsrand.",
                "Architrave senza cassonetto. Telaio da Uf con taglio adiabatico al bordo del vetro o del pannello."),
            Self::Sill=>l.t("Brüstung ohne Blech und Konsolen. Ersatzprofil aus Uf mit adiabatischem Schnitt am Glasrand.",
                "Davanzale senza lamiera e staffe. Telaio da Uf con taglio adiabatico al bordo del vetro."),
            Self::Exposed => l.t(
                "Außendecke unter der Wand. Der Deckenrand schließt außen bündig ab.",
                "Solaio esterno sotto la parete. Bordo esterno a filo.",
            ),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Reference {
    pub arm: String,
    pub length_m: f64,
    pub rsi: f64,
    pub rse: f64,
    pub u_w_m2k: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Layer {
    pub code: String,
    pub material: String,
    pub width_m: f64,
    pub lambda: f64,
    pub branch: Option<Branch>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Branch {
    pub material: String,
    pub fraction: f64,
    pub lambda: f64,
    pub base_lambda: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Soil {
    pub joint: plinth::Joint,
    pub climate: plinth::Month,
    pub area_m2: f64,
    pub perimeter_m: f64,
    pub characteristic_m: f64,
    pub hg_w_k: f64,
    pub left_m: f64,
    pub right_m: f64,
    pub bottom_m: f64,
    pub wall_m: f64,
    pub slab_m: f64,
}
/// When the grid is mapped, the layer rectangles in surface and loss
/// are construction coordinates. These vertices and edges are physical
/// coordinates in metres, in the same order as the grid materials and films.
#[derive(Clone, Debug, Serialize)]
pub struct RoofProfile {
    pub pitch_deg: f64,
    pub line_deg: f64,
    pub section_deg: f64,
    pub plane: fem::RoofPlane,
    pub materials: Vec<RoofRegion>,
    pub edges: Vec<[Point; 2]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RoofRegion {
    pub id: String,
    pub vertices: [Point; 4],
}

#[derive(Clone, Debug, Serialize)]
pub struct Model {
    pub form: Form,
    pub layers: Vec<Layer>,
    pub references: Vec<Reference>,
    pub surface: Section,
    pub loss: Section,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mount: Option<placement::Mount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soil: Option<Soil>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof: Option<RoofProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<details::HeightSlice>,
    /// Actual interfaces for display, omitting artificial element boundaries.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub interfaces: Vec<[Point; 2]>,
}

#[derive(Debug, Serialize)]
pub struct Result2d {
    pub preview_only: bool,
    pub model_sha256: String,
    pub temperature: fem::Comparison,
    pub heat: fem::Comparison,
    pub converged: bool,
    pub reference_w_mk: f64,
    pub psi_external_w_mk: f64,
    pub homogenised: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installation: Option<Inlet>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Inlet {
    /// 1D surface temperature of the free frame.
    pub frame_1d_c: f64,
    pub wall: fem::Surface,
    pub frame: fem::Surface,
}

#[derive(Debug)]
pub struct Solution {
    pub result: Result2d,
    pub field: fem::Field,
}

/// Independent of the scope of any rehabilitation exception. This checks
/// only the thermal criterion, never the evidence needed for exemption.
pub fn a11_limit(summary: &Summary, r: &crate::klimahaus::static137::ResultSet) -> Option<f64> {
    let rank = super::rank(&r.string("rating"))?;
    summary
        .checks_active
        .then(|| super::resolve::minimum(summary.ventilation, summary.gold || rank == 0))
}

impl Model {
    pub fn note(&self, l: Lang) -> String {
        if let Some(q) = &self.span {
            let label = if q.with_partition {
                l.t("Ecke mit Innenwand", "Angolo con tramezzo")
            } else {
                l.t("Ecke ohne Innenwand", "Angolo senza tramezzo")
            };
            return format!(
                "{} · z {}–{} m. {} {}. {}",
                label,
                l.num(q.range_m[0], 3),
                l.num(q.range_m[1], 3),
                l.t("Weitere Teilhöhe bei", "Altra quota in"),
                q.peer,
                l.t(
                    "ψ gilt nur in diesem Abschnitt. Den Übergang dreidimensional prüfen.",
                    "ψ vale solo per questo tratto. Verificare in 3D il cambio di sezione."
                )
            );
        }
        let base = self.form.note(l);
        if let Some(q) = &self.roof {
            return format!(
                "{} {} {}° · {} {}° · {} {}°",
                base,
                l.t("Dach", "Tetto"),
                l.num(q.pitch_deg, 1),
                l.t("Linie", "Linea"),
                l.num(q.line_deg, 1),
                l.t("Schnitt", "Sezione"),
                l.num(q.section_deg, 1)
            );
        }
        base.into()
    }
    pub fn fingerprint(&self) -> String {
        store::fingerprint(&("KH-section/1", self))
    }
    pub fn solve(&self, stop: &Cancel) -> Result<Solution> {
        let plane = self.roof.as_ref().map(|q| q.plane);
        let (temperature, field) = self.surface.refine_in(plane, 0.04, 4, stop)?;
        let (heat, _) = self.loss.refine_in(plane, 0.04, 4, stop)?;
        let reference_w_mk = self
            .references
            .iter()
            .map(|q| q.u_w_m2k * q.length_m)
            .sum::<f64>();
        let psi = heat.fine.flux.context("FEM · Φ")?.l2d_w_mk - reference_w_mk;
        let installation = if let Some(m) = &self.mount {
            let te = self.surface.outside_c;
            let ti = self.surface.inside_c;
            let point = |y| -> Result<fem::Surface> {
                let at = [m.x_m + m.depth_m, y];
                let c = field.sample(at).context("FEM · θi")?;
                Ok(fem::Surface {
                    at,
                    c,
                    factor: (c - te) / (ti - te),
                })
            };
            Some(Inlet {
                frame_1d_c: ti - 0.13 * m.uf * (ti - te),
                wall: point(0.)?,
                frame: point(if matches!(self.form, Form::Sill | Form::Threshold) {
                    m.gap_m
                } else {
                    -m.gap_m
                })?,
            })
        } else {
            None
        };
        let result = Result2d {
            installation,
            preview_only: true,
            model_sha256: self.fingerprint(),
            temperature,
            heat,
            converged: temperature.converged && heat.converged,
            reference_w_mk,
            psi_external_w_mk: psi,
            homogenised: self.layers.iter().any(|q| q.branch.is_some()),
        };
        Ok(Solution { result, field })
    }
}

/// Caller resolves occupied areas and the adjacency overrides first.
pub struct Source<'a> {
    pub(super) c: &'a Case,
    survey: &'a super::Survey,
    placed: Placements<'a>,
    inv: crate::junctions::Inventory,
    ids: std::collections::BTreeMap<String, (usize, details::Identity)>,
    l: Lang,
}

impl<'a> Source<'a> {
    pub fn new(c: &'a Case, s: &'a Settings, l: Lang) -> Self {
        let inv = c.junctions_for(Some(s));
        let ids = details::identities(c, &inv, Some(s))
            .into_iter()
            .enumerate()
            .map(|(i, id)| (id.place.clone(), (i, id)))
            .collect();
        Self {
            c,
            survey: &s.audit.joints,
            placed: Placements::new(c, Some(s)),
            inv,
            ids,
            l,
        }
    }
    pub fn prepare(
        &self,
        s: &Summary,
        r: &Row,
        face: Face,
        floors: &[ground::Reading],
    ) -> Result<Model> {
        let l = self.l;
        let link = &r.link;
        let (i, identity) = self
            .ids
            .get(&link.place)
            .filter(|(_, id)| id.token == link.token && id.code == link.detail)
            .context(l.t("Anschluss neu berechnen.", "Ricalcolare il nodo."))?;
        let line = &self.inv.graph.lines[*i];
        ensure!(
            line.parts == link.parts && line.kind == link.kind,
            "FEM · {}",
            link.id
        );
        ensure!(
            (!link.ground || identity.base.is_some()) && !link.unheated,
            "{}",
            l.t(
                "Erdreich oder unbeheizter Bereich. Temperaturkorrektur und Geometrie ergänzen.",
                "Terreno o spazio non riscaldato. Integrare correzione di temperatura e geometria."
            )
        );
        let outside = s
            .coldest
            .filter(|v| v.is_finite() && *v < 20.)
            .context(l.t(
                "Kältesten Monat des Standorts prüfen.",
                "Verificare il mese più freddo della località.",
            ))?;
        let rsi = if face == Face::Wardrobe { 1. } else { 0.25 };
        if let Some(slab) = &identity.base {
            return self.raft(line, slab, rsi, s.soil.as_ref(), floors);
        }
        if let Some(slice) = &identity.slice {
            let reason = l.t("Zweite Teilhöhe prüfen.", "Verificare la seconda quota.");
            let heights = slice.heights();
            let peer = s
                .rows
                .iter()
                .find(|q| q.link.id == heights.peer)
                .context(reason)?;
            let peer_id = self.ids.get(&peer.link.place).context(reason)?;
            ensure!(
                peer_id.0 == slice.peer
                    && peer_id.1.slice.as_ref().is_some_and(|p| p.peer == *i)
                    && peer_id.1.token == peer.link.token
                    && peer_id.1.code == peer.link.detail
                    && !peer.link.unheated
                    && !peer.link.ground
                    && peer_id.1.crossing.is_none()
                    && identity.crossing.is_none(),
                "{reason}"
            );
            let film =
                if slice.branch.is_some() && self.survey.proof(&peer.link).face == Face::Wardrobe {
                    1.
                } else {
                    rsi
                };
            let mut section = self.assemble(line, outside, film, slice.branch.as_ref())?;
            section.span = Some(heights);
            return Ok(section);
        }
        self.assemble(line, outside, rsi, identity.crossing.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        klimahaus::static137::{ResultSet, adjacent},
        study::Study,
    };
    use std::{collections::BTreeSet, path::Path};

    #[test]
    #[ignore = "requires local A.11 dossier with both calculated variants"]
    fn junctions_from_verified_working_copy() -> Result<()> {
        let (Ok(path), Ok(root)) = (
            std::env::var("KIONOV_KH_A11_TEST"),
            std::env::var("KIONOV_KH_FEM_DOSSIER"),
        ) else {
            return Ok(());
        };
        let study = Study::open(Path::new(&path))?;
        let mut solved = BTreeSet::new();
        for (ix, c) in study.project.cases.iter().enumerate() {
            let cfg = Settings::for_case(&study.project, c);
            let name = format!("V{:02}", ix + 1);
            let set: ResultSet = serde_json::from_slice(&store::read(
                &Path::new(&root)
                    .join("Berechnung")
                    .join(&name)
                    .join("Statik.json"),
                32,
            )?)?;
            let s = set.review.joints.context("A.11")?;
            let view = adjacent::thermal(c, &cfg);
            let source = Source::new(&view, &cfg, Lang::De);
            let mut types = BTreeSet::new();
            for r in &s.rows {
                let face = cfg.audit.joints.proof(&r.link).face;
                let Ok(m) = source.prepare(&s, r, face, &set.review.ground) else {
                    continue;
                };
                assert!(!r.link.ground && !r.link.unheated);
                assert!(
                    m.surface
                        .edges
                        .iter()
                        .filter(|e| e.side == Side::Inside)
                        .all(|e| e.r == 0.25 || e.r == 1.)
                );
                assert!(
                    m.loss
                        .edges
                        .iter()
                        .filter(|e| e.side == Side::Inside)
                        .all(|e| [0.10, 0.13, 0.17].contains(&e.r))
                );
                types.insert(r.link.detail.clone());
                if !solved.insert(format!("{:?}", m.form)) {
                    continue;
                }
                let solution = m.solve(&Cancel::default())?;
                let q = &solution.result;
                let t = q.temperature.fine.surface;
                assert!((0.0..1.).contains(&t.factor));
                assert!((solution.field.sample(t.at).unwrap() - t.c).abs() < 1e-8);
                assert!(q.converged, "{q:?}");
                println!(
                    "FEM {name} {} {:?} · {} triangles · {:.6} °C · {:.7} W/(mK)",
                    r.link.detail, m.form, q.temperature.fine.elements, t.c, q.psi_external_w_mk
                );
            }
            println!("FEM {name} · {} types", types.len());
            assert!(types.len() >= 7);
        }
        for kind in ["Corner", "DividedCorner", "Partition", "Slab", "Roof"] {
            assert!(solved.contains(kind), "{kind}");
        }
        Ok(())
    }
}
