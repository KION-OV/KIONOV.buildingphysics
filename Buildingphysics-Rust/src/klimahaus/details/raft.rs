//! Local F2 drawing coordinates match the section solver. The deep soil
//! cut is shown only in the thermal field, to keep the edge legible here.
use super::*;

impl Section {
    pub(super) fn raft(
        &mut self,
        site: &plinth::Site,
        b: Vec<Band>,
        w: f64,
        frame: Option<(f64, f64)>,
        l: Lang,
    ) -> bool {
        let s = &site.joint;
        let d = b.iter().map(|q| q.mm / 1000.).sum::<f64>();
        let len = w + 0.52;
        if d < 0.005 {
            self.warning(l.t("Bodenaufbau fehlt.", "Manca la stratigrafia del pavimento."));
            return false;
        }
        let edge = match s.cut(d, w, frame.map(|p| p.0), l) {
            Ok(v) => v,
            Err(e) => {
                self.warning(&format!("{e:#}"));
                return false;
            }
        };
        let seat = match s.seat(
            &edge,
            frame.map_or(w, |p| p.1),
            b.iter().map(|v| (v.id.as_str(), v.mm / 1000.)),
            l,
        ) {
            Ok(v) => v,
            Err(e) => {
                self.warning(&format!("{e:#}"));
                return false;
            }
        };
        if let Some(q) = seat {
            self.draw(b, |a, b| {
                let start = q.start(-d + a);
                vec![
                    p(start, -d + a),
                    p(len, -d + a),
                    p(len, -d + b),
                    p(start, -d + b),
                ]
            });
            let m = q.support;
            self.rect(band_layer(m.lambda), q.x0, q.x1, q.y0, 0., "T", &site.key);
            self.layers.push(Band {
                id: "T".into(),
                source: s.assembly.clone(),
                name: m.caption(l),
                mm: -q.y0 * 1000.,
                conductivity: Some(m.lambda),
                parallel: None,
                extra: false,
                excluded: false,
                limit: None,
                material: None,
            });
            self.note.push(format!(
                "T · {} B{}   /   {} × {} mm   /   {} · {}",
                l.t("ab Oberkante", "dal lato superiore di"),
                m.layer,
                l.num((q.x1 - q.x0) * 1000., 1),
                l.num(-q.y0 * 1000., 1),
                if m.assumed {
                    l.t("Annahme", "Ipotesi")
                } else {
                    l.t("Quelle", "Fonte")
                },
                m.source
            ));
        } else {
            self.horizontal(b, edge.x1, len, -d, 1.);
        }
        self.measure(p(len + 0.06, -d), p(len + 0.06, 0.));
        self.example |= s.assumed();
        let z = -s.drop_m();
        let x = edge.x0;
        let side = x - 0.38;
        let bottom = edge.y0;
        let cut = bottom.min(-d) - 0.17;
        let mut points = vec![p(side, z), p(x, z)];
        if let Some(q) = s.rim {
            points.extend([p(x, bottom), p(edge.x1, bottom)]);
            self.rect("KH-INSULATION", x, edge.x1, bottom, edge.y1, "P", &site.key);
            self.layers.push(Band {
                id: "P".into(),
                source: s.assembly.clone(),
                name: l
                    .t("Vertikale Randdämmung", "Isolamento perimetrale verticale")
                    .into(),
                mm: q.width_m * 1000.,
                conductivity: Some(q.lambda()),
                parallel: None,
                extra: false,
                excluded: false,
                limit: None,
                material: None,
            });
            self.note.push(format!(
                "P · Rn {} m²K/W   /   dn {} mm   /   D {} mm",
                l.num(q.resistance, 3),
                l.num(q.width_m * 1000., 1),
                l.num(q.depth_m * 1000., 1)
            ));
            if s.spec.continuous {
                self.note.push(format!(
                    "P · {} {} mm",
                    l.t(
                        "Bündig bis Fertigfußboden, Höhe",
                        "A filo fino al pavimento finito, altezza"
                    ),
                    l.num(-bottom * 1000., 1)
                ));
            }
        }
        if (bottom + d).abs() > 1e-8 {
            points.push(p(edge.x1, -d));
        }
        points.extend([p(len, -d), p(len, cut), p(side, cut)]);
        // The centroid of the L-shaped polygon can lie in the slab.
        self.poly("KH-SOIL", points, true, "S", &site.key);
        if let Some(shape) = self.shapes.last_mut() {
            shape.anchor = p(side + 0.18, z - 0.14);
        }
        if s.drop_m() >= 0.001 {
            self.measure(p(side + 0.11, z), p(side + 0.11, 0.));
        }
        self.note.push(format!(
            "F2 · {} {} mm   /   S · λ {} W/(mK)",
            l.t(
                "Gelände unter Fertigfußboden",
                "Terreno sotto pavimento finito"
            ),
            l.num(s.spec.drop_mm, 1),
            l.num(edge.lambda, 3)
        ));
        self.note.push(format!(
            "{} · {}",
            if s.spec.assumed {
                l.t("Annahme", "Ipotesi")
            } else {
                l.t("Quelle", "Fonte")
            },
            s.spec.source
        ));
        self.note.push(
            l.t(
                "Auflager und Abdichtung gesondert prüfen.",
                "Verificare a parte appoggio e impermeabilizzazione.",
            )
            .into(),
        );
        true
    }
}
