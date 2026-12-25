//! A vertical elevation and a section normal to a sloping verge show
//! different thicknesses. The FEM section must use the true roof depth.
use super::*;
use glam::DVec2;

struct Trace {
    gradient: f64,
    line_slope: f64,
    along_ridge_normal: f64,
    inward_ridge_normal: f64,
    ridge_offset: f64,
}

impl Trace {
    fn new(line: &Line, inward: DVec2, normal: DVec2, ridge: f64, pitch: f64) -> Option<Self> {
        let start = DVec2::new(line.a[0], line.a[1]);
        let end = DVec2::new(line.b[0], line.b[1]);
        let unit = (end - start).try_normalize()?;
        let span = start.distance(end);
        let rise = line.b[2] - line.a[2];
        let k = rise / span;
        let sec = fem::section_length(k, 1.);
        let mid = ((start + end) * 0.5).dot(normal) - ridge;
        let d0 = start.dot(normal) - ridge;
        let d1 = end.dot(normal) - ridge;
        let n = normal.dot(inward);
        let t = normal.dot(unit);
        let tan = pitch.to_radians().tan();
        // One straight segment can end at, but cannot traverse, a ridge.
        if !(span > 1e-7
            && (span.hypot(rise) - line.metres).abs() < 1e-6
            && mid.abs() > 1e-7
            && d0 * mid.signum() >= -1e-7
            && d1 * mid.signum() >= -1e-7
            && (0.0..89.).contains(&pitch)
            && pitch > 1e-7
            && (inward.length() - 1.).abs() < 1e-7
            && (normal.length() - 1.).abs() < 1e-7
            && inward.dot(unit).abs() < 1e-7
            && (k + tan * t * mid.signum()).abs() < 1e-6)
        {
            return None;
        }
        let gradient = -tan * n * mid.signum() / sec;
        Some(Self {
            gradient: if gradient.abs() < 1e-12 { 0. } else { gradient },
            line_slope: k,
            along_ridge_normal: t,
            inward_ridge_normal: n,
            ridge_offset: mid,
        })
    }

    /// The section's up axis is the projection of the vertical into
    /// the plane normal to the 3D seam. Reject a return over the ridge.
    fn on_one_plane(&self, roof: &RoofProfile, wall: f64) -> bool {
        let [h, _] = roof.plane.reaches();
        let k = self.line_slope;
        let tilt = k / fem::section_length(k, 1.);
        let centre = h - wall * 0.5 * self.gradient;
        roof.materials
            .iter()
            .filter(|a| a.id.starts_with('B'))
            .all(|a| {
                a.vertices.iter().all(|[x, y]| {
                    let d = self.ridge_offset + (x - wall * 0.5) * self.inward_ridge_normal
                        - (y - centre) * tilt * self.along_ridge_normal;
                    d * self.ridge_offset.signum() >= -1e-8
                })
            })
    }
}

impl Source<'_> {
    pub(super) fn pitched(&self, line: &Line, te: f64, rsi: f64) -> Result<Model> {
        let l = self.l;
        let reason = l.t(
            "Dachanschluss prüfen. Die Schnittlage oder der Aufbau ist nicht eindeutig.",
            "Verificare il nodo del tetto. Piano di sezione o stratigrafia non univoci.",
        );
        let [outside, cover] = line.parts.as_slice() else {
            bail!("{reason}")
        };
        let id = outside
            .strip_prefix("W-")
            .and_then(|v| v.parse::<u32>().ok())
            .context(reason)?;
        let wall = self
            .c
            .model
            .faces
            .iter()
            .find(|f| f.wall == id && line.zones.first() == Some(&f.from))
            .context(reason)?;
        let inward = -wall.outward.v().try_normalize().context(reason)?;
        let body = self.c.model.shell.roof(line.floor).context(reason)?;
        let cut = self.c.roof_cut(line).context(reason)?;
        let trace = Trace::new(
            line,
            inward,
            DVec2::from_array(body.normal),
            body.ridge,
            body.pitch,
        )
        .context(reason)?;
        ensure!(
            (trace.gradient - cut.gradient() / fem::section_length(trace.line_slope, 1.)).abs()
                < 1e-7,
            "{reason}"
        );
        let mut a = self.arm(outside, "A", 0.13)?;
        let mut b = self.arm(cover, "B", 0.10)?;
        ensure!(
            (a.d - wall.thickness).abs() < 1e-6 && (b.d - cut.depth).abs() < 1e-6,
            "{}",
            l.t(
                "Wand- und Dachstärken in Modell und Schichtaufbau prüfen.",
                "Verificare gli spessori di parete e tetto nel modello e nelle stratigrafie.",
            )
        );
        let plane = fem::RoofPlane::new(a.d, b.d, a.reach, b.reach, trace.gradient)?;
        [a.reach, b.reach] = plane.reaches();
        let mut drawing = Drawing::new(Form::PitchedRoof, te, rsi);
        drawing.deck(&a, &b);
        let mut model = drawing.model;
        let [aw, bw] = plane.exterior();
        model.references = vec![a.reference("A", aw), b.reference("B", bw)];
        let profile = RoofProfile {
            pitch_deg: body.pitch,
            line_deg: if trace.gradient == 0. {
                // A true verge follows the pitch. Avoid splitting equal
                // profiles by round-off from short segments near the ridge.
                body.pitch
            } else {
                trace.line_slope.abs().atan().to_degrees()
            },
            section_deg: trace.gradient.atan().to_degrees(),
            plane,
            materials: model
                .loss
                .regions
                .iter()
                .map(|r| {
                    let [x, y] = r.a;
                    let [u, v] = r.b;
                    RoofRegion {
                        id: r.id.clone(),
                        vertices: [r.a, [u, y], r.b, [x, v]].map(|p| plane.point(p)),
                    }
                })
                .collect(),
            edges: model
                .loss
                .edges
                .iter()
                .map(|e| [plane.point(e.a), plane.point(e.b)])
                .collect(),
        };
        ensure!(
            trace.on_one_plane(&profile, a.d),
            "{}",
            l.t(
                "Der Dachquerschnitt reicht über den First. Eigenen Schnitt anlegen.",
                "La sezione del tetto supera il colmo. Preparare una sezione specifica.",
            )
        );
        model.roof = Some(profile);
        model.layers.extend(a.layers);
        model.layers.extend(b.layers);
        model.surface.regions = model.loss.regions.clone();
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(rise: f64) -> Line {
        Line {
            kind: Kind::Roof,
            floor: 1,
            zones: vec![0],
            parts: vec![],
            a: [0., 0., 6.],
            b: [2., 0., 6. + rise],
            metres: 2.0_f64.hypot(rise),
            angle: None,
        }
    }

    #[test]
    fn pitch_is_resolved_across_the_3d_seam() {
        let g = 35.0_f64.to_radians().tan();
        let eave = Trace::new(&line(0.), DVec2::Y, DVec2::Y, 4., 35.).unwrap();
        assert!((eave.gradient - g).abs() < 1e-12 && eave.line_slope == 0.);
        let verge = Trace::new(&line(2. * g), DVec2::Y, DVec2::X, 4., 35.).unwrap();
        assert!(verge.gradient == 0. && (verge.line_slope - g).abs() < 1e-12);
        let n = DVec2::new(0.6, 0.8);
        let mut seam = line(2. * g * 0.6);
        for _ in 0..2 {
            let cut = Trace::new(&seam, DVec2::Y, n, 4., 35.).unwrap();
            assert!((cut.gradient - 0.8 * g / (0.6 * g).hypot(1.)).abs() < 1e-12);
            std::mem::swap(&mut seam.a, &mut seam.b);
        }
    }

    #[test]
    fn inconsistent_line_or_two_roof_planes_stay_open() {
        let g = 35.0_f64.to_radians().tan();
        let mut q = line(2. * g);
        assert!(Trace::new(&q, DVec2::Y, DVec2::X, 1., 35.).is_none());
        assert!(Trace::new(&q, DVec2::Y, DVec2::X, 2., 35.).is_some());
        assert!(Trace::new(&q, DVec2::X, DVec2::X, 4., 35.).is_none());
        assert!(Trace::new(&q, DVec2::Y, DVec2::X, 4., 33.).is_none());
        assert!(Trace::new(&line(0.), DVec2::Y, DVec2::Y, 0., 35.).is_none());
        q.metres = 2.;
        assert!(Trace::new(&q, DVec2::Y, DVec2::X, 4., 35.).is_none());
        q.a = q.b;
        assert!(Trace::new(&q, DVec2::Y, DVec2::X, 4., 35.).is_none());
    }
}
