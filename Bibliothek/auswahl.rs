//! Same editor in Plan and buildingphysics. The host commits the returned draft
//! in a single transaction. File operations never change the drawing.
use super::components::*;
use super::{HZ, Material};
use crate::library_egui::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub enum Finish {
    Apply,
    Close,
}
pub struct Picker {
    pub draft: Bindings,
    pub inventory: Inventory,
    baseline: Bindings,
    kind: Kind,
    selected: BTreeSet<String>,
    list: Vec<Spec>,
    product: usize,
    filter: String,
    pub error: String,
    message: String,
    path: String,
    export_path: String,
    scope: u8,
    session_created: BTreeSet<String>,
    page: u8,
    editor: Option<Editor>,
    discard: bool,
    readonly: bool,
    pub it: bool,
}
fn t(it: bool, de: &'static str, ita: &'static str) -> &'static str {
    if it { ita } else { de }
}
fn ink() -> Color32 {
    Color32::from_rgb(17, 32, 51)
}
fn sub() -> Color32 {
    Color32::from_rgb(82, 98, 120)
}
fn accent() -> Color32 {
    Color32::from_rgb(0, 120, 140)
}
fn warning(ui: &mut Ui, msg: &str) {
    ui.label(
        RichText::new(msg)
            .color(Color32::from_rgb(145, 71, 7))
            .size(13.),
    );
}
fn muted(ui: &mut Ui, msg: impl Into<String>) {
    ui.label(RichText::new(msg.into()).color(sub()).size(13.));
}
fn button(ui: &mut Ui, title: &str, enabled: bool, primary: bool) -> bool {
    let mut b = Button::new(RichText::new(title).size(14.).strong().color(if primary {
        Color32::WHITE
    } else {
        ink()
    }))
    .min_size(vec2(0., 32.))
    .corner_radius(6);
    if primary {
        b = b.fill(ink())
    }
    ui.add_enabled(enabled, b).clicked()
}
fn num(x: f64) -> String {
    let s = format!("{x:.5}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn key_label(s: &Slot) -> String {
    if s.kind.wall() || matches!(s.kind, Kind::Window | Kind::Door) {
        format!("{} · {}", s.display_id(), s.label)
    } else {
        s.label.clone()
    }
}
fn heading(ui: &mut Ui, name: impl Into<String>) {
    ui.label(RichText::new(name.into()).size(18.).strong().color(ink()));
}
fn lang<'a>(name: &'a str, it: bool) -> &'a str {
    name.split_once(" / ")
        .map_or(name, |(de, ita)| if it { ita } else { de })
}
fn file(ui: &mut Ui, value: &mut String, save: bool, it: bool) -> bool {
    let mut ok = false;
    ui.horizontal(|v| {
        let w = (v.available_width() - 140.).max(95.);
        v.add_sized(
            vec2(w, 30.),
            TextEdit::singleline(value).hint_text(t(
                it,
                "Lokale Datei (.json)",
                "File locale (.json)",
            )),
        );
        #[cfg(windows)]
        if v.button("…")
            .on_hover_text(t(it, "Datei wählen", "Scegli file"))
            .clicked()
        {
            let dialog = rfd::FileDialog::new().add_filter("KIONOV.library", &["json"]);
            let choice = if save {
                dialog.set_file_name("KIONOV-Bauteile.json").save_file()
            } else {
                dialog.pick_file()
            };
            if let Some(p) = choice {
                *value = p.display().to_string();
                ok = !save;
            }
        }
        let label = if save {
            t(it, "Speichern", "Salva")
        } else {
            t(it, "Laden", "Carica")
        };
        ok |= button(v, label, !value.trim().is_empty(), false);
    });
    ok
}
impl Picker {
    pub fn new(
        inventory: Inventory,
        draft: Bindings,
        selected: Option<&str>,
        it: bool,
        readonly: bool,
    ) -> Self {
        let mut list = Catalogue::examples();
        for spec in draft.products.values() {
            if !list.contains(spec) {
                list.push(spec.clone());
            }
        }
        let start = selected
            .and_then(|k| inventory.0.get(k))
            .or_else(|| inventory.0.values().find(|s| s.kind == Kind::Wall))
            .or_else(|| inventory.0.values().next());
        let kind = start.map_or(Kind::Wall, |s| s.kind);
        let selected = start.map(|s| s.key.clone()).into_iter().collect();
        let mut me = Self {
            baseline: draft.clone(),
            inventory,
            draft,
            kind,
            selected,
            list,
            product: 0,
            filter: String::new(),
            it,
            readonly,
            error: String::new(),
            message: String::new(),
            path: String::new(),
            export_path: String::new(),
            scope: 0,
            session_created: BTreeSet::new(),
            page: 0,
            editor: None,
            discard: false,
        };
        me.choose_product();
        me
    }
    fn choose_product(&mut self) {
        let assigned = self.selected.iter().next().and_then(|k| self.draft.get(k));
        let eligible = |e: &&Spec| e.part.kind == self.kind;
        let fits = |e: &Spec| {
            self.selected
                .iter()
                .all(|k| self.inventory.0.get(k).is_some_and(|s| e.u(s).is_ok()))
        };
        self.product = self
            .list
            .iter()
            .position(|e| Some(e) == assigned)
            .or_else(|| self.list.iter().position(|e| eligible(&e) && fits(e)))
            .or_else(|| self.list.iter().position(|e| eligible(&e)))
            .unwrap_or(0);
    }
    fn install(&mut self, items: Vec<Spec>) -> Check<()> {
        let first = items
            .iter()
            .find(|e| e.part.kind == self.kind)
            .or(items.first())
            .ok_or("Keine Einträge / Libreria vuota")?
            .clone();
        for e in &items {
            e.check()?;
            if self
                .list
                .iter()
                .any(|old| old.part.key() == e.part.key() && old != e)
            {
                return Err(format!(
                    "{} · Version vergeben / Versione già usata",
                    e.part.key()
                ));
            }
        }
        for e in items {
            if !self.list.contains(&e) {
                self.list.push(e)
            }
        }
        if first.part.kind != self.kind {
            self.change_kind(first.part.kind);
        }
        self.product = self.list.iter().position(|e| e == &first).unwrap();
        self.error.clear();
        Ok(())
    }
    fn change_kind(&mut self, kind: Kind) {
        self.kind = kind;
        self.filter.clear();
        self.message.clear();
        self.error.clear();
        self.selected.clear();
        if let Some(s) = self.inventory.0.values().find(|s| s.kind == kind) {
            self.selected.insert(s.key.clone());
        }
        self.choose_product()
    }
    fn assign(&mut self, remove: bool) {
        let prod = (!remove).then_some(&self.list[self.product]);
        match self.draft.apply(&self.inventory, &self.selected, prod) {
            Ok(()) => {
                self.error.clear();
                self.message = format!(
                    "{} · {}",
                    self.selected.len(),
                    if remove {
                        t(self.it, "Zuordnungen gelöst", "Assegnazioni rimosse")
                    } else {
                        t(
                            self.it,
                            "zugeordnet · noch nicht übernommen",
                            "assegnati · da applicare",
                        )
                    }
                );
            }
            Err(e) => self.error = e,
        }
    }
    fn objects(&mut self, ui: &mut Ui) {
        let it = self.it;
        ui.horizontal_wrapped(|u| {
            for k in Kind::ALL {
                let count = self.inventory.0.values().filter(|s| s.kind == k).count();
                if u.selectable_label(k == self.kind, format!("{} ({count})", k.name(it)))
                    .clicked()
                {
                    self.change_kind(k)
                }
            }
        });
        ui.add_space(6.);
        ui.add_sized(
            vec2(ui.available_width(), 30.),
            TextEdit::singleline(&mut self.filter).hint_text(t(
                it,
                "Kennung, Raum oder Aufbau suchen",
                "Cerca codice, locale o stratigrafia",
            )),
        );
        let q = self.filter.trim().to_lowercase();
        let mut eligible: Vec<_> = self
            .inventory
            .0
            .values()
            .filter(|s| s.kind == self.kind)
            .filter(|s| {
                q.is_empty()
                    || key_label(s).to_lowercase().contains(&q)
                    || s.key.to_lowercase().contains(&q)
                    || self
                        .draft
                        .get(&s.key)
                        .is_some_and(|e| e.part.title(it).to_lowercase().contains(&q))
            })
            .collect();
        eligible.sort_by_key(|s| {
            (
                s.floor,
                s.key
                    .get(2..)
                    .and_then(|k| k.parse::<u32>().ok())
                    .unwrap_or_default(),
                s.label.clone(),
            )
        });
        let first = self
            .selected
            .iter()
            .next()
            .and_then(|key| self.inventory.0.get(key));
        let level = first.map(|s| s.floor);
        ui.horizontal_wrapped(|u| {
            if u.button(t(it, "Alle Treffer", "Tutti i risultati"))
                .clicked()
            {
                self.selected = eligible.iter().map(|s| s.key.clone()).collect();
            }
            if let Some(floor) = level {
                if u.button(t(it, "Gleiches Geschoss", "Stesso piano"))
                    .clicked()
                {
                    self.selected = eligible
                        .iter()
                        .filter(|s| s.floor == floor)
                        .map(|s| s.key.clone())
                        .collect();
                }
            }
            if u.button(t(it, "Passende Maße", "Misure compatibili"))
                .clicked()
            {
                self.selected = eligible
                    .iter()
                    .filter(|s| self.list[self.product].u(s).is_ok())
                    .map(|s| s.key.clone())
                    .collect();
            }
            let binding = self
                .selected
                .iter()
                .next()
                .and_then(|k| self.draft.assignments.get(k));
            let same = binding.filter(|v| {
                self.selected
                    .iter()
                    .all(|k| self.draft.assignments.get(k) == Some(*v))
            });
            if u.add_enabled(
                same.is_some(),
                Button::new(t(it, "Gleicher Aufbau", "Stesso tipo")),
            )
            .on_hover_text(t(
                it,
                "Treffer mit derselben zugeordneten Fassung",
                "Risultati con la stessa versione assegnata",
            ))
            .clicked()
            {
                self.selected = eligible
                    .iter()
                    .filter(|s| self.draft.assignments.get(&s.key) == same)
                    .map(|s| s.key.clone())
                    .collect();
            }
            if u.button(t(it, "Ohne Zuordnung", "Non assegnati")).clicked() {
                self.selected = eligible
                    .iter()
                    .filter(|s| !self.draft.assignments.contains_key(&s.key))
                    .map(|s| s.key.clone())
                    .collect();
            }
            if u.button(t(it, "Auswahl lösen", "Deseleziona")).clicked() {
                self.selected.clear()
            }
        });
        let count = eligible.len();
        let mut single = None;
        if count == 0 {
            muted(
                ui,
                t(
                    it,
                    "Keine passenden Bauteile",
                    "Nessun elemento corrispondente",
                ),
            );
        }
        for s in eligible {
            ui.push_id(&s.key, |u| {
                u.separator();
                let mut selected = self.selected.contains(&s.key);
                u.horizontal(|u| {
                    if u.checkbox(&mut selected, "").changed() {
                        if selected {
                            self.selected.insert(s.key.clone());
                        } else {
                            self.selected.remove(&s.key);
                        }
                    }
                    u.vertical(|u| {
                        let name = key_label(s);
                        if u.add(
                            Button::new(
                                RichText::new(&name)
                                    .color(if selected { accent() } else { ink() })
                                    .strong(),
                            )
                            .frame(false)
                            .wrap(),
                        )
                        .on_hover_text(t(
                            it,
                            "Nur dieses Bauteil auswählen",
                            "Seleziona solo questo elemento",
                        ))
                        .clicked()
                        {
                            single = Some(s.key.clone())
                        }
                        let dims = if let Some(mm) = s.mm {
                            format!(" · {} mm", num(mm))
                        } else if let Some((w, h)) = s.size {
                            format!(" · {} × {} m", num(w), num(h))
                        } else {
                            String::new()
                        };
                        let assigned = self.draft.get(&s.key).map_or_else(
                            || t(it, "ohne Zuordnung", "non assegnato").into(),
                            |e| e.part.code(),
                        );
                        muted(
                            u,
                            format!(
                                "{} {} · {} m²{dims} · {assigned}",
                                t(it, "Ebene", "Livello"),
                                s.floor,
                                num(s.area)
                            ),
                        );
                    });
                });
            });
        }
        if let Some(k) = single {
            self.selected = BTreeSet::from([k]);
            self.choose_product();
            self.message.clear();
            self.error.clear();
        }
    }
    fn product_panel(&mut self, ui: &mut Ui) {
        let it = self.it;
        let count = self.selected.len();
        let area = self
            .selected
            .iter()
            .filter_map(|k| self.inventory.0.get(k))
            .map(|s| s.area)
            .sum();
        heading(
            ui,
            format!(
                "{} · {} {} · {} m²",
                self.kind.name(it),
                t(it, "Auswahl", "Selezione"),
                count,
                num(area)
            ),
        );
        let filter = self.filter.trim().to_lowercase();
        let hidden = self
            .selected
            .iter()
            .filter(|k| {
                self.inventory.0.get(*k).is_some_and(|s| {
                    !key_label(s).to_lowercase().contains(&filter)
                        && !s.key.to_lowercase().contains(&filter)
                        && !self
                            .draft
                            .get(&s.key)
                            .is_some_and(|e| e.part.title(it).to_lowercase().contains(&filter))
                })
            })
            .count();
        if hidden > 0 {
            warning(
                ui,
                &format!(
                    "{} · {}",
                    hidden,
                    t(
                        it,
                        "ausgewählte Elemente ausgeblendet",
                        "selezionati non visibili"
                    )
                ),
            );
        }
        let entries = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, e)| e.part.kind == self.kind);
        ComboBox::from_id_salt("versions")
            .selected_text(self.list[self.product].part.title(it))
            .width(ui.available_width().min(470.))
            .show_ui(ui, |u| {
                for (i, p) in entries {
                    if u.selectable_value(&mut self.product, i, p.part.title(it))
                        .changed()
                    {
                        self.message.clear();
                        self.error.clear();
                    }
                }
            });
        let spec = &self.list[self.product];
        let p = &spec.part;
        muted(ui, lang(&p.source, it));
        let preview = self
            .selected
            .iter()
            .filter_map(|k| self.inventory.0.get(k))
            .map(|s| spec.u(s))
            .collect::<Check<Vec<_>>>();
        if let Err(e) = &preview {
            warning(ui, e)
        }
        if let Some(ud) = p.ud {
            muted(
                ui,
                t(
                    it,
                    "Gesamte Tür einschließlich Zarge",
                    "Porta completa di telaio",
                ),
            );
            heading(ui, format!("Ud {} W/(m²K)", num(ud)));
        } else if let Some(w) = &p.window {
            let mode = if w.declared_uw.is_some() {
                t(it, "Uw angegeben", "Uw dichiarato")
            } else {
                t(it, "Uw je Öffnung", "Uw per apertura")
            };
            muted(
                ui,
                format!(
                    "{mode} · Ug {} / Uf {} W/(m²K) · Ψg {} W/(m·K)",
                    num(w.ug),
                    num(w.uf),
                    num(w.edge_psi)
                ),
            );
            muted(
                ui,
                format!(
                    "{} mm · g {} · τv {}",
                    num(w.frame_mm),
                    num(w.g),
                    num(w.tau)
                ),
            );
            if let Ok(v) = &preview {
                if !v.is_empty() {
                    let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = v.iter().copied().fold(0., f64::max);
                    heading(
                        ui,
                        format!(
                            "Uw {}{} W/(m²K)",
                            num(lo),
                            if hi - lo > 1e-6 {
                                format!(" – {}", num(hi))
                            } else {
                                String::new()
                            }
                        ),
                    );
                }
            }
        } else {
            heading(
                ui,
                format!("{} mm · U {} W/(m²K)", num(p.width()), num(spec.opaque_u())),
            );
            muted(
                ui,
                match self.kind {
                    Kind::Floor => t(it, "Erdreich → Raum", "Terreno → locale"),
                    Kind::Slab => t(it, "Oben → unten", "Alto → basso"),
                    Kind::Partition => t(it, "Seite A → B", "Lato A → B"),
                    _ => t(it, "Außen → innen", "Esterno → interno"),
                },
            );
            strip(ui, spec);
        }
        if !self.readonly {
            ui.horizontal_wrapped(|u| {
                if button(
                    u,
                    t(it, "Zuordnen", "Assegna"),
                    count > 0 && preview.is_ok() && hidden == 0,
                    false,
                ) {
                    self.assign(false);
                }
                if button(
                    u,
                    t(it, "Zuordnung lösen", "Rimuovi"),
                    self.selected.iter().any(|k| self.draft.get(k).is_some()) && hidden == 0,
                    false,
                ) {
                    self.assign(true);
                }
            });
        }
        let spec = &self.list[self.product];
        let p = &spec.part;
        if !p.layers.is_empty() {
            for (i, l) in p.layers.iter().enumerate() {
                let m = &spec.materials[&l.material];
                ui.label(format!(
                    "{:02} · {} · {} mm",
                    i + 1,
                    lang(&m.name, it),
                    num(l.mm)
                ))
                .on_hover_text(format!(
                    "{} · λ {} W/(m·K) · ρ {} kg/m³ · c {} J/(kg·K) · μ {}\n{}",
                    l.material,
                    num(m.lambda),
                    num(m.rho),
                    num(m.cp),
                    num(m.mu),
                    m.source
                ));
                if let Some(b) = &l.parallel {
                    muted(
                        ui,
                        format!(
                            "↳ {} · {} %",
                            lang(&spec.materials[&b.material].name, it),
                            num(b.fraction * 100.)
                        ),
                    )
                }
            }
            muted(ui, format!("Rsi {} · Rse {} m²K/W", num(p.rsi), num(p.rse)));
            if p.layers.iter().filter(|l| l.parallel.is_some()).count() > 1 {
                muted(
                    ui,
                    t(
                        it,
                        "Parallele Lagen liegen mittig übereinander.",
                        "Le fasce parallele sono centrate e sovrapposte.",
                    ),
                );
            }
        }
        ui.collapsing(t(it, "Akustik · Oktaven", "Acustica · Ottave"), |u| {
            muted(
                u,
                p.acoustic_source
                    .as_deref()
                    .unwrap_or(t(it, "Keine Prüfquelle", "Nessuna fonte")),
            );
            let alpha = spec.surface(false).or(p.opening_alpha);
            let opposite = if matches!(p.kind, Kind::Slab | Kind::Partition) {
                spec.surface(true)
            } else {
                None
            };
            if p.kind == Kind::Slab {
                muted(u, t(it, "α unten / oben", "α sotto / sopra"));
            }
            if p.kind == Kind::Partition {
                muted(u, t(it, "α Seite B / A", "α lato B / A"));
            }
            for (i, hz) in HZ.iter().enumerate() {
                let value = |v: Option<[f64; 7]>| v.map_or("—".to_string(), |a| num(a[i]));
                u.label(format!(
                    "{hz} Hz · R {} dB · α {}{}",
                    value(p.r_db),
                    if matches!(p.kind, Kind::Slab | Kind::Partition) {
                        format!("{} / {}", value(alpha), value(opposite))
                    } else {
                        value(alpha)
                    },
                    if p.kind == Kind::Slab {
                        format!(" · Ln {} dB", value(p.ln_db))
                    } else {
                        String::new()
                    }
                ));
            }
        });
        if button(
            ui,
            t(it, "Eigene Fassung anlegen", "Crea una versione"),
            self.editor.is_none(),
            false,
        ) {
            self.editor = Some(Editor::new(spec, &self.list));
            self.page = 2;
            self.error.clear();
            self.message.clear();
        }
    }
    fn files(&mut self, ui: &mut Ui) {
        let it = self.it;
        heading(ui, t(it, "Bibliothek laden", "Carica libreria"));
        muted(
            ui,
            t(
                it,
                "Lokale Datei im Format KIONOV.library/1 oder /2. Neue Versionen erst den gewünschten Bauteilen zuordnen.",
                "File locale KIONOV.library/1 o /2. Assegna le nuove versioni agli elementi desiderati.",
            ),
        );
        if file(ui, &mut self.path, false, it) {
            match Catalogue::load(Path::new(self.path.trim())).and_then(|items| self.install(items))
            {
                Err(e) => self.error = e,
                Ok(()) => {
                    self.page = 3;
                    self.message = t(
                        it,
                        "Geladen · Zuordnungen unverändert",
                        "Caricato · Assegnazioni invariate",
                    )
                    .into()
                }
            }
        }
        ui.separator();
        heading(
            ui,
            t(it, "Als neue Datei speichern", "Salva come nuovo file"),
        );
        if !self.session_created.is_empty() {
            for id in self.session_created.clone() {
                if self.draft.products.contains_key(&id) {
                    continue;
                }
                ui.horizontal_wrapped(|u| {
                    u.label(&id);
                    if u.button(t(it, "Fassung verwerfen", "Scarta versione"))
                        .clicked()
                    {
                        self.session_created.remove(&id);
                        self.list.retain(|s| s.part.key() != id);
                        self.choose_product();
                        self.message.clear();
                    }
                });
            }
        }
        let chosen = &self.list[self.product];
        ui.radio_value(&mut self.scope, 0, chosen.part.title(it));
        ui.add_enabled_ui(!self.draft.is_empty(), |u| {
            u.radio_value(
                &mut self.scope,
                1,
                format!(
                    "{} · {}",
                    t(it, "Alle zugeordneten Typen", "Tutti i tipi assegnati"),
                    self.draft.products.len()
                ),
            );
        });
        ui.radio_value(
            &mut self.scope,
            2,
            format!(
                "{} · {}",
                t(it, "Alle geladenen Typen", "Tutti i tipi caricati"),
                self.list.len()
            ),
        );
        muted(
            ui,
            t(
                it,
                "Mit Materialwerten, ohne Projektgeometrie. Vorhandene Dateien bleiben erhalten.",
                "Con i dati dei materiali, senza geometria del progetto. I file esistenti vengono conservati.",
            ),
        );
        if file(ui, &mut self.export_path, true, it) {
            let items: Vec<_> = match self.scope {
                1 => self.draft.products.values().collect(),
                2 => self.list.iter().collect(),
                _ => vec![chosen],
            };
            match Catalogue::from_specs(items.iter().copied())
                .and_then(|c| c.save(Path::new(self.export_path.trim())))
            {
                Ok(()) => {
                    for e in items {
                        self.session_created.remove(&e.part.key());
                    }
                    self.error.clear();
                    self.message = t(
                        it,
                        "Bibliothek gespeichert und geprüft",
                        "Libreria salvata e verificata",
                    )
                    .into();
                }
                Err(e) => self.error = e,
            }
        }
    }
    pub fn show(&mut self, ctx: &Context) -> Option<Finish> {
        let it = self.it;
        let mut result = None;
        let size = ctx.screen_rect().size();
        let w = (size.x - 64.).clamp(320., 1130.);
        let h = (size.y - 64.).clamp(300., 770.);
        let compact = w < 820.;
        if !compact && self.page == 3 {
            self.page = 0;
        }
        let close_key =
            ctx.input(|i| i.key_pressed(Key::Escape)) && !ctx.memory(|m| m.any_popup_open());
        let frame = Frame::new()
            .fill(Color32::WHITE)
            .inner_margin(16)
            .corner_radius(10);
        Modal::new(Id::new("kionov.library2")).frame(frame).show(ctx,|ui|{
        ui.set_width(w);ui.set_height(h);
        ui.visuals_mut().override_text_color=None;
        ui.spacing_mut().item_spacing=vec2(8.,6.);
        ui.spacing_mut().button_padding=vec2(9.,6.);
        ui.horizontal_wrapped(|u|{
            heading(u,t(it,"Bauteilbibliothek","Libreria elementi"));
            for (i,label) in [(0,t(it,"Bauteile","Elementi")),(3,t(it,"Aufbau","Tipo")),(1,t(it,"Datei","File")),(2,t(it,"Eigene Fassung","Versione personale"))]{
                if i==3&&!compact{continue}
                if i==2&&self.editor.is_none(){continue}
                if u.selectable_label(self.page==i,label).clicked(){self.page=i;self.error.clear();self.message.clear();}
            }
        });
        ui.separator();
        let body_h=(h-if compact{161.}else{153.}).max(110.);
        ui.allocate_ui_with_layout(vec2(w,body_h),Layout::top_down(Align::Min),|u|{
            let scroll=|ui:&mut Ui,id:&str,f:&mut dyn FnMut(&mut Ui)|{
                ScrollArea::vertical().id_salt(id).auto_shrink([false,false]).max_height(body_h).show(ui,|v|{v.set_max_width(v.available_width());f(v);});
            };
            match self.page{
                0 if !compact=>{
                    u.columns(2,|cols|{
                        scroll(&mut cols[0],"objects",&mut |v|self.objects(v));
                        scroll(&mut cols[1],"choices",&mut |v|self.product_panel(v));
                    });
                }
                0=>scroll(u,"compact-targets",&mut |v|self.objects(v)),
                3=>scroll(u,"compact-product",&mut |v|self.product_panel(v)),
                1=>scroll(u,"library-files",&mut |v|self.files(v)),
                _=>{
                    let mut created=None;
                    if let Some(editor)=&mut self.editor{
                        let slots:Vec<_>=self.selected.iter().filter_map(|k|self.inventory.0.get(k)).filter(|s|s.kind==editor.draft.part.kind).collect();
                        if w>=960. {
                            u.columns(2,|cols|{
                                scroll(&mut cols[0],"custom",&mut |v|created=editor.ui(v,it,&self.list));
                                scroll(&mut cols[1],"custom-preview",&mut |v|editor.preview(v,it,&slots,true));
                            });
                        }else{
                            scroll(u,"custom-small",&mut |v|{
                                editor.preview(v,it,&slots,false);
                                v.separator();
                                created=editor.ui(v,it,&self.list);
                            });
                        }
                    }
                    if let Some(new)=created{
                        match new.and_then(|e|{
                            let key=e.part.key();
                            if self.list.iter().any(|old|old.part.key()==key){
                                return Err(format!("{} · {}",key,t(it,"Andere ID oder Version wählen","Scegli un altro ID o un’altra versione")));
                            }
                            self.install(vec![e])?;
                            self.session_created.insert(key);Ok(())
                        }){
                            Ok(())=>{self.editor=None;self.page=if compact{3}else{0};self.message=t(it,"Fassung erstellt · zuordnen oder als Datei speichern","Versione creata · assegna o salva su file").into()}
                            Err(e)=>self.error=e
                        }
                    }
                }
            }
        });
        ui.separator();
        let unbound=self.session_created.iter().any(|k|!self.draft.products.contains_key(k));
        if self.discard{
            warning(ui,t(it,"Offene Bearbeitung verwerfen?","Scartare le modifiche in corso?"));
            ui.horizontal_wrapped(|u|{
                if button(u,t(it,"Weiter bearbeiten","Continua"),true,true){self.discard=false;}
                if button(u,t(it,"Verwerfen","Scarta"),true,false){result=Some(Finish::Close)}
            });
        }else{
            let stale:Vec<_>=self.draft.assignments.keys().filter(|k|!self.inventory.0.contains_key(*k)).cloned().collect();
            let missing=self.draft.missing_walls(&self.inventory).len();
            let geometry=self.draft.check_geometry(&self.inventory);
            if !self.error.is_empty(){warning(ui,&self.error)}
            else if let Err(e)=&geometry{warning(ui,e)}
            else if unbound{warning(ui,t(it,"Neue Fassung zuerst zuordnen oder unter Datei speichern.","Assegna prima la nuova versione o salvala in File."))}
            else if !self.message.is_empty(){muted(ui,&self.message)}
            else if self.readonly{muted(ui,t(it,"Referenz A · Zum Ändern in Entwurf B wechseln.","Riferimento A · Passa alla proposta B per modificare."))}
            else if missing!=0{warning(ui,&format!("{} · {}",missing,t(it,"Außenwände ohne Aufbau","Pareti esterne non assegnate")))}
            else if self.kind.wall()&&self.inventory.0.values().any(|s|s.kind.wall()&&s.mm.is_none()){muted(ui,t(it,"Die Schichten bestimmen die Wandstärke. Die Raummaße bleiben gleich.","Gli strati determinano lo spessore. Le dimensioni del locale restano invariate."))}
            else{muted(ui,t(it,"Änderungen gelten nach der Übernahme. Geometrie bleibt unverändert.","Modifiche valide dopo la conferma. Geometria invariata."))}
            ui.horizontal_wrapped(|u|{
                if button(u,t(it,"Schließen","Chiudi"),true,false)||close_key{
                    if self.draft!=self.baseline||self.editor.is_some()||unbound{self.discard=true}else{result=Some(Finish::Close)}
                }
                if !stale.is_empty()&&!self.readonly&&button(u,t(it,"Verwaiste Zuordnungen lösen","Rimuovi riferimenti orfani"),true,false){
                    for k in stale{self.draft.assignments.remove(&k);}self.draft.prune();self.error.clear();
                }
                muted(u,format!("{} / {} · {}",self.draft.assignments.len(),self.inventory.0.len(),t(it,"zugeordnet","assegnati")));
                if !self.readonly&&button(u,t(it,"Übernehmen","Applica"),self.draft!=self.baseline&&geometry.is_ok()&&self.editor.is_none()&&!unbound,true){result=Some(Finish::Apply);}
                if self.editor.is_some()&&button(u,t(it,"Fassung verwerfen","Scarta versione"),true,false){self.editor=None;self.page=0;self.error.clear();}
            });
        }
    });
        result
    }
}
fn strip(ui: &mut Ui, spec: &Spec) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
    let mut x = r.left();
    for (i, l) in spec.part.layers.iter().enumerate() {
        let w = (r.width() as f64 * l.mm / spec.part.width()) as f32;
        let part = Rect::from_min_size(pos2(x, r.top()), vec2(w, 40.));
        let color = [0xb8ced8, 0x93d7d4, 0xf0d6a8, 0xdbe3eb, 0xc3dfdb, 0xd0c2b9][i % 6];
        ui.painter().rect_filled(
            part,
            0,
            Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, color as u8),
        );
        if let Some(b) = &l.parallel {
            let alt =
                Rect::from_center_size(part.center(), vec2(w, (40. * b.fraction as f32).max(1.)));
            ui.painter().rect_filled(alt, 0, ink());
        }
        if w > 30. {
            ui.painter().text(
                if l.parallel.as_ref().is_some_and(|b| b.fraction < 0.44) {
                    pos2(part.center().x, part.top() + 8.)
                } else {
                    part.center()
                },
                Align2::CENTER_CENTER,
                format!("{:02}", i + 1),
                FontId::proportional(13.),
                if l.parallel.as_ref().is_some_and(|b| b.fraction >= 0.44) {
                    Color32::WHITE
                } else {
                    ink()
                },
            );
        }
        x += w;
    }
}
struct Editor {
    draft: Spec,
    index: usize,
    material: String,
    new_id: String,
    bands: Option<[f64; 7]>,
    impact: Option<[f64; 7]>,
    glass: Option<[f64; 7]>,
    report: String,
}
fn line(ui: &mut Ui, label: &str, value: &mut String) {
    ui.horizontal_wrapped(|u| {
        u.label(label);
        u.add(
            TextEdit::singleline(value)
                .desired_width((u.available_width() - 12.).clamp(120., 480.)),
        );
    });
}
fn field(ui: &mut Ui, name: &str, x: &mut f64, lo: f64, hi: f64, step: f64) {
    ui.horizontal(|v| {
        v.label(name);
        v.add(
            DragValue::new(x)
                .range(lo..=hi)
                .speed(step)
                .max_decimals(5)
                .custom_formatter(|n, _| num(n))
                .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok()),
        );
    });
}
fn spectrum(ui: &mut Ui, name: &str, a: &mut Option<[f64; 7]>, db: bool) {
    let mut enabled = a.is_some();
    if ui.checkbox(&mut enabled, name).changed() {
        *a = enabled.then_some([0.; 7]);
    }
    if let Some(values) = a {
        ui.push_id(name, |u| {
            u.horizontal_wrapped(|v| {
                for (i, x) in values.iter_mut().enumerate() {
                    field(
                        v,
                        &format!("{} Hz", HZ[i]),
                        x,
                        if db { -20. } else { 0. },
                        if db {
                            if name.starts_with('L') { 180. } else { 150. }
                        } else {
                            1.
                        },
                        if db { 0.1 } else { 0.01 },
                    );
                }
            })
        });
    }
}
impl Editor {
    fn new(base: &Spec, list: &[Spec]) -> Self {
        let mut draft = base.clone();
        let p = &mut draft.part;
        let last = list
            .iter()
            .filter(|s| s.part.id == p.id)
            .map(|s| s.part.revision)
            .max()
            .unwrap_or(p.revision);
        if last < 99999 {
            p.revision = last + 1;
        } else {
            p.id.clear();
            p.revision = 1;
        }
        if let Some(window) = &mut p.window {
            window.declared_uw = None;
        }
        p.source.clear();
        p.r_db = None;
        p.ln_db = None;
        p.opening_alpha = None;
        p.acoustic_source = None;
        Self {
            draft,
            index: 0,
            material: String::new(),
            new_id: String::new(),
            bands: None,
            impact: None,
            glass: None,
            report: String::new(),
        }
    }
    fn preview(&self, ui: &mut Ui, it: bool, slots: &[&Slot], wide: bool) {
        let s = &self.draft;
        let p = &s.part;
        if wide {
            heading(ui, t(it, "Vorschau", "Anteprima"));
            muted(
                ui,
                format!(
                    "{} · {} {}",
                    p.kind.name(it),
                    t(it, "Auswahl", "Selezione"),
                    slots.len()
                ),
            );
        }
        if let Some(w) = &p.window {
            if wide {
                ui.label(t(
                    it,
                    "Rahmen und Glas je Öffnung",
                    "Telaio e vetro per apertura",
                ));
            }
            let mut shown = BTreeSet::new();
            for slot in slots {
                let Some((x, y)) = slot.size else { continue };
                if !shown.insert((x.to_bits(), y.to_bits())) {
                    continue;
                }
                if let Ok(pane) = w.pane(x, y) {
                    ui.label(format!(
                        "{} × {} m · Uw {} W/(m²K)",
                        num(x),
                        num(y),
                        num(pane.uw)
                    ));
                    muted(
                        ui,
                        format!(
                            "{} {} m² · {} %",
                            t(it, "Glas", "Vetro"),
                            num(pane.clear),
                            num(100. * pane.glass_share)
                        ),
                    );
                }
                if !wide {
                    break;
                }
            }
        } else if let Some(ud) = p.ud {
            heading(ui, format!("Ud {} W/(m²K)", num(ud)));
        } else {
            heading(
                ui,
                format!("{} mm · U {} W/(m²K)", num(p.width()), num(s.opaque_u())),
            );
            strip(ui, s);
        }
        if let Some(e) = slots.iter().find_map(|slot| s.u(slot).err()) {
            warning(ui, &e);
        }
        if !wide {
            return;
        }
        if !p.layers.is_empty() {
            for (i, l) in p.layers.iter().enumerate() {
                ui.separator();
                let m = &s.materials[&l.material];
                let row = format!("{:02} · {} · {} mm", i + 1, lang(&m.name, it), num(l.mm));
                if i == self.index {
                    ui.label(RichText::new(row).strong().color(accent()));
                } else {
                    ui.label(row);
                }
                muted(
                    ui,
                    format!("λ {} W/(m·K) · ρ {} kg/m³", num(m.lambda), num(m.rho)),
                );
                if let Some(b) = &l.parallel {
                    let m = &s.materials[&b.material];
                    ui.label(format!(
                        "+ {} · {} % · λ {} W/(m·K)",
                        lang(&m.name, it),
                        num(100. * b.fraction),
                        num(m.lambda)
                    ));
                }
            }
        }
        ui.separator();
        muted(
            ui,
            t(
                it,
                "Schallwerte gelten nur für die dokumentierte Fassung.",
                "I dati acustici valgono solo per la versione documentata.",
            ),
        );
        if let Some(r) = &self.bands {
            ui.label(format!("R · 500 Hz · {} dB", num(r[3])));
        }
        if let Some(ln) = &self.impact {
            ui.label(format!("Ln · 500 Hz · {} dB", num(ln[3])));
        }
    }
    fn finish(&self) -> Check<Spec> {
        let mut out = self.draft.clone();
        let p = &mut out.part;
        p.id = p.id.trim().into();
        p.name = p.name.trim().into();
        p.r_db = self.bands;
        p.ln_db = self.impact;
        p.opening_alpha = self.glass;
        if p.r_db.is_some() || p.ln_db.is_some() || p.opening_alpha.is_some() {
            p.acoustic_source = Some(self.report.clone());
        }
        out.materials.retain(|id, _| {
            p.layers.iter().any(|l| {
                l.material == *id || l.parallel.as_ref().is_some_and(|b| b.material == *id)
            })
        });
        out.check()?;
        Ok(out)
    }
    fn ui(&mut self, ui: &mut Ui, it: bool, list: &[Spec]) -> Option<Check<Spec>> {
        let mut error = None;
        let p = &mut self.draft.part;
        heading(ui, p.kind.name(it));
        ui.horizontal_wrapped(|u| {
            u.label("ID");
            u.add(TextEdit::singleline(&mut p.id).desired_width(140.));
            u.label(t(it, "Version", "Versione"));
            u.add(DragValue::new(&mut p.revision).range(1..=99999));
        });
        muted(
            ui,
            t(
                it,
                "Für einen neuen Typ eine eigene ID vergeben. Die bisherige Fassung bleibt erhalten.",
                "Per un nuovo tipo cambia il codice ID. La versione precedente resta disponibile.",
            ),
        );
        line(ui, t(it, "Name", "Nome"), &mut p.name);
        line(ui, t(it, "Quelle", "Fonte"), &mut p.source);
        if let Some(ud) = &mut p.ud {
            field(ui, "Ud W/(m²K)", ud, 0.05, 12., 0.01);
            muted(
                ui,
                t(
                    it,
                    "Wert für Tür und Zarge gemeinsam verwenden.",
                    "Inserisci il valore per la porta completa di telaio.",
                ),
            );
        } else if let Some(w) = &mut p.window {
            muted(
                ui,
                t(
                    it,
                    "Ein rechteckiges Glasfeld. g und τv gelten für die Glasfläche.",
                    "Una superficie vetrata rettangolare. g e τv si riferiscono al vetro.",
                ),
            );
            ui.horizontal_wrapped(|u| {
                field(
                    u,
                    t(it, "Rahmenbreite mm", "Telaio mm"),
                    &mut w.frame_mm,
                    0.,
                    500.,
                    1.,
                );
                field(u, "Ug W/(m²K)", &mut w.ug, 0.05, 12., 0.01);
                field(u, "Uf W/(m²K)", &mut w.uf, 0.05, 12., 0.01);
                field(u, "Ψg W/(m·K)", &mut w.edge_psi, 0., 1., 0.001);
                field(u, "g", &mut w.g, 0., 1., 0.01);
                field(u, "τv", &mut w.tau, 0., 1., 0.01);
            });
            let mut use_uw = w.declared_uw.is_some();
            if ui
                .checkbox(
                    &mut use_uw,
                    t(
                        it,
                        "Deklariertes Uw für alle zugeordneten Größen",
                        "Uw dichiarato per tutte le dimensioni assegnate",
                    ),
                )
                .changed()
            {
                w.declared_uw = use_uw.then_some(1.);
            }
            if let Some(x) = &mut w.declared_uw {
                field(ui, "Uw W/(m²K)", x, 0.05, 12., 0.01)
            }
        } else {
            ui.horizontal_wrapped(|v| {
                field(v, "Rsi m²K/W", &mut p.rsi, 0., 2., 0.01);
                field(v, "Rse m²K/W", &mut p.rse, 0., 2., 0.01);
                v.label(format!("{} mm", num(p.width())));
            });
            muted(
                ui,
                match p.kind {
                    Kind::Floor => t(it, "Erdreich → Raum", "Terreno → locale"),
                    Kind::Slab => t(it, "Oben → unten", "Alto → basso"),
                    Kind::Partition => t(it, "Seite A → B", "Lato A → B"),
                    _ => t(it, "Außen → innen", "Esterno → interno"),
                },
            );
            ui.horizontal_wrapped(|v| {
                for (i, l) in p.layers.iter().enumerate() {
                    if v.selectable_label(
                        i == self.index,
                        format!("{:02} · {} · {} mm", i + 1, l.material, num(l.mm)),
                    )
                    .clicked()
                    {
                        self.index = i
                    }
                }
            });
            let mut k = self.index;
            ui.horizontal_wrapped(|v| {
                if button(
                    v,
                    t(it, "Duplizieren", "Duplica"),
                    p.layers.len() < 32,
                    false,
                ) {
                    let copy = p.layers[k].clone();
                    p.layers.insert(k + 1, copy);
                    k += 1;
                }
                if button(v, "←", k > 0, false) {
                    p.layers.swap(k, k - 1);
                    k -= 1;
                }
                if button(v, "→", k + 1 < p.layers.len(), false) {
                    p.layers.swap(k, k + 1);
                    k += 1;
                }
                if button(v, t(it, "Entfernen", "Elimina"), p.layers.len() > 1, false) {
                    p.layers.remove(k);
                    k = k.min(p.layers.len() - 1);
                }
            });
            self.index = k;
            if p.layers.iter().any(|l| l.parallel.is_some()) {
                muted(
                    ui,
                    t(
                        it,
                        "Parallelanteile über mehrere Lagen liegen mittig übereinander. 0,14 entspricht 14 %.",
                        "Fasce parallele su più strati centrate e sovrapposte. 0,14 equivale al 14 %.",
                    ),
                );
            }
            let l = &mut p.layers[k];
            let materials = &mut self.draft.materials;
            let mut options: BTreeMap<String, Material> = BTreeMap::new();
            for c in list {
                for (id, m) in &c.materials {
                    options.entry(id.clone()).or_insert_with(|| m.clone());
                }
            }
            options.extend(materials.clone());
            let pick = |u: &mut Ui, id: &str, value: &mut String| {
                ComboBox::from_id_salt(id)
                    .selected_text(format!("{} · {}", value, lang(&options[value].name, it)))
                    .width(u.available_width().min(315.))
                    .show_ui(u, |v| {
                        for (code, m) in &options {
                            v.selectable_value(
                                value,
                                code.clone(),
                                format!("{} · {}", code, lang(&m.name, it)),
                            );
                        }
                    });
            };
            ui.horizontal_wrapped(|v| {
                pick(v, "main", &mut l.material);
                field(
                    v,
                    t(it, "Dicke mm", "Spessore mm"),
                    &mut l.mm,
                    0.1,
                    5000.,
                    0.5,
                );
            });
            materials
                .entry(l.material.clone())
                .or_insert_with(|| options[&l.material].clone());
            {
                let mut on = l.parallel.is_some();
                if ui
                    .checkbox(
                        &mut on,
                        t(
                            it,
                            "Paralleler Wärmeweg in dieser Lage",
                            "Percorso termico parallelo in questo strato",
                        ),
                    )
                    .changed()
                {
                    l.parallel = on.then(|| Branch {
                        material: l.material.clone(),
                        fraction: 0.1,
                    });
                }
                if let Some(b) = &mut l.parallel {
                    ui.horizontal_wrapped(|v| {
                        pick(v, "alternate", &mut b.material);
                        field(
                            v,
                            t(it, "Anteil", "Frazione"),
                            &mut b.fraction,
                            0.001,
                            0.999,
                            0.005,
                        );
                    });
                    materials
                        .entry(b.material.clone())
                        .or_insert_with(|| options[&b.material].clone());
                }
            }
            ui.collapsing(
                t(
                    it,
                    "Eigenes Material aus der gewählten Lage",
                    "Crea materiale dallo strato selezionato",
                ),
                |v| {
                    muted(
                        v,
                        t(
                            it,
                            "Neue Material-ID vergeben. Die Quelldaten bleiben erhalten.",
                            "Assegna un nuovo codice. I dati originali restano invariati.",
                        ),
                    );
                    v.horizontal_wrapped(|u| {
                        u.label("ID");
                        u.add(TextEdit::singleline(&mut self.new_id).desired_width(130.));
                        let id = self.new_id.trim().to_owned();
                        if button(
                            u,
                            t(it, "Anlegen", "Crea"),
                            !id.is_empty() && !options.contains_key(&id),
                            false,
                        ) {
                            let mut m = materials[&l.material].clone();
                            m.name.clear();
                            m.source.clear();
                            m.alpha = None;
                            materials.insert(id.clone(), m);
                            self.material = id.clone();
                            l.material = id;
                            self.new_id.clear();
                        }
                    });
                    if let Some(m) = materials.get_mut(&self.material) {
                        v.label(RichText::new(&self.material).strong());
                        line(v, t(it, "Name", "Nome"), &mut m.name);
                        line(v, t(it, "Materialart", "Tipo"), &mut m.role);
                        line(v, t(it, "Quelle", "Fonte"), &mut m.source);
                        v.horizontal_wrapped(|u| {
                            field(u, "λ W/(m·K)", &mut m.lambda, 0.0001, 500., 0.001);
                            field(u, "ρ kg/m³", &mut m.rho, 0.1, 50000., 1.);
                            field(u, "c J/(kg·K)", &mut m.cp, 0.1, 100000., 1.);
                            field(u, "μ", &mut m.mu, 0.01, 10000000., 0.1);
                        });
                        spectrum(v, "α", &mut m.alpha, false);
                    }
                },
            );
        }
        ui.separator();
        muted(
            ui,
            t(
                it,
                "Schallwerte nur für den neuen Gesamtaufbau angeben. Unbekannte Reihen ausgeschaltet lassen.",
                "Inserisci dati acustici riferiti alla nuova costruzione. Lascia disattivati i dati sconosciuti.",
            ),
        );
        spectrum(ui, "R · dB", &mut self.bands, true);
        if p.kind == Kind::Slab {
            spectrum(ui, "Ln · dB", &mut self.impact, true);
        }
        if matches!(p.kind, Kind::Window | Kind::Door) {
            spectrum(ui, "α", &mut self.glass, false);
        }
        if self.bands.is_some() || self.impact.is_some() || self.glass.is_some() {
            line(
                ui,
                t(it, "Prüfquelle", "Rapporto di prova"),
                &mut self.report,
            );
        }
        if button(ui, t(it, "Fassung anlegen", "Crea versione"), true, false) {
            error = Some(self.finish());
        }
        error
    }
}

#[cfg(test)]
mod revisions {
    use super::*;
    #[test]
    fn new_revision_resets_test_data_and_roundtrips_parallel_layers() {
        let mut list = Catalogue::examples();
        let base = list.iter().find(|e| e.part.id == "AW02").unwrap();
        let mut edit = Editor::new(base, &list);
        assert!(edit.finish().is_err(), "A new source is required");
        let p = &mut edit.draft.part;
        assert_eq!(p.revision, 2);
        assert!(p.r_db.is_none() && p.acoustic_source.is_none());
        p.source = "Test · prova".into();
        p.layers[3].parallel.as_mut().unwrap().fraction = 0.23;
        edit.bands = Some([41.; 7]);
        assert!(edit.finish().is_err(), "R needs a separate source");
        edit.report = "Test fixture".into();
        let second = edit.finish().unwrap();
        assert_ne!(second.opaque_u(), base.opaque_u());
        assert_eq!(second.part.r_db.unwrap()[3], 41.);
        assert_ne!(base.part.r_db.unwrap()[3], 41.);
        let book = Catalogue::from_specs([base, &second]).unwrap();
        let check = Catalogue::parse(&serde_json::to_vec(&book).unwrap()).unwrap();
        assert_eq!(check[1], second);
        list.push(second.clone());
        assert_eq!(Editor::new(&second, &list).draft.part.revision, 3);
        let mut other = list
            .iter()
            .find(|e| e.part.kind == Kind::Window)
            .unwrap()
            .clone();
        other.part.window.as_mut().unwrap().declared_uw = Some(0.82);
        let fresh = Editor::new(&other, &list);
        assert!(fresh.draft.part.window.unwrap().declared_uw.is_none());
    }
    #[test]
    fn staged_selection_and_shared_wall_labels() {
        let mut inventory = Inventory::default();
        for name in ["01 · Bad", "02 · Büro", "01 · Bad"] {
            inventory.wall(3, true, 0, name, 3., 0.36);
        }
        let target = &inventory.0["W-3"];
        assert_eq!(target.label, "01 · Bad  |  02 · Büro");
        assert_eq!(target.area, 9.);
        let mut editor = Picker::new(inventory, Bindings::default(), Some("W-3"), false, false);
        editor.assign(false);
        let old = editor.draft.clone();
        let mut spec = editor.list[editor.product].clone();
        spec.part.revision += 1;
        spec.part.id = "NEU".into();
        spec.part.source = "Test".into();
        editor.install(vec![spec.clone()]).unwrap();
        assert_eq!(editor.draft, old);
        editor.assign(false);
        assert_eq!(editor.draft.get("W-3"), Some(&spec));
        let current = editor.draft.clone();
        spec.part.source = "Anderer Stand".into();
        assert!(editor.install(vec![spec]).is_err());
        assert_eq!(current, editor.draft);
    }
}
