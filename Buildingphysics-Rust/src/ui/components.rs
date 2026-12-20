//! One component editor for Plan and both buildingphysics cases. A is the
//! reference. Choosing its displayed cross-section does not change assignments.
use super::{
    building::Pick,
    frame::{App, Page},
    inspector::select,
    pages::n,
    style::*,
};
use crate::{
    library::{
        components::{self as co, Kind},
        picker::{Finish, Picker},
    },
    model::Lang,
};
use egui::{Context, Ui};

impl App {
    fn object_key(&self) -> Option<String> {
        let c = self.study.case();
        let m = &c.model;
        if self.page == Page::Materials || self.page == Page::Heat {
            return c.section.clone();
        }
        if self.page == Page::Parts {
            if self.subtab == 3 {
                return m.slots().get(self.part).map(|s| s.key.clone());
            }
            if self.subtab == 2 {
                return m.deck_rows().get(self.part).map(|d| m.slab_key(d));
            }
            if self.subtab == 0 {
                if let Some((id, outside)) = m.wall_rows().keys().nth(self.part).copied() {
                    if self.view.pick == Pick::Wall(id) {
                        return Some(co::wall(id, outside));
                    }
                }
            }
        }
        match self.view.pick {
            Pick::Wall(id) => m
                .faces
                .iter()
                .find(|f| f.wall == id)
                .map(|f| co::wall(id, f.outside())),
            Pick::Opening(id) => m.opening(id).map(|(_, o)| {
                if o.window() {
                    co::window(id)
                } else {
                    co::door(id)
                }
            }),
            Pick::Roof => m
                .horizontal
                .iter()
                .find(|d| d.top && d.to.is_none() && !d.junction)
                .map(|d| m.slab_key(d)),
            Pick::Room(j) => m
                .faces
                .iter()
                .find(|f| f.outside() && f.from == j)
                .map(|f| co::wall(f.wall, true)),
        }
    }

    pub(super) fn open_components(&mut self, focus: Option<&str>) {
        let key = self.object_key();
        let c = self.study.case();
        let target = focus.or(key.as_deref());
        self.parts_ui = Some(Picker::new(
            c.model.assignment_targets(),
            c.parts.clone(),
            target,
            self.lang() == Lang::It,
            self.study.selected == 0,
        ));
    }
    pub(super) fn dialog_components(&mut self, ctx: &Context) {
        let Some(mut picker) = self.parts_ui.take() else {
            return;
        };
        picker.it = self.lang() == Lang::It;
        match picker.show(ctx) {
            Some(Finish::Apply) => {
                let i = self.study.selected;
                if i == 0 {
                    return;
                }
                let mut next = self.study.case().clone();
                match next
                    .set_parts(picker.draft.clone())
                    .and_then(|_| next.verify_parts())
                {
                    Ok(()) => {
                        self.study.project.cases[i] = next;
                        self.dirty = true;
                        self.layer = 0;
                        self.notice(
                            self.lang().t(
                                "Zuordnungen in B übernommen · Projekt speichern",
                                "Assegnazioni applicate a B · Salva il progetto",
                            ),
                            false,
                        );
                    }
                    Err(e) => {
                        picker.error = e.to_string();
                        self.parts_ui = Some(picker);
                    }
                }
            }
            Some(Finish::Close) => {}
            None => self.parts_ui = Some(picker),
        }
    }
    pub(super) fn inspect_component(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let c = self.study.case();
        let key = self.object_key();
        let inv = c.model.inventory();
        let Some(slot) = key.as_ref().and_then(|k| inv.0.get(k)) else {
            tag(ui, l.t("Bauteile", "Elementi"));
            text(
                ui,
                l.t(
                    "Eine Fläche aus der Liste wählen. Wandanschlüsse bleiben ohne Schichtaufbau.",
                    "Scegli una superficie dall’elenco. I nodi sono privi di stratigrafia.",
                ),
            );
            return;
        };
        let it = l == Lang::It;
        let short = c
            .model
            .deck_labels()
            .remove(&slot.key)
            .unwrap_or_else(|| slot.display_id());
        tag(ui, &format!("{} · {}", short, slot.kind.name(it)));
        heading(ui, &slot.label);
        pair(
            ui,
            l.t("Gesamtfläche", "Superficie totale"),
            n(l, slot.area, 2, "m²"),
        );
        if let Some(mm) = slot.mm {
            pair(
                ui,
                if c.model.free_depth {
                    l.t("Wandstärke", "Spessore")
                } else {
                    l.t("Planstärke", "Spessore in pianta")
                },
                n(l, mm, 1, "mm"),
            );
        }
        if let Some((w, h)) = slot.size {
            pair(
                ui,
                l.t("Maße", "Dimensioni"),
                format!("{} × {} m", l.num(w, 2), l.num(h, 2)),
            );
        }
        let mut detail = false;
        if let Some(e) = c.parts.get(&slot.key) {
            let t = &e.part;
            ui.separator();
            heading(ui, &t.title(it));
            if let Ok(u) = e.u(slot) {
                pair(
                    ui,
                    match t.kind {
                        Kind::Window => "Uw",
                        Kind::Door => "Ud",
                        _ => "U",
                    },
                    n(l, u, 3, "W/(m²K)"),
                );
            }
            if let (Some(w), Some((x, y))) = (&t.window, slot.size) {
                if let Ok(p) = w.pane(x, y) {
                    pair(ui, l.t("Glasfläche", "Vetro"), n(l, p.clear, 2, "m²"));
                }
                pair(
                    ui,
                    l.t("Rahmenbreite", "Larghezza telaio"),
                    n(l, w.frame_mm, 1, "mm"),
                );
                pair(
                    ui,
                    "g · τv",
                    format!("{} · {}", l.num(w.g, 2), l.num(w.tau, 2)),
                );
            }
            if !t.layers.is_empty() {
                pair(
                    ui,
                    l.t("Schichten", "Strati"),
                    format!("{} · {} mm", t.layers.len(), l.num(t.width(), 1)),
                );
            }
            let band = if self.subtab == 3 { self.band } else { 3 };
            let hz = crate::model::BANDS[band];
            if let Some(r) = t.r_db {
                pair(ui, &format!("R · {hz} Hz"), n(l, r[band], 1, "dB"));
            } else if !matches!(t.kind, Kind::Floor | Kind::Roof) {
                pair(
                    ui,
                    l.t("Schalldämmung R", "Potere fonoisolante R"),
                    l.t("Offen", "Mancante"),
                )
            }
            if let Some(ln) = t.ln_db {
                pair(ui, &format!("Ln · {hz} Hz"), n(l, ln[band], 1, "dB"));
            }
            if self.subtab == 3 {
                let [inside, opposite] = e.absorption_sides();
                let (side, back) = match t.kind {
                    Kind::Slab => (l.t("α unten", "α sotto"), l.t("α oben", "α sopra")),
                    Kind::Partition => (l.t("α Seite B", "α lato B"), l.t("α Seite A", "α lato A")),
                    _ => (l.t("α innen", "α interno"), ""),
                };
                if let Some(a) = inside {
                    pair(ui, side, n(l, a[band], 3, ""));
                }
                if let Some(a) = opposite {
                    pair(ui, back, n(l, a[band], 3, ""));
                }
                if let Some(src) = &t.acoustic_source {
                    tag(ui, l.t("Quelle Akustik", "Fonte acustica"));
                    text(ui, super::pages::split_layer(src, l));
                }
                text(
                    ui,
                    l.t(
                        "Ein Strich bedeutet, dass für dieses Bauteil kein Wert vorliegt.",
                        "Un trattino indica un dato non disponibile per questo elemento.",
                    ),
                );
            } else {
                text(ui, super::pages::split_layer(&t.source, l));
            }
            if t.kind == Kind::Wall
                && row(
                    ui,
                    "inspect-profile",
                    "Layers",
                    l.t("Schichten ansehen", "Esamina strati"),
                )
            {
                detail = true;
            }
        } else if c.assigned_walls() && slot.kind == Kind::Wall {
            note(
                ui,
                l.t(
                    "Aufbau für die Bilanz erforderlich.",
                    "Stratigrafia necessaria per il bilancio.",
                ),
                true,
            );
        } else {
            text(
                ui,
                l.t(
                    "Keine Zuordnung. Es gelten die Vorgaben der Variante.",
                    "Nessuna assegnazione. Si applicano i dati generali della variante.",
                ),
            );
        }
        ui.separator();
        if detail {
            if self.study.case().section.as_ref() != Some(&slot.key) {
                if let Err(e) = self.study.select_section(&slot.key) {
                    self.warn(e.to_string());
                    return;
                }
                self.dirty = true;
            }
            self.go(Page::Materials);
            self.layer = 0;
            self.subtab = 0;
        } else if self.study.selected == 0
            && row(
                ui,
                "assign-b",
                "Pencil",
                l.t("In B zuordnen", "Assegna in B"),
            )
        {
            let tab = self.subtab;
            self.choose_case(1);
            self.subtab = tab;
            self.open_components(Some(&slot.key));
        } else if matches!(slot.kind, Kind::Door | Kind::Window)
            && row(
                ui,
                "size-b",
                "Pencil",
                l.t("Maße in B ändern", "Modifica misure in B"),
            )
        {
            self.show(super::frame::Dialog::Edit);
        } else if row(
            ui,
            "show-model",
            "cube",
            l.t("Im Modell zeigen", "Mostra nel modello"),
        ) {
            self.go(Page::Model)
        }
    }

    pub(super) fn component_action(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let c = self.study.case();
        if self.study.project.component {
            return;
        }
        if let Some(id) = self.object_key().filter(|_| {
            !matches!(self.view.pick, Pick::Room(_)) || self.page == Page::Parts && self.subtab == 2
        }) {
            if let Some(e) = c.parts.get(&id) {
                tag(ui, &e.part.title(l == Lang::It));
                if let Some(s) = c.model.inventory().0.get(&id) {
                    if let Ok(u) = e.u(s) {
                        pair(
                            ui,
                            match e.part.kind {
                                Kind::Window => "Uw",
                                Kind::Door => "Ud",
                                _ => "U",
                            },
                            n(l, u, 3, "W/(m²K)"),
                        );
                    }
                }
            }
        }
        if self.page != Page::Parts
            && row(
                ui,
                "assign-here",
                "book",
                l.t("Bauteilbibliothek", "Libreria elementi"),
            )
        {
            self.open_components(None)
        }
        if self.study.selected == 0
            && row(
                ui,
                "parts-b",
                "Pencil",
                l.t("In B zuordnen", "Assegna in B"),
            )
        {
            let focus = self.object_key();
            let tab = self.subtab;
            self.choose_case(1);
            self.subtab = tab;
            self.open_components(focus.as_deref())
        }
    }
    pub(super) fn component_summary(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let c = self.study.case();
        let inv = c.model.inventory();
        let count = c.parts.assignments.len();
        let c_local = c.model.free_depth;
        let missing = c.parts.missing_walls(&inv).len();
        if action(
            ui,
            "all-assemblies",
            l.t("Bauteilbibliothek", "Libreria elementi"),
            "book",
            false,
        ) {
            self.open_components(None)
        }
        pair(
            ui,
            l.t("Zugeordnet", "Assegnati"),
            format!("{} / {}", count, inv.0.len()),
        );
        if c_local {
            text(ui,l.t("Die Schichten bestimmen die Wandstärke. Die Raummaße bleiben gleich.","Gli strati determinano lo spessore. Le dimensioni del locale restano invariate."));
        }
        if missing > 0 {
            note(
                ui,
                &format!(
                    "{} {}",
                    missing,
                    l.t(
                        "Außenwänden fehlt ein Aufbau. Vor der Bilanz zuordnen.",
                        "pareti esterne senza stratigrafia. Assegna prima del bilancio."
                    )
                ),
                true,
            );
        } else if count > 0 && !self.study.project.component {
            text(ui,l.t("In der Bilanz zählt jede zugeordnete Fläche. Für freie Flächen gelten die Vorgaben.","Il bilancio usa tutte le superfici assegnate. Per le altre valgono i dati generali."));
        }
        ui.separator();
    }
    pub(super) fn section_choice(&mut self, ui: &mut Ui) {
        let l = self.lang();
        let c = self.study.case();
        if !c.assigned_walls() {
            return;
        }
        let inv = c.model.inventory();
        let mut choices = inv
            .0
            .values()
            .filter(|s| s.kind == Kind::Wall)
            .filter_map(|s| {
                c.parts.get(&s.key).map(|e| {
                    (
                        s.key.clone(),
                        format!("{} · {} · {}", s.display_id(), e.part.code(), s.label),
                    )
                })
            })
            .collect::<Vec<_>>();
        choices.sort_by_key(|(k, _)| k[2..].parse::<u32>().unwrap_or_default());
        let Some(mut pos) = choices
            .iter()
            .position(|(k, _)| Some(k) == c.section.as_ref())
        else {
            return;
        };
        if select(
            ui,
            "profile",
            l.t("Wand im Detail", "Parete in dettaglio"),
            &choices.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>(),
            &mut pos,
        ) {
            if let Err(e) = self.study.select_section(&choices[pos].0) {
                self.warn(e.to_string())
            } else {
                self.layer = 0;
                self.dirty = true;
            }
        }
        let c = self.study.case();
        if let Some(e) = c.selected_part() {
            pair(
                ui,
                l.t("U · Detail", "U · Dettaglio"),
                n(l, e.opaque_u(), 3, "W/(m²K)"),
            );
            if self.page == Page::Materials {
                text(ui, &e.part.title(l == Lang::It));
                text(ui, super::pages::split_layer(&e.part.source, l));
                if c.fabric.strip.is_some() {
                    text(ui,l.t("Die Temperaturkurve folgt dem Grundmaterial. Für U zählen alle parallelen Wege.","Il profilo termico segue il materiale base. U comprende tutti i percorsi paralleli."));
                }
                if let Some(r) = e.part.r_db {
                    pair(ui, "R · 500 Hz", n(l, r[3], 1, "dB"));
                }
                if let Some(a) = e.surface(false) {
                    pair(ui, "α · 500 Hz", n(l, a[3], 2, ""));
                }
                ui.separator();
            }
        }
    }
}
