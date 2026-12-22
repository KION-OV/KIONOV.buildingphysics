use super::{
    frame::{App, Page},
    pages::{band, n, opt, summary, table},
    style::*,
};
use crate::{
    engine::joint_hygro::{self as ham, Status, Survey},
    model::Lang,
};
use egui::*;

#[path="joint_fields.rs"]
mod fields;
pub(super) struct Panel {
    fields:fields::View,
    pub glaser: super::glaser::Settings,
    pub mode: usize,
    pub filter: usize,
    pub index: usize,
    pub follow: Option<usize>,
    pending: Option<Survey>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            glaser:Default::default(),
            fields:fields::View::initial(),
            mode: if std::env::args_os().any(|a| a == "--glaser") {
                2
            } else {
                usize::from(std::env::args_os().any(|a| a == "--joint-hygro"))
            },
            filter: 0,
            index: 0,
            follow: None,
            pending: None,
        }
    }
}
impl App {
    pub(super) fn in_joint_hygro(&self) -> bool {
        self.page == Page::Hygro
            && !self.show_archive
            && !self.study.project.component
            && self.moisture_joints.mode == 1
    }
    fn prepare_rows(&mut self) {
        let i = self.study.selected;
        if self.study.survey(i).is_some() {
            return;
        }
        let p = &self.study.project;
        if self
            .moisture_joints
            .pending
            .as_ref()
            .is_none_or(|s| s.case != i || s.stamp != ham::stamp(p, i))
        {
            self.moisture_joints.pending = ham::preview(p, i).ok();
        }
    }
    pub(super) fn moisture_switch(&mut self, ui: &mut Ui, r: &mut Rect) -> bool {
        if self.show_archive {
            return false;
        }
        let l = self.lang();
        let section = l.t("Bauteilschnitt", "Sezione");
        let chart = super::glaser::label(l);
        if self.study.project.component {
            let mut selected = usize::from(self.in_glaser());
            band(ui, r, "moisture-component", &[section, chart], &mut selected);
            self.moisture_joints.mode = selected * 2;
        } else {
            band(ui, r, "moisture-purpose", &[section, l.t("Anschlüsse aus Plan", "Nodi da Plan"), chart],
                &mut self.moisture_joints.mode);
        }
        if self.in_glaser() {
            self.draw_glaser(ui, *r);
            return true;
        }
        if !self.in_joint_hygro() {
            return false;
        }
        self.prepare_rows();
        let j = &mut self.moisture_joints;
        let Some(s) = self
            .study
            .survey(self.study.selected)
            .or(j.pending.as_ref())
        else {
            return true;
        };
        band(ui,r,"ham-view",&[l.t("Liste","Elenco"),l.t("Gebäude","Edificio"),l.t("Schnitt","Sezione 2D"),l.t("Wasserbilanz","Bilancio idrico")],&mut j.fields.mode);
        if j.fields.mode!=0 {
            j.fields.draw(ui,*r,l,s,&mut j.index);
            return true;
        }
        let count = s.count();
        let open = s
            .rows
            .iter()
            .filter(|v| matches!(v.status, Status::Open(_) | Status::Failed(_)))
            .count();
        let peak = s
            .rows
            .iter()
            .filter_map(|v| v.reading().map(|x| x.rh))
            .reduce(f64::max);
        summary(
            ui,
            r,
            &[
                (l.t("Anschlüsse", "Nodi"), s.rows.len().to_string()),
                (l.t("Berechnet", "Calcolati"), count.to_string()),
                (l.t("Offen", "Aperti"), open.to_string()),
                (l.t("Max. r. F.", "UR max"), opt(l, peak, 1, "%")),
            ],
        );
        band(
            ui,
            r,
            "moisture-filter",
            &[
                l.t("Alle", "Tutti"),
                l.t("Berechenbar", "Calcolabili"),
                l.t("Offen", "Aperti"),
            ],
            &mut j.filter,
        );
        let mut visible = s
            .rows
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                j.filter == 0
                    || (j.filter == 2) == matches!(q.status, Status::Open(_) | Status::Failed(_))
            })
            .collect::<Vec<_>>();
        visible.sort_by(|(_, x), (_, y)| {
            let score = |r: &ham::Row| {
                r.reading().map_or(
                    if matches!(r.status, Status::Ready) {
                        -1.
                    } else {
                        -2.
                    },
                    |v| v.rh,
                )
            };
            score(y).total_cmp(&score(x))
        });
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
        if !visible.iter().any(|(i, _)| *i == j.index) {
            j.index = visible[0].0;
        }
        let rows = visible
            .iter()
            .map(|(_, q)| {
                let m = q.reading();
                vec![
                    q.line.kind.name(l == Lang::It).into(),
                    q.line.label(),
                    q.state(l).into(),
                    opt(l, m.map(|x| x.t), 1, ""),
                    opt(l, m.map(|x| x.rh), 1, ""),
                    opt(l, m.map(|x| x.delta_kg * 1000.), 1, ""),
                ]
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(
            ui,
            *r,
            "moisture-joints",
            &[
                (l.t("Anschluss", "Nodo"), 0.215),
                (l.t("Bauteile", "Elementi"), 0.22),
                (l.t("Stand", "Stato"), 0.18),
                ("Min °C", 0.125),
                (l.t("r. F. %", "UR %"), 0.12),
                ("Δ g/m", 0.14),
            ],
            &rows,
            visible.iter().position(|(i, _)| *i == j.index),
        ) {
            j.index = visible[i].0;
        }
        true
    }
    pub(super) fn inspect_moisture_joint(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let i = self.study.selected;
        let mut settings = self.study.case().ham_details.clone().unwrap_or_default();
        let before = crate::store::fingerprint(&settings);
        if self.study.project.sample && (settings.windows || settings.doors) && settings.frame == 0 {
            note(
                ui,
                l.t(
                    "Rechentest mit Ziegel als Platzhalter für den Rahmen. Keine realen Profile.",
                    "Prova con laterizio al posto del telaio. Profili fittizi.",
                ),
                true,
            );
        }
        ui.collapsing(l.t("Detailannahmen · Variante","Ipotesi di dettaglio · Variante"),|u|{
            text(u,l.t("Für alle passenden Anschlüsse dieser Variante. Maße und Kennlinien vor der Anwendung prüfen.","Per tutti i nodi compatibili della variante. Verificare misure e curve."));
            u.checkbox(&mut settings.windows,l.t("Fenster · Ersatzrahmen","Finestre · Telaio equivalente"));
            u.checkbox(&mut settings.doors,l.t("Türen · Ersatzrahmen und Schwelle","Porte · Telaio equivalente e soglia"));
            if settings.doors {text(u,l.t("Gleiche Maße wie Fenster. Bodengleiche Schwelle auf Bodenplatte, ohne Türblatt.","Stesse misure delle finestre. Soglia a filo sul pavimento a terra, senza anta."));}
            if settings.windows || settings.doors{
             for (name,x) in [(l.t("Abstand außen","Arretramento"),&mut settings.offset),(l.t("Rahmentiefe","Profondità"),&mut settings.depth),(l.t("Ansichtsbreite","Larghezza a vista"),&mut settings.sight)]{
              u.horizontal(|u|{u.label(name);u.add(DragValue::new(x).range(0.0..=1.5).speed(0.001).suffix(" m"));});
             }
             let curves=&crate::engine::hygro::CURVES;
             u.label(l.t("Rahmenmaterial","Materiale del telaio"));
             ComboBox::from_id_salt("frame-ham").width(u.available_width()).selected_text(curves.get(settings.frame).and_then(|v|v["name"].as_str()).unwrap_or("–")).show_ui(u,|u|{
              for (i,v) in curves.iter().enumerate(){u.selectable_value(&mut settings.frame,i,v["name"].as_str().unwrap());}
             });
             if settings.windows && !self.study.case().model.window_details.is_empty(){
                note(u,l.t("Planmaße haben Vorrang. Ersatzmaterialien für Fuge und Dichtband prüfen.","Prevalgono le misure di Plan. Verificare i materiali equivalenti di giunto e nastro."),true);
                for (id,label,choice) in [("gap12",l.t("Montagefuge","Giunto di posa"),&mut settings.gap_curve),("seal12",l.t("Dichtband","Nastro"),&mut settings.seal_curve)] {
                    u.label(label);
                    ComboBox::from_id_salt(id).width(u.available_width()).selected_text(choice.and_then(|i|curves.get(i)).and_then(|v|v["name"].as_str()).unwrap_or("–")).show_ui(u,|u|{
                        u.selectable_value(choice,None,"–");
                        for(i,v) in curves.iter().enumerate(){u.selectable_value(choice,Some(i),v["name"].as_str().unwrap());}
                    });
                }
             }
             note(u,l.t("Homogener Testquerschnitt ohne Glas und Dichtungen.","Sezione omogenea di prova senza vetro e guarnizioni."),true);
            }
            u.checkbox(&mut settings.base,l.t("Sockel · fester Erdrand","Basamento · Terreno costante"));
            if settings.base{u.horizontal(|u|{
             u.add(DragValue::new(&mut settings.ground_t).range(-30.0..=50.).suffix(" °C"));
             u.add(DragValue::new(&mut settings.ground_rh).range(1.0..=100.).suffix(" %"));
            });text(u,l.t("Bodenplatte aus Bibliothek erforderlich.","Serve una stratigrafia del pavimento a terra."));}
            u.checkbox(&mut settings.cantilever,l.t("Balkon · Platte läuft durch","Balcone · Soletta continua"));
            u.collapsing(l.t("Herstellerdaten","Dati dei produttori"),|u|{
                note(u,l.t("Ausgewählte Produkte sperren die betroffenen Ersatzmodelle. Angaben reichen für die Feuchterechnung noch nicht aus.","I prodotti selezionati bloccano i modelli equivalenti interessati. Dati insufficienti per il calcolo igrometrico."),true);
                for p in crate::engine::joint_hygro::PRODUCTS.iter(){
                    let mut selected=settings.products.contains(&p.id);
                    if u.checkbox(&mut selected,&*p.name).changed(){
                        settings.products.retain(|v|v!=&p.id);
                        if selected{settings.products.push(p.id.clone());}
                    }
                    text(u,&p.description(l));
                    u.hyperlink_to(l.t("Quelle","Fonte"),&p.url);
                }
            });
            if settings.cantilever && !settings.products.iter().any(|id|crate::engine::joint_hygro::PRODUCTS.iter().any(|p|&p.id==id && p.affected.contains(&crate::library::joints::Kind::Balcony))){text(u,l.t("Wie Geschossdecke, ohne thermische Trennung.","Come il solaio interno, senza taglio termico."));}
        });
        if before != crate::store::fingerprint(&settings) {
            self.study.project.cases[i].ham_details = Some(settings);
            self.dirty = true;
        }
        self.prepare_rows();
        let i = self.study.selected;
        let c = self.study.case();
        let j = &mut self.moisture_joints;
        let Some(s) = self.study.survey(i).or(j.pending.as_ref()) else {
            return;
        };
        for msg in s.issues.iter().take(2) {
            note(ui, msg, true);
        }
        if let Some(q) = s.rows.get(j.index) {
            tag(ui, &q.line.label());
            if ui.button(l.t("Einzeln untersuchen","Analizza singolo nodo")).clicked(){
                let selected=j.index;
                self.run_selection(i,Some(selected));
                return;
            }
            if let Some(detail)=q.line.parts.get(1).and_then(|v|v.strip_prefix("F-")).and_then(|id|id.parse::<u32>().ok()).and_then(|id|c.model.window_details.get(&id)){
                pair(ui,l.t("Einrückung / Tiefe","Arretramento / profondità"),format!("{} / {} mm",detail.recess,detail.frame));
                pair(ui,l.t("Fuge / Überdämmung","Giunto / sormonto"),format!("{} / {} mm",detail.gap,detail.overlap));
            }
            if let Some(v)=q.reading(){
                if v.stride>0 && v.stride!=c.moisture.output_hours as i64 {
                    note(ui,&format!("{} · {} h",l.t("Tatsächliches Ausgabeintervall","Intervallo di uscita effettivo"),v.stride),true);
                }
                if v.reused {text(ui,l.t("Unveränderter Schnitt · Lauf geprüft","Sezione invariata · calcolo verificato"));}
            }
            if q.reading().is_some() && j.fields.mode!=2 && ui.button(l.t("Felder und Verlauf","Campi e andamento")).clicked(){j.fields.mode=2;}
            ui.label(
                RichText::new(q.line.kind.name(l == Lang::It))
                    .font(title(20.))
                    .color(INK),
            );
            pair(
                ui,
                l.t("Geschoss", "Piano"),
                super::pages::floor(l, &c.model.shell, q.line.floor),
            );
            pair(ui, l.t("Länge", "Lunghezza"), n(l, q.line.metres, 2, "m"));
            if !q.bearings.is_empty() {
                pair(
                    ui,
                    "Azimut",
                    q.bearings
                        .iter()
                        .map(|v| n(l, *v, 1, "°"))
                        .collect::<Vec<_>>()
                        .join(" / "),
                );
            }
            match &q.status {
                Status::Open(msg) | Status::Failed(msg) => note(ui, msg, true),
                Status::Ready => text(
                    ui,
                    l.t(
                        "Bereit für den gemeinsamen Lauf.",
                        "Pronto per il calcolo dei nodi.",
                    ),
                ),
                Status::Done(v) => {
                    heading(ui, l.t("Raumseitige Randzellen", "Celle sul bordo interno"));
                    pair(
                        ui,
                        l.t("Max. rel. Feuchte", "Umidità max"),
                        n(l, v.rh, 2, "%"),
                    );
                    pair(
                        ui,
                        l.t("Spitze nach", "Picco dopo"),
                        format!("{} h", v.peak_hour),
                    );
                    pair(
                        ui,
                        l.t("Min. Temperatur", "Temperatura min"),
                        n(l, v.t, 2, "°C"),
                    );
                    pair(
                        ui,
                        l.t("Wasseränderung", "Variazione acqua"),
                        n(l, v.delta_kg * 1000., 2, "g/m"),
                    );
                    pair(
                        ui,
                        l.t("Regenaufnahme", "Pioggia assorbita"),
                        n(l, v.rain_kg * 1000., 2, "g/m"),
                    );
                    if v.overshoot > 1e-6 {
                        note(
                            ui,
                            l.t(
                                "Wassergehalt außerhalb der Kennlinie",
                                "Acqua oltre la curva del materiale",
                            ),
                            true,
                        );
                    }
                    ui.collapsing(l.t("Rechenprotokoll", "Registro di calcolo"), |ui| {
                        text(ui, &v.run);
                        pair(ui, l.t("Zellen", "Celle"), v.cells.to_string());
                        pair(ui, "Δm", format!("{:.2e} kg", v.balance_kg));
                        pair(ui, "ΔQ", format!("{:.2e} J", v.balance_j));
                    });
                }
            }
            if matches!(
                q.line.kind,
                crate::library::joints::Kind::Head
                    | crate::library::joints::Kind::Sill
                    | crate::library::joints::Kind::Jamb
            ) && c.ham_details.as_ref().is_some_and(|s| s.windows)
            {
                text(
                    ui,
                    l.t(
                        "Ersatzrahmen ohne Verglasung",
                        "Telaio equivalente senza vetro",
                    ),
                );
            }
            if q.standard {
                text(
                    ui,
                    l.t("Standardwand des Modells", "Parete standard del modello"),
                );
            }
        }
        heading(ui, l.t("Anschlussprüfung · 2D", "Analisi dei nodi · 2D"));
        pair(
            ui,
            l.t("Dauer / Ausgabe", "Durata / output"),
            format!("{} h / {} h", c.moisture.hours, c.moisture.output_hours),
        );
        text(ui, &self.study.project.weather.source);
        text(ui,l.t("Idealisierte Schnitte je Meter. Extremwerte der gespeicherten Randzellen ab der ersten Ausgabe. Kein Schimmelnachweis.","Sezioni ideali per metro. Estremi delle celle di bordo dalla prima uscita. Nessuna verifica della muffa."));
        if self.study.link.is_some() {
            let mut on = j.follow == Some(i);
            if ui
                .checkbox(
                    &mut on,
                    l.t(
                        "Bei Planänderung neu rechnen",
                        "Ricalcola alle modifiche del piano",
                    ),
                )
                .changed()
            {
                j.follow = on.then_some(i);
            }
        }
        if ui
            .button(l.t("Im Anschlussmodell zeigen", "Mostra nel modello"))
            .clicked()
        {
            self.joint.mode = 1;
            self.joint.select(j.index);
            self.go(Page::Bridge);
        }
        if ui
            .button(l.t("Zeitraum und Raster ändern", "Cambia periodo e griglia"))
            .clicked()
        {
            self.moisture_joints.mode = 0;
        }
        if ui.button(l.t("Bauteile öffnen", "Apri elementi")).clicked() {
            self.go(Page::Parts);
        }
        if ui.button(l.t("Wetter öffnen", "Apri meteo")).clicked() {
            self.go(Page::Weather);
        }
    }
}
