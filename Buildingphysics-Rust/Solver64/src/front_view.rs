use super::*;
use crate::project::MAX_CELLS;

impl Studio {
    pub(super) fn front_options(&mut self, ui: &mut Ui) {
        let single = self.p.split_dimensions() == 1;
        let mut active = self.p.moving_front.is_some();
        let mut q = self.p.moving_front.unwrap_or_default();
        let clicked = ui
            .add_enabled(
                single || active,
                egui::Checkbox::new(&mut active, "Wandernde Feuchtefront verfolgen"),
            )
            .on_disabled_hover_text(
                "Eine Teilungsrichtung auswählen. Die übrigen Koordinaten bleiben erhalten.",
            )
            .changed();
        if active {
            ui.small("Experimentell · Die Rechnung verdichtet vor der Front und legt Zellen in ruhigen Bereichen wieder zusammen. Dauerhafte Bereiche bleiben erhalten.");
            egui::Grid::new("moving-front")
                .spacing([8., 4.])
                .show(ui, |ui| {
                    ui.label("Zielweite");
                    ui.add(
                        egui::DragValue::new(&mut q.width_mm)
                            .speed(0.01)
                            .range(0.01..=100.)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label("Abstand je Seite");
                    ui.add(
                        egui::DragValue::new(&mut q.margin_mm)
                            .speed(0.2)
                            .range(0.0..=1000.)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label("Änderung r. F.");
                    ui.add(
                        egui::DragValue::new(&mut q.rh_pp_per_mm)
                            .speed(0.02)
                            .range(0.00001..=1e5)
                            .suffix(" Pp./mm"),
                    );
                    ui.end_row();
                    ui.label("Änderung Wasser");
                    ui.add(
                        egui::DragValue::new(&mut q.water_per_mm)
                            .speed(0.05)
                            .range(0.00001..=1e6)
                            .suffix(" kg/m³ je mm"),
                    );
                    ui.end_row();
                    ui.label("Netz prüfen alle");
                    ui.add(
                        egui::DragValue::new(&mut q.every_steps)
                            .range(1..=10000)
                            .suffix(" Schritte"),
                    );
                    ui.end_row();
                    ui.label("Höchstens");
                    ui.add(
                        egui::DragValue::new(&mut q.max_cells)
                            .range(1..=MAX_CELLS)
                            .speed(100.)
                            .suffix(" Zellen"),
                    );
                    ui.end_row();
                });
            let dimensions = if self.p.is_3d { 3 } else { 2 };
            let mut bounded = q.region_m.is_some();
            if ui
                .checkbox(&mut bounded, "Front nur in einem Ausschnitt verfolgen")
                .changed()
            {
                q.region_m = bounded.then(|| {
                    [
                        std::array::from_fn(|k| self.p.axes[k][0]),
                        std::array::from_fn(|k| *self.p.axes[k].last().unwrap()),
                    ]
                });
            }
            if let Some([lo, hi]) = &mut q.region_m {
                if let Some(probe)=self.marker.and_then(|m|self.p.probes.get(m))
                    && ui.button(format!("Streifen durch {} wählen",probe.name)).on_hover_text("In Teilungsrichtung die ganze Tiefe, quer 100 mm rings um das Messvolumen.").clicked(){
                    for a in 0..dimensions {
                        let near=self.p.axes[a][0];
                        let far=*self.p.axes[a].last().unwrap();
                        let w=0.1+0.5*probe.size[a];
                        if self.p.refinement_axes[a] {
                            lo[a]=near; hi[a]=far;
                        } else {
                            lo[a]=(probe.xyz[a]-w).max(near);
                            hi[a]=(probe.xyz[a]+w).min(far);
                        }
                    }
                }
                super::inspection::xyz(ui, "Von · mm", lo, dimensions, false);
                super::inspection::xyz(ui, "Bis · mm", hi, dimensions, false);
                ui.small("Das Netz bleibt außerhalb durchgehend. Für den 2∶1-Übergang dürfen auch angrenzende Zellen unterteilt werden.");
            }
            ui.small("Die Steigungen lösen die Verfeinerung aus. Rechenfehler separat durch Halbieren von Zellweite und Zeitschritt prüfen. Die Messauflösung oben bezieht sich auf das Startnetz.");
            if let Err(e) = q.check(&self.p) {
                ui.colored_label(Color32::from_rgb(180, 78, 26), e.to_string());
            }
            if let Some(o) = self.out.as_ref()
                && let Some(s) = o.movement.as_ref()
            {
                ui.strong(format!(
                    "{} Netzwechsel · {} bis {} Zellen",
                    s.changes, s.min_cells, s.max_cells
                ));
                ui.label(format!(
                    "{} Teilungen · {} Vereinigungen · min. {:.4} mm",
                    s.refines, s.merges, s.min_width_mm
                ));
                ui.small(format!("Summe absoluter Übertragungsfehler inkl. Film und Vorlauf {:.2e} kg und {:.2e} J",s.sum_abs_mass_transfer_kg,s.sum_abs_heat_transfer_j));
            }
        }
        let value = active.then_some(q);
        if clicked || value != self.p.moving_front {
            self.p.moving_front = value;
            self.clear();
        }
        if active
            && ui
                .add_enabled(single, egui::Button::new("Mit Frontverfolgung rechnen"))
                .clicked()
        {
            self.begin_run(false);
        }
    }
}
