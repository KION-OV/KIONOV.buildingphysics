//! Cut the idealised frame at the glazing edge. Uf belongs to the free,
//! vertical frame. Glazing, edge spacer and leaf stay in the product balance.
//! The connection reference uses exterior *visible* dimensions per A.10.
use super::super::placement::{self, Mount};
use super::*;

impl Source<'_> {
    pub(super) fn opening(&self, line: &Line, te: f64, rsi: f64) -> Result<Model> {
        use Kind::*;
        let l = self.l;
        let profile = placement::lookup(self.survey, line).context(l.t(
            "Unter Anschlüsse den Einbauschnitt für die 2D-Prüfung festlegen.",
            "Nella scheda Nodi definire la sezione di posa per la verifica 2D.",
        ))?;
        let a = self.arm(line.parts.first().context("FEM · A")?, "A", 0.13)?;
        let m = profile.resolve(self.c, line, a.d, l)?;
        let form =
            match line.kind {
                Head | DoorHead => Form::Head,
                Jamb | DoorJamb => Form::Jamb,
                Sill => {
                    let g = line.parts[1]
                        .strip_prefix("F-")
                        .and_then(|v| v.parse::<u32>().ok())
                        .and_then(|id| self.c.model.opening(id))
                        .context("FEM · ID")?
                        .1;
                    ensure!(g.sill>=0.15,"{}",l.t(
                    "Bodennaher Anschluss. Bodenaufbau und Schwelle im Schnitt ergänzen.",
                    "Nodo vicino al pavimento. Completare il solaio e la soglia nella sezione."));
                    Form::Sill
                }
                _ => bail!(
                    "{}",
                    l.t(
                        "Für die Türschwelle Bodenaufbau und Auflager ergänzen.",
                        "Completare il solaio e l’appoggio per la soglia della porta."
                    )
                ),
            };
        Drawing::installed(form, a, m, te, rsi, l)
    }
}

impl Drawing {
    pub(super) fn profile_layers(m: &Mount, l: Lang) -> Result<[Layer; 3]> {
        let gap = m.gap_m;
        let reveal = gap + m.cover_m;
        let lambda = m.depth_m / (1. / m.uf - 0.13 - 0.04);
        ensure!((0.0001..=2000.).contains(&lambda), "FEM · Uf");
        let layer = |code: &str, name: &str, width_m: f64, lambda: f64| Layer {
            code: code.into(),
            material: name.into(),
            width_m,
            lambda,
            branch: None,
        };
        let frame = layer("F", l.t("Rahmen aus Uf", "Telaio da Uf"), m.depth_m, lambda);
        let joint = layer("J", l.t("Montagefuge", "Giunto di posa"), gap, m.gap_lambda);
        let lining = layer(
            "L",
            l.t("Laibungsdämmung", "Isolante della spalletta"),
            reveal,
            m.lining_lambda,
        );
        Ok([frame, joint, lining])
    }
    /// Wall above the opening. Reflect for a sill. The frame, gap, insulation
    /// return and two reveal surfaces use the same coordinates as the plans.
    fn installed(form: Form, a: Arm, m: Mount, te: f64, rsi: f64, l: Lang) -> Result<Model> {
        let mut b = Self::new(form, te, rsi);
        let x = m.x_m;
        let u = x + m.depth_m;
        let gap = m.gap_m;
        let reveal = gap + m.cover_m;
        let edge = reveal + m.visible_m;
        let (flow, sign) = match form {
            Form::Sill => (0.17, 1.),
            Form::Head => (0.10, -1.),
            _ => (0.13, -1.),
        };
        let [frame, joint, lining] = Self::profile_layers(&m, l)?;
        b.vertical(&a, 0., a.reach, false);
        b.area(&joint, [x, -gap], [u, 0.]);
        b.area(&lining, [0., -reveal], [x, 0.]);
        b.area(&frame, [x, -edge], [u, -gap]);
        b.edge([0., a.reach], [a.d, a.reach], Adiabatic, 0.);
        b.edge([0., a.reach], [0., -reveal], Outside, 0.04);
        b.edge([0., -reveal], [x, -reveal], Outside, 0.04);
        b.edge([x, -reveal], [x, -edge], Outside, 0.04);
        b.edge([x, -edge], [u, -edge], Adiabatic, 0.);
        b.edge([u, -edge], [u, -gap], Inside, 0.13);
        b.model.surface.edges.last_mut().context("FEM · Rsi")?.r = 0.13;
        b.edge([u, -gap], [u, 0.], Inside, 0.13);
        b.edge([u, 0.], [a.d, 0.], Inside, flow);
        b.edge([a.d, 0.], [a.d, a.reach], Inside, 0.13);
        b.model.references.push(a.reference("A", a.reach + reveal));
        b.model.references.push(Reference {
            arm: "F".into(),
            length_m: m.visible_m,
            u_w_m2k: m.uf,
            rsi: 0.13,
            rse: 0.04,
        });
        b.model.layers = a.layers;
        b.model.layers.extend([frame, joint, lining]);
        if sign > 0. {
            for q in &mut b.model.loss.regions {
                (q.a[1], q.b[1]) = (-q.b[1], -q.a[1]);
            }
            for e in b
                .model
                .loss
                .edges
                .iter_mut()
                .chain(&mut b.model.surface.edges)
            {
                e.a[1] *= -1.;
                e.b[1] *= -1.;
            }
        }
        b.model.surface.regions = b.model.loss.regions.clone();
        b.model.mount = Some(m);
        Ok(b.model)
    }
}
