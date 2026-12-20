//! F2 raft with an explicitly located outside ground line. Both simulations
//! keep the same solid geometry. At the remote soil cut the transmission
//! problem has zero flux; the temperature study uses the stated ground mean.
//! The latter is a design approximation, not a normative compliance report.
use super::*;

impl Source<'_> {
    pub(in super::super) fn raft(
        &self,
        line: &Line,
        site: &plinth::Site,
        rsi: f64,
        climate: Option<&plinth::Month>,
        floors: &[ground::Reading],
    ) -> Result<Model> {
        let l = self.l;
        let t = climate.context(l.t(
            "Monatsmittel für die Bodentemperatur prüfen.",
            "Verificare le medie mensili per la temperatura del terreno.",
        ))?;
        let data = &site.joint;
        let a = self.arm(line.parts.first().context("FEM · A")?, "A", 0.13)?;
        let b = self.arm(&site.key, "B", 0.17)?;
        let rd=floors.iter().find(|r|r.link.detail==Some(data.spec.row)&&r.link.keys.contains(&site.key))
            .filter(|r|r.matched && r.link.first()==Some(14) && !r.link.wall && !r.link.over_basement)
            .context(l.t("Bodenplatte und Zeile 14 oder 15 in der detaillierten Erdreichrechnung abgleichen.",
               "Verificare platea e riga 14 o 15 nel calcolo analitico del terreno."))?;
        let area = rd.area.filter(|v| *v > 0.).context("FEM · A")?;
        let perimeter = rd.perimeter.filter(|v| *v > 0.).context("FEM · P")?;
        let width = rd.characteristic.context("FEM · B′")?;
        let hg = rd.hg.filter(|v| *v > 0.).context("FEM · Hg")?;
        let x = 0.5 * width;
        let far = 2.5 * width;
        let z = -data.drop_m();
        let bottom = -b.d - far;
        ensure!(
            (width - 2. * area / perimeter).abs() < 1e-6
                && x >= a.d + b.reach
                && far >= 3.
                && bottom >= -100.
                && data
                    .rim
                    .is_none_or(|v| v.width_m < far && z - v.depth_m > bottom),
            "{}",
            l.t(
                "Bezugsmaß B′ oder Ausdehnung des Erdreichblocks prüfen.",
                "Verificare la dimensione B′ e l’estensione del blocco di terreno."
            )
        );
        ensure!(
            rd.speed == Some(0.)
                && rd.depth.is_some_and(|d| d >= z - bottom)
                && rd.hg_water.is_some_and(|v| (v - hg).abs() < 1e-6),
            "{}",
            l.t(
                "Strömung oder Grundwasser im Schnitt gesondert untersuchen.",
                "Verificare separatamente il moto o la falda nella sezione."
            )
        );
        ensure!(
            rd.width.is_some_and(|w| (w - a.d).abs() <= 0.002),
            "{}",
            l.t(
                "Wanddicke und Erdreichblatt abgleichen.",
                "Verificare lo spessore della parete nel foglio terreno."
            )
        );
        let mount = match line.kind {
            Kind::Ground => None,
            Kind::Threshold => Some(
                placement::lookup(self.survey, line)
                    .context(l.t(
                        "Für die Schwelle das Rahmenprofil und die Auflagerfuge ergänzen.",
                        "Per la soglia definire il telaio e il giunto di appoggio.",
                    ))?
                    .resolve(self.c, line, a.d, l)?,
            ),
            _ => bail!("FEM · F2"),
        };
        let cut = data.cut(b.d, a.d, mount.as_ref().map(|m| m.x_m), l)?;
        let mut d = Drawing::new(
            if mount.is_some() {
                Form::Threshold
            } else {
                Form::Raft
            },
            t.outside_c,
            rsi,
        );
        d.model.soil = Some(Soil {
            joint: data.clone(),
            climate: t.clone(),
            area_m2: area,
            perimeter_m: perimeter,
            characteristic_m: width,
            hg_w_k: hg,
            left_m: -far,
            bottom_m: bottom,
            right_m: x,
            wall_m: a.d,
            slab_m: b.d,
        });
        d.model.surface.soil_c = Some(t.ground_c);
        let earth = Layer {
            code: "S".into(),
            material: l.t("Erdreich", "Terreno").into(),
            width_m: far,
            lambda: cut.lambda,
            branch: None,
        };
        if let Some(spec) = data.rim {
            let layer = Layer {
                code: "P".into(),
                material: l
                    .t("Vertikale Randdämmung", "Isolamento perimetrale verticale")
                    .into(),
                width_m: spec.width_m,
                lambda: spec.lambda(),
                branch: None,
            };
            d.area(&layer, [cut.x0, cut.y0], [cut.x1, cut.y1]);
            d.area(&earth, [cut.x0, bottom], [cut.x1, cut.y0]);
            d.model.layers.push(layer);
        }
        let start = cut.x1;
        d.area(&earth, [-far, bottom], [cut.x0, z]);
        d.area(&earth, [start, bottom], [x, -b.d]);
        d.model.layers.push(earth);
        // Keep real material edges, omitting the auxiliary subdivisions of the soil.
        d.model.interfaces.push([[start, -b.d], [start, 0.]]);
        if data.rim.is_some() {
            d.model.interfaces.extend([
                [[cut.x0, z], [cut.x0, cut.y0]],
                [[cut.x0, cut.y0], [start, cut.y0]],
            ]);
            let lower = if data.spec.continuous { -b.d } else { z };
            if lower != cut.y0 {
                d.model.interfaces.push([[start, cut.y0], [start, lower]]);
            }
        }
        let seat = data.seat(
            &cut,
            mount.as_ref().map_or(a.d, |m| m.x_m + m.depth_m),
            b.layers.iter().map(|v| (v.code.as_str(), v.width_m)),
            l,
        )?;
        if let Some(q) = &seat {
            let layer = Layer {
                code: "T".into(),
                material: q.support.caption(l),
                width_m: -q.y0,
                lambda: q.support.lambda,
                branch: None,
            };
            d.area(&layer, [q.x0, q.y0], [q.x1, 0.]);
            d.model
                .interfaces
                .extend([[[q.x0, q.y0], [q.x1, q.y0]], [[q.x1, q.y0], [q.x1, 0.]]]);
            d.model.layers.push(layer);
        }
        let mut y = -b.d;
        for layer in &b.layers {
            let left = seat.as_ref().map_or(start, |q| q.start(y));
            d.area(layer, [left, y], [x, y + layer.width_m]);
            d.model.interfaces.push([[left, y], [x, y]]);
            y += layer.width_m;
        }
        d.model.interfaces.push([[0., 0.], [x, 0.]]);
        d.edge([-far, z], [-far, bottom], Adiabatic, 0.);
        d.edge([-far, bottom], [x, bottom], Side::Soil, 0.);
        d.edge([x, bottom], [x, 0.], Adiabatic, 0.);
        d.edge([-far, z], [0., z], Outside, 0.04);
        d.edge([0., z], [0., 0.], Outside, 0.04);
        let start = if let Some(m) = mount {
            d.threshold(m, l)?
        } else {
            d.vertical(&a, 0., a.reach, false);
            d.edge([0., 0.], [0., a.reach], Outside, 0.04);
            d.edge([0., a.reach], [a.d, a.reach], Adiabatic, 0.);
            d.edge([a.d, a.reach], [a.d, 0.], Inside, 0.13);
            let mut cursor = 0.;
            for v in &a.layers {
                cursor += v.width_m;
                d.model.interfaces.push([[cursor, 0.], [cursor, a.reach]]);
            }
            d.model.references.push(a.reference("A", a.reach - z));
            d.model.layers.extend(a.layers);
            a.d
        };
        d.edge([start, 0.], [x, 0.], Inside, 0.17);
        // Use the analytical coefficient of this exact floor, before any
        // linear correction and including any perimeter insulation.
        d.model.references.push(Reference {
            arm: "B".into(),
            length_m: x,
            rsi: b.rsi,
            rse: b.rse,
            u_w_m2k: hg / area,
        });
        d.model.layers.extend(b.layers);
        d.model.surface.regions = d.model.loss.regions.clone();
        Ok(d.model)
    }
}

impl Drawing {
    fn threshold(&mut self, m: placement::Mount, l: Lang) -> Result<f64> {
        let [frame, joint, lining] = Self::profile_layers(&m, l)?;
        let x = m.x_m;
        let u = x + m.depth_m;
        let g = m.gap_m;
        let y = g + m.cover_m;
        let h = y + m.visible_m;
        self.area(&joint, [x, 0.], [u, g]);
        self.area(&lining, [0., 0.], [x, y]);
        self.area(&frame, [x, g], [u, h]);
        self.edge([0., 0.], [0., y], Outside, 0.04);
        self.edge([0., y], [x, y], Outside, 0.04);
        self.edge([x, y], [x, h], Outside, 0.04);
        self.edge([x, h], [u, h], Adiabatic, 0.);
        self.edge([u, h], [u, g], Inside, 0.13);
        self.model.surface.edges.last_mut().context("FEM · Rsi")?.r = 0.13;
        self.edge([u, g], [u, 0.], Inside, 0.13);
        self.model
            .interfaces
            .extend([[[x, 0.], [x, y]], [[x, g], [u, g]]]);
        self.model.references.push(Reference {
            arm: "F".into(),
            length_m: m.visible_m,
            u_w_m2k: m.uf,
            rsi: 0.13,
            rse: 0.04,
        });
        self.model.layers.extend([frame, joint, lining]);
        self.model.mount = Some(m);
        Ok(u)
    }
}
