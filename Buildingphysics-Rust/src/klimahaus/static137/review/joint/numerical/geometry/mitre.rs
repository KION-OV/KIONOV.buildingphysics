//! Two laminated walls meet along (0,0) -> (thickness A, thickness B).
//! The normalized cuts of both laminates are shared. Each rectangular strip
//! crossing the mitre is split into two triangles with their own conductivity.
use super::*;

fn stack(arm: &Arm, reentrant: bool) -> Vec<(f64, &Layer)> {
    let mut through = 0.;
    let n = arm.layers.len();
    (0..n)
        .map(|i| {
            let p = &arm.layers[if reentrant { n - 1 - i } else { i }];
            through += p.width_m;
            (if i == n - 1 { 1. } else { through / arm.d }, p)
        })
        .collect()
}
impl Drawing {
    pub(super) fn mitre(&mut self, a: &Arm, b: &Arm, reentrant: bool) -> Result<()> {
        let x = a.d + b.reach;
        let y = b.d + a.reach;
        let set_a = stack(a, reentrant);
        let set_b = stack(b, reentrant);
        let mut cuts: Vec<_> = set_a.iter().chain(&set_b).map(|e| e.0).collect();
        cuts.push(0.);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|u, v| (*u - *v).abs() <= 1e-10);
        let active = |set: &[(f64, &Layer)], u: f64| set.partition_point(|(p, _)| *p < u);
        for span in cuts.windows(2) {
            let t = 0.5 * (span[0] + span[1]);
            let left = span[0] * a.d;
            let right = span[1] * a.d;
            let bottom = span[0] * b.d;
            let top = span[1] * b.d;
            let material_a = set_a.get(active(&set_a, t)).context("FEM · A")?.1;
            let material_b = set_b.get(active(&set_b, t)).context("FEM · B")?.1;
            self.area(material_a, [left, top], [right, y]);
            self.area(material_b, [right, bottom], [x, top]);
            self.model.loss.regions.push(Region {
                a: [left, bottom],
                b: [right, top],
                id: material_a.code.clone(),
                lambda: material_a.lambda,
                below: Some(fem::Material {
                    id: material_b.code.clone(),
                    lambda: material_b.lambda,
                }),
            });
        }
        self.model.interfaces.push([[0., 0.], [a.d, b.d]]);
        for (u, _) in set_a {
            self.model
                .interfaces
                .push([[u * a.d, u * b.d], [u * a.d, y]]);
        }
        for (v, _) in set_b {
            self.model
                .interfaces
                .push([[v * a.d, v * b.d], [x, v * b.d]]);
        }
        self.elbow(a, b, reentrant);
        Ok(())
    }

    pub(super) fn branch(
        &mut self,
        a: &Arm,
        b: &Arm,
        c: &Arm,
        same_outside: bool,
        l: Lang,
    ) -> Result<()> {
        let x0 = 0.5 * (a.d - c.d);
        let x1 = 0.5 * (a.d + c.d);
        let y = -c.reach;
        ensure!(
            x0 >= 1e-5,
            "{}",
            l.t(
                "Lage der Innenwand im Eckanschluss prüfen.",
                "Verificare il tramezzo nel nodo d’angolo."
            )
        );
        let end = [a.d + b.reach, 0.];
        // Replace the indoor edge of B by two segments and the three
        // new boundary edges. There is no film on the bonded contact.
        for section in [&mut self.model.surface, &mut self.model.loss] {
            let i = section
                .edges
                .iter()
                .position(|e| e.side == Inside && e.a == [0., 0.] && e.b == end)
                .context("FEM · B / C")?;
            section.edges.remove(i);
        }
        self.edge([0., 0.], [x0, 0.], Inside, b.rsi);
        self.edge([x1, 0.], end, Inside, b.rsi);
        self.edge([x0, 0.], [x0, y], Inside, c.rsi);
        self.edge([x1, 0.], [x1, y], Inside, c.rsi);
        self.edge([x0, y], [x1, y], Adiabatic, 0.);
        self.model.interfaces.push([[x0, 0.], [x1, 0.]]);
        let mut start = x0;
        for i in 0..c.layers.len() {
            let p = &c.layers[if same_outside {
                c.layers.len() - 1 - i
            } else {
                i
            }];
            let finish = start + p.width_m;
            self.area(p, [start, y], [finish, 0.]);
            self.model.interfaces.push([[finish, y], [finish, 0.]]);
            start = finish;
        }
        Ok(())
    }
}
