use super::*;
use kh::review::daylight::{self, Grid, Use};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct LightRooms {
    selected: String,
    edited: BTreeMap<String, String>,
    message: String,
    invalid_value: bool,
    pub(super) reset: bool,
}
impl LightRooms {
    pub(super) fn ready(&self) -> bool {
        !self.invalid_value
    }
    pub(super) fn invalidate(&mut self) {
        self.invalid_value = false;
        self.reset = false;
        self.edited.clear();
        self.message.clear();
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        c: &crate::model::Case,
        run: &Run,
        cfg: &Settings,
        draft: &mut kh::review::Audit,
    ) -> bool {
        let rooms: Vec<_> = c
            .model
            .zones
            .iter()
            .enumerate()
            .filter(|(i, _)| daylight::heated(c, *i))
            .collect();
        if rooms.is_empty() {
            empty(
                ui,
                r,
                "CircleAlert",
                l.t("Keine beheizten Räume", "Nessun locale riscaldato"),
                l.t("Raumgrenzen prüfen.", "Verificare i locali."),
            );
            return false;
        }
        let mut u = sub(ui, r, "kh-light-rooms");
        let ui = &mut u;
        ui.spacing_mut().interact_size.y = 30.;
        let name = |i: usize, z: &crate::model::Zone| format!("R{} · {}", i + 1, z.name);
        let current = rooms
            .iter()
            .find(|(_, z)| z.id == self.selected)
            .or_else(|| {
                rooms
                    .iter()
                    .find(|(_, z)| draft.light_rooms.contains_key(&z.id))
            })
            .copied()
            .unwrap_or(rooms[0]);
        self.selected = current.1.id.clone();
        let mut apply = false;
        ui.horizontal_wrapped(|ui| {
            let dirty = draft != &cfg.audit || !self.message.is_empty();
            let width = (ui.available_width() - if dirty { 195. } else { 0. }).clamp(170., 465.);
            ComboBox::from_id_salt("nature-room-select")
                .width(width)
                .truncate()
                .height(360.)
                .selected_text(name(current.0, current.1))
                .show_ui(ui, |ui| {
                    for &(i, z) in &rooms {
                        ui.selectable_value(&mut self.selected, z.id.clone(), name(i, z));
                    }
                });
            if dirty {
                if self.message.is_empty() {
                    let (a, _) =
                        ui.allocate_exact_size(egui::vec2(125., 32.), egui::Sense::hover());
                    if btn(
                        ui,
                        a,
                        "kh-light-use",
                        l.t("Übernehmen", "Applica"),
                        "Check",
                        true,
                    ) {
                        apply = true;
                    }
                }
                let (b, _) = ui.allocate_exact_size(egui::vec2(34., 32.), egui::Sense::hover());
                let undo = l.t("Änderungen verwerfen", "Annulla modifiche");
                if hit(ui, b, "kh-light-retry", undo)
                    .on_hover_text(undo)
                    .clicked()
                {
                    *draft = cfg.audit.clone();
                    self.invalidate();
                    self.reset = true;
                }
                icon(ui.painter(), b.center(), "History", 18., PET);
            }
        });
        if !self.message.is_empty() {
            note(ui, &self.message, true);
        }
        ui.add_space(6.);
        let Some(&(i, z)) = rooms.iter().find(|(_, z)| z.id == self.selected) else {
            return false;
        };
        let checked = run.result.review.light_rooms.iter().find(|s| s.id == z.id);
        let mut include = draft.light_rooms.contains_key(&z.id);
        let mut choice = draft.light_rooms.get(&z.id).cloned().unwrap_or_default();
        let before = choice.clone();
        let active = include;
        let measured = daylight::with_dormers(c, i, &choice, &cfg.dormers);
        ScrollArea::vertical().id_salt(("nature-room-content",&z.id)).auto_shrink([false,false]).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y=6.;
            ui.horizontal_wrapped(|ui|{
                ui.checkbox(&mut include,l.t("Für Nature prüfen","Verifica per Nature"));
                if include{
                    ComboBox::from_id_salt("kh-room-role")
                        .width(250.).selected_text(choice.usage.label(l))
                        .show_ui(ui,|ui|{
                            for v in [Use::Living,Use::Kitchen,Use::Guest,Use::Workplace]{
                                ui.selectable_value(&mut choice.usage,v,v.label(l));
                            }
                        });
                }
            });
            if include{
                ui.checkbox(&mut choice.simulate,l.t("Tageslichtfaktor berechnen","Calcola il fattore di luce diurna"));
                if choice.simulate{
                    text(ui,l.t("CIE-Himmel bedeckt, ohne Sonne. Das Modell berücksichtigt die erfassten Fenster und Wände. Umgebung und Raumoberflächen vor der Verwendung prüfen.","Cielo coperto CIE senza sole. Il modello considera finestre e pareti rilevate. Verificare ostacoli esterni e finiture interne."));
                }
                ui.horizontal_wrapped(|ui|{
                    text(ui,l.t("Externer Nachweis · FLDm","Verifica esterna · FLDm"));
                    let buf=self.edited.entry(z.id.clone()).or_insert_with(||choice.external_mean.map(|v|v.to_string().replace('.',",")).unwrap_or_default());
                    if ui.add(egui::TextEdit::singleline(buf).char_limit(16).desired_width(88.).hint_text("–")).changed(){
                        choice.external_mean=buf.trim().replace(',',".").parse::<f64>().ok().filter(|v|v.is_finite()&&(0. ..=100.).contains(v));
                    }
                    text(ui,"%");
                    if matches!(choice.usage,Use::Guest|Use::Workplace){
                        ui.checkbox(&mut choice.en17037,l.t("Nachweis UNI EN 17037","Verifica UNI EN 17037"));
                    }else{choice.en17037=false;}
                });
            }
            if include{openings(ui,l,&mut choice,&measured);}
            if include&&(!active||before!=choice){draft.light_rooms.insert(z.id.clone(),choice.clone());}
            if !include{
                draft.light_rooms.remove(&z.id);
                self.edited.remove(&z.id);
            }
            heading(ui,l.t("Glasanteile aus dem Modell","Superfici vetrate dal modello"));
            let fmt=|v:Option<f64>,unit:&str|v.map(|a|n(l,a,2,unit)).unwrap_or_else(||"–".into());
            pair(ui,l.t("Raumfläche netto","Superficie netta"),n(l,measured.net_m2,2,"m²"));
            pair(ui,l.t("Glas ohne Rahmen","Vetro senza telaio"),fmt(measured.glass_m2,"m²"));
            for g in &measured.dormers{
                pair(ui,&format!("{} · DoP",g.id),fmt(g.applied_m2,"m²"));
            }
            if !measured.dormers.is_empty(){text(ui,l.t("Gaubenfenster unter Dachgauben → Verglasung bearbeiten.","Modificare le finestre in Abbaini → Vetrate."));}
            pair(ui,l.t("Vertikale Außenfläche","Superficie verticale esterna"),fmt(measured.wall_m2,"m²"));
            pair(ui,l.t("Glas je Raumfläche","Vetro rispetto al pavimento"),fmt(measured.over_floor,"%"));
            pair(ui,l.t("Glas je Außenfläche","Vetro rispetto alle pareti"),fmt(measured.over_wall,"%"));
            if let Some(space)=checked.filter(|_|include&&cfg.audit.light_rooms.get(&z.id)==Some(&choice)){
                for code in &space.notes{note(ui,daylight::message(code,l),true);}
                heading(ui,&format!("Nature 6.1 · {}",space.outcome.label(l)));
                text(ui,&space.method(l));
                if let Some(grid)=&space.grid{map(ui,l,grid);}
            }else{
                for code in &measured.notes{note(ui,daylight::message(code,l),true);}
            }
            ui.add_space(8.);
            text(ui,l.t("Wohngebäude je Hauptwohnraum prüfen. Für Nichtwohngebäude feste Arbeitsplätze, für Beherbergungsstätten Gästezimmer und Hauptaufenthaltsräume zuordnen.","Verificare il soggiorno di ogni alloggio. Selezionare le postazioni fisse per gli altri usi e le camere o i soggiorni per le strutture ricettive."));
            let lost:Vec<_>=draft.light_rooms.keys().filter(|id|!rooms.iter().any(|(_,z)|z.id.as_str()==id.as_str())).cloned().collect();
            for id in lost{
                let desc=format!("{} · {id}",l.t("Fehlenden Raum entfernen","Rimuovi locale mancante"));
                if row(ui,&format!("kh-del-light-{id}"),"minus",&desc){
                    draft.light_rooms.remove(&id);self.edited.remove(&id);
                }
            }
        });
        self.message = String::new();
        for (id, raw) in &self.edited {
            let s = raw.trim();
            if draft.light_rooms.contains_key(id)
                && !s.is_empty()
                && !s
                    .replace(',', ".")
                    .parse::<f64>()
                    .is_ok_and(|v| v.is_finite() && (0. ..=100.).contains(&v))
            {
                let room = rooms
                    .iter()
                    .find(|(_, z)| z.id == *id)
                    .map_or(id.as_str(), |(_, z)| &z.name);
                self.message = format!("{room} · FLDm · 0–100 %");
                break;
            }
        }
        self.invalid_value = !self.message.is_empty();
        if let Err(e) = draft.validate() {
            self.message = e.to_string();
        }
        apply && self.message.is_empty()
    }
}
fn map(ui: &mut Ui, l: Lang, g: &Grid) {
    let m = &g.map;
    let scale = (ui.available_width() / g.span_m[0] as f32).min(246. / g.span_m[1] as f32);
    let dx = scale * g.span_m[0] as f32 / m.cols as f32;
    let dy = scale * g.span_m[1] as f32 / m.rows as f32;
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(dx * m.cols as f32, dy * m.rows as f32),
        egui::Sense::hover(),
    );
    let p = ui.painter();
    let hover = resp.hover_pos();
    let mut over = None;
    for (i, &sample) in m.values.iter().enumerate() {
        let Some(x) = sample else { continue };
        let (col, row) = (i % m.cols, m.rows - 1 - i / m.cols);
        let cell = boxat(
            rect.left() + col as f32 * dx,
            rect.top() + row as f32 * dy,
            dx,
            dy,
        );
        let color = if x >= 5. {
            NAV
        } else if x >= 2. {
            PET
        } else if x >= 1. {
            rgb(164, 222, 228)
        } else {
            rgb(255, 230, 202)
        };
        p.rect_filled(cell.shrink(0.6), 2, color);
        if hover.is_some_and(|h| cell.contains(h)) {
            over = Some(x);
        }
    }
    if let Some(x) = over {
        resp.on_hover_text(n(l, x, 2, "%"));
    }
    text(
        ui,
        l.t(
            "Orange < 1 %   ·   Hellblau 1–2 %   ·   Petrol 2–5 %   ·   Dunkelblau ab 5 %",
            "Arancio < 1 %   ·   Azzurro 1–2 %   ·   Petrolio 2–5 %   ·   Blu da 5 %",
        ),
    );
    text(
        ui,
        &format!(
            "{} · {}–{}   ·   {} × {}   ·   h = {}",
            l.t("Bereich", "Intervallo"),
            n(l, g.low, 2, "%"),
            n(l, g.high, 2, "%"),
            g.points,
            g.rays,
            n(l, g.workplane_m, 2, "m")
        ),
    );
}

// The geometry concerns this room's share of each opening. A product
// declaration never silently changes the U-value or the lighting model.
fn openings(ui: &mut Ui, l: Lang, choice: &mut daylight::Choice, space: &daylight::Space) {
    if space.windows.is_empty() && choice.glazing.is_empty() {
        return;
    }
    let name = format!(
        "{} · {}",
        l.t(
            "Fenster und Leistungserklärungen",
            "Finestre e dichiarazioni di prestazione"
        ),
        space.windows.len()
    );
    egui::CollapsingHeader::new(name).id_salt(("kh-light-glass",&space.id)).show(ui,|ui|{
        text(ui,l.t("Bei geteilten Öffnungen nur den Anteil im gewählten Raum eintragen. Die Zeichenhilfe berücksichtigt bei mehreren Flügeln auch die Zwischenrahmen.","Per aperture condivise inserire solo la parte del locale selezionato. La guida considera anche i montanti tra le ante."));
        for w in &space.windows{
            let id=w.window;
            ui.push_id(id,|ui|{
                let mut v=choice.glazing.get(&id).cloned().unwrap_or_default();
                let dimension=format!("{} × {} m",l.num(w.width_m,3),l.num(w.height_m,3));
                let frame=w.frame_mm.map(|v|format!("{} mm",l.num(v,1))).unwrap_or_else(||"–".into());
                heading(ui,&format!("F-{id} · {dimension} · {} {frame}",l.t("Rahmen","Telaio")));
                ui.horizontal_wrapped(|ui|{
                    text(ui,l.t("Flügel","Ante"));
                    ui.add(egui::DragValue::new(&mut v.leaves).range(1..=128));
                    let area=w.geometric_m2.map(|x|n(l,x,4,"m²")).unwrap_or_else(||"–".into());
                    text(ui,&format!("{} · {area}",l.t("Modell","Modello")));
                    let mut enabled=v.glass_m2.is_some();
                    if ui.checkbox(&mut enabled,l.t("Glas laut DoP","Vetro da DoP")).changed(){
                        v.glass_m2=enabled.then_some(0.);
                        if !enabled{v.source.clear();}
                    }
                });
                if let Some(value)=&mut v.glass_m2{
                    ui.horizontal_wrapped(|ui|{
                        ui.add(egui::DragValue::new(value).speed(0.001).min_decimals(3).max_decimals(6).suffix(" m²"));
                        ui.add(egui::TextEdit::singleline(&mut v.source).char_limit(96).hint_text(l.t("Belegnummer","Riferimento documento")).desired_width((ui.available_width()-20.).clamp(115.,320.)));
                    });
                    if *value>w.width_m*w.height_m+1e-8{note(ui,daylight::message("glass-limit",l),true);}
                }else if v.leaves>1 && w.geometric_m2.is_none(){note(ui,daylight::message("glass-proof",l),true);}
                if v==daylight::Declaration::default(){choice.glazing.remove(&id);}else{choice.glazing.insert(id,v);}
                ui.add_space(8.);
            });
        }
        let stale=choice.glazing.keys().copied().filter(|id|!space.windows.iter().any(|w|w.window==*id)).collect::<Vec<_>>();
        for id in stale{
            let title=format!("F-{id} · {}",l.t("Fehlendes Fenster entfernen","Rimuovi finestra mancante"));
            if row(ui,&format!("kh-light-drop-{id}"),"minus",&title){choice.glazing.remove(&id);}
        }
    });
}
