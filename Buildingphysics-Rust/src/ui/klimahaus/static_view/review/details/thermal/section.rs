//! Read-only section preview. Invalidate the result as soon as the position,
//! study, boundary condition or assembly changes.
use super::*;
use crate::{
    engine::Cancel,
    klimahaus::static137::review::joint::numerical::{
        Model, Solution, Source,
        map::{self, Map},
    },
};
use egui::{Color32, TextureHandle, pos2, vec2};

pub(super) enum Open {
    Single,
    Overview(Option<std::sync::Arc<Solution>>),
}

struct View {
    model: Model,
    solution: std::sync::Arc<Solution>,
    map: Map,
    other: Option<Map>,
    full: bool,
    texture: Option<TextureHandle>,
}
#[derive(Default)]
pub(super) struct Panel {
    key: String,
    edit: Option<focus::Request>,
    open: bool,
    task: Option<Job<View>>,
    cancel: Cancel,
    view: Option<View>,
    error: String,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.cancel.stop();
    }
}

impl Panel {
    pub(super) fn take_edit(&mut self) -> Option<focus::Request> {
        self.edit.take()
    }
    pub(super) fn opened(&self) -> bool {
        self.open
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        cfg: &Settings,
        s: &Summary,
        r: &Row,
        face: Face,
        floors: &[crate::klimahaus::static137::ground::Reading],
        scope: &str,
        limit: Option<f64>,
        mode: Open,
    ) -> bool {
        let overview = matches!(mode, Open::Overview(_));
        let key = format!("{scope}/{}/{face:?}/{:?}", r.link.place, s.coldest);
        if key != self.key {
            *self = Self::default();
            self.key = key;
        }
        let mut start = false;
        if !self.open {
            start = overview
                || row(
                    ui,
                    "kh-fem-calc",
                    "thermometer",
                    l.t("2D-Schnitt berechnen", "Calcola sezione 2D"),
                );
            if !start {
                return false;
            }
            self.open = true;
        }
        if start && self.view.is_none() {
            self.error.clear();
            self.cancel = Cancel::default();
            let cancel = self.cancel.clone();
            let result = Source::new(c, cfg, l)
                .prepare(s, r, face, floors)
                .map_err(|e| format!("{e:#}"))
                .and_then(|model| {
                    work(move || {
                        let solution = match mode {
                            Open::Overview(Some(solution))
                                if solution.result.model_sha256 == model.fingerprint() =>
                            {
                                solution
                            }
                            _ => std::sync::Arc::new(model.solve(&cancel)?),
                        };
                        cancel.check()?;
                        let map = Map::render(&model, &solution.field);
                        let other = (model.mount.is_some() || model.soil.is_some())
                            .then(|| Map::overview(&model, &solution.field));
                        Ok(View {
                            other,
                            full: false,
                            model,
                            solution,
                            map,
                            texture: None,
                        })
                    })
                });
            match result {
                Ok(job) => self.task = Some(job),
                Err(err) => self.error = err,
            }
        }
        if let Some(result) = poll(ui, &mut self.task) {
            start = true;
            match result {
                Ok(view) => self.view = Some(view),
                Err(err) => self.error = err,
            }
        }
        let running = self.task.is_some();
        let back = if running {
            l.t("Berechnung abbrechen", "Interrompi calcolo")
        } else if overview {
            l.t("Zur 2D-Übersicht", "Torna al riepilogo 2D")
        } else {
            l.t(
                "Zurück zur Temperaturprüfung",
                "Torna alla verifica della temperatura",
            )
        };
        if start && ui.ctx().screen_rect().height() < 810. {
            ui.scroll_to_rect(
                egui::Rect::from_min_size(ui.next_widget_position(), vec2(1., 36.)),
                Some(egui::Align::TOP),
            );
        }
        if action(
            ui,
            "kh-fem-back",
            back,
            if running { "stop" } else { "back" },
            false,
        ) || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.open = false;
            if running {
                self.cancel.stop();
                self.task = None;
            }
            return false;
        }
        if running {
            ui.horizontal(|ui| {
                ui.spinner();
                text(
                    ui,
                    l.t(
                        "Zwei Randbedingungen und Netzverfeinerung …",
                        "Due condizioni al contorno e raffinamento della griglia …",
                    ),
                );
            });
        }
        if !running && let Some(edit) = focus::Edit::actions(ui, l, r) {
            self.edit = Some(focus::Request {
                scope: scope.into(),
                place: r.link.place.clone(),
                edit,
            });
            ui.ctx().request_repaint();
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        if let Some(v) = &mut self.view {
            v.show(ui, l, r, limit);
        }
        true
    }
}

impl View {
    fn plot(&mut self, ui: &mut Ui, l: Lang, width: f32) {
        let size = [map::WIDTH, map::HEIGHT];
        let tex = self.texture.get_or_insert_with(|| {
            ui.ctx().load_texture(
                "kh-2d-t",
                egui::ColorImage::from_rgb(size, &self.map.rgb),
                egui::TextureOptions::LINEAR,
            )
        });
        let height = width * map::HEIGHT as f32 / map::WIDTH as f32;
        let zoom = self.other.is_some();
        let (box_, resp) = ui.allocate_exact_size(
            vec2(width, height + 33.),
            if zoom {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let resp = if zoom {
            resp.on_hover_cursor(if self.full {
                egui::CursorIcon::ZoomIn
            } else {
                egui::CursorIcon::ZoomOut
            })
        } else {
            resp
        };
        let toggle = resp.clicked();
        let target = Rect::from_min_size(box_.min, vec2(width, height));
        let p = ui.painter();
        p.image(
            tex.id(),
            target,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        if let Some(pt) = resp.hover_pos().filter(|v| target.contains(*v)) {
            let pos = (pt - target.min) / width;
            let at = self.map.to_point(
                pos.x as f64 * map::WIDTH as f64,
                pos.y as f64 * map::WIDTH as f64,
            );
            if let Some(t) = self.solution.field.sample(at) {
                resp.on_hover_text(format!(
                    "{} °C\nx  {} m   y  {} m",
                    l.num(t, 3),
                    l.num(at[0], 4),
                    l.num(at[1], 4)
                ));
            }
        }
        if zoom && width >= 220. {
            p.text(
                box_.center_bottom(),
                egui::Align2::CENTER_BOTTOM,
                if self.full {
                    l.t("Ausschnitt", "Dettaglio")
                } else {
                    l.t("Gesamtschnitt", "Intera sezione")
                },
                bold(12.),
                PET,
            );
        }
        if toggle && let Some(map) = &mut self.other {
            std::mem::swap(&mut self.map, map);
            self.full = !self.full;
            self.texture = None;
            ui.ctx().request_repaint();
        }
        for i in 0..96 {
            let [r, g, b] = map::colour(i as f64 / 95.);
            let left = target.left() + i as f32 * width / 96.;
            p.rect_filled(
                Rect::from_min_size(
                    pos2(left, target.bottom() + 3.),
                    vec2(width / 96. + 0.6, 6.),
                ),
                0,
                Color32::from_rgb(r, g, b),
            );
        }
        for (pt, c, align) in [
            (
                box_.left_bottom(),
                self.model.surface.outside_c,
                egui::Align2::LEFT_BOTTOM,
            ),
            (
                box_.right_bottom(),
                self.model.surface.inside_c,
                egui::Align2::RIGHT_BOTTOM,
            ),
        ] {
            p.text(pt, align, format!("{} °C", l.num(c, 2)), font(12.), DIM);
        }
    }

    fn values(&self, ui: &mut Ui, l: Lang, r: &Row, limit: Option<f64>) {
        let x = &self.solution.result;
        let t = x.temperature.fine.surface;
        let samples = x.samples();
        let low = samples
            .is_some_and(|p| p.below(r.minimum) == Some(true) || p.below(limit) == Some(true));
        let uncertain = samples
            .and_then(|p| p.warning(l, r.minimum, limit))
            .is_some();
        tag(ui, l.t("Innenoberfläche", "Superficie interna"));
        ui.label(
            egui::RichText::new(format!("{} °C", l.num(t.c, 3)))
                .font(bold(23.))
                .color(if low || uncertain || !x.converged {
                    WARN
                } else {
                    PET
                }),
        );
        if low {
            ui.label(
                egui::RichText::new(l.t(
                    "2D-Vorprüfung · unter Grenzwert",
                    "Preverifica 2D · sotto il limite",
                ))
                .font(bold(13.))
                .color(WARN),
            );
        }
        pair(ui, "fRsi", l.num(t.factor, 5));
        if let Some(v) = r.minimum {
            pair(ui, "4.1 / 5.6", n(l, v, 2, "°C"));
        } else {
            pair(ui, "4.1 / 5.6", l.t("Zu prüfen", "Da verificare"));
        }
        if let Some(v) = limit {
            pair(ui, "A.11", n(l, v, 2, "°C"));
        }
        if let Some(v) = r.surface {
            pair(ui, l.t("Eingetragen", "Inserito"), n(l, v, 2, "°C"));
        }
        pair(ui, "ψe", n(l, x.psi_external_w_mk, 5, "W/(mK)"));
        if let Some(q) = x.heat.fine.flux {
            pair(ui, "L2D", n(l, q.l2d_w_mk, 5, "W/(mK)"));
        }
    }

    fn show(&mut self, ui: &mut Ui, l: Lang, r: &Row, limit: Option<f64>) {
        let width = ui.available_width();
        let wide = width >= 500.;
        ui.add_space(5.);
        if wide {
            ui.horizontal_top(|ui| {
                let plot = (width * 0.49).min(360.);
                self.plot(ui, l, plot);
                ui.add_space(5.);
                ui.vertical(|ui| self.values(ui, l, r, limit));
            });
        } else {
            self.values(ui, l, r, limit);
            self.plot(ui, l, width.min(358.));
        }
        ui.add_space(7.);
        let x = &self.solution.result;
        if !x.converged {
            note(ui,l.t("Netzvergleich offen. Zahlen zur Diagnose, Grenzwert gesondert prüfen.",
                "Confronto griglie aperto. Valori diagnostici, verificare separatamente il limite."),true);
        } else if let Some(pair) = x.samples()
            && let Some(message) = pair.warning(l, r.minimum, limit)
        {
            note(ui, message, true);
            text(ui, &pair.label(l));
        }
        text(ui, &self.model.note(l));
        if let Some(b) = &self.model.soil {
            super::raft::boundary(ui, l, b);
        }
        if let (Some(q), Some(p)) = (&self.model.mount, &x.installation) {
            heading(
                ui,
                l.t("Temperaturen an der Fuge", "Temperature del giunto"),
            );
            note(ui, &q.label(l), q.assumed);
            pair(
                ui,
                if self.model.soil.is_some() {
                    l.t("An der Bodenplatte", "Lato platea")
                } else {
                    l.t("Am Wandrand", "Lato parete")
                },
                n(l, p.wall.c, 3, "°C"),
            );
            pair(
                ui,
                l.t("Am Rahmenrand", "Lato telaio"),
                n(l, p.frame.c, 3, "°C"),
            );
            pair(
                ui,
                l.t("Freier Rahmen · 1D", "Telaio isolato · 1D"),
                n(l, p.frame_1d_c, 3, "°C"),
            );
            pair(ui, "Uf", n(l, q.uf, 3, "W/(m²K)"));
            pair(
                ui,
                l.t("Fuge / Überdeckung", "Giunto / sormonto"),
                format!(
                    "{} / {} mm",
                    l.num(q.gap_m * 1000., 1),
                    l.num(q.cover_m * 1000., 1)
                ),
            );
            text(ui,l.t("Das Ersatzprofil bildet die Einbausituation vereinfacht ab. Glas, Abstandshalter und Türfüllung gehören zur Produktrechnung.",
                "Il telaio equivalente semplifica la posa. Vetro, distanziatore e pannello della porta rientrano nel calcolo del prodotto."));
        }
        if x.homogenised {
            note(
                ui,
                l.t(
                    "Parallele Schichten sind anteilig gemittelt. Stege im Detail prüfen.",
                    "Strati paralleli mediati per area. Verificare i montanti in dettaglio.",
                ),
                true,
            );
        }
        text(ui,l.t("Vorprüfung mit Außenmaßen. Die Markierung zeigt das Minimum. Die Bilanz und die Belege bleiben unverändert.",
            "Verifica preliminare con dimensioni esterne. Il punto indica il minimo. Bilancio e documenti restano invariati."));
        let t = x.temperature.fine.surface;
        let info = &x.temperature;
        heading(ui, l.t("Randbedingungen und Netz", "Condizioni e griglia"));
        pair(
            ui,
            l.t("Innen / außen", "Interno / esterno"),
            format!(
                "{} / {} °C",
                l.num(self.model.surface.inside_c, 1),
                l.num(self.model.surface.outside_c, 3)
            ),
        );
        if let Some(q) = self
            .model
            .surface
            .edges
            .iter()
            .filter(|q| q.side == crate::engine::fem::Side::Inside)
            .max_by(|a, b| a.r.total_cmp(&b.r))
        {
            if self.model.mount.is_some() {
                pair(
                    ui,
                    l.t("Rsi opak / Rahmen", "Rsi opaco / telaio"),
                    format!("{} / 0,13 m²K/W", l.num(q.r, 2)),
                );
                pair(ui, "Rse", "0,04 m²K/W");
            } else {
                pair(ui, "Rsi / Rse", format!("{} / 0,04 m²K/W", l.num(q.r, 2)));
            }
        }
        pair(
            ui,
            "x / y",
            format!("{} / {} m", l.num(t.at[0], 4), l.num(t.at[1], 4)),
        );
        pair(
            ui,
            l.t("Dreiecke", "Triangoli"),
            format!("{} / {}", info.coarse.elements, info.fine.elements),
        );
        pair(ui, "Δθsi", n(l, info.surface_delta_k, 5, "K"));
        pair(ui, "ΔfRsi", l.num(info.factor_delta, 6));
        if let Some(q) = x.heat.flow_delta {
            pair(ui, "ΔΦ", n(l, 100. * q, 5, "%"));
        }
        pair(ui, "Σ U·l", n(l, x.reference_w_mk, 5, "W/(mK)"));
        text(
            ui,
            l.t(
                "Die Projektmappe enthält das vollständige Rechenblatt unter Berechnung → FEM.",
                "Il fascicolo contiene la scheda completa in Berechnung → FEM.",
            ),
        );
    }
}
