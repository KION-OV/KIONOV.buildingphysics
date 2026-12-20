use super::{
    frame::{App, Page},
    pages::{band, n, opt, summary, table},
    style::*,
};
use crate::{
    engine::thermal::junction_mesh::{Estimate, estimate},
    junctions::{Inventory, Rule},
    model::{Case, Lang},
    store::fingerprint,
};
use egui::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Navigator {
    pub mode: usize,
    filter: usize,
    index: usize,
    stamp: String,
    data: Option<Inventory>,
    results: BTreeMap<String, Option<Estimate>>,
    editing: String,
    draft: Rule,
}
impl Navigator {
    pub(super) fn select(&mut self,i:usize){self.filter=0;self.index=i;}
    fn refresh(&mut self, c: &Case) {
        let sig = fingerprint(&(&c.model, &c.parts, &c.fabric, &c.bridges));
        if self.stamp != sig {
            self.stamp = sig;
            let data = c.junctions();
            self.index = self.index.min(data.keys.len().saturating_sub(1));
            self.data = Some(data);
            self.results.clear();
            self.editing.clear();
        }
    }
    fn draw(&mut self, ui: &mut Ui, area: Rect, l: Lang, c: &Case, visible: &[usize]) {
        let g = &self.data.as_ref().unwrap().graph;
        let p = ui.painter().with_clip_rect(area);
        panel(&p, area);
        let xy =
            |[x, y, z]: [f64; 3]| vec2((x - 0.65 * y) as f32, (0.32 * x + 0.49 * y - z) as f32);
        let mut bounds = Rect::NOTHING;
        for line in &g.lines {
            for q in [line.a, line.b] {
                bounds = bounds.union(Rect::from_center_size(xy(q).to_pos2(), Vec2::ZERO));
            }
        }
        let scale = ((area.width() - 48.) / bounds.width().max(0.1))
            .min((area.height() - 70.) / bounds.height().max(0.1))
            .max(0.01);
        let point = |v| area.center() + (xy(v) - bounds.center().to_vec2()) * scale;
        let response = ui.interact(area, ui.id().with("physical-map"), Sense::click());
        let mut closest = (9f32, None);
        for line in &g.lines {
            p.line_segment([point(line.a), point(line.b)], Stroke::new(1.1_f32, LINE));
        }
        let data = self.data.as_ref().unwrap();
        for &i in visible {
            let line = &g.lines[i];
            let a = point(line.a);
            let b = point(line.b);
            let col = if c.bridges.values.contains_key(&data.keys[i]) {
                PET
            } else {
                WARM
            };
            p.line_segment([a, b], Stroke::new(1.8_f32, col));
            if let Some(q) = response.hover_pos() {
                let v = b - a;
                let d =
                    q.distance(a + v * ((q - a).dot(v) / v.length_sq().max(1e-8)).clamp(0., 1.));
                if d < closest.0 {
                    closest = (d, Some(i));
                }
            }
        }
        if let Some(i) = closest.1 {
            if response.clicked() {
                self.index = i;
            }
            let line = &g.lines[i];
            response.on_hover_text(format!(
                "{} · {} · {} m",
                line.kind.name(l == Lang::It),
                line.label(),
                l.num(line.metres, 2)
            ));
        }
        if let Some(v) = g.lines.get(self.index) {
            let ab = [point(v.a), point(v.b)];
            p.line_segment(ab, Stroke::new(4.5_f32, NAV));
            for q in ab {
                p.circle_filled(q, 4.0, NAV);
            }
        }
        txt(
            &p,
            area.left() + 15.,
            area.top() + 17.,
            l.t(
                "Orange · offen     Petrol · belegt     Dunkel · Auswahl",
                "Arancio · aperto     Petrolio · assegnato     Scuro · selezione",
            ),
            font(12.),
            DIM,
        );
    }
}
impl App {
    pub(super) fn building_bridges(&self) -> bool {
        self.page == Page::Bridge && !self.study.project.component && self.joint.mode != 2
    }
    pub(super) fn joint_page(&mut self, ui: &mut Ui, r: &mut Rect) -> bool {
        if self.study.project.component {
            return false;
        }
        let l = self.lang();
        let it = l == Lang::It;
        let c = self.study.case();
        let j = &mut self.joint;
        band(
            ui,
            r,
            "bridge-mode",
            &[
                l.t("Anschlüsse", "Nodi"),
                l.t("Gebäude 3D", "Edificio 3D"),
                l.t("Fuge und Anker", "Giunto e ancoraggio"),
            ],
            &mut j.mode,
        );
        if j.mode == 2 {
            return false;
        }
        j.refresh(c);
        let data = j.data.as_ref().unwrap();
        let g = &data.graph;
        summary(
            ui,
            r,
            &[
                (l.t("Anschlüsse", "Nodi"), g.lines.len().to_string()),
                (l.t("Länge", "Lunghezza"), n(l, g.length(), 2, "m")),
                (l.t("ψ offen", "ψ mancanti"), data.open.to_string()),
                (
                    l.t("Σ belegt", "Σ assegnati"),
                    if data.open == g.lines.len() {
                        "–".into()
                    } else {
                        n(l, data.known_h, 3, "W/K")
                    },
                ),
            ],
        );
        band(
            ui,
            r,
            "joint-filter",
            &[
                l.t("Alle", "Tutti"),
                l.t("Wände", "Pareti"),
                l.t("Decken", "Solai"),
                l.t("Öffnungen", "Aperture"),
                l.t("Offen", "Aperti"),
            ],
            &mut j.filter,
        );
        let visible = g
            .lines
            .iter()
            .enumerate()
            .filter(|(i, q)| {
                j.filter == 0
                    || j.filter == q.kind.group()
                    || j.filter == 4 && !c.bridges.values.contains_key(&data.keys[*i])
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if visible.is_empty() {
            txt(
                ui.painter(),
                r.left() + 10.,
                r.top() + 25.,
                l.t("Keine passenden Anschlüsse", "Nessun nodo corrispondente"),
                font(14.),
                DIM,
            );
            return true;
        }
        if !visible.contains(&j.index) {
            j.index = visible[0];
        }
        if j.mode == 1 {
            j.draw(ui, *r, l, c, &visible);
            return true;
        }
        let rows = visible
            .iter()
            .map(|&i| {
                let q = &g.lines[i];
                let psi = c.bridges.values.get(&data.keys[i]).map(|v| v.psi);
                let floor = c
                    .model
                    .shell
                    .levels
                    .get(q.floor)
                    .map(|v| v.name.clone())
                    .unwrap_or_else(|| format!("{:02}", q.floor));
                vec![
                    q.kind.name(it).into(),
                    floor,
                    q.label(),
                    l.num(q.metres, 2),
                    opt(l, psi, 3, ""),
                    opt(l, psi.map(|v| v * q.metres), 3, ""),
                ]
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(
            ui,
            *r,
            "joint-lines",
            &[
                (l.t("Anschluss", "Nodo"), 0.245),
                (l.t("Ebene", "Piano"), 0.135),
                (l.t("Bauteile", "Elementi"), 0.26),
                ("m", 0.10),
                ("ψ W/mK", 0.14),
                ("H W/K", 0.12),
            ],
            &rows,
            visible.iter().position(|&i| i == j.index),
        ) {
            j.index = visible[i];
        }
        true
    }
    pub(super) fn inspect_joint(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let it = l == Lang::It;
        let locked = self.reference(ui);
        let c = &mut self.study.project.cases[self.study.selected];
        let j = &mut self.joint;
        j.refresh(c);
        let data = j.data.as_ref().unwrap();
        for issue in data.graph.issues.iter().take(3) {
            ui.colored_label(WARN, issue);
        }
        let Some(line) = data.graph.lines.get(j.index) else {
            return;
        };
        let key = &data.keys[j.index];
        let refs = data.keys.iter().filter(|k| *k == key).count();
        let value = c.bridges.values.get(key);
        if j.editing != *key {
            j.editing = key.clone();
            j.draft = value.cloned().unwrap_or_default();
        }
        if ui.button(l.t("Feuchte untersuchen","Analizza umidità")).clicked(){
            self.moisture_joints.mode=1;
            self.moisture_joints.index=j.index;
            self.moisture_joints.filter=0;
            self.go(Page::Hygro);
            return;
        }
        tag(ui, &line.label());
        ui.label(
            RichText::new(line.kind.name(it))
                .font(title(20.))
                .color(INK),
        );
        pair(ui, l.t("Länge", "Lunghezza"), n(l, line.metres, 3, "m"));
        if let Some(a) = line.angle {
            pair(ui, l.t("Winkel", "Angolo"), n(l, a, 1, "°"));
        }
        for &idx in &line.zones {
            let z = &c.model.zones[idx];
            text(ui, &z.name);
            if c.model.shell.boundary.unheated.contains(&z.id) {
                text(ui, l.t("Unbeheizt", "Non riscaldato"));
            }
        }
        if c.buried(line) {
            text(ui, l.t("Erdkontakt", "Terreno"));
        }
        for k in &line.parts {
            if let Some(spec) = c.parts.get(k) {
                text(
                    ui,
                    &format!(
                        "{} · {}",
                        spec.part.code(),
                        spec.part
                            .name
                            .split(" / ")
                            .nth(it as usize)
                            .unwrap_or(&spec.part.name)
                    ),
                );
            }
        }
        ui.collapsing(l.t("Koordinaten in m", "Coordinate in m"), |u| {
            for q in [line.a, line.b] {
                u.monospace(format!("{:.3} / {:.3} / {:.3}", q[0], q[1], q[2]));
            }
        });
        ui.separator();
        let est = j
            .results
            .entry(key.clone())
            .or_insert_with(|| estimate(c, line));
        if let Some(m) = est {
            heading(
                ui,
                l.t("2D-Vorschau · idealisiert", "Anteprima 2D · ideale"),
            );
            pair(ui, "ψ", n(l, m.psi, 4, "W/(mK)"));
            pair(ui, "ψ × L", n(l, m.psi * line.metres, 4, "W/K"));
            pair(ui, "Δψ · 40 → 20 mm", n(l, m.delta, 5, "W/(mK)"));
            pair(ui, "fRsi", l.num(m.factor, 4));
            pair(
                ui,
                "Tsi min",
                n(
                    l,
                    c.fabric.outside + m.factor * (c.fabric.inside - c.fabric.outside),
                    2,
                    "°C",
                ),
            );
            if m.parallel {
                text(
                    ui,
                    l.t("Parallele Lagen gemittelt", "Strati paralleli mediati"),
                );
            }
            text(
                ui,
                l.t(
                    "Achsmaß · 1 m Schenkel. Vorschau ohne Übernahme in die Bilanz.",
                    "Assi · bracci da 1 m. Anteprima esclusa dal bilancio.",
                ),
            );
        } else {
            text(
                ui,
                l.t(
                    "Für diesen Anschluss fehlt ein passendes 2D-Detail.",
                    "Serve un dettaglio 2D per questo nodo.",
                ),
            );
        }
        pair(ui, "ΔH / 0,01 W/(mK)", n(l, 0.01 * line.metres, 4, "W/K"));
        ui.separator();
        heading(ui, l.t("Kennwert mit Quelle", "Valore con fonte"));
        text(
            ui,
            &format!(
                "{} {}",
                refs,
                l.t("gleiche Anschlüsse", "nodi dello stesso tipo")
            ),
        );
        ui.add_enabled_ui(!locked, |u| {
            val(u, "ψ", &mut j.draft.psi, -5., 100., 0.001, "W/(mK)");
            field(
                u,
                l.t("Quelle und Detail", "Fonte e dettaglio"),
                &mut j.draft.source,
            );
            if u.add_enabled(
                !j.draft.source.trim().is_empty() && j.draft.source.len() <= 1000,
                Button::new(l.t("Für diesen Typ speichern", "Salva per questo tipo")),
            )
            .clicked()
            {
                c.bridges.values.insert(key.clone(), j.draft.clone());
                self.dirty = true;
            }
            if c.bridges.values.contains_key(key)
                && u.button(l.t("Wert entfernen", "Rimuovi valore")).clicked()
            {
                c.bridges.values.remove(key);
                self.dirty = true;
            }
            if u.add_enabled(
                data.complete() || c.bridges.active,
                Checkbox::new(
                    &mut c.bridges.active,
                    l.t("In Bilanz verwenden", "Usa nel bilancio"),
                ),
            )
            .changed()
            {
                self.dirty = true;
            }
        });
        text(
            ui,
            if c.bridges.active {
                l.t(
                    "Liste ersetzt pauschales ψ × L. χ bleibt erhalten.",
                    "Elenco al posto di ψ × L globale. χ resta attivo.",
                )
            } else {
                l.t("Bilanz nutzt den Ansatz aus Wärmeschutz. Liste erst mit allen Quellen aktivierbar.","Bilancio secondo Isolamento termico. Per attivare servono tutte le fonti.")
            },
        );
    }
}
