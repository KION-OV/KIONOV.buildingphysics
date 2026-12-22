use super::{
    building::Pick,
    frame::{App, Dialog, Page},
    pages::*,
    style::*,
};
use crate::{engine::hygro, model::*, rules, study::*};
use egui::*;

fn title_(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).font(title(21.)).color(INK));
    ui.add_space(6.);
}
fn group(ui: &mut Ui, label: &str, f: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(RichText::new(label).font(bold(13.)))
        .default_open(false)
        .show_unindented(ui, f);
}
fn cut(ui: &mut Ui) {
    ui.add_space(5.);
    ui.separator();
    ui.add_space(4.)
}
pub(super) fn select(
    ui: &mut Ui,
    id: &str,
    label: &str,
    items: &[String],
    index: &mut usize,
) -> bool {
    if items.is_empty() {
        return false;
    }
    if !label.is_empty() {
        text(ui, label)
    }
    let old = *index;
    *index = (*index).min(items.len() - 1);
    ComboBox::from_id_salt(id)
        .width(ui.available_width() - 2.)
        .selected_text(&items[*index])
        .truncate()
        .show_ui(ui, |u| {
            for (i, s) in items.iter().enumerate() {
                u.selectable_value(index, i, s);
            }
        });
    *index != old
}
fn toggle(ui: &mut Ui, l: Lang, b: &mut bool, id: &str) -> bool {
    let mut value = usize::from(*b);
    let ch = chip(
        ui,
        &[
            l.t("2D · Schnitt", "2D · Sezione"),
            l.t("3D · Volumen", "3D · Volume"),
        ],
        &mut value,
        id,
    );
    *b = value == 1;
    ch
}
fn slice_control(ui: &mut Ui, l: Lang, k: &mut usize, len: usize, axis: usize) {
    *k = (*k).min(len - 1);
    let mut local = *k + 1;
    ui.horizontal(|u| {
        let width = (u.available_width() - 109.).max(60.);
        u.spacing_mut().slider_width = width;
        u.add(
            Slider::new(&mut local, 1..=len)
                .show_value(false)
                .trailing_fill(true),
        );
        u.label(
            RichText::new(format!("{} {} / {len}", ["X", "Y", "Z"][axis], local)).font(bold(12.)),
        )
        .on_hover_text(l.t("Schnittebene", "Piano di sezione"));
    });
    *k = local - 1;
}
fn zone_select(app: &mut App, ui: &mut Ui) {
    let l = app.lang();
    let mut zone = app.study.zone;
    let options = app
        .study
        .case()
        .model
        .zones
        .iter()
        .map(|z| format!("{} · {}", floor(l, &app.study.case().model.shell, z.floor), z.name))
        .collect::<Vec<_>>();
    if select(
        ui,
        "select-zone",
        l.t("Raum", "Locale"),
        &options,
        &mut zone,
    ) {
        app.view.choose(&mut app.study, Pick::Room(zone));
        app.cell = 0;
        app.per_zone = app
            .study
            .case()
            .per_zone
            .contains_key(&app.study.case().model.zones[zone].id);
    }
}
fn number(ui: &mut Ui, name: &str, v: &mut u32, lo: usize, hi: usize, unit: &str) -> bool {
    let mut n = *v as usize;
    let ch = uint(ui, name, &mut n, lo, hi, unit);
    *v = n as u32;
    ch
}
fn usage(ui: &mut Ui, l: Lang, u: &mut Usage) -> bool {
    let mut ch = false;
    ch |= ui
        .checkbox(
            &mut u.free_floating,
            l.t(
                "Frei schwingend · ohne Heizen und Kühlen",
                "Senza riscaldamento e raffrescamento",
            ),
        )
        .changed();
    ch |= val(
        ui,
        l.t("Heizsollwert", "Riscaldamento"),
        &mut u.heat,
        -30.,
        u.cool,
        0.1,
        "°C",
    );
    ch |= val(
        ui,
        l.t("Kühlgrenze", "Limite estivo"),
        &mut u.cool,
        u.heat,
        70.,
        0.1,
        "°C",
    );
    ch |= val(
        ui,
        l.t("Luftwechsel", "Ricambio d’aria"),
        &mut u.air_change,
        0.,
        50.,
        0.01,
        "1/h",
    );
    ch |= val(
        ui,
        l.t("Nachtlüftung", "Ventilazione notturna"),
        &mut u.night_air,
        0.,
        50.,
        0.01,
        "1/h",
    );
    ch |= val(
        ui,
        l.t("Rückgewinnung", "Recupero"),
        &mut u.recovery,
        0.,
        1.,
        0.005,
        "",
    );
    ch |= val(
        ui,
        l.t("Personen", "Persone"),
        &mut u.occupancy,
        0.,
        10000.,
        0.1,
        "",
    );
    ch |= number(ui, l.t("Beginn", "Inizio"), &mut u.start_hour, 0, 23, "h");
    ch |= number(ui, l.t("Ende", "Fine"), &mut u.end_hour, 0, 24, "h");
    ch |= val(
        ui,
        l.t("Interne Last", "Carichi interni"),
        &mut u.watt_per_m2,
        0.,
        1000.,
        0.1,
        "W/m²",
    );
    ch |= val(
        ui,
        l.t("Speicherkapazität", "Capacità"),
        &mut u.capacity,
        0.,
        5000.,
        1.,
        "kJ/(m²K)",
    );
    ch |= val(
        ui,
        l.t("Sonnenschutzanteil", "Ombreggiamento"),
        &mut u.shade,
        0.,
        1.,
        0.005,
        "",
    );
    ch |= val(
        ui,
        l.t("g · Vorgabe", "g · valore base"),
        &mut u.gain_factor,
        0.,
        1.,
        0.005,
        "",
    );
    ch |= val(
        ui,
        l.t("Erdreich", "Terreno"),
        &mut u.ground,
        -30.,
        60.,
        0.1,
        "°C",
    );
    ch |= val(
        ui,
        l.t("Anfangstemperatur", "Temperatura iniziale"),
        &mut u.start_t,
        -30.,
        60.,
        0.1,
        "°C",
    );
    ch |= val(
        ui,
        l.t("Anfangsfeuchte", "Umidità iniziale"),
        &mut u.initial_rh,
        0.,
        100.,
        1.,
        "%",
    );
    cut(ui);
    heading(ui, l.t("Zeitraum der Stundenrechnung", "Periodo del calcolo orario"));
    ch |= ui
        .checkbox(
            &mut u.summer_night_air,
            l.t(
                "Nachtlüftung nur Mai bis September",
                "Ricambio notturno solo da maggio a settembre",
            ),
        )
        .changed();
    ch |= ui
        .checkbox(
            &mut u.summer_shade,
            l.t(
                "Verschattung nur Mai bis September",
                "Ombreggiamento solo da maggio a settembre",
            ),
        )
        .changed();
    text(
        ui,
        l.t(
            "Ohne Häkchen gilt der Wert ganzjährig. Es zählt die Ortszeit des Projekts. Die Einstellungen wirken auf Energie und Raumklima. Der statische Sonnenschutz bleibt separat.",
            "Senza spunta il valore vale tutto l’anno. Si usa l’ora locale del progetto. Le opzioni riguardano energia e clima interno. Il calcolo statico delle schermature è separato.",
        ),
    );
    ch
}
fn exposure(ui: &mut Ui, l: Lang, m: &mut Moisture) -> bool {
    let mut ch = val(
        ui,
        l.t("Azimut ab Nord", "Azimut da nord"),
        &mut m.azimuth,
        0.,
        360.,
        1.,
        "°",
    );
    ch |= val(
        ui,
        l.t("Exposition", "Esposizione"),
        &mut m.exposure,
        0.,
        10.,
        0.01,
        "",
    );
    ch |= val(
        ui,
        l.t("Auftrefffaktor", "Coefficiente d’urto"),
        &mut m.deposition,
        0.,
        5.,
        0.01,
        "",
    );
    ch |= val(
        ui,
        l.t("Haftanteil", "Frazione trattenuta"),
        &mut m.retained,
        0.,
        1.,
        0.01,
        "",
    );
    ch
}
impl App {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        if self.study.project.component
            && matches!(
                self.page,
                Page::Model
                    | Page::Parts
                    | Page::Rooms
                    | Page::Sound
                    | Page::Light
                    | Page::Energy
                    | Page::Air
            )
        {
            let l = self.lang();
            tag(ui, l.t("Einzelbauteil · 1 m²", "Elemento singolo · 1 m²"));
            self.link(
                ui,
                Page::Materials,
                l.t("Aufbau bearbeiten", "Modifica stratigrafia"),
            );
            self.link(ui, Page::Heat, l.t("Wärmeschutz", "Isolamento termico"));
            if action(
                ui,
                "new-project",
                l.t("Neues Projekt", "Nuovo progetto"),
                "Plus",
                false,
            ) {
                self.show(Dialog::New)
            }
            return;
        }
        match self.page {
            Page::Model => self.inspect_pick(ui),
            Page::Parts => self.inspect_component(ui),
            Page::Rooms => self.inspect_rooms(ui),
            Page::Site => self.inspect_site(ui),
            Page::Materials if self.subtab==4 => self.expertise_panel(ui),
            Page::Materials => self.inspect_materials(ui),
            Page::Heat => self.inspect_heat(ui),
            Page::Bridge if self.building_bridges()=>self.inspect_joint(ui),
            Page::Bridge => self.inspect_bridge(ui),
            Page::Weather => self.inspect_weather(ui),
            Page::Hygro if self.in_joint_hygro()=>self.inspect_moisture_joint(ui),
            Page::Hygro if self.in_glaser() => self.inspect_glaser(ui),
            Page::Hygro => self.inspect_hygro(ui),
            Page::Energy | Page::Air => self.inspect_energy(ui),
            Page::Light => self.inspect_light(ui),
            Page::Sound => self.inspect_sound(ui),
            Page::Compare => self.inspect_compare(ui),
            Page::Rules => self.inspect_rules(ui),
            Page::Review => self.inspect_review(ui),
            Page::Report => self.inspect_report(ui),
            Page::Climate => self.climate_panel(ui),
        }
    }
    pub(super) fn primary(&mut self, ui: &Ui, r: Rect) {
        let l = self.lang();
        let p = self.page;
        if let Some(job) = &self.job {
            if btn(
                ui,
                r,
                "stop-run",
                l.t("Lauf abbrechen", "Interrompi calcolo"),
                "stop",
                true,
            ) {
                job.cancel.stop()
            }
            return;
        }
        if self.study.project.component
            && matches!(
                p,
                Page::Model
                    | Page::Parts
                    | Page::Rooms
                    | Page::Sound
                    | Page::Light
                    | Page::Energy
                    | Page::Air
            )
        {
            if btn(
                ui,
                r,
                "component",
                l.t("Zum Bauteil", "Vai all’elemento"),
                "Layers",
                true,
            ) {
                self.go(Page::Materials)
            }
            return;
        }
        if p==Page::Materials && self.subtab==4{
            if btn(ui,r,"export-expert",l.t("Gutachten DE + IT","Perizie DE + IT"),"Download",true){ self.export_expertise(); }
            return;
        }
        if self.in_glaser() {
            if btn(ui, r, "glaser-layers", l.t("Schichten öffnen", "Apri strati"), "Layers", true) {
                self.go(Page::Materials);
            }
            return;
        }
        if self.building_bridges(){if btn(ui,r,"primary",l.t("Zum Wärmeschutz","Isolamento termico"),"ArrowRight",true){self.go(Page::Heat);}return;}
        let label = match p {
            Page::Model => l.t("Varianten vergleichen", "Confronta varianti"),
            Page::Parts => l.t("Bibliothek öffnen", "Apri libreria"),
            Page::Site => l.t("Standort übernehmen", "Applica sito"),
            Page::Materials => l.t("Wärmeschutz öffnen", "Apri isolamento termico"),
            Page::Rooms => l.t("Raumklima öffnen", "Apri clima interno"),
            Page::Hygro if self.in_joint_hygro()=>l.t("Anschlüsse untersuchen","Analizza nodi"),
            Page::Hygro => {
                if self.show_archive {
                    l.t("Zurück zum Projekt", "Torna al progetto")
                } else {
                    l.t("Simulation starten", "Avvia simulazione")
                }
            }
            Page::Weather => l.t("Wetter-CSV öffnen", "Apri CSV meteo"),
            Page::Compare => l.t("A und Entwurf berechnen", "Calcola A e proposta"),
            Page::Rules => l.t("Arbeitsbericht öffnen", "Apri relazione di lavoro"),
            Page::Climate => l.t("Stundenrechnung öffnen", "Apri calcolo orario"),
            Page::Report => l.t("Bericht ausgeben", "Esporta relazione"),
            Page::Review => {
                if self.study.project.component {
                    l.t("Zwei Verfahren berechnen", "Calcola due metodi")
                } else {
                    l.t("Fünf Verfahren berechnen", "Calcola cinque metodi")
                }
            }
            _ => {
                if self.study.output(p.method().unwrap()).is_some() {
                    l.t("Neu berechnen", "Ricalcola")
                } else {
                    l.t("Berechnen", "Calcola")
                }
            }
        };
        let ico = if p == Page::Parts {
            "book"
        } else if p == Page::Report {
            "Download"
        } else if p == Page::Weather {
            "Folder"
        } else if p == Page::Site {
            "Check"
        } else if (p.method().is_some() && !(p == Page::Hygro && self.show_archive))
            || matches!(p, Page::Compare | Page::Review)
        {
            "play"
        } else {
            "ArrowRight"
        };
        let primary = p != Page::Climate || !self.climate.editing_plans();
        if btn(ui, r, "primary", label, ico, primary) {
            match p {
                Page::Model => self.go(Page::Compare),
                Page::Parts => self.open_components(None),
                Page::Rooms => self.go(Page::Air),
                Page::Materials => self.go(Page::Heat),
                Page::Site => {
                    if let Err(e) = self.site_edit.validate() {
                        self.warn(e.to_string());
                        return;
                    }
                    if self.site_edit.city.trim().is_empty() {
                        self.warn(l.t("Ort fehlt", "Comune mancante"));
                        return;
                    }
                    self.study.project.site = self.site_edit.clone();
                    self.dirty = true;
                    self.problem.clear();
                    self.notice(
                        l.t(
                            "Standort übernommen · Wetterzuordnung prüfen",
                            "Sito salvato · Controllare i dati meteo",
                        ),
                        false,
                    );
                }
                Page::Weather => self.show(Dialog::Weather),
                Page::Hygro if self.show_archive => self.show_archive = false,
                Page::Compare => {
                    let i = self.study.selected.max(1);
                    self.start_jobs(
                        [0, i]
                            .into_iter()
                            .flat_map(|j| Method::LOCAL.into_iter().map(move |m| (j, m)))
                            .collect(),
                    )
                }
                Page::Review => {
                    self.start_jobs(Method::LOCAL.map(|m| (self.study.selected, m)).to_vec())
                }
                Page::Rules => self.go(Page::Report),
                Page::Report => self.show(Dialog::Export),
                Page::Climate => self.go(Page::Energy),
                _ => self.run_page(),
            }
        }
    }
    pub(super) fn reference(&mut self, ui: &mut Ui) -> bool {
        if self.study.selected != 0 {
            return false;
        }
        let l = self.lang();
        if row(
            ui,
            "edit-b",
            "Pencil",
            l.t("In Entwurf B bearbeiten", "Modifica nella proposta B"),
        ) {
            self.choose_case(1)
        }
        self.study.selected == 0
    }
    fn link(&mut self, ui: &mut Ui, p: Page, label: &str) {
        if row(ui, p.name(self.lang()), p.icon(), label) {
            self.go(p)
        }
    }
    fn inspect_pick(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let s = &self.study;
        let m = &s.case().model;
        let zone = &m.zones[s.zone];
        let current = self.view.pick;
        let opening = match current {
            Pick::Opening(i) => m.opening(i),
            Pick::Wall(id) => m.openings().find(|(f, _)| f.wall == id),
            _ => m.openings().find(|(f, _)| f.from == s.zone),
        };
        let wall = opening
            .map(|e| e.0.wall)
            .or_else(|| m.faces.iter().find(|f| f.from == s.zone).map(|f| f.wall))
            .unwrap_or_default();
        let wall = if let Pick::Wall(k) = current { k } else { wall };
        let wcode = format!("W-{wall:02}");
        let room = zone.name.clone();
        let top = format!("{} · {}", floor(l, &m.shell, zone.floor), wcode);
        tag(ui, &top);
        let title = match current {
            Pick::Opening(id) => {
                if opening.is_some_and(|(_, o)| o.window()) {
                    format!("{} F-{id:02}", l.t("Fenster", "Finestra"))
                } else {
                    format!("{} {}-{id:02}", l.t("Tür", "Porta"), l.t("T", "P"))
                }
            }
            Pick::Wall(id) => format!("{} W-{id:02}", l.t("Wand", "Parete")),
            Pick::Room(_) => room.clone(),
            Pick::Roof => l.t("Dach", "Copertura").into(),
        };
        let mut edit = false;
        let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 35.), Sense::hover());
        fit(
            ui.painter(),
            rr.with_max_x(rr.max.x - 40.),
            &title,
            super::style::title(21.5),
            INK,
        );
        if let Pick::Opening(_) = current {
            let r = rr.with_min_x(rr.right() - 35.);
            edge(ui.painter(), r, 8, LINE);
            edit = icon_btn(ui, r, l.t("Maße ändern", "Modifica misure"), "Pencil")
        }
        ui.add_space(8.);
        let mut choices = Vec::new();
        if let Some((_, o)) = opening {
            choices.push((
                format!(
                    "{}-{:02}",
                    if o.window() { "F" } else { l.t("T", "P") },
                    o.id
                ),
                Pick::Opening(o.id),
            ))
        }
        if wall != 0 {
            choices.push((wcode.clone(), Pick::Wall(wall)))
        }
        choices.push((l.t("Raum", "Locale").into(), Pick::Room(s.zone)));
        choices.push((l.t("Dach", "Tetto").into(), Pick::Roof));
        let mut active = choices
            .iter()
            .position(|(_, a)| *a == current)
            .unwrap_or_default();
        let change = chip(
            ui,
            &choices.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>(),
            &mut active,
            "objects",
        );
        ui.add_space(4.);
        match current {
            Pick::Opening(_) => {
                if let Some((_, o)) = opening {
                    pair(
                        ui,
                        l.t("Breite", "Larghezza"),
                        n(l, o.width() * 1000., 0, "mm"),
                    );
                    pair(ui, l.t("Höhe", "Altezza"), n(l, o.height * 1000., 0, "mm"));
                    pair(
                        ui,
                        l.t("Brüstung", "Davanzale"),
                        n(l, o.sill * 1000., 0, "mm"),
                    );
                    pair(
                        ui,
                        l.t("Öffnungsfläche", "Area apertura"),
                        n(l, o.area, 2, "m²"),
                    );
                }
            }
            Pick::Wall(id) => {
                let v = m.wall_stats(id);
                if v.0 > 0. {
                    pair(
                        ui,
                        l.t("Bruttofläche", "Superficie lorda"),
                        n(l, v.0, 2, "m²"),
                    );
                    pair(
                        ui,
                        l.t("Nettofläche", "Superficie netta"),
                        n(l, v.1, 2, "m²"),
                    )
                }
                if let Some(f) = m.faces.iter().find(|f| f.wall == id) {
                    pair(
                        ui,
                        if m.free_depth {
                            l.t("Wandstärke", "Spessore")
                        } else {
                            l.t("Wandstärke im Plan", "Spessore in pianta")
                        },
                        n(l, f.thickness * 1000., 0, "mm"),
                    );
                    pair(ui, l.t("Abschnitt", "Tratto"), n(l, f.length(), 2, "m"));
                    if f.outside() {
                        pair(
                            ui,
                            l.t("Azimut", "Azimut"),
                            n(l, f.bearing(s.project.site.north), 1, "°"),
                        )
                    }
                }
            }
            Pick::Room(i) => {
                let z = &m.zones[i];
                pair(
                    ui,
                    l.t("Nutzfläche", "Superficie utile"),
                    n(l, z.area, 2, "m²"),
                );
                pair(ui, l.t("Raumhöhe", "Altezza"), n(l, z.height, 2, "m"));
                pair(ui, l.t("Volumen", "Volume"), n(l, z.volume, 2, "m³"))
            }
            Pick::Roof => {
                pair(
                    ui,
                    l.t("Fläche oben", "Area superiore"),
                    n(
                        l,
                        m.horizontal
                            .iter()
                            .filter(|d| d.top && d.to.is_none() && !d.junction)
                            .map(|d| d.area)
                            .sum(),
                        2,
                        "m²",
                    ),
                );
                let mut area = 0.;
                let mut sum = 0.;
                for d in m
                    .horizontal
                    .iter()
                    .filter(|d| d.top && d.to.is_none() && !d.junction)
                {
                    area += d.area;
                    sum += d.area
                        * s.case()
                            .parts
                            .get(&m.slab_key(d))
                            .map_or(s.case().fabric.roof_u, |e| e.opaque_u());
                }
                if area > 0. {
                    pair(ui, "U Ø", n(l, sum / area, 3, "W/(m²K)"));
                }
            }
        }
        text(
            ui,
            &format!("{} · {} · Rev. {}", room, s.project.sheet, m.revision),
        );
        if self.view.tab > 0 {
            let mut floors = m.zones.iter().map(|z| z.floor).collect::<Vec<_>>();
            floors.sort();
            floors.dedup();
            let mut k = floors
                .iter()
                .position(|f| *f == self.view.floor)
                .unwrap_or_default();
            if select(
                ui,
                "floors",
                "",
                &floors.iter().map(|i| floor(l, &m.shell, *i)).collect::<Vec<_>>(),
                &mut k,
            ) {
                let idx = m.zones.iter().position(|a| a.floor == floors[k]).unwrap();
                self.view.choose(&mut self.study, Pick::Room(idx));
            }
        }
        if change {
            self.view.choose(&mut self.study, choices[active].1)
        }
        if edit {
            self.show(Dialog::Edit)
        }
        self.component_action(ui);
        if let Pick::Wall(id) = current {
            if self
                .study
                .case()
                .model
                .faces
                .iter()
                .any(|f| f.wall == id && f.outside())
                && row(
                    ui,
                    "new-window",
                    "Plus",
                    l.t("Fenster einsetzen", "Aggiungi finestra"),
                )
            {
                self.add_to_wall(id)
            }
        }
        cut(ui);
        heading(ui, l.t("Untersuchen", "Analisi"));
        self.link(
            ui,
            Page::Bridge,
            l.t("Anschluss untersuchen", "Analizza nodo"),
        );
        self.link(
            ui,
            Page::Light,
            l.t("Tageslicht im Raum", "Luce naturale nel locale"),
        );
        if row(
            ui,
            "sound",
            "sound",
            if matches!(current, Pick::Opening(_)) {
                l.t("Akustik am Fenster", "Acustica della finestra")
            } else {
                l.t("Akustik untersuchen", "Analizza acustica")
            },
        ) {
            self.go(Page::Sound);
            self.subtab = 0;
            self.sound_case = if matches!(current, Pick::Opening(_)) {
                5
            } else {
                0
            }
        }
        ui.add_space(3.);
        let msg = if self.study.project.sample {
            l.t(
                "Planmaße aus dem Muster. Die Material- und Nutzungswerte sind Annahmen.",
                "Misure dal disegno di esempio. Materiali e profili di utilizzo sono ipotesi.",
            )
        } else {
            l.t(
                "Materialien und Nutzungswerte sind Vorgaben. Vor der Berechnung anpassen.",
                "Materiali e profili sono valori iniziali. Modificarli prima del calcolo.",
            )
        };
        note(ui, msg, false);
        group(ui, l.t("Ansicht und Auswahl", "Vista e selezione"), |u| {
            text(
                u,
                l.t(
                    "Ziehen zum Drehen, Mausrad zum Zoomen, Doppelklick zum Einpassen.",
                    "Trascinare per ruotare, rotella per lo zoom, doppio clic per adattare.",
                ),
            );
            zone_select(self, u);
            if action(
                u,
                "go-zone",
                l.t("Zone zeigen", "Mostra zona"),
                "room",
                false,
            ) {
                self.view.tab = 2;
                self.view.pick = Pick::Room(self.study.zone)
            }
        });
    }

    fn inspect_site(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("Projektweit", "Intero progetto"));
        title_(ui, l.t("Standort", "Sito"));
        if self.study.project.plan_inputs.is_some() {
            text(ui,l.t("KIONOV.plan · Ort, Gebiet und Zeitzone prüfen. Schichtaufbau und Nutzungsprofil ergänzen.","KIONOV.plan · Verificare comune, territorio e fuso orario. Completare stratigrafia e profilo d’uso."));
        }
        let s = &mut self.site_edit;
        let mut choice = COUNTRIES
            .iter()
            .position(|k| *k == s.country)
            .unwrap_or_default();
        if chip(ui, &COUNTRIES, &mut choice, "country") {
            let preset = Site::preset(COUNTRIES[choice]);
            s.country = preset.country;
            s.region.clear();
            if self.study.project.plan_inputs.is_none() {
                s.city = preset.city;
                s.lat = preset.lat;
                s.lon = preset.lon;
                s.utc_offset = preset.utc_offset;
            }
        }
        let package = rules::pack(s);
        text(ui, package.name(l));
        let mut options = vec![l.t("Bitte auswählen", "Seleziona").to_owned()];
        options.extend(package.areas.clone());
        if !s.region.is_empty() && !options.contains(&s.region) {
            options.push(s.region.clone())
        }
        let mut k = options.iter().position(|v| *v == s.region).unwrap_or(0);
        if select(ui, "area", package.level(l, 1), &options, &mut k) {
            s.region = if k == 0 {
                String::new()
            } else {
                options[k].clone()
            }
        }
        field(ui, l.t("Ort", "Comune"), &mut s.city);
        val(
            ui,
            l.t("Breitengrad", "Latitudine"),
            &mut s.lat,
            -90.,
            90.,
            0.005,
            "°",
        );
        val(
            ui,
            l.t("Längengrad", "Longitudine"),
            &mut s.lon,
            -180.,
            180.,
            0.005,
            "°",
        );
        val(
            ui,
            l.t("Ortszeit ab UTC", "Ora locale da UTC"),
            &mut s.utc_offset,
            -14.,
            14.,
            0.5,
            "h",
        );
        val(
            ui,
            l.t("Nordrichtung im Plan", "Nord in pianta"),
            &mut s.north,
            -360.,
            360.,
            0.5,
            "°",
        );
        ui.checkbox(
            &mut s.oriented,
            l.t("Ausrichtung bestätigt", "Orientamento confermato"),
        );
        field(
            ui,
            l.t("Stichtag · JJJJ-MM-TT", "Data · AAAA-MM-GG"),
            &mut s.date,
        );
        let kinds = ["new", "renovation", "existing"];
        let mut ix = kinds.iter().position(|k| *k == s.kind).unwrap_or(0);
        if select(
            ui,
            "kind",
            l.t("Vorhaben", "Intervento"),
            &kinds.map(|k| rules::kind(l, k).into()),
            &mut ix,
        ) {
            s.kind = kinds[ix].into()
        }
        let uses = ["residential", "office", "school", "other"];
        let mut ix = uses.iter().position(|k| *k == s.use_case).unwrap_or(0);
        if select(
            ui,
            "use",
            l.t("Nutzung", "Destinazione"),
            &uses.map(|k| rules::use_case(l, k).into()),
            &mut ix,
        ) {
            s.use_case = uses[ix].into()
        }
        note(ui,l.t("Änderungen mit „Standort übernehmen“ speichern. Ein Ortswechsel erfordert eine neue Zuordnung der Wetterreihe.","Salvare con «Applica sito». Un cambio di località richiede una nuova associazione dei dati meteo."),false);
        self.link(ui, Page::Rooms, l.t("Nutzung je Zone", "Utilizzo per zona"))
    }
    fn inspect_rooms(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("Thermische Zone", "Zona termica"));
        zone_select(self, ui);
        let z = &self.study.case().model.zones[self.study.zone];
        pair(ui, l.t("Fläche", "Area"), n(l, z.area, 2, "m²"));
        pair(
            ui,
            l.t("Luftvolumen", "Volume d’aria"),
            n(l, z.volume, 2, "m³"),
        );
        let locked = self.reference(ui);
        let i = self.study.selected;
        let c = &mut self.study.project.cases[i];
        let z = &mut c.model.zones[self.study.zone];
        heading(ui, l.t("Nutzung und Betrieb", "Uso e gestione"));
        let mut ch = false;
        ui.add_enabled_ui(!locked, |u| {
            ch |= field(u, l.t("Raumname", "Nome locale"), &mut z.name);
            ch |= u
                .checkbox(
                    &mut z.inside,
                    l.t("Konditionierte Zone", "Zona climatizzata"),
                )
                .changed();
            let mut custom = c.per_zone.contains_key(&z.id);
            if u.checkbox(
                &mut custom,
                l.t(
                    "Eigenes Profil für diesen Raum",
                    "Profilo specifico per il locale",
                ),
            )
            .changed()
            {
                ch = true;
                if custom {
                    c.per_zone.insert(z.id.clone(), c.usage.clone());
                } else {
                    c.per_zone.remove(&z.id);
                }
            }
            text(
                u,
                if custom {
                    l.t(
                        "Gilt für den gewählten Raum.",
                        "Solo per il locale selezionato.",
                    )
                } else {
                    l.t(
                        "Gilt für alle Räume ohne eigenes Profil.",
                        "Si applica ai locali senza un profilo specifico.",
                    )
                },
            );
            ch |= usage(u, l, c.per_zone.get_mut(&z.id).unwrap_or(&mut c.usage))
        });
        self.dirty |= ch;
    }
    fn library_panel(&mut self, ui: &mut Ui, locked: bool) {
        use crate::library::{Entry, Library};
        let l = self.lang();
        let k = self.study.selected;
        let p = &mut self.study.project;
        let c = &mut p.cases[k];
        let key = Id::new("kionov.library");
        if let Some(e) = c.active_wall() {
            tag(ui, &e.title());
            text(ui, &e.wall.source);
            let m = &e.materials[self.layer.min(3)];
            if m.source != e.wall.source {
                text(ui, &m.source);
            }
            group(
                ui,
                l.t("Akustik des Aufbaus", "Acustica della parete"),
                |u| {
                    if e.wall.r_source.as_ref() != Some(&e.wall.source) {
                        text(
                            u,
                            e.wall
                                .r_source
                                .as_deref()
                                .unwrap_or(l.t("Kein R für die Fassade", "R di facciata assente")),
                        );
                    }
                    for (j, hz) in BANDS.iter().enumerate() {
                        let r = e.wall.r_db.map_or("—".into(), |v| n(l, v[j], 1, "dB"));
                        let a = e.materials[3]
                            .alpha
                            .map_or("—".into(), |v| n(l, v[j], 2, ""));
                        pair(u, &format!("{hz} Hz"), format!("R {r} · α {a}"));
                    }
                },
            );
        }
        if c.detached_wall() {
            note(
                ui,
                l.t(
                    "Geänderter Aufbau · kein R für die Fassade",
                    "Stratigrafia modificata · R di facciata assente",
                ),
                true,
            );
            if let Some(source) = &c.fabric.layers[self.layer.min(c.fabric.layers.len() - 1)].origin
            {
                text(ui, source);
            }
        }
        let mut picked = None;
        let mut single = None;
        group(
            ui,
            l.t(
                "Einzelaufbau · Format 1",
                "Stratigrafia singola · Formato 1",
            ),
            |u| {
                let mut path = u.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
                if field(u, l.t("Bibliothek (.json)", "Libreria (.json)"), &mut path) {
                    u.data_mut(|d| d.insert_temp(key, path.clone()));
                }
                if row(
                    u,
                    "lib-load",
                    "book",
                    l.t("Bibliothek öffnen", "Apri libreria"),
                ) {
                    #[cfg(windows)]
                    if let Some(f) = rfd::FileDialog::new()
                        .add_filter("KIONOV.library", &["json"])
                        .pick_file()
                    {
                        path = f.display().to_string();
                        u.data_mut(|d| d.insert_temp(key, path.clone()));
                    }
                    if !path.trim().is_empty() {
                        let res = Library::load(std::path::Path::new(path.trim()));
                        u.data_mut(|d| d.insert_temp(key, res));
                    }
                }
                let entries = u.data(|d| d.get_temp::<Result<Vec<Entry>, String>>(key));
                let mut list = Vec::new();
                for (id, e) in &p.catalog {
                    if !list.iter().any(|(_, v)| v == e) {
                        list.push((format!("W-{id}"), e.clone()))
                    }
                }
                match entries {
                    Some(Err(e)) => note(u, &e, true),
                    Some(Ok(v)) => list.extend(v.into_iter().map(|e| (String::new(), e))),
                    None => (),
                }
                list.extend(Library::examples().into_iter().map(|e| (String::new(), e)));
                text(
                    u,
                    l.t(
                        "Ersetzt alle Schichten der Variante. Die Akustik gilt für die Fassade.",
                        "Sostituisce tutti gli strati della variante. R vale per la facciata.",
                    ),
                );
                group(
                    u,
                    l.t("Einzelmaterial übernehmen", "Applica un materiale"),
                    |v| {
                        text(v,l.t("Ersetzt die gewählte Schicht bei gleicher Dicke. Bauteilwerte entfallen.","Sostituisce lo strato selezionato mantenendo lo spessore. I dati della parete decadono."));
                        let mut shown = std::collections::BTreeSet::new();
                        for (_, e) in &list {
                            for (m, layer) in e.materials.iter().zip(e.stack()) {
                                let token = crate::store::fingerprint(m);
                                if shown.insert(token.clone()) {
                                    v.push_id(token, |v| {
                                        if v.add_enabled(
                                            !locked,
                                            Button::new(split_layer(&m.name, l)),
                                        )
                                        .on_hover_text(format!(
                                            "{} · λ {} W/(mK) · ρ {} kg/m³",
                                            m.source, m.lambda, m.rho
                                        ))
                                        .clicked()
                                        {
                                            single = Some(layer);
                                        }
                                    });
                                }
                            }
                        }
                    },
                );
                for (i, (id, e)) in list.into_iter().enumerate() {
                    u.push_id(i, |v| {
                        cut(v);
                        text(v, &format!("{id} {} · {}", e.wall.name, e.wall.source));
                        if v.add_enabled(!locked, Button::new(e.title()))
                            .on_hover_text(
                                e.materials
                                    .iter()
                                    .zip(e.wall.mm)
                                    .map(|(m, t)| format!("{} · {t} mm", m.name))
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            )
                            .clicked()
                        {
                            picked = Some(e);
                        }
                    });
                }
            },
        );
        if let Some(mut item) = single {
            let i = self.layer.min(c.fabric.layers.len() - 1);
            item.mm = c.fabric.layers[i].mm;
            c.fabric.layers[i] = item;
            c.catalogue = None;
            self.dirty = true;
        }
        if let Some(e) = picked {
            if c.set_wall(&e).is_ok() {
                self.layer = 0;
                self.dirty = true;
            }
        }
        if !locked && c.fabric.layers.len() == 4 && c.fabric.strip.is_none() {
            super::library_editor::editor(ui, c, l);
        }
        cut(ui);
    }
    fn inspect_materials(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let locked = self.reference(ui);
        self.component_summary(ui);
        self.section_choice(ui);
        if !self.study.case().assigned_walls() {
            self.library_panel(ui, locked);
        }
        let bound = self.study.case().assigned_walls();
        let locked = locked || bound;
        let c = &mut self.study.project.cases[self.study.selected];
        let f = &mut c.fabric;
        self.layer = self.layer.min(f.layers.len() - 1);
        let k = self.layer;
        tag(
            ui,
            &format!(
                "{} {:02} / {:02}",
                l.t("Schicht", "Strato"),
                k + 1,
                f.layers.len()
            ),
        );
        title_(ui, split_layer(&f.layers[k].name, l));
        if bound {
            let d = &f.layers[k];
            pair(ui, l.t("Dicke", "Spessore"), n(l, d.mm, 2, "mm"));
            pair(ui, "λ", n(l, d.conductivity, 4, "W/(mK)"));
            pair(ui, "ρ", n(l, d.density, 1, "kg/m³"));
            pair(ui, "c", n(l, d.capacity, 1, "J/(kgK)"));
            pair(ui, "μ", n(l, d.mu, 1, ""));
            if let Some(s) = f.strip_at(k) {
                pair(
                    ui,
                    l.t("Parallelanteil", "Quota parallela"),
                    n(l, 100. * s.fraction, 1, "%"),
                );
                pair(ui, "λ₂", n(l, s.conductivity, 4, "W/(mK)"));
            }
            if let Some(source) = &d.origin {
                text(ui, source);
            }
            text(ui,l.t("Für Änderungen eine eigene Fassung in der Bibliothek anlegen. Feuchtekennlinien sind separat erforderlich.","Per le modifiche crea una versione personale nella libreria. Le curve igrometriche vanno fornite separatamente."));
            return;
        }
        let mut ch = false;
        ui.add_enabled_ui(!locked,|u|{
   let interior=k+1==f.layers.len();
   let d=&mut f.layers[k];
   let curves=&hygro::CURVES;
   let current=hygro::curve_for(d);
   u.label(l.t("Feuchtekennlinie","Curva igrometrica"));
   ComboBox::from_id_salt("curve-layer").width(u.available_width()).selected_text(current.and_then(|i|curves[i]["name"].as_str()).unwrap_or(l.t("Material wählen","Scegli materiale"))).show_ui(u,|v|{
    for (i,m) in curves.iter().enumerate(){
     let name=m["name"].as_str().unwrap();
     if v.selectable_label(current==Some(i),name).clicked(){
      d.name=name.into();d.material=Some(i);d.origin=Some(format!("HAM-{i} · {}",m["source"].as_str().unwrap()));
      d.conductivity=m["lambda_dry"].as_f64().unwrap();d.density=m["density"].as_f64().unwrap();d.capacity=m["heat_capacity"].as_f64().unwrap();d.mu=m["mu"].as_f64().unwrap();ch=true;
     }
    }
   });
   if d.material.is_some_and(|i|i>=3){text(u,l.t("Tampere · Laborwerte, mittlere Kurve. Produkt und Dicke prüfen.","Tampere · Curva media di laboratorio. Verificare prodotto e spessore."));}
   ch|=field(u,l.t("Materialname","Materiale"),&mut d.name);
   ch|=val(u,l.t("Dicke","Spessore"),&mut d.mm,0.1,5000.,0.5,"mm");
   let mut prop=val(u,"λ",&mut d.conductivity,0.0001,500.,0.0001,"W/(mK)");
   prop|=val(u,l.t("Rohdichte","Densità"),&mut d.density,0.1,50000.,1.,"kg/m³");
   prop|=val(u,l.t("Wärmekapazität","Calore specifico"),&mut d.capacity,0.1,100000.,1.,"J/(kgK)");
   prop|=val(u,"μ",&mut d.mu,0.01,10000000.,0.1,"");
   if prop{d.material=None;d.origin=None;ch=true}
   pair(u,"R",n(l,d.mm/1000./d.conductivity,4,"m²K/W"));pair(u,"sd",n(l,d.mm*d.mu/1000.,3,"m"));
   if d.material.is_none(){note(u,l.t("Keine passende Feuchtekennlinie. Für Hygrothermik ein Kurvenmaterial wählen.","Curva igrometrica assente. Per l’igrotermia scegliere un materiale con curva."),true)}
   else{text(u,l.t("Feuchtekennlinie vorhanden · Entwicklungsdaten","Curva igrometrica disponibile · Dati di sviluppo"))}
   group(u,l.t("Inhomogene Schicht","Strato eterogeneo"),|v|{
    let mut enabled=f.strip.as_ref().is_some_and(|s|s.layer==k);
    if v.checkbox(&mut enabled,l.t("Paralleler Wärmeweg in dieser Schicht","Percorso termico parallelo nello strato")).changed(){
     f.strip=enabled.then_some(Strip{layer:k,..Default::default()});ch=true;
    }
    if let Some(s)=f.strip.as_mut().filter(|s|s.layer==k){
     ch|=val(v,l.t("Flächenanteil","Frazione di area"),&mut s.fraction,0.001,0.999,0.005,"");
     ch|=val(v,"λ",&mut s.conductivity,0.0001,500.,0.001,"W/(mK)");
     ch|=val(v,"ρ",&mut s.density,1.,50000.,1.,"kg/m³");ch|=val(v,"c",&mut s.capacity,1.,100000.,1.,"J/(kgK)");
    }
    text(v,l.t("Ein Streifen je Aufbau. Das Temperaturprofil zeigt den Grundpfad. Hygro3D benötigt einen Aufbau ohne diesen Streifen.","Una fascia per pacchetto. Il profilo mostra il percorso base. Hygro3D richiede strati senza questa fascia."));
   });
   group(u,l.t("Licht und Schall an der Oberfläche","Luce e suono sulla superficie"),|v|{
    let mut surface=d.finish.is_some();
    if v.checkbox(&mut surface,l.t("Oberflächenwerte hinterlegen","Definisci proprietà superficiali")).changed(){
     d.finish=surface.then(||Finish{reflectance:c.optics.wall,alpha:c.sound.absorption,source:"Modellannahme / Ipotesi".into()});ch=true;
    }
    text(v,if interior{l.t("Als innerste Schicht bestimmt diese Oberfläche den Wandwert für alle Räume des Entwurfs.","Questa finitura interna definisce le proprietà delle pareti in tutti i locali della variante.")}else{l.t("Wirkt erst an der innersten Schicht.","Si applica solo allo strato più interno.")});
    if let Some(q)=&mut d.finish{
     ch|=val(v,l.t("Lichtreflexion","Riflessione luminosa"),&mut q.reflectance,0.,1.,0.005,"");
     for (i,hz)in BANDS.iter().enumerate(){ch|=val(v,&format!("α · {hz} Hz"),&mut q.alpha[i],0.,1.,0.005,"")}
     ch|=field(v,l.t("Quelle Oberfläche","Fonte finitura"),&mut q.source);
    }
   });
   heading(u,l.t("Materialbibliothek","Catalogo materiali"));
   let mut options=Fabric::default().layers;
   options.push(Layer{origin:None,finish:None,name:"Wärmedämmputz / Intonaco termoisolante".into(),mm:30.,conductivity:0.1,density:610.,capacity:1000.,mu:6.9,material:Some(2)});
   for(item,v)in options.iter().enumerate(){
    if row(u,&format!("mat{item}"),"book",split_layer(&v.name,l)){let mm=d.mm;*d=v.clone();d.mm=mm;ch=true}
   }
   cut(u);
   if action(u,"addlayer",l.t("Schicht duplizieren","Duplica strato"),"Plus",false)&&f.layers.len()<32{let next=f.layers[k].clone();f.layers.insert(k+1,next);if let Some(s)=f.strip.as_mut().filter(|s|s.layer>k){s.layer+=1}self.layer=k+1;ch=true}
   if k>0&&row(u,"up","back",l.t("Nach außen verschieben","Sposta verso l’esterno")){f.layers.swap(k,k-1);if let Some(s)=&mut f.strip{if s.layer==k{s.layer-=1}else if s.layer==k-1{s.layer+=1}}self.layer=k-1;ch=true}
   if k+1<f.layers.len()&&row(u,"down","right",l.t("Nach innen verschieben","Sposta verso l’interno")){f.layers.swap(k,k+1);if let Some(s)=&mut f.strip{if s.layer==k{s.layer+=1}else if s.layer==k+1{s.layer-=1}}self.layer=k+1;ch=true}
   if f.layers.len()>1&&row(u,"drop","minus",l.t("Schicht entfernen","Rimuovi strato")){f.layers.remove(k);if let Some(s)=&mut f.strip{if s.layer==k{f.strip=None}else if s.layer>k{s.layer-=1}}self.layer=k.min(f.layers.len()-1);ch=true}
  });
        if ch && c.active_wall().is_none() {
            c.catalogue = None;
        }
        self.dirty |= ch;
    }
    fn inspect_heat(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let envelope = !self.study.project.component
            && self.subtab == 0
            && !self.study.case().parts.is_empty();
        if envelope {
            tag(ui, l.t("Gebäudehülle", "Involucro"));
            title_(ui, l.t("Wärmeverluste", "Dispersioni"));
            if let Some(Output::Heat(h)) = self.study.output(Method::Heat) {
                use crate::library::components::Kind;
                let inv = self.study.case().model.inventory();
                let mut values = std::collections::BTreeMap::new();
                for t in &h.components {
                    if let Some(s) = inv.0.get(&t.key) {
                        *values.entry(s.kind).or_insert(0.) += t.h;
                    }
                }
                for k in [
                    Kind::Wall,
                    Kind::Window,
                    Kind::Door,
                    Kind::Roof,
                    Kind::Floor,
                ] {
                    if let Some(v) = values.get(&k) {
                        pair(ui, k.name(l == Lang::It), n(l, *v, 2, "W/K"));
                    }
                }
                let c = self.study.case();
                pair(
                    ui,
                    l.t("Wärmebrücken", "Ponti termici"),
                    opt(l, c.bridge_h().ok(), 2, "W/K"),
                );
                pair(ui, l.t("Gesamt H", "Totale H"), n(l, h.h, 2, "W/K"));
                ui.separator();
            }
            self.component_summary(ui);
        } else {
            tag(
                ui,
                l.t("Außenwand · stationär", "Parete esterna · stazionario"),
            );
            title_(ui, l.t("Wärmedurchgang", "Trasmittanza"));
            self.section_choice(ui);
            if let Some(Output::Heat(h)) = self.study.output(Method::Heat) {
                pair(ui, "R", n(l, h.resistance, 3, "m²K/W"));
                pair(
                    ui,
                    l.t("Flächenmasse", "Massa superficiale"),
                    n(l, h.mass, 1, "kg/m²"),
                );
                pair(
                    ui,
                    l.t("Wärmekapazität", "Capacità"),
                    n(l, h.capacity, 1, "kJ/(m²K)"),
                );
                if self.study.case().parts.is_empty() {
                    pair(
                        ui,
                        l.t("Restwandfläche", "Parete opaca"),
                        n(l, h.opaque, 2, "m²"),
                    );
                    pair(ui, l.t("Öffnungen", "Aperture"), n(l, h.openings, 2, "m²"));
                }
            }
            self.link(
                ui,
                Page::Materials,
                l.t("Schichten bearbeiten", "Modifica strati"),
            );
        }
        let locked = self.reference(ui);
        let i = self.study.selected;
        let scheduled=self.study.case().bridges.active;
        let automatic_length = self.study.case().window_perimeter();
        let case = self.study.case();
        let assigned = case.assigned_walls();
        let inv = case.model.inventory();
        let free = |kind| {
            case.parts.is_empty()
                || inv
                    .0
                    .values()
                    .any(|s| s.kind == kind && case.parts.get(&s.key).is_none())
        };
        use crate::library::components::Kind;
        let defaults = [Kind::Window, Kind::Door, Kind::Roof, Kind::Floor].map(free);
        let f = &mut self.study.project.cases[i].fabric;
        let mut ch = false;
        ui.add_enabled_ui(!locked, |u| {
            heading(u, l.t("Randbedingungen", "Condizioni al contorno"));
            ch |= val(
                u,
                l.t("Außen", "Esterno"),
                &mut f.outside,
                -90.,
                80.,
                0.2,
                "°C",
            );
            ch |= val(
                u,
                l.t("Innen", "Interno"),
                &mut f.inside,
                -40.,
                80.,
                0.2,
                "°C",
            );
            u.add_enabled_ui(!assigned, |u| {
                ch |= val(u, "Rsi", &mut f.rsi, 0.001, 1., 0.001, "m²K/W");
                ch |= val(u, "Rse", &mut f.rse, 0.001, 1., 0.001, "m²K/W");
            });
            if defaults.contains(&true) {
                heading(
                    u,
                    l.t(
                        "Vorgaben für freie Flächen",
                        "Valori per elementi non assegnati",
                    ),
                );
            }
            for ((label, v), available) in [
                (l.t("Fenster Uw", "Finestre Uw"), &mut f.uw),
                (l.t("Tür Ud", "Porta Ud"), &mut f.door_u),
                (l.t("Dach", "Tetto"), &mut f.roof_u),
                (l.t("Bodenplatte", "Pavimento"), &mut f.floor_u),
            ]
            .into_iter()
            .zip(defaults)
            {
                if available {
                    ch |= val(u, label, v, 0.01, 20., 0.01, "W/(m²K)");
                }
            }
            heading(u, l.t("Wärmebrücken", "Ponti termici"));
            if scheduled{text(u,l.t("Anschlussliste aktiv","Elenco nodi attivo"));}else{
            ch |= u
                .checkbox(
                    &mut f.edge_auto,
                    l.t(
                        "Alle Fensterumfänge verwenden",
                        "Usa il perimetro di tutte le finestre",
                    ),
                )
                .changed();
            if f.edge_auto {
                pair(
                    u,
                    l.t("Anschlusslänge", "Perimetro"),
                    n(l, automatic_length, 3, "m"),
                )
            } else {
                ch |= val(
                    u,
                    l.t("Länge der Brücke", "Lunghezza ponte"),
                    &mut f.psi_length,
                    0.,
                    100000.,
                    0.1,
                    "m",
                );
            }
            ch |= val(u, "ψ", &mut f.psi, -5., 100., 0.001, "W/(mK)");
            }
            ch |= val(u, "Σ χ", &mut f.chi, -10., 100., 0.001, "W/K");
        });
        self.dirty |= ch;
    }
    fn inspect_bridge(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(
            ui,
            l.t("Anschlussdetail · FVM", "Nodo costruttivo · Volumi finiti"),
        );
        title_(ui, l.t("Fuge und Anker", "Giunto e ancoraggio"));
        self.section_choice(ui);
        let mut transfer = None;
        if let Some(Output::Bridge(b)) = self.study.output(Method::Bridge) {
            let f = &b.field;
            let sh = f.shape();
            let [x, y, z] = indices(self.chart);
            chip(
                ui,
                &[l.t("Temperatur", "Temperatura"), "λ", "qₓ"],
                &mut self.variable,
                "bridge-var",
            );
            if self.variable == 0 && self.chart != 3 {
                ui.checkbox(&mut self.isolines, l.t("Isothermen", "Isoterme"));
            }
            if sh[z] > 1 {
                slice_control(ui, l, &mut self.slice, sh[z], z);
            }
            pair(
                ui,
                l.t("Netz", "Griglia"),
                format!("{} × {} × {}", sh[0], sh[1], sh[2]),
            );
            let pt = point_index(sh, self.chart, self.slice, self.cell.min(sh[x] * sh[y] - 1));
            pair(ui, l.t("Messpunkt", "Punto"), n(l, f.t[pt], 2, "°C"));
            pair(ui, "λ", n(l, f.conductivity[pt], 4, "W/(mK)"));
            pair(ui, "fRsi", l.num(b.factor, 4));
            if let Some(e) = &b.change {
                group(ui, l.t("Netzvergleich", "Confronto delle griglie"), |u| {
                    pair(
                        u,
                        l.t("Zellen", "Celle"),
                        format!("{} → {}", e.cells, f.t.len()),
                    );
                    pair(u, "Δψ", n(l, e.delta_psi, 5, "W/(mK)"));
                    if let Some(q) = e.delta_chi {
                        pair(u, "Δχ", n(l, q, 6, "W/K"))
                    }
                    pair(u, "ΔT min", n(l, e.delta_min, 4, "K"));
                    text(u,l.t("Feines Netz abzüglich des gröberen. Bei relevanten Abweichungen die Auflösung weiter erhöhen.","Griglia fine meno griglia grossolana. Se gli scarti sono rilevanti aumentare la risoluzione."));
                });
            }
            group(ui, l.t("Bilanz und Bezug", "Bilancio e riferimento"), |u| {
                pair(u, "U", n(l, b.reference_u, 4, "W/(m²K)"));
                pair(u, "L₂D", n(l, b.linear_conductance, 4, "W/(mK)"));
                let unit = if sh[2] == 1 { "W/m" } else { "W" };
                pair(
                    u,
                    l.t("Wärme innen", "Calore interno"),
                    n(l, f.q_inner, 6, unit),
                );
                pair(
                    u,
                    l.t("Wärme außen", "Calore esterno"),
                    n(l, f.q_outer, 6, unit),
                );
                pair(u, l.t("Iterationen", "Iterazioni"), f.steps.to_string());
                pair(u, l.t("Residuum", "Residuo"), format!("{:.3e}", f.residual));
                if self.study.selected != 0 && !self.study.case().bridges.active
                    && action(
                        u,
                        "take-bridge",
                        l.t("ψ und χ übernehmen", "Applica ψ e χ"),
                        "Check",
                        false,
                    )
                {
                    transfer = Some((b.psi, b.chi.unwrap_or(0.)))
                }
                text(
                    u,
                    l.t(
                        "Die Anschlusslänge separat im Wärmeschutz festlegen.",
                        "Definire la lunghezza del ponte in Isolamento termico.",
                    ),
                );
            });
        }
        let locked = self.reference(ui);
        let c = &mut self.study.project.cases[self.study.selected];
        let d = &mut c.detail;
        let thickness = c.fabric.layers.iter().map(|d| d.mm).sum::<f64>();
        let mut ch = false;
        if let Some((psi, chi)) = transfer {
            c.fabric.psi = psi;
            c.fabric.chi = chi;
            ch = true
        }
        ui.add_enabled_ui(!locked,|u|{
   heading(u,l.t("Geometrie","Geometria"));ch|=toggle(u,l,&mut d.three_d,"bridge3d");
   ch|=val(u,l.t("Breite","Larghezza"),&mut d.width,0.05,10.,0.01,"m");ch|=val(u,l.t("Höhe","Altezza"),&mut d.height,0.05,10.,0.01,"m");
   ch|=val(u,l.t("Fugenbreite","Larghezza giunto"),&mut d.strip_mm,0.,1000.*d.width,1.,"mm");
   ch|=val(u,l.t("λ Fuge","λ giunto"),&mut d.strip_k,0.001,500.,0.01,"W/(mK)");
   if d.three_d{ch|=val(u,l.t("Ankerkante","Lato ancoraggio"),&mut d.anchor_mm,0.,d.width.min(d.height)*1000.,0.5,"mm");
    ch|=val(u,l.t("λ Anker","λ ancoraggio"),&mut d.anchor_k,0.001,500.,0.05,"W/(mK)")}
   ch|=val(u,l.t("Zusatzdämmung","Isolante aggiuntivo"),&mut d.end_insulation_mm,0.,500.,0.5,"mm");
   ch|=uint(u,l.t("Grundauflösung","Risoluzione"),&mut d.resolution,3,72,"");
   ch|=u.checkbox(&mut d.refine,l.t("An Grenzflächen verfeinern","Raffina alle interfacce")).changed();
   group(u,l.t("Eigene Materialbereiche","Inserti personalizzati"),|u|{
    text(u,l.t("Quader in mm. X beginnt an der Außenseite. Y und Z laufen über Breite und Höhe. Spätere Einträge überschreiben frühere.","Parallelepipedi in mm. X inizia all’esterno. Y e Z corrispondono a larghezza e altezza. L’ultimo inserto ha priorità."));
    let mm=[thickness+d.end_insulation_mm,d.width*1000.,d.height*1000.];
    let mut remove=None;
    for (i,p)in d.inserts.iter_mut().enumerate(){u.push_id(i,|v|{
     ch|=field(v,l.t("Bezeichnung","Nome"),&mut p.label);ch|=v.checkbox(&mut p.local_3d,l.t("Nur im 3D-Modell","Solo in 3D")).changed();
     for j in 0..if p.local_3d{3}else{2}{
      let name=["X","Y","Z"][j];
      ch|=val(v,&format!("{name} · min"),&mut p.from_mm[j],0.,mm[j]-0.01,0.1,"mm");
      ch|=val(v,&format!("{name} · max"),&mut p.to_mm[j],(p.from_mm[j]+0.01).min(mm[j]),mm[j],0.1,"mm")
     }
     ch|=val(v,"λ",&mut p.conductivity,0.001,500.,0.01,"W/(mK)");
     if row(v,"remove","minus",l.t("Bereich entfernen","Rimuovi inserto")){remove=Some(i)}
    });}
    if let Some(i)=remove{d.inserts.remove(i);ch=true}
    if d.inserts.len()<40&&action(u,"insert",l.t("Bereich einfügen","Aggiungi inserto"),"Plus",false){
     d.inserts.push(Insert{label:format!("{} {}",l.t("Einsatz","Inserto"),d.inserts.len()+1),from_mm:mm.map(|x|x*0.15),to_mm:mm.map(|x|x*0.4),conductivity:1.2,local_3d:d.three_d});ch=true
    }
   });
  });
        self.dirty |= ch;
        note(ui,l.t("Modellierter Wandanschluss mit mittiger Fuge. Netz verfeinern und ψ, χ und die niedrigste Oberflächentemperatur vergleichen.","Nodo modellato con giunto centrale. Raffinare la griglia e confrontare ψ, χ e la temperatura minima superficiale."),false);
        self.link(
            ui,
            Page::Heat,
            l.t("Randbedingungen ändern", "Modifica condizioni"),
        )
    }

    fn inspect_weather(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let p = &mut self.study.project;
        tag(ui, l.t("Stündliche Daten · UTC", "Dati orari · UTC"));
        title_(ui, &p.site.city);
        let count = p.weather.hours.len();
        if count > 0 {
            text(ui, &p.weather.source);
            let first = p.weather.hours[0].time - chrono::Duration::hours(1);
            pair(
                ui,
                l.t("Beginn", "Inizio"),
                first.format("%d.%m.%Y %H h").to_string(),
            );
            pair(
                ui,
                l.t("Ende", "Fine"),
                p.weather.hours[count - 1]
                    .time
                    .format("%d.%m.%Y %H h")
                    .to_string(),
            );
            if let Err(e) = p.check_weather() {
                note(ui, &e.to_string(), true);
                if action(
                    ui,
                    "link",
                    l.t("Wetter diesem Ort zuordnen", "Associa dati al sito"),
                    "Check",
                    false,
                ) {
                    p.weather_site = p.weather_key();
                    self.dirty = true
                }
            }
            let h = &p.weather.hours[self.hour.min(count - 1)];
            heading(ui, &h.time.format("%d.%m.%Y · %H UTC").to_string());
            pair(ui, l.t("Temperatur", "Temperatura"), n(l, h.t, 1, "°C"));
            pair(ui, "RH", n(l, h.rh, 1, "%"));
            pair(
                ui,
                l.t("Wind", "Vento"),
                format!("{} m/s · {}°", l.num(h.wind, 1), l.num(h.direction, 0)),
            );
            pair(
                ui,
                l.t("Sonnenhöhe", "Altezza solare"),
                n(l, h.sun(&p.site).z.asin().to_degrees(), 1, "°"),
            );
            let m = &p.cases[self.study.selected].moisture;
            let load = h.rain_load(m.azimuth, m.exposure, m.deposition);
            pair(
                ui,
                l.t("Schlagregen", "Pioggia battente"),
                n(l, load, 3, "kg/m²"),
            );
            pair(
                ui,
                l.t("Haftend", "Trattenuta"),
                n(l, load * m.retained, 3, "kg/m²"),
            );
            if h.wdr_mm.is_some() {
                text(
                    ui,
                    l.t(
                        "Der Fassadenwert stammt aus der CSV.",
                        "Il valore in facciata proviene dal CSV.",
                    ),
                )
            }
            if count < 8760 {
                note(
                    ui,
                    l.t(
                        "Teilzeitraum. Summen gelten für die geladenen Stunden.",
                        "Periodo parziale. Le somme si riferiscono alle ore caricate.",
                    ),
                    false,
                )
            }
        } else {
            note(ui,l.t("CSV mit fortlaufenden Stundenenden in UTC laden. Datenquelle und Standort anschließend prüfen.","Caricare un CSV con ore consecutive in UTC e verificare fonte e località."),false)
        }
        let locked = self.reference(ui);
        let m = &mut self.study.project.cases[self.study.selected].moisture;
        heading(ui, l.t("Fassadenlast", "Carico di pioggia"));
        self.dirty |= ui.add_enabled_ui(!locked, |u| exposure(u, l, m)).inner;
        self.link(ui, Page::Site, l.t("Standort ändern", "Modifica sito"));
        self.link(
            ui,
            Page::Hygro,
            l.t("Feuchtetransport rechnen", "Calcola trasporto di umidità"),
        )
    }
    fn inspect_hygro(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let archived = self.show_archive;
        if !archived {
            self.section_choice(ui);
        }
        tag(
            ui,
            if archived {
                l.t("Separates Archiv", "Archivio separato")
            } else {
                hygro::Solver::local().label(l==Lang::It)
            },
        );
        title_(
            ui,
            if archived {
                l.t("Ergebnisdatei", "File dei risultati")
            } else {
                l.t("Feuchtetransport", "Trasporto di umidità")
            },
        );
        let run = if archived {
            self.archive.as_ref()
        } else if let Some(Output::Hygro(v)) = self.study.output(Method::Hygro) {
            Some(v)
        } else {
            None
        };
        if let Some(v) = run {
            let out = &v.result;
            let dims = out.shape();
            let f = &out.frames[self.frame.min(out.frames.len() - 1)];
            let prev = self.chart;
            chip(ui, &["XY", "XZ", "YZ", "3D"], &mut self.chart, "hygro-sect");
            if self.chart != 3 {
                ui.checkbox(&mut self.isolines, l.t("Isolinien", "Isolinee"));
            }
            if self.chart != prev {
                self.cell = 0;
                self.slice = 0
            }
            let [x, y, z] = indices(self.chart);
            if dims[z] > 1 {
                slice_control(ui, l, &mut self.slice, dims[z], z);
            }
            let k = point_index(
                dims,
                self.chart,
                self.slice,
                self.cell.min(dims[x] * dims[y] - 1),
            );
            if let Some(q) = &f.fields[k] {
                pair(ui, l.t("Temperatur", "Temperatura"), n(l, q.t, 2, "°C"));
                pair(
                    ui,
                    l.t("Relative Feuchte", "Umidità relativa"),
                    n(l, q.rh, 2, "%"),
                );
                pair(
                    ui,
                    l.t("Wassergehalt", "Contenuto d’acqua"),
                    n(l, q.water, 3, "kg/m³"),
                )
            }
            pair(
                ui,
                l.t("Massensaldo", "Residuo di massa"),
                format!("{:.3e} kg", out.water_balance_kg),
            );
            pair(
                ui,
                l.t("Wärmesaldo", "Residuo termico"),
                format!("{:.3e} J", out.heat_balance_j),
            );
            if out.curve_overshoot_kg_m3 > 0.00001 {
                note(
                    ui,
                    l.t(
                        "Materialkurve überschritten. Ergebnis fachlich prüfen.",
                        "Curva del materiale superata. Verificare il risultato.",
                    ),
                    true,
                )
            }
            group(ui, l.t("Lauf und Herkunft", "Calcolo e provenienza"), |u| {
                text(u, &v.id);
                text(u, &format!("SHA-256 · {}", v.digest));
                if !v.solver.is_empty() {
                    text(u, &format!("Hygro3D · SHA-256 · {}", v.solver))
                }
                pair(
                    u,
                    l.t("Zeitschritte", "Passi di tempo"),
                    out.accepted_steps.to_string(),
                );
                text(u, &out.weather_source)
            });
        }
        if run.is_some_and(|v| !archived && v.solver != hygro::Solver::local().digest) {
            note(ui,l.t("Gespeicherter Lauf mit anderem Solverstand. Der lokale Stand ist separat zu prüfen.","Calcolo salvato con un’altra versione del solutore. Verificare separatamente il programma locale."),true);
        }
        if archived {
            note(ui,l.t("Dieser Lauf ist keine Berechnung für das geöffnete Projekt und erscheint nicht im Bericht.","Questo calcolo è separato dal progetto e non compare nella relazione."),true);
            return;
        }
        if row(
            ui,
            "archive",
            "History",
            l.t("Ergebnisdatei öffnen", "Apri file di risultati"),
        ) {
            self.show(Dialog::Archive)
        }
        if self.archive.is_some()
            && row(
                ui,
                "recent",
                "Eye",
                l.t("Archiv ansehen", "Mostra archivio"),
            )
        {
            self.show_archive = true;
            self.frame = usize::MAX
        }
        if let Err(e) = self.study.project.check_weather() {
            note(ui, &e.to_string(), true)
        }
        let solver = hygro::Solver::local();
        if !solver.integrated() && (!solver.path.is_file() || solver.digest.len()!=64) {
            note(
                ui,
                l.t(
                    "Externen Solver und Prüfsumme gemeinsam angeben.",
                    "Specificare sia il solutore esterno sia la sua impronta.",
                ),
                true,
            )
        }
        self.link(
            ui,
            Page::Weather,
            l.t("Wetter und Schlagregen", "Meteo e pioggia battente"),
        );
        self.link(
            ui,
            Page::Materials,
            l.t("Materialien und Kurven", "Materiali e curve"),
        );
        let lock = self.reference(ui);
        let count = self.study.project.weather.hours.len();
        let c = &mut self.study.project.cases[self.study.selected];
        let m = &mut c.moisture;
        let mut ch = false;
        ui.add_enabled_ui(!lock, |u| {
            heading(u, l.t("Zeitraum und Raster", "Periodo e griglia"));
            ch |= toggle(u, l, &mut m.three_d, "hygro3d");
            let limit = count.max(1);
            ch |= uint(
                u,
                l.t("Startversatz", "Ora di avvio"),
                &mut m.period_start,
                0,
                limit - 1,
                "h",
            );
            ch |= uint(
                u,
                l.t("Dauer", "Durata"),
                &mut m.hours,
                1,
                limit.saturating_sub(m.period_start).max(1),
                "h",
            );
            ch |= uint(
                u,
                l.t("Ausgabe alle", "Intervallo output"),
                &mut m.output_hours,
                1,
                m.hours.max(1),
                "h",
            );
            ch |= val(
                u,
                l.t("Maximaler Schritt", "Passo massimo"),
                &mut m.step_min,
                1.,
                60.,
                0.5,
                "min",
            );
            ch |= uint(u, l.t("Zellen X", "Celle X"), &mut m.nx, 1, 500, "");
            ch |= uint(u, l.t("Zellen Y", "Celle Y"), &mut m.ny, 1, 500, "");
            if m.three_d {
                ch |= uint(u, l.t("Zellen Z", "Celle Z"), &mut m.nz, 1, 500, "")
            }
            ch |= u
                .checkbox(
                    &mut m.cut,
                    l.t(
                        "Unterbrechung der letzten Schicht",
                        "Interruzione dell’ultimo strato",
                    ),
                )
                .changed();
            ch |= u
                .checkbox(&mut m.gravity, l.t("Schwerkraft", "Gravità"))
                .changed();
            heading(
                u,
                l.t("Anfangs- und Randwerte", "Valori iniziali e al contorno"),
            );
            ch |= val(
                u,
                l.t("Breite", "Larghezza"),
                &mut c.detail.width,
                0.05,
                10.,
                0.01,
                "m",
            );
            if m.three_d {
                ch |= val(
                    u,
                    l.t("Höhe", "Altezza"),
                    &mut c.detail.height,
                    0.05,
                    10.,
                    0.01,
                    "m",
                )
            }
            ch |= val(
                u,
                l.t("Temperatur zu Beginn", "Temperatura iniziale"),
                &mut m.initial_t,
                -40.,
                80.,
                0.2,
                "°C",
            );
            ch |= val(
                u,
                l.t("Anfangsfeuchte", "Umidità iniziale"),
                &mut m.initial_rh,
                0.01,
                99.99,
                0.5,
                "%",
            );
            ch |= val(
                u,
                l.t("Raumtemperatur", "Temperatura ambiente"),
                &mut c.fabric.inside,
                -30.,
                80.,
                0.1,
                "°C",
            );
            ch |= val(
                u,
                l.t("Raumfeuchte", "Umidità ambiente"),
                &mut m.room_rh,
                0.01,
                99.99,
                0.5,
                "%",
            );
            ch |= exposure(u, l, m);
        });
        self.dirty |= ch;
        text(ui,l.t("Jeder Start schreibt einen eigenen Lauf. Der Abbruch betrifft nur diesen Prozess.","Ogni avvio crea una cartella dedicata. L’interruzione riguarda solo questo processo."));
    }
    fn inspect_energy(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("Mehrzonensimulation", "Simulazione multizona"));
        if self
            .study
            .case()
            .parts
            .assignments
            .keys()
            .any(|k| k.starts_with("F-"))
        {
            text(ui,l.t("Zugeordnete Fenster verwenden Glasfläche und g aus der Bibliothek. Die Verschattung gilt zusätzlich.","Per le finestre assegnate valgono la superficie vetrata e il fattore g della libreria. L’ombreggiamento si applica in aggiunta."));
        }
        zone_select(self, ui);
        let c = self.study.case();
        let profile = c.usage_for(&c.model.zones[self.study.zone]);
        if profile.summer_night_air || profile.summer_shade {
            let period = |summer| {
                if summer {
                    l.t("Mai–Sep.", "Mag–Set")
                } else {
                    l.t("Ganzjährig", "Tutto l’anno")
                }.to_owned()
            };
            pair(ui, l.t("Nachtlüftung", "Ricambio notturno"), period(profile.summer_night_air));
            pair(ui, l.t("Verschattung", "Ombreggiamento"), period(profile.summer_shade));
        }
        if let Some(Output::Energy(d)) = self.study.output(Method::Energy) {
            let i = self.hour.min(d.hours - 1);
            let q = &d.zones[self.study.zone][i];
            heading(
                ui,
                &(d.start + chrono::Duration::hours(i as i64))
                    .format("%d.%m.%Y · %H UTC")
                    .to_string(),
            );
            if self.page == Page::Energy {
                pair(ui, l.t("Heizen", "Riscaldamento"), n(l, q.heat, 3, "kW"));
                pair(ui, l.t("Kühlen", "Raffrescamento"), n(l, q.cool, 3, "kW"));
                pair(
                    ui,
                    l.t("Solarer Gewinn", "Apporto solare"),
                    n(l, q.solar, 3, "kW"),
                );
            } else {
                pair(ui, l.t("Luft", "Aria"), n(l, q.air, 2, "°C"));
                pair(
                    ui,
                    l.t("Oberfläche · Mittel", "Superficie · media"),
                    n(l, q.surface, 2, "°C"),
                );
                pair(ui, l.t("Operativ", "Operante"), n(l, q.operative, 2, "°C"));
                pair(ui, "CO₂", n(l, q.co2, 0, "ppm"));
                pair(ui, "RH", n(l, q.rh, 1, "%"));
            }
            heading(
                ui,
                l.t("Gebäude · gesamter Zeitraum", "Edificio · intero periodo"),
            );
            pair(ui, l.t("Wetterstunden", "Ore meteo"), d.hours.to_string());
            pair(
                ui,
                l.t("Kühlspitze", "Picco frigorifero"),
                n(l, d.peak_cool, 3, "kW"),
            );
            pair(
                ui,
                l.t("Übertemperatur", "Surriscaldamento"),
                format!("{} {}", d.summer_hours, l.t("Zonen-h", "ore-zona")),
            );
            pair(
                ui,
                l.t("Bilanzfehler", "Residuo bilancio"),
                format!("{:.2e} Wh", d.imbalance_wh),
            );
            if !d.solar_available {
                note(ui,l.t("Die Wetterreihe hat unvollständige Strahlungsdaten. Fehlende solare Gewinne sind null.","Dati di radiazione incompleti. Gli apporti solari mancanti sono pari a zero."),true)
            }
            if d.hours < 8760 {
                note(
                    ui,
                    l.t(
                        "Teilzeitraum ohne Hochrechnung.",
                        "Periodo parziale senza estrapolazione.",
                    ),
                    false,
                )
            }
        } else if let Err(e) = self.study.project.check_weather() {
            note(ui, &e.to_string(), true)
        }
        let c = &mut self.study.project.cases[self.study.selected];
        ui.add_enabled_ui(self.study.selected != 0, |u| {
            let mut idx = [1, 2, 4, 8]
                .iter()
                .position(|v| *v == c.energy_steps)
                .unwrap_or(0);
            if select(
                u,
                "substeps",
                l.t("Rechenschritt", "Passo di calcolo"),
                &["60 min", "30 min", "15 min", "7,5 min"].map(str::to_string),
                &mut idx,
            ) {
                c.energy_steps = [1, 2, 4, 8][idx];
                self.dirty = true
            }
        });
        text(
            ui,
            l.t(
                "Stündliche Wetterwerte bleiben während der Teilschritte konstant.",
                "Dati meteo orari costanti durante i sottopassi.",
            ),
        );
        self.link(
            ui,
            Page::Rooms,
            l.t("Nutzung und Lüftung", "Utilizzo e ricambi"),
        );
        self.link(ui, Page::Weather, l.t("Wetterzeitraum", "Periodo meteo"));
        if self.page == Page::Energy {
            self.link(
                ui,
                Page::Air,
                l.t("Raumklima ansehen", "Vedi clima interno"),
            )
        } else {
            self.link(
                ui,
                Page::Energy,
                l.t("Energiebilanz", "Bilancio energetico"),
            )
        }
    }
    fn inspect_light(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("3D · Lichttransport", "3D · Trasporto della luce"));
        if self
            .study
            .case()
            .parts
            .assignments
            .keys()
            .any(|k| k.starts_with("F-"))
        {
            text(ui,l.t("Zugeordnete Fenster verwenden ihren Rahmen und den Lichtdurchlass des Glases.","Le finestre assegnate usano il proprio telaio e la trasmissione luminosa del vetro."));
        }
        zone_select(self, ui);
        if let Some(Output::Light(a)) = self.study.output(Method::Light) {
            let m = &a.total;
            let i = self.cell.min(m.values.len() - 1);
            heading(
                ui,
                &format!(
                    "{}  X {} · Y {}",
                    l.t("Messpunkt", "Punto"),
                    i % m.cols + 1,
                    i / m.cols + 1
                ),
            );
            pair(
                ui,
                l.t("Direkt", "Diretta"),
                opt(l, a.direct.values[i], 1, "lx"),
            );
            pair(
                ui,
                l.t("Diffus", "Diffusa"),
                opt(l, a.diffuse.values[i], 1, "lx"),
            );
            pair(
                ui,
                l.t("Reflektiert", "Riflessa"),
                opt(l, a.reflected.values[i], 1, "lx"),
            );
            pair(
                ui,
                l.t("Sonnenhöhe", "Altezza solare"),
                n(l, a.altitude, 1, "°"),
            );
            pair(
                ui,
                l.t("Messpunkte", "Punti di misura"),
                a.points.to_string(),
            );
        }
        if !self.study.project.site.oriented {
            note(
                ui,
                l.t("Nordrichtung bestätigen.", "Confermare il nord."),
                true,
            );
            self.link(ui, Page::Site, l.t("Zum Standort", "Vai al sito"))
        }
        let locked = self.reference(ui);
        let c = &mut self.study.project.cases[self.study.selected];
        let finish = c.finish().cloned();
        let d = &mut c.optics;
        let height = c.model.zones[self.study.zone].height;
        let mut ch = false;
        ui.add_enabled_ui(!locked, |u| {
            heading(u, l.t("Himmel und Sonne", "Cielo e sole"));
            ch |= number(
                u,
                l.t("Tag im Jahr", "Giorno dell’anno"),
                &mut d.day,
                1,
                366,
                "",
            );
            ch |= val(
                u,
                l.t("Ortszeit", "Ora locale"),
                &mut d.hour,
                0.,
                24.,
                0.1,
                "h",
            );
            ch |= val(
                u,
                l.t("Himmel · horizontal", "Cielo · orizzontale"),
                &mut d.sky_lux,
                0.,
                250000.,
                100.,
                "lx",
            );
            ch |= val(
                u,
                l.t("Sonne · normal", "Sole · normale"),
                &mut d.sun_lux,
                0.,
                250000.,
                100.,
                "lx",
            );
            ch |= val(
                u,
                l.t("Nutzebene", "Piano di lavoro"),
                &mut d.workplane,
                0.01,
                (height - 0.01).max(0.01),
                0.01,
                "m",
            );
            ch |= val(
                u,
                l.t("Lichtdurchlass · Vorgabe", "Trasmissione · base"),
                &mut d.transmittance,
                0.,
                1.,
                0.005,
                "",
            );
            if let Some(q) = &finish {
                pair(
                    u,
                    l.t("Reflexion aus Material", "Riflessione materiale"),
                    l.num(q.reflectance, 3),
                );
                text(u, &q.source)
            } else {
                ch |= val(
                    u,
                    l.t("Reflexion Wand", "Riflessione parete"),
                    &mut d.wall,
                    0.,
                    1.,
                    0.005,
                    "",
                );
            }
            ch |= val(
                u,
                l.t("Reflexion Decke", "Riflessione soffitto"),
                &mut d.ceiling,
                0.,
                1.,
                0.005,
                "",
            );
            ch |= val(
                u,
                l.t("Reflexion Boden", "Riflessione pavimento"),
                &mut d.floor,
                0.,
                1.,
                0.005,
                "",
            );
            heading(u, l.t("Strahlverfolgung", "Tracciamento dei raggi"));
            ch |= uint(
                u,
                l.t("Rasterweite · Anzahl", "Risoluzione"),
                &mut d.resolution,
                2,
                64,
                "",
            );
            ch |= uint(
                u,
                l.t("Strahlen pro Punkt", "Raggi per punto"),
                &mut d.rays,
                8,
                8192,
                "",
            );
            ch |= uint(
                u,
                l.t("Reflexionen", "Riflessioni"),
                &mut d.bounces,
                0,
                16,
                "",
            );
        });
        self.dirty |= ch;
        self.link(
            ui,
            Page::Rooms,
            l.t("Verschattung im Profil", "Ombreggiamento del profilo"),
        )
    }

    fn inspect_sound(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let k = self.sound_case;
        if let Some(e) = self.study.case().active_wall() {
            text(
                ui,
                &format!(
                    "{} · {}",
                    e.title(),
                    e.wall
                        .r_source
                        .as_deref()
                        .unwrap_or(l.t("Fassade · R fehlt", "Facciata · R assente"))
                ),
            );
        }
        if !self.study.case().parts.is_empty() {
            text(ui,l.t("Bauteilwerte haben Vorrang. R und Ln für zugeordnete Bauteile kommen aus der Bibliothek. Türen ohne Prüfdaten lassen den Weg offen.","Prevalgono i dati degli elementi. R e Ln provengono dalla libreria per gli elementi assegnati. Con porte senza dati il percorso resta aperto."));
        }
        tag(ui, l.t("Akustik · Oktaven", "Acustica · Ottave"));
        title_(ui, l.pair(SUBJECTS[7 + k]));
        zone_select(self, ui);
        let names = BANDS.map(|v| format!("{v} Hz"));
        select(
            ui,
            "frequencies",
            l.t("Frequenz", "Frequenza"),
            &names,
            &mut self.band,
        );
        let i = self.band;
        if row(
            ui,
            "audio-import",
            "Folder",
            l.t("Prüfdaten aus CSV laden", "Importa dati di prova CSV"),
        ) {
            self.show(Dialog::Acoustic)
        }
        if let Some(Output::Sound(s)) = self.study.output(Method::Sound) {
            let b = &s.bands[i];
            let z = &self.study.case().model.zones;
            match k {
                0 => {
                    ui.label(RichText::new(format!("T₃₀ · {} Hz", b.hz)));
                    ui.label(
                        RichText::new(opt(l, b.rt, 3, "s"))
                            .font(title(28.))
                            .color(PET),
                    );
                    pair(
                        ui,
                        l.t("Absorptionsfläche", "Area assorbente"),
                        n(l, b.area, 2, "m²"),
                    );
                    pair(ui, l.t("Volumen", "Volume"), n(l, s.volume, 1, "m³"));
                    pair(ui, "Sabine", n(l, b.diffuse_s, 3, "s"));
                    pair(
                        ui,
                        l.t("Frühe Wege", "Percorsi precoci"),
                        s.paths.len().to_string(),
                    );
                    if s.bands[3]
                        .rt
                        .is_some_and(|rt| (b.hz as f64) < 2000. * (rt / s.volume).sqrt())
                    {
                        note(ui,l.t("Tiefes Band im Bereich der Raummoden. Geometrische Akustik bildet Welleninterferenz und Moden nicht ab.","Banda bassa nel campo dei modi. L’acustica geometrica non rappresenta modi e interferenze."),true)
                    }
                    if let Some(t) = b.rt {
                        pair(
                            ui,
                            l.t("Abweichung vom Ziel", "Scarto dall’obiettivo"),
                            n(l, t - self.study.case().sound.target_s, 3, "s"),
                        )
                    }
                }
                1 => {
                    pair(
                        ui,
                        l.t("Nachbarzone", "Zona adiacente"),
                        s.adjacent.and_then(|j| z.get(j)).map_or("–", |v| &v.name),
                    );
                    pair(ui, "D", opt(l, b.air, 2, "dB"));
                    if let Some(paths) = b.path_share {
                        pair(
                            ui,
                            l.t("Direkter Anteil", "Quota diretta"),
                            n(l, paths[0] * 100., 1, "%"),
                        );
                        pair(
                            ui,
                            l.t("Vier Flankenwege", "Quattro percorsi laterali"),
                            n(l, (1. - paths[0]) * 100., 1, "%"),
                        )
                    }
                    text(
                        ui,
                        l.t(
                            "Größte gemeinsame Wand und vier angesetzte Flankenwege.",
                            "Parete comune principale e quattro percorsi laterali ipotizzati.",
                        ),
                    )
                }
                2 => {
                    pair(
                        ui,
                        l.t("Raum darüber", "Locale superiore"),
                        s.above.and_then(|j| z.get(j)).map_or("–", |v| &v.name),
                    );
                    pair(
                        ui,
                        l.t("Pegel im Raum", "Livello nel locale"),
                        opt(l, b.impact, 2, "dB"),
                    )
                }
                3 => {
                    pair(
                        ui,
                        l.t("Anlagenpegel", "Livello impianto"),
                        opt(l, b.plant, 2, "dB"),
                    );
                    pair(
                        ui,
                        l.t("Luftweg", "Via aerea"),
                        opt(l, b.plant_air, 2, "dB"),
                    );
                    pair(
                        ui,
                        l.t("Körperschallweg", "Via strutturale"),
                        opt(l, b.plant_solid, 2, "dB"),
                    )
                }
                _ => {
                    pair(
                        ui,
                        l.t("Fensterfläche", "Superficie vetrata"),
                        n(l, s.window_area, 2, "m²"),
                    );
                    pair(
                        ui,
                        l.t("Außenfläche", "Superficie esterna"),
                        n(l, s.facade_area, 2, "m²"),
                    );
                    pair(
                        ui,
                        l.t("Fassade R", "Facciata R"),
                        opt(l, b.composite, 2, "dB"),
                    );
                    pair(
                        ui,
                        l.t("Innenpegel", "Livello interno"),
                        opt(l, b.outdoor, 2, "dB"),
                    )
                }
            }
        }
        let locked = self.reference(ui);
        let finish = self.study.case().finish().cloned();
        let a = &mut self.study.project.cases[self.study.selected].sound;
        let mut ch = false;
        ui.add_enabled_ui(!locked, |u| {
            heading(u, l.t("Eingaben", "Dati di calcolo"));
            match k {
                0 => {
                    ch |= val(
                        u,
                        l.t("Ziel · Nachhall", "Obiettivo · riverbero"),
                        &mut a.target_s,
                        0.01,
                        30.,
                        0.005,
                        "s",
                    );
                    ch |= val(
                        u,
                        l.t("Absorberanteil Decke", "Frazione assorbente"),
                        &mut a.ceiling_fraction,
                        0.,
                        1.,
                        0.005,
                        "",
                    );
                }
                1 => {
                    ch |= val(
                        u,
                        l.t("Vorsatzschale", "Controparete"),
                        &mut a.lining_db,
                        -20.,
                        80.,
                        0.1,
                        "dB",
                    );
                    if a.present[5] {
                        if let Some(band) = &mut a.flank {
                            ch |= val(
                                u,
                                l.t("Flanke R · Band", "Laterale R · banda"),
                                &mut band[i],
                                0.,
                                150.,
                                0.1,
                                "dB",
                            )
                        } else {
                            ch |= val(
                                u,
                                l.t("Flanke R", "Laterale R"),
                                &mut a.flank_db,
                                0.,
                                150.,
                                0.1,
                                "dB",
                            )
                        }
                        group(
                            u,
                            l.t("Korrekturen der Flanken", "Correzioni laterali"),
                            |v| {
                                for (j, lbl) in [
                                    l.t("Links", "Sinistra"),
                                    l.t("Rechts", "Destra"),
                                    l.t("Decke", "Soffitto"),
                                    l.t("Boden", "Pavimento"),
                                ]
                                .iter()
                                .enumerate()
                                {
                                    ch |= val(v, lbl, &mut a.path_delta[j], -100., 100., 0.1, "dB")
                                }
                            },
                        )
                    }
                }
                2 => {
                    ch |= val(
                        u,
                        l.t("Bodenauflage ΔL", "Rivestimento ΔL"),
                        &mut a.flooring_db,
                        -20.,
                        80.,
                        0.1,
                        "dB",
                    );
                }
                3 => {
                    ch |= val(
                        u,
                        l.t("Schalldämpfer", "Silenziatore"),
                        &mut a.silencer_db,
                        0.,
                        120.,
                        0.1,
                        "dB",
                    );
                    if a.present[6] {
                        ch |= val(
                            u,
                            l.t("Körperweg · Verlust", "Perdita strutturale"),
                            &mut a.structure[i],
                            0.,
                            150.,
                            0.1,
                            "dB",
                        )
                    }
                }
                _ => {
                    ch |= val(
                        u,
                        l.t("Verbesserung Fenster", "Miglioria finestra"),
                        &mut a.glass_db,
                        -30.,
                        80.,
                        0.1,
                        "dB",
                    );
                }
            }
            heading(
                u,
                &format!("{} Hz · {}", BANDS[i], l.t("Banddaten", "Dati in banda")),
            );
            if let Some(q) = &finish {
                pair(
                    u,
                    l.t("α aus Material", "α materiale"),
                    l.num(q.alpha[i], 3),
                );
                text(u, &q.source)
            } else {
                ch |= val(
                    u,
                    l.t("α Wand", "α parete"),
                    &mut a.absorption[i],
                    0.,
                    1.,
                    0.005,
                    "",
                );
            }
            for (name, v) in [
                (l.t("α Deckensegel", "α pannello"), &mut a.ceiling),
                (l.t("α Boden", "α pavimento"), &mut a.floor),
            ] {
                ch |= val(u, name, &mut v[i], 0., 1., 0.005, "")
            }
            for (j, name, v) in [
                (1, l.t("Wand R", "Parete R"), &mut a.partition),
                (0, l.t("Glas R", "Vetro R"), &mut a.glazing),
                (2, l.t("Trittschall Ln", "Calpestio Ln"), &mut a.impact),
                (
                    3,
                    l.t("Schallleistung Lw", "Potenza sonora Lw"),
                    &mut a.power,
                ),
                (4, l.t("Außenpegel", "Livello esterno"), &mut a.outside),
            ] {
                if a.present[j] {
                    ch |= val(u, name, &mut v[i], -120., 250., 0.1, "dB");
                } else {
                    pair(u, name, l.t("Fehlt", "Assente"))
                }
            }
            ch |= field(
                u,
                l.t("Prüfbericht oder Datenquelle", "Rapporto di prova o fonte"),
                &mut a.provenance,
            );
            if a.provenance.is_empty() {
                note(
                    u,
                    l.t(
                        "Quelle ergänzen oder die Werte ausdrücklich als Annahme kennzeichnen.",
                        "Indicare la fonte o classificare i valori come ipotesi.",
                    ),
                    true,
                );
                if action(
                    u,
                    "hypothesis",
                    l.t("Als Annahme verwenden", "Usa come ipotesi"),
                    "Check",
                    false,
                ) {
                    a.provenance = "Modellannahme / Ipotesi".into();
                    ch = true
                }
            }
            if !a.data_hash.is_empty() {
                if ch {
                    a.changed = true
                }
                text(
                    u,
                    &format!(
                        "{} · SHA-256 {}",
                        if a.changed {
                            l.t("Nach Import bearbeitet", "Modificato dopo l’importazione")
                        } else {
                            l.t("CSV importiert", "CSV importato")
                        },
                        a.data_hash.chars().take(17).collect::<String>()
                    ),
                )
            }
            group(
                u,
                l.t("Quelle und Empfänger", "Sorgente e ricevitore"),
                |v| {
                    text(
                        v,
                        l.t(
                            "Anteile der X-, Y- und Z-Ausdehnung des Raumes, jeweils von 0 bis 1.",
                            "Frazione delle dimensioni X, Y e Z del locale, da 0 a 1.",
                        ),
                    );
                    for (name, pt) in [
                        (l.t("Quelle", "Sorgente"), &mut a.source),
                        (l.t("Empfänger", "Ricevitore"), &mut a.receiver),
                    ] {
                        for (ix, val_) in pt.iter_mut().enumerate() {
                            ch |= val(
                                v,
                                &format!("{name} {}", ["X", "Y", "Z"][ix]),
                                val_,
                                0.001,
                                0.999,
                                0.005,
                                "",
                            )
                        }
                    }
                    ch |= uint(v, l.t("Strahlen", "Raggi"), &mut a.rays, 64, 50000, "");
                },
            );
        });
        self.dirty |= ch;
        note(ui,l.t("Unbewertete Oktavpegel. Zielzeiten sind eigene Planungswerte. Einzahlwerte und normative Beurteilungen sind offen.","Livelli in ottava non ponderati. I tempi obiettivo sono valori di progetto. Indici unici e valutazione normativa sono aperti."),false);
    }
    fn inspect_compare(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("Ausgangsstand A", "Riferimento A"));
        title_(ui, l.t("Entwürfe", "Proposte"));
        if let Some(id) = self.study.opening {
            if let Some((f, o)) = self.study.case().model.opening(id) {
                pair(
                    ui,
                    &format!("F-{id:02} · W-{:02}", f.wall),
                    &n(l, o.width() * o.height, 2, "m²"),
                );
            }
        }
        if action(
            ui,
            "new-case",
            l.t("Variante duplizieren", "Duplica variante"),
            "Plus",
            false,
        ) {
            match self.study.project.add_variant(self.study.selected) {
                Ok(i) => {
                    self.choose_case(i);
                    self.dirty = true
                }
                Err(e) => self.warn(e.to_string()),
            }
        }
        if self.study.selected != 0 {
            if row(
                ui,
                "baseline",
                "Folder",
                l.t("Als neues Projekt öffnen", "Apri come nuovo progetto"),
            ) {
                self.replace(self.study.baseline(), None);
                return;
            }
            text(ui,l.t("Übernimmt den aktuellen Entwurf als Ausgangsstand. Berechnungen danach neu starten.","La variante attuale diventa la base del nuovo progetto. Ripetere i calcoli."));
        }
        cut(ui);
        zone_select(self, ui);
        text(ui,l.t("Die Tabelle vergleicht den gewählten Entwurf mit A. Eine Zeile öffnet die zugehörige Untersuchung.","La tabella confronta la proposta con A. Selezionare una riga per aprire la relativa analisi."));
        note(ui,l.t("Die gemeinsame Rechnung umfasst die anwendbaren internen Verfahren. Die Hygro3D-Simulation pro Variante separat starten.","Il calcolo congiunto comprende i metodi interni applicabili. Avviare la simulazione Hygro3D per ogni variante separatamente."),false);
    }
    fn inspect_review(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("Rechenstand", "Stato dei calcoli"));
        title_(ui, l.t("Prüfprotokoll", "Registro dei controlli"));
        zone_select(self, ui);
        pair(ui, "KIONOV.buildingphysics", RELEASE);
        if let Some(link) = &self.study.link {
            heading(ui, "KIONOV.plan");
            text(ui, &link.path.display().to_string());
            pair(
                ui,
                l.t("Speicherstand", "Salvataggio"),
                link.revision.to_string(),
            );
            if let Some(reason) = &link.issue {
                note(ui, reason, true);
                text(
                    ui,
                    l.t(
                        "Plan oder Variante prüfen. Berechnung und Ausgabe bleiben gesperrt.",
                        "Verificare il piano o la variante. Calcolo ed esportazione sono bloccati.",
                    ),
                );
                if action(
                    ui,
                    "retry-link",
                    l.t("Erneut abgleichen", "Riprova"),
                    "Check",
                    false,
                ) {
                    if let Some(link) = &mut self.study.link {
                        link.stamp = None;
                    }
                }
            }
            if action(
                ui,
                "unlink",
                l.t(
                    "Als eigene Studie fortführen",
                    "Continua come studio separato",
                ),
                "Copy",
                false,
            ) {
                self.study.link = None;
                self.path = None;
                self.dirty = true;
                self.notice(
                    l.t(
                        "Verknüpfung gelöst · separat speichern",
                        "Collegamento rimosso · salvare separatamente",
                    ),
                    false,
                );
            }
        }
        let m = &self.study.case().model;
        pair(ui, l.t("Revision", "Revisione"), &m.revision);
        pair(ui, l.t("Zonen", "Zone"), m.zones.len().to_string());
        pair(
            ui,
            l.t("Wandabschnitte", "Tratti di parete"),
            m.faces.len().to_string(),
        );
        pair(
            ui,
            l.t("Öffnungen", "Aperture"),
            m.openings().count().to_string(),
        );
        heading(ui, l.t("Datenstand", "Impronte"));
        for (label, digest) in [
            ("Plan", &m.fingerprint),
            (l.t("Wetter", "Meteo"), &self.study.project.weather.digest),
            ("Hygro3D", &hygro::Solver::local().digest),
        ] {
            pair(
                ui,
                label,
                if digest.is_empty() {
                    "–".into()
                } else {
                    digest.chars().take(17).collect::<String>()
                },
            );
        }
        note(ui,l.t("Aktuell bedeutet, dass die Eingaben seit dem Lauf unverändert sind. Eine fachliche Freigabe steht aus.","Attuale indica dati invariati dal calcolo. L’approvazione tecnica è ancora in sospeso."),false);
        self.link(
            ui,
            Page::Hygro,
            l.t("Hygro3D separat starten", "Avvia Hygro3D a parte"),
        );
        self.link(
            ui,
            Page::Rules,
            l.t("Regelwerke und Quellen", "Regole e fonti"),
        )
    }
    fn inspect_rules(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let k = self.subject;
        let s = &self.study.project.site;
        let pkg = rules::pack(s);
        tag(ui, &format!("{} · {}", pkg.name(l), pkg.edition));
        title_(ui, l.pair(SUBJECTS[k]));
        let key = s.key();
        let item = self.study.project.notes.get(&key).and_then(|v| v.get(&k));
        let mut draft = item.cloned().unwrap_or_default();
        let stat = rules::state(pkg, s, k, item);
        if s.region.is_empty() {
            note(
                ui,
                l.t(
                    "Gebiet offen. Region oder autonome Provinz am Standort ergänzen.",
                    "Ambito da definire. Indicare regione o provincia autonoma nella sede.",
                ),
                true,
            );
        }
        if let Some(id) = self.study.opening {
            if let Some((face, _)) = self.study.case().model.opening(id) {
                pair(
                    ui,
                    l.t("Modellauswahl", "Selezione modello"),
                    &format!("W-{:02} · F-{id:02}", face.wall),
                );
            }
        }
        pair(ui, l.t("Prüfstand", "Stato"), stat.name(l));
        pair(
            ui,
            l.t("Gebiet", "Ambito"),
            if s.region.is_empty() {
                "–"
            } else {
                &s.region
            },
        );
        pair(ui, l.t("Vorhaben", "Intervento"), rules::kind(l, &s.kind));
        pair(
            ui,
            l.t("Nutzung", "Destinazione"),
            rules::use_case(l, &s.use_case),
        );
        text(
            ui,
            &format!(
                "{} · {} · {}",
                pkg.level(l, 0),
                pkg.level(l, 1),
                pkg.level(l, 2)
            ),
        );
        self.link(
            ui,
            Page::Site,
            l.t("Geltungsbereich ändern", "Modifica ambito"),
        );
        let mut ch = false;
        heading(ui, l.t("Eigene Prüfnotiz", "Nota di verifica"));
        ch |= field(ui, l.t("Quelle", "Fonte"), &mut draft.source);
        ch |= field(ui, l.t("Ausgabe", "Edizione"), &mut draft.edition);
        ch |= field(ui, l.t("Abschnitt", "Sezione"), &mut draft.clause);
        ch |= field(
            ui,
            l.t("Fundstelle oder Dokument", "Riferimento o documento"),
            &mut draft.reference,
        );
        ch |= field(ui, l.t("Zuständigkeit", "Responsabile"), &mut draft.contact);
        ch |= field(
            ui,
            l.t("Offene Frage", "Questione aperta"),
            &mut draft.question,
        );
        ch |= ui
            .checkbox(
                &mut draft.include,
                l.t("Notiz im Bericht zeigen", "Includi nota nella relazione"),
            )
            .changed();
        if ch {
            self.study
                .project
                .notes
                .entry(key)
                .or_default()
                .insert(k, draft);
            self.dirty = true
        }
        if row(
            ui,
            "open-subject",
            "ArrowRight",
            l.t("Untersuchung öffnen", "Apri analisi"),
        ) {
            self.open_subject(k)
        }
        note(
            ui,
            l.t(
                "Die Notiz gilt für diesen Standort und Stichtag. Sie gibt keinen Nachweis frei.",
                "La nota è legata a questo sito e a questa data. Non approva una verifica.",
            ),
            true,
        );
    }
    fn inspect_report(&mut self, ui: &mut Ui) {
        let l = self.lang();
        tag(ui, l.t("Lokale Ausgabe", "Esportazione locale"));
        title_(ui, l.t("Arbeitsbericht", "Relazione di lavoro"));
        text(ui, l.t("Berichtssprache", "Lingua della relazione"));
        let mut i = (self.language_report == Lang::It) as usize;
        if chip(ui, &["Deutsch", "Italiano"], &mut i, "output-language") {
            self.language_report = if i == 0 { Lang::De } else { Lang::It }
        }
        pair(ui, l.t("Projekt", "Progetto"), &self.study.project.name);
        pair(ui, l.t("Variante", "Variante"), &self.study.case().name);
        zone_select(self, ui);
        self.link(ui,Page::Climate,l.t("KlimaHaus öffnen","Apri CasaClima"));
        heading(ui, l.t("Inhalt", "Contenuto"));
        for (label, desc) in [
            ("PDF", l.t("Lesbarer Arbeitsbericht", "Relazione di lavoro")),
            ("CSV", l.t("Werte und Einheiten", "Valori e unità")),
            ("JSON", l.t("Eingaben und Rechenstände", "Dati e calcoli")),
        ] {
            pair(ui, label, desc)
        }
        text(ui,l.t("Der Bericht enthält die gewählte Variante, einen Vergleich mit A, Quellen, Verfahrensstände und offene Punkte. Nur aktuelle Ergebnisse werden übernommen.","La relazione comprende la variante, un confronto con A, fonti, versioni e questioni aperte. Include solo i risultati attuali."));
        note(ui,l.t("Kein rechtsverbindlicher Nachweis. Die Berechnungsverfahren sind noch nicht freigegeben.","Non costituisce verifica formale. I metodi di calcolo non sono ancora approvati."),true);
        self.link(ui, Page::Review, l.t("Prüfstand öffnen", "Apri controlli"));
        self.link(ui, Page::Rules, l.t("Quellen ergänzen", "Integra fonti"));
    }
}
