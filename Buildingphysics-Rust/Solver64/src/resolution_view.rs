use super::*;

/// A geometry check only. Always clear the readout when the grid or probe
/// list changes, including edits made from the heating/rain panel.
impl Studio {
    pub(super) fn inspect_resolution(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui|{
            if ui.button("Messauflösung prüfen").on_hover_text("Ermittelt die tatsächlichen Rechenzellen und die räumliche Mittelung je Messstelle.").clicked(){
                match crate::solver::mesh_audit(&self.p){
                  Ok(a)=>{
                      let n=a["active_cells"].as_u64().unwrap_or_default();
                      self.mesh_info=Some(a);
                      self.report(format!("Messauflösung für {n} Rechenzellen ermittelt"),false);
                  }
                  Err(e)=>{self.mesh_info=None;self.report(format!("{e:#}"),true);}
                }
            }
            if ui.button("Zellgrenzen als CSV").on_hover_text("Alle aktiven Zellen vor dem Rechnen exportieren. Zell- und Materialnummern beginnen bei null.").clicked()
              && let Some(path)=rfd::FileDialog::new().set_file_name("Zellgrenzen.csv").save_file(){
                match crate::solver::mesh_cells_csv(&self.p,&path){
                    Ok(())=>self.report("Zellgrenzen gespeichert",false),
                    Err(e)=>self.report(format!("{e:#}"),true)
                }
            }
        });
        let mut pick = None;
        if let Some(a) = &self.mesh_info {
            let dim = if self.p.is_3d { 3 } else { 2 };
            let mm = |r: &serde_json::Value| -> String {
                (0..dim)
                    .map(|k| format!("{:.2}", r[k].as_f64().unwrap_or(0.)))
                    .collect::<Vec<_>>()
                    .join(" × ")
            };
            let pct = |value: &serde_json::Value| match value.as_f64() {
                Some(x) if x > 0.999 && x < 1. => ">99,9 %".to_string(),
                Some(x) if x > 0. && x < 0.001 => "<0,1 %".to_string(),
                Some(x) => format!("{:.1} %", 100. * x).replace('.', ","),
                None => "–".to_string(),
            };
            ui.small(format!(
                "Kleinste Zellbreite je Achse · {} mm",
                mm(&a["min_cell_mm"]).replace('.', ",")
            ));
            if let Some(probes) = a["probes"].as_array()
                && !probes.is_empty()
            {
                ui.small("Die Werte einer Zelle gelten für ihr gesamtes Volumen. Eine Randzelle mittelt auch über Bereiche außerhalb des Fühlers.");
                egui::ScrollArea::vertical().id_salt("Aufloesung").max_height(240.).show(ui,|ui|{
                    for (i,p)in probes.iter().enumerate(){
                        let name=p["name"].as_str().unwrap_or("Messung");
                        let cells=p["cells"].as_u64().unwrap_or(0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui|{
                            if ui.selectable_label(self.marker==Some(i),RichText::new(name).strong()).on_hover_text("Im Modell markieren").clicked(){
                                pick=Some(i);
                            }
                            ui.label(if cells==1{"1 Zelle".to_string()}else{format!("{cells} Zellen")});
                            if p["covered_fraction"].as_f64().unwrap_or(0.)<1.-1e-7{
                                ui.colored_label(Color32::from_rgb(170,81,28),format!("{} abgedeckt",pct(&p["covered_fraction"])));
                            }
                        });
                        let q=&p["resolution"];
                        let axes=(0..dim).map(|k|format!("{} {}",["X","Y","Z"][k],pct(&q["outside_bounds_by_axis"][k]))).collect::<Vec<_>>().join("   ");
                        ui.small(format!("Soll   {} mm",mm(&p["size_mm"]).replace('.',",")));
                        ui.small(format!("Zellen zusammen   {} mm",mm(&p["effective_width_mm"]).replace('.',",")));
                        ui.small("Außerhalb je Achse");
                        ui.label(axes).on_hover_text("Räumlicher Anteil der Zellmittel außerhalb der jeweiligen Messgrenzen, gewichtet wie die Messung. Bei einem Bohrkern gelten je Achse die Grenzen der umschließenden Box. Diese Anteile dürfen nicht addiert werden.");
                        if dim==3&&q["outside_volume_fraction"].is_number(){
                            ui.small(format!("Außerhalb des Volumens   {}",pct(&q["outside_volume_fraction"])));
                        }
                    }
                });
                ui.small("Die Prozentwerte beschreiben die räumliche Mittelung. Für eine Fehlerabschätzung muss ein feineres Netz durchgerechnet werden.");
            }
        }
        if let Some(i) = pick {
            self.pick_probe(i);
        }
    }
}
