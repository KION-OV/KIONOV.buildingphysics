use super::*;
mod mitre;
mod opening;
mod raft;
mod roof;
use Side::{Adiabatic, Inside, Outside};

struct Arm {
    layers: Vec<Layer>,
    d: f64,
    reach: f64,
    rsi: f64,
    rse: f64,
}
impl Arm {
    fn reference(&self, arm: &str, length_m: f64) -> Reference {
        let r = self
            .layers
            .iter()
            .map(|q| q.width_m / q.lambda)
            .sum::<f64>();
        Reference {
            arm: arm.into(),
            length_m,
            rsi: self.rsi,
            rse: self.rse,
            u_w_m2k: 1. / (self.rsi + r + self.rse),
        }
    }
    fn same(&self, other: &Self) -> bool {
        self.layers.len() == other.layers.len()
            && self.layers.iter().zip(&other.layers).all(|(a, b)| {
                (a.width_m - b.width_m).abs() < 1e-11 && (a.lambda - b.lambda).abs() < 1e-11
            })
    }
}

impl Source<'_> {
    fn arm(&self, key: &str, name: &str, rsi: f64) -> Result<Arm> {
        let l = self.l;
        let spec = self.c.parts.get(key).with_context(|| {
            format!(
                "{key} · {}",
                l.t(
                    "Schichten und Leitfähigkeiten ergänzen.",
                    "Completare gli strati e le conduttività."
                )
            )
        })?;
        ensure!(
            self.placed.get(key).is_none(),
            "{}",
            l.t(
                "Hinterlüfteter Anschluss. Rücksprung und Luftschicht im Einzelnachweis festlegen.",
                "Nodo ventilato. Definire rientro e intercapedine nella verifica specifica."
            )
        );
        let mut d = 0.;
        let mut layers = Vec::new();
        for (i, p) in spec.part.layers.iter().enumerate() {
            let base = spec.materials.get(&p.material).context("FEM · λ")?;
            let mut lambda = base.lambda;
            let branch = if let Some(v) = &p.parallel {
                let other = spec.materials.get(&v.material).context("FEM · λ")?;
                ensure!((0.0..=1.0).contains(&v.fraction), "FEM · %");
                lambda += v.fraction * (other.lambda - lambda);
                Some(Branch {
                    material: other.name.clone(),
                    fraction: v.fraction,
                    lambda: other.lambda,
                    base_lambda: base.lambda,
                })
            } else {
                None
            };
            let width_m = p.mm / 1000.;
            ensure!(
                width_m >= 1e-6 && (0.0001..=2000.).contains(&lambda),
                "FEM · {key} · λ / mm"
            );
            layers.push(Layer {
                code: format!("{name}{}", i + 1),
                material: base.name.clone(),
                width_m,
                lambda,
                branch,
            });
            d += width_m;
        }
        ensure!(
            (0.005..=1.5).contains(&d) && layers.len() <= 40,
            "FEM · {key} · mm"
        );
        Ok(Arm {
            layers,
            d,
            reach: (3. * d).max(1.),
            rsi,
            rse: 0.04,
        })
    }

    pub(super) fn assemble(
        &self,
        line: &Line,
        te: f64,
        rsi: f64,
        crossing: Option<&details::Intersection>,
    ) -> Result<Model> {
        use Kind::*;
        if let Some(join) = crossing {
            let a = self.arm(&join.arms[0], "A", 0.13)?;
            let b = self.arm(&join.arms[1], "B", 0.13)?;
            let c = self.arm(&join.arms[2], "C", 0.13)?;
            let mut section = Drawing::new(Form::DividedCorner, te, rsi);
            section.mitre(&a, &b, true)?;
            section.branch(&a, &b, &c, join.outside_at_start, self.l)?;
            let model = &mut section.model;
            model.layers.extend(a.layers);
            model.layers.extend(b.layers);
            model.layers.extend(c.layers);
            model.surface.regions = model.loss.regions.clone();
            return Ok(section.model);
        }
        let l = self.l;
        let straight = |desired: f64| {
            line.angle
                .is_some_and(|angle| (angle - desired).abs() < 1e-6)
        };
        let form = match line.kind {
            Corner if straight(90.) => Form::Corner,
            Reentrant if straight(270.) => Form::Reentrant,
            Partition if straight(90.) && line.parts.len() == 2 => Form::Partition,
            Seam => Form::Seam,
            Slab if line.parts.len() == 3 => Form::Slab,
            Roof if self
                .c
                .model
                .shell
                .roof(line.floor)
                .is_none_or(|q| q.pitch.abs() < 1e-7)
                && self.c.roof_cut(line).is_none_or(|q| q.pitch.abs() < 1e-7) =>
            {
                Form::Roof
            }
            Roof => return self.pitched(line, te, rsi),
            Exposed => Form::Exposed,
            Head | Jamb | Sill | DoorHead | DoorJamb | Threshold => {
                return self.opening(line, te, rsi);
            }
            _ => bail!(
                "{}",
                l.t(
                    "Winkel oder Bauteilverlauf erfordert einen eigenen Schnitt.",
                    "Angolo o geometria richiedono una sezione specifica."
                )
            ),
        };
        let a = self.arm(line.parts.first().context("FEM · A")?, "A", 0.13)?;
        let b = self.arm(
            line.parts.get(1).context("FEM · B")?,
            "B",
            match form {
                Form::Roof => 0.10,
                Form::Exposed => 0.17,
                _ => 0.13,
            },
        )?;
        let mut drawing = Drawing::new(form, te, rsi);
        match form {
            Form::Corner | Form::Reentrant => {
                if a.same(&b) {
                    drawing.corner(&a, &b, form == Form::Reentrant);
                } else {
                    drawing.mitre(&a, &b, form == Form::Reentrant)?;
                }
            }
            Form::Roof | Form::Exposed => drawing.deck(&a, &b),
            Form::Seam => drawing.seam(&a, &b),
            Form::Raft
            | Form::Threshold
            | Form::PitchedRoof
            | Form::DividedCorner
            | Form::Head
            | Form::Jamb
            | Form::Sill => bail!("FEM · Profilo"),
            Form::Partition => drawing.tee(&a, &b, &a),
            Form::Slab => {
                let c = self.arm(&line.parts[2], "C", 0.13)?;
                ensure!(
                    (a.d - c.d).abs() < 1e-10,
                    "{}",
                    l.t(
                        "Versatz der Außenwand prüfen.",
                        "Verificare il disassamento della parete esterna."
                    )
                );
                drawing.tee(&a, &b, &c);
                drawing.model.layers.extend(c.layers);
            }
        }
        let mut layers = a.layers;
        layers.extend(b.layers);
        layers.append(&mut drawing.model.layers);
        drawing.model.layers = layers;
        drawing.model.surface.regions = drawing.model.loss.regions.clone();
        Ok(drawing.model)
    }
}

struct Drawing {
    model: Model,
    rsi: f64,
}
impl Drawing {
    fn new(form: Form, te: f64, rsi: f64) -> Self {
        let section = Section {
            outside_c: te,
            soil_c: None,
            inside_c: 20.,
            regions: vec![],
            edges: vec![],
        };
        Self {
            model: Model {
                form,
                layers: vec![],
                references: vec![],
                surface: section.clone(),
                loss: section,
                mount: None,
                soil: None,
                roof: None,
                span: None,
                interfaces: Vec::new(),
            },
            rsi,
        }
    }
    fn edge(&mut self, a: Point, b: Point, side: Side, r: f64) {
        if a == b {
            return;
        }
        let mut e = Boundary { a, b, side, r };
        self.model.loss.edges.push(e);
        e.r = match side {
            Inside => self.rsi,
            Outside | Side::Soil => 0.04,
            Adiabatic => 0.,
        };
        self.model.surface.edges.push(e);
    }
    fn area(&mut self, p: &Layer, a: Point, b: Point) {
        self.model.loss.regions.push(Region {
            id: p.code.clone(),
            below: None,
            a,
            b,
            lambda: p.lambda,
        });
    }
    fn vertical(&mut self, a: &Arm, y: f64, end: f64, reverse: bool) {
        let mut x = 0.;
        for i in 0..a.layers.len() {
            let p = &a.layers[if reverse { a.layers.len() - i - 1 } else { i }];
            self.area(p, [x, y], [x + p.width_m, end]);
            x += p.width_m;
        }
    }
    fn horizontal(&mut self, b: &Arm, x: f64, end: f64, reverse: bool) {
        let mut y = 0.;
        for i in 0..b.layers.len() {
            let p = &b.layers[if reverse { b.layers.len() - i - 1 } else { i }];
            self.area(p, [x, y], [end, y + p.width_m]);
            y += p.width_m;
        }
    }

    // When the two laminates match, each pair of corresponding layers is
    // continuous through its mitre. Their union is exactly two rectangles.
    fn corner(&mut self, a: &Arm, b: &Arm, reentrant: bool) {
        let x = a.d + b.reach;
        let y = b.d + a.reach;
        let mut start = 0.;
        for i in 0..a.layers.len() {
            let k = if reentrant { a.layers.len() - i - 1 } else { i };
            let end = start + a.layers[k].width_m;
            self.area(&a.layers[k], [start, start], [end, y]);
            self.area(&b.layers[k], [end, start], [x, end]);
            start = end;
        }
        self.elbow(a, b, reentrant);
    }
    fn elbow(&mut self, a: &Arm, b: &Arm, reentrant: bool) {
        let x = a.d + b.reach;
        let y = b.d + a.reach;
        let side = |arm: &Arm, outer: bool| {
            if outer ^ reentrant {
                (Outside, arm.rse)
            } else {
                (Inside, arm.rsi)
            }
        };
        let (s, r) = side(a, true);
        self.edge([0., 0.], [0., y], s, r);
        let (s, r) = side(a, false);
        self.edge([a.d, b.d], [a.d, y], s, r);
        let (s, r) = side(b, true);
        self.edge([0., 0.], [x, 0.], s, r);
        let (s, r) = side(b, false);
        self.edge([a.d, b.d], [x, b.d], s, r);
        self.edge([x, 0.], [x, b.d], Adiabatic, 0.);
        self.edge([0., y], [a.d, y], Adiabatic, 0.);
        self.model
            .references
            .push(a.reference("A", if reentrant { a.reach } else { y }));
        self.model
            .references
            .push(b.reference("B", if reentrant { b.reach } else { x }));
    }
    fn deck(&mut self, a: &Arm, b: &Arm) {
        let y = b.d + a.reach;
        self.vertical(a, b.d, y, false);
        self.horizontal(b, 0., a.d + b.reach, false);
        self.elbow(a, b, false);
        if matches!(self.model.form, Form::Roof | Form::PitchedRoof) {
            for m in &mut self.model.loss.regions {
                (m.a[1], m.b[1]) = (y - m.b[1], y - m.a[1]);
            }
            for e in self
                .model
                .loss
                .edges
                .iter_mut()
                .chain(&mut self.model.surface.edges)
            {
                e.a[1] = y - e.a[1];
                e.b[1] = y - e.b[1];
            }
        }
    }
    fn tee(&mut self, a: &Arm, b: &Arm, c: &Arm) {
        let join = b.d / 2.;
        let y0 = -a.reach;
        let y1 = b.d + c.reach;
        let x = a.d + b.reach;
        self.vertical(a, y0, join, false);
        self.vertical(c, join, y1, false);
        self.horizontal(b, a.d, x, true);
        self.edge([0., y0], [a.d, y0], Adiabatic, 0.);
        self.edge([0., y1], [c.d, y1], Adiabatic, 0.);
        self.edge([x, 0.], [x, b.d], Adiabatic, 0.);
        self.edge([0., y0], [0., join], Outside, a.rse);
        self.edge([0., join], [0., y1], Outside, c.rse);
        self.edge([a.d, y0], [a.d, 0.], Inside, a.rsi);
        self.edge([c.d, b.d], [c.d, y1], Inside, c.rsi);
        let slab = self.model.form == Form::Slab;
        self.edge([a.d, 0.], [x, 0.], Inside, if slab { 0.10 } else { 0.13 });
        self.edge([a.d, b.d], [x, b.d], Inside, if slab { 0.17 } else { 0.13 });
        self.model.references.push(a.reference("A", join - y0));
        self.model
            .references
            .push(c.reference(if slab { "C" } else { "A" }, y1 - join));
    }
    fn seam(&mut self, a: &Arm, b: &Arm) {
        let y0 = -a.reach;
        let y1 = b.reach;
        self.vertical(a, y0, 0., false);
        self.vertical(b, 0., y1, false);
        self.edge([0., y0], [a.d, y0], Adiabatic, 0.);
        self.edge([0., y1], [b.d, y1], Adiabatic, 0.);
        self.edge([0., y0], [0., 0.], Outside, a.rse);
        self.edge([0., 0.], [0., y1], Outside, b.rse);
        self.edge([a.d, y0], [a.d, 0.], Inside, a.rsi);
        self.edge([b.d, 0.], [b.d, y1], Inside, b.rsi);
        if (a.d - b.d).abs() > 1e-10 {
            self.edge(
                [a.d, 0.],
                [b.d, 0.],
                Inside,
                if a.d > b.d { 0.17 } else { 0.10 },
            );
        }
        self.model.references.push(a.reference("A", a.reach));
        self.model.references.push(b.reference("B", b.reach));
    }
}
