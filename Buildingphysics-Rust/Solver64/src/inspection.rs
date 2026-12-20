//! Physical measurement volumes, spatial initial conditions and their hourly traces.
use super::*;
use crate::project::{InitialRegion, Probe};

pub(super) fn xyz(ui: &mut Ui, label: &str, v: &mut [f64; 3], dimensions: usize, positive: bool) -> bool {
    ui.small(label);
    let mut dirty = false;
    ui.horizontal_wrapped(|ui| {
        for (i, key) in ["x", "y", "z"].iter().enumerate().take(dimensions) {
            let mut mm = v[i] * 1000.;
            if ui
                .add(
                    egui::DragValue::new(&mut mm)
                        .prefix(format!("{key} "))
                        .speed(0.25)
                        .max_decimals(4)
                        .range(if positive { 0. ..=1e8 } else { -1e8..=1e8 }),
                )
                .changed()
            {
                v[i] = mm / 1000.;
                dirty = true;
            }
        }
    });
    dirty
}
fn footprint(ui:&mut Ui,item:&mut Probe,dims:usize)->bool{
    let old=item.cylinder_axis;
    let mut dirty=false;
    ui.horizontal_wrapped(|ui|{
        ui.selectable_value(&mut item.cylinder_axis,None,"Punkt oder Quader");
        for (i,key) in ["X","Y","Z"].iter().enumerate(){
            ui.selectable_value(&mut item.cylinder_axis,Some(i),format!("Kern {key}"));
        }
    });
    let diameter=old.map(|a|item.size[(a+1)%3]).unwrap_or(0.010);
    let len=old.map(|a|item.size[a]).unwrap_or(0.020);
    if item.cylinder_axis!=old{
        dirty=true;
        if let Some(axis)=item.cylinder_axis{
            item.size=[diameter;3];item.size[axis]=len;
        }else{item.size=[0.;3];}
    }
    if let Some(axis)=item.cylinder_axis{
        let mut d=1000.*item.size[(axis+1)%3];
        let mut length=1000.*item.size[axis];
        let changed=num(ui,"Durchmesser · mm",&mut d,0.001..=100000.,0.25)
            |num(ui,"Bohrlänge · mm",&mut length,0.001..=100000.,0.25);
        if changed{item.size=[d/1000.;3];item.size[axis]=length/1000.;dirty=true;}
        ui.small("Der gesamte Zylinder muss im Bauteil liegen. Materialfilter für eine Ausgabe in Masse-% setzen.");
        if dims==2{ui.small("Im 2D-Schnitt gilt das Material über die gesamte Tiefe als gleichförmig.");}
    }else{
        dirty|=xyz(ui,"Messvolumen in mm · 0 für einen Punkt",&mut item.size,dims,true);
    }
    dirty
}
fn filter(ui: &mut Ui, ms: &[Material], v: &mut Option<usize>) -> bool {
    let start = *v;
    let label = match v {
        None => "Alle Materialien",
        Some(k) => ms
            .get(*k)
            .map(|m| m.name.as_str())
            .unwrap_or("Fehlendes Material"),
    };
    egui::ComboBox::from_id_salt("m")
        .selected_text(label)
        .show_ui(ui, |ui| {
            ui.selectable_value(v, None, "Alle Materialien");
            for (i, m) in ms.iter().enumerate() {
                ui.selectable_value(v, Some(i), &m.name);
            }
        });
    *v != start
}
impl Studio {
    pub(super) fn air_ports(&mut self, ui: &mut Ui) -> bool {
        use crate::project::AirPort;
        let mut dirty = false;
        let p = &mut self.p;
        egui::CollapsingHeader::new(format!("Druckanschlüsse · {}",p.air_ports.len())).id_salt("ports").show(ui,|ui|{
            ui.small("Mindestens zwei Anschlüsse je verbundenem Luftraum. Temperatur und Feuchte kommen von der gewählten Randbedingung. Positiver Überdruck treibt Luft in den Spalt.");
            ui.small("Druck relativ zur trockenen Bezugssäule auf Höhe y₀. Für alle Anschlüsse desselben Raums dasselbe y₀ verwenden. In 2D gilt die Fläche für 1 m Tiefe.");
            let usable=|b:&Boundary|matches!(b.kind,Kind::Indoor|Kind::Outdoor);
            let selected=p.cells.get(self.cell).and_then(|i|*i).and_then(|i|p.materials.get(i)).is_some_and(|m|m.air_gap.is_some());
            let side=p.boundaries.iter().position(|b|b.kind==Kind::Indoor).or_else(||p.boundaries.iter().position(usable));
            if ui.add_enabled(selected&&side.is_some()&&p.air_ports.len()<128,egui::Button::new("Anschluss in der Luftzelle anlegen")).clicked(){
                let at=coordinates(p.shape(),self.cell);
                let centre=std::array::from_fn(|j|(p.axes[j][at[j]]+p.axes[j][at[j]+1])*0.5);
                let name=(1..).map(|k|format!("Fuge {k}")).find(|x|p.air_ports.iter().all(|v|v.name!=*x)).unwrap();
                p.air_ports.push(AirPort::slit(name,centre,side.unwrap()));
                dirty=true;
            }
            if !selected{ui.small("Im Schnitt zuerst eine Luftzelle auswählen.");}
            if side.is_none(){ui.small("Zuerst ein Innen- oder Außenklima festlegen.");}
            if !p.is_3d {
                ui.collapsing("Zusätzliche Klimaränder in 2D",|ui|{
                    ui.small("Für die Druckanschlüsse können zwei eigene Luftzustände angegeben werden. Sie wirken in 2D auf keine Bauteilfläche.");
                    for i in 4..6{ui.push_id(("zusatz",i),|ui|{ui.strong(FACE_LABELS[i]); dirty|=boundary_form(ui,&mut p.boundaries[i]);});}
                });
            }
            let mut del=None;
            for (j,a) in p.air_ports.iter_mut().enumerate(){
                ui.push_id(("öffnungen",j),|ui|{
                    egui::CollapsingHeader::new(format!("{}   ·   {:.2} Pa",a.name,a.pressure_pa)).id_salt("port").show(ui,|ui|{
                        dirty|=ui.text_edit_singleline(&mut a.name).changed();
                        dirty|=xyz(ui,"Anschlussposition · mm",&mut a.xyz,if p.is_3d{3}else{2},false);
                        let label=|i:usize|format!("{} · {}",FACE_LABELS[i],p.boundaries[i].kind.label());
                        egui::ComboBox::from_id_salt("klima").selected_text(if a.boundary<6 {label(a.boundary)} else {"Bitte auswählen".into()})
                            .show_ui(ui,|ui|{for (i,_) in p.boundaries.iter().enumerate().filter(|(_,b)|usable(b)){
                                dirty|=ui.selectable_value(&mut a.boundary,i,label(i)).changed();
                            }});
                        dirty|=num(ui,"Überdruck · Pa",&mut a.pressure_pa,-500.0..=500.,0.005);
                        dirty|=num(ui,"Bezugshöhe y₀ · m",&mut a.reference_y,-1e8..=1e8,0.001);
                        dirty|=num(ui,"Freie Fläche · mm²",&mut a.area_mm2,0.001..=1e6,1.);
                        dirty|=num(ui,"Spaltweite · mm",&mut a.gap_mm,0.01..=100.,0.01);
                        dirty|=num(ui,"Weglänge · mm",&mut a.length_mm,0.01..=10000.,0.1);
                        dirty|=num(ui,"Verlustbeiwert ζ",&mut a.zeta,0.0..=1e4,0.01);
                        if a.area_mm2<10.*a.gap_mm.powi(2){ui.small("Die Näherung für parallele Platten setzt eine schmale, breite Fuge voraus.");}
                        if ui.small_button("Anschluss entfernen").clicked(){del=Some(j);}
                    });
                });
            }
            if let Some(i)=del{p.air_ports.remove(i);dirty=true;}
        });
        dirty
    }
    pub(super) fn gauges(&mut self, ui: &mut Ui) -> bool {
        let pos = coordinates(self.p.shape(), self.cell);
        let lo = std::array::from_fn(|a| self.p.axes[a][pos[a]]);
        let hi = std::array::from_fn(|a| self.p.axes[a][pos[a] + 1]);
        let xyz0 = std::array::from_fn(|a| 0.5 * (lo[a] + hi[a]));
        let dims = if self.p.is_3d { 3 } else { 2 };
        let mat = self.p.cells[self.cell];
        let mut dirty = false;
        ui.separator();
        ui.heading("Messstellen");
        ui.small("Die ausgewählte Zelle legt die Startposition fest. Die Auswertung erfolgt stündlich, auch bei selteneren Feldbildern.");
        let p = &mut self.p;
        if ui
            .add_enabled(
                mat.is_some() && p.probes.len() < 256,
                egui::Button::new("Messstelle in Zelle anlegen"),
            )
            .clicked()
        {
            let name = (1..)
                .map(|i| format!("P{i}"))
                .find(|s| p.probes.iter().all(|q| q.name != *s))
                .unwrap();
            p.probes.push(Probe {
                cylinder_axis:None,
                name,
                xyz: xyz0,
                size: [0.; 3],
                material: mat,
            });
            dirty = true;
        }
        let mut remove = None;
        let mut selected = None;
        for (i, item) in p.probes.iter_mut().enumerate() {
            ui.push_id(("gauge", i), |ui| {
                let title = format!(
                    "{}   ·   {:.1} / {:.1}{} mm",
                    item.name,
                    1000. * item.xyz[0],
                    1000. * item.xyz[1],
                    if dims == 3 {
                        format!(" / {:.1}", 1000. * item.xyz[2])
                    } else {
                        String::new()
                    }
                );
                egui::CollapsingHeader::new(title)
                    .id_salt("probe")
                    .show(ui, |ui| {
                        dirty |= ui.text_edit_singleline(&mut item.name).changed();
                        dirty |= xyz(ui, "Mitte in mm", &mut item.xyz, dims, false);
                        dirty |= footprint(ui,item,dims);
                        dirty |= filter(ui, &p.materials, &mut item.material);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Im Schnitt zeigen").clicked() {
                                selected = Some(i);
                            }
                            if ui.button("Entfernen").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
            });
        }
        if let Some(i) = remove {
            p.probes.remove(i);
            self.marker = None;
            dirty = true;
        }
        ui.separator();
        ui.heading("Wärme- und Wasserstrom");
        ui.small("Rechteck auf einer Netzebene. Positive Werte zeigen in Richtung der gewählten Achse. Gezählt wird der gesamte Enthalpiestrom einschließlich des Dampftransports.");
        if ui
            .add_enabled(
                mat.is_some() && p.flux_probes.len() < 256,
                egui::Button::new("Linke Zellfläche messen"),
            )
            .clicked()
        {
            let name = (1..)
                .map(|i| format!("Q{i}"))
                .find(|s| p.flux_probes.iter().all(|q| q.name != *s))
                .unwrap();
            let mut end = hi;
            end[0] = lo[0];
            p.flux_probes.push(crate::project::FluxProbe {
                name,
                under_coating:false,
                axis: 0,
                lo,
                hi: end,
            });
            dirty = true;
        }
        let mut del = None;
        for (i, item) in p.flux_probes.iter_mut().enumerate() {
            ui.push_id(("flux-plane", i), |ui| {
                let a = item.axis.min(dims - 1);
                ui.collapsing(
                    format!(
                        "{}   ·   {} = {:.2} mm",
                        item.name,
                        ["x", "y", "z"][a],
                        1000. * item.lo[a]
                    ),
                    |ui| {
                        dirty |= ui.text_edit_singleline(&mut item.name).changed();
                        dirty |= ui.checkbox(&mut item.under_coating,"Feuchte unter der Innenbeschichtung messen")
                            .on_hover_text("Die Oberflächenfeuchte wird auf der Materialseite ermittelt. Auf unbeschichteten Flächen stimmen beide Seiten überein.").changed();
                        ui.horizontal(|ui| {
                            ui.label("Normale");
                            for (j, key) in ["X", "Y", "Z"].iter().enumerate().take(dims) {
                                if ui.selectable_label(item.axis == j, *key).clicked() {
                                    if a != j {
                                        item.hi[a] = item.lo[a] + (hi[a] - lo[a]);
                                    }
                                    item.axis = j;
                                    item.hi[j] = item.lo[j];
                                    dirty = true;
                                }
                            }
                        });
                        dirty |= xyz(ui, "Untere Ecke in mm", &mut item.lo, dims, false);
                        ui.small("Obere Ecke in mm");
                        let mut area = 1.;
                        ui.horizontal_wrapped(|ui| {
                            for j in 0..3 {
                                if j == item.axis {
                                    item.hi[j] = item.lo[j];
                                    continue;
                                }
                                if j < dims {
                                    let mut mm = item.hi[j] * 1000.;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut mm)
                                                .prefix(["x ", "y ", "z "][j])
                                                .speed(0.25)
                                                .max_decimals(4),
                                        )
                                        .changed()
                                    {
                                        item.hi[j] = 0.001 * mm;
                                        dirty = true;
                                    }
                                }
                                area *= (item.hi[j] - item.lo[j]).max(0.);
                            }
                        });
                        ui.label(format!("{:.3} cm²  ·  inkl. Teilflächen", area * 1e4));
                        if ui.button("Fläche entfernen").clicked() {
                            del = Some(i);
                        }
                    },
                );
            });
        }
        if let Some(i) = del {
            p.flux_probes.remove(i);
            dirty = true;
        }
        ui.separator();
        ui.heading("Lokale Anfangswerte");
        ui.small("Gültig für Zellmittelpunkte im Bereich. Alle anderen Zellen behalten die Anfangswerte des Aufbaus.");
        if ui
            .add_enabled(mat.is_some(), egui::Button::new("Startbereich aus Zelle"))
            .clicked()
        {
            p.regions.push(InitialRegion {
                lo,
                hi,
                material: mat,
                t: p.initial_t,
                rh: p.initial_rh,
            });
            dirty = true;
        }
        let mut remove = None;
        for (i, z) in p.regions.iter_mut().enumerate() {
            ui.push_id(("start", i), |ui| {
                egui::CollapsingHeader::new(format!(
                    "Bereich {} · {:.1} °C, {:.1} %",
                    i + 1,
                    z.t,
                    z.rh
                ))
                .id_salt("zone")
                .show(ui, |ui| {
                    dirty |= xyz(ui, "Von · mm", &mut z.lo, dims, false);
                    dirty |= xyz(ui, "Bis · mm", &mut z.hi, dims, false);
                    dirty |= filter(ui, &p.materials, &mut z.material);
                    dirty |= num(ui, "Temperatur · °C", &mut z.t, -65. ..=85., 0.1);
                    dirty |= num(ui, "Relative Feuchte · %", &mut z.rh, 0.01..=100., 0.2);
                    if ui.button("Bereich entfernen").clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove {
            p.regions.remove(i);
            dirty = true;
        }
        if let Some(i) = selected {
            self.pick_probe(i);
        }
        dirty
    }
}
pub(super) fn traces(ui: &mut Ui, out: &Outcome, frame: usize, status: &mut String) {
    if out.readings.is_empty()
        || (out.project.probes.is_empty()
            && out.project.flux_probes.is_empty()
            && !out.project.component_balance
            && !out.project.circulation && !out.project.mixed_pressure)
    {
        return;
    }
    let time = out.frames[frame].time;
    let i = out
        .readings
        .partition_point(|x| x.end < time)
        .min(out.readings.len() - 1);
    let row = &out.readings[i];
    if let Some(s)=&out.movement && !s.readouts.is_empty(){
        let k=s.readouts.partition_point(|v|v.end<time);
        if let Some(now)=s.readouts.get(k).filter(|v|v.end==time){
            ui.collapsing(format!("Auflösung an den Messstellen · {} Zellen",now.cells),|ui|{
                ui.small(format!("Teilungsrichtung {}   ·   {} gespeicherte Zeitpunkte",["x","y","z"][s.axis],s.readouts.len()));
                for (p,l) in out.project.probes.iter().zip(&now.probes){
                    ui.label(format!("{}   ·   {} Zellen   ·   {:.3} bis {:.3} mm",p.name,l.cells,l.min_mm,l.max_mm));
                    if let Some(v)=l.support.outside_bounds_by_axis[s.axis]{
                        ui.small(format!("Gewicht außerhalb der Messbreite   {:.1} %",100.*v));
                    }
                }
                ui.small("Der Anteil außerhalb der Messbreite beschreibt die räumliche Mittelung. Er ist kein Maß für die Genauigkeit des Transports.");
                if ui.button("Netzverlauf als CSV").clicked() && let Some(file)=rfd::FileDialog::new().set_file_name("Netzverlauf.csv").save_file(){
                    *status=out.front_csv(&file).map_or_else(|e|e.to_string(),|_|"Netzverlauf exportiert".into());
                }
            });
        }
    }
    if let (Some(p),Some(v))=(row.liquid_pressure,row.pressure_interval) {
        ui.collapsing("Flüssigwasser bei Sättigung",|ui|{
            ui.label(format!("Am Stundenende {:.3} Pa in {} Zellen   ·   {:.4} l Materialvolumen unter Druck",p.max_pa,p.pressurized_cells,p.pressurized_m3*1000.));
            if let (Some(m),Some(at),Some(x))=(v.peak.material,v.peak_after_s,v.peak.center_m) {
                ui.label(format!("Höchster Druck der Stunde {:.3} Pa im Material {} nach {:.1} s",v.peak.max_pa,out.project.materials[m].name,at));
                ui.small(format!("Zellmitte in mm   ·   x {:.3}   y {:.3}   z {:.3}",1000.*x[0],1000.*x[1],1000.*x[2]));
            }
            ui.small(format!("In dieser Stunde {:.1} s mit positivem Druck   ·   Maximum der Rechnung {:.3} Pa",v.active_s,out.boundary_totals.peak_liquid_pressure_pa));
            ui.small("Der Druck leitet Flüssigkeit weiter. Das angezeigte Volumen beschreibt das gesättigte Material. Die gespeicherte Wassermasse bleibt auf die Retentionskurve begrenzt.");
            if ui.button("Flüssigwasserdruck als CSV").clicked() && let Some(file)=rfd::FileDialog::new().set_file_name("Wasserdruck.csv").save_file(){
                *status=out.pressure_csv(&file).map_or_else(|e|e.to_string(),|_|"Flüssigwasserdruck exportiert".into());
            }
        });
    }
    if let Some(q) = row.circulation {
        ui.collapsing("Luftbewegung im Spalt", |ui|{
            ui.label(format!("{} Luftzellen   ·   größte Geschwindigkeit {:.4} m/s   ·   Re {:.1}   ·   Pe {:.1}",q.gas_cells,q.peak_speed_m_s,q.peak_re_gap,q.peak_cell_peclet));
            ui.label(format!("Größter lokaler Volumenfehler {:.2e} m³/s   ·   viskose Dissipation {:.2e} W",q.max_volume_defect_m3_s,q.dissipation_w));
            if !row.air_flows.is_empty(){
                ui.label(format!("Zu- / Abluft {:.5} / {:.5} m³/h   ·   Re in der Fuge {:.1}",q.air_in_m3_s*3600.,q.air_out_m3_s*3600.,q.peak_slit_re));
                ui.small("Momentanwerte am Zeitstempel. Positive Werte strömen in den Spalt.");
                for (a,x) in out.project.air_ports.iter().zip(&row.air_flows){
                    ui.label(format!("{}   ·   {:+.5} m³/h   ·   {:+.4} g/h   ·   {:+.3} W",a.name,3600.*x.inlet_m3_s,3.6e6*x.vapor_in_kg_s,x.dry_air_heat_w+x.vapor_heat_w));
                }
                if ui.button("Luftströme als CSV").clicked() && let Some(file)=rfd::FileDialog::new().set_file_name("Luftstroeme.csv").save_file(){
                    *status=out.air_csv(&file).map_or_else(|e|e.to_string(),|_|"Luftströme exportiert".into());
                }
            }
            if out.project.momentum {
                ui.small(format!("Laminare Impulsbilanz · {} Newton-Schritte · Rest {:.2e} √W",q.inertia_iterations,q.inertia_residual_sqrt_w));
            }else if q.peak_re_gap>1.{ui.small("Trägheit kann relevant sein. Kriechströmung als Sensitivitätsrechnung behandeln.");}
        });
    }
    if let Some(q) = &row.components {
        let e = q.stored;
        ui.collapsing("Wärmespeicher und Randströme",|ui|{
            ui.label(format!("Wärmekapazität der trockenen Matrix {:.3} kJ/K · sensible Wärmekapazität im Bauteil {:.3} kJ/K",e.matrix_capacity_j_k/1000.,e.sensible_capacity_j_k/1000.));
            if i>0 && let Some(v)=&out.readings[i-1].components{
                let a=v.cumulative.total();let b=q.cumulative.total();
                let p=v.stored;
                let h=b.energy()-a.energy();
                ui.label(format!("Letzte Stunde · Konvektion {:+.2} W · Sonne {:+.2} W · langwellig {:+.2} W · latent {:+.2} W",
                    (b.convection_j-a.convection_j)/3600.,(b.absorbed_solar_j-a.absorbed_solar_j)/3600.,
                    (b.longwave_j-a.longwave_j)/3600.,(b.vapor_latent_j-a.vapor_latent_j)/3600.));
                if !row.air_flows.is_empty(){
                    ui.label(format!("Luftwechsel · {:.5} m³ Zuluft · trockene Luft {:+.3} W · Wasserdampf {:+.4} g",b.air_in_m3-a.air_in_m3,(b.air_sensible_j-a.air_sensible_j)/3600.,(b.advected_vapor_kg-a.advected_vapor_kg)*1000.));
                }
                ui.label(format!("Gesamter Wärmeeintrag {:+.2} W · Änderung des Speichers im Bauteil {:+.2} kJ · im Film {:+.2} kJ · Rest {:.2e} J",
                    h/3600.,(e.material()-p.material())/1000.,(e.film_j-p.film_j)/1000.,e.material()-p.material()+e.film_j-p.film_j-h));
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong("Messung und Bilanz");
        if out.project.component_balance
            && ui.button("Bilanz als CSV").clicked()
            && let Some(file) = rfd::FileDialog::new()
                .set_file_name("Energiebilanz.csv")
                .save_file()
        {
            *status = out
                .energy_csv(&file)
                .map_or_else(|e| e.to_string(), |_| "Stundenbilanz exportiert".into());
        }
        ui.small(row.end.format("%d.%m.%Y %H:%M UTC").to_string());
        if out.project.pore_ice {
            ui.small(format!("Poreneis im Bauteil  {:.4} kg", row.ice_kg));
        }
        if !out.project.flux_probes.is_empty()
            && ui.button("Flüsse als CSV").clicked()
            && let Some(file) = rfd::FileDialog::new()
                .set_file_name("Fluesse.csv")
                .save_file()
        {
            *status = out.flux_csv(&file).map_or_else(
                |e| e.to_string(),
                |_| "Wärme- und Wasserströme exportiert".into(),
            );
        }
        if !out.project.probes.is_empty()
            && ui.button("Messwerte als CSV").clicked()
            && let Some(file) = rfd::FileDialog::new()
                .set_file_name("Messstellen.csv")
                .save_file()
        {
            *status = out
                .gauge_csv(&file)
                .map_or_else(|e| e.to_string(), |_| "Stundenwerte exportiert".into());
        }
    });
    ui.horizontal_wrapped(|ui| {
        if i > 0 {
            for (j,((p, m), prev)) in out
                .project
                .flux_probes
                .iter()
                .zip(&row.flux_integrals)
                .zip(&out.readings[i - 1].flux_integrals)
                .enumerate()
            {
                ui.label(format!(
                    "{}   {:+.2} W/m²   {:+.3} g/(m² h)",
                    p.name,
                    (m[1] - prev[1]) / 3600.,
                    1000. * (m[0] - prev[0])
                ))
                .on_hover_text(format!(
                    "Stundenmittel, positiv in Richtung {}. Summe {:+.3} kWh/m² und {:+.4} kg/m²",
                    ["X", "Y", "Z"][p.axis],
                    m[1] / 3.6e6,
                    m[0]
                ));
                if let Some(Some([t,h]))=row.face_states.get(j){
                    ui.label(format!("{t:.2} °C   {h:.1} %")).on_hover_text("Flächenmittel des gekoppelten Randknotens am Ende des letzten angenommenen Teilschritts");
                }
            }
        }
        for (p, [t, h, w]) in out.project.probes.iter().zip(&row.values) {
            let mass=p.moisture_dry_pct(&out.project,*w).map(|u|format!("   {u:.2} Masse-%")).unwrap_or_default();
            let text=if p.cylinder_axis.is_some(){format!("{}   {t:.1} °C   {h:.1} % r. F.{mass}",p.name)}
                else{format!("{}   {t:.1} °C   {h:.1} %",p.name)};
            ui.label(text)
                .on_hover_text(format!(
                    "{w:.2} kg/m³{mass}   ·   x {:.1}  y {:.1}  z {:.1} mm",
                    1000. * p.xyz[0],
                    1000. * p.xyz[1],
                    1000. * p.xyz[2]
                ));
        }
    });
}
