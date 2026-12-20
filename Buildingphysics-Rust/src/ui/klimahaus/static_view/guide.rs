//! Form-based editing of the same, addressable inputs as the field browser.
//! Drafts are local to the current calculation. Applying is atomic. Controls
//! whose sources depend on another choice use the projected, edited inputs.
use super::inputs::{choices, origin, origin_name, projected};
use super::*;
use crate::study::Study;
use kh::services::{self, Item, Kind};
use kionov_rechenblatt::Control;
use std::collections::BTreeMap;

mod generation;
mod ground;
mod parcel;
mod quantities;
mod saved;
mod water;

enum Edit {
    Text(String),
    Set(Input),
    Link(Input),
    Revert,
}
struct Field {
    item: Item,
    edit: Edit,
}
impl Field {
    fn effective(&self) -> anyhow::Result<Option<Input>> {
        Ok(match &self.edit {
            Edit::Text(raw) => Some(self.item.parse(raw)?),
            Edit::Set(v) | Edit::Link(v) => {
                v.check()?;
                Some(v.clone())
            }
            Edit::Revert => None,
        })
    }
}
type Choices = BTreeMap<String, Result<Vec<(Input, String)>, String>>;
#[derive(Default)]
pub(super) struct Guide {
    groups: BTreeMap<usize, usize>,
    rows: BTreeMap<(usize, usize), u32>,
    pending: BTreeMap<String, Field>,
    water: water::Editor,
    parcel: parcel::Editor,
    shelf: saved::Shelf,
    current: Option<(usize, usize, u32)>,
    lists: Choices,
    loading: Option<Job<Choices>>,
    submitting: Option<Job<Settings>>,
    error: String,
}
impl Guide {
    pub(super) fn invalidate(&mut self) {
        self.pending.clear();
        self.water = Default::default();
        self.parcel = Default::default();
        self.reset_stamp();
        self.error.clear();
        self.current = None;
        self.submitting = None;
        self.loading = None;
        self.lists.clear();
    }
    pub(super) fn changed(&self) -> bool {
        !self.pending.is_empty() || self.water.len() > 0 || self.parcel.changed()
    }
    pub(super) fn cost_section(&mut self, form: usize, row: u32) {
        self.groups.insert(services::BUDGET, form);
        if row > 0 {
            self.rows.insert((services::BUDGET, form), row);
        }
        self.current = None;
    }
    pub(super) fn plant_section(&mut self, sheet: &str, addr: &str, l: Lang) {
        if let Some(i) = services::forms(services::PLANT, l)
            .iter()
            .position(|f| f.items.iter().any(|a| a.sheet == sheet && a.cell == addr))
        {
            self.groups.insert(services::PLANT, i);
            self.current = None;
        }
    }
    pub(super) fn working(&self) -> bool {
        self.loading.is_some() || self.submitting.is_some()
    }
    fn updated(&self, mut settings: Settings) -> anyhow::Result<Settings> {
        anyhow::ensure!(!self.stale(), "Formular veraltet / Modulo non aggiornato");
        let manual = self.pending.keys().any(|k| kh::parcel::linked(k));
        self.parcel.apply(&mut settings, manual)?;
        for (addr, field) in &self.pending {
            if let Some(row)=quantities::cost_row(&field.item) {
                if matches!(field.edit, Edit::Link(_)) {
                    settings.model_amounts.insert(row);
                    settings.fields.remove(addr);
                    continue;
                }
                settings.model_amounts.remove(&row);
            }
            if let Some(v) = field
                .effective()
                .map_err(|e| anyhow::anyhow!("{} · {addr} · {e}", field.item.name))?
            {
                settings.fields.insert(addr.clone(), v);
            } else {
                settings.fields.remove(addr);
            }
        }
        self.water.apply(
            &mut settings,
            self.parcel.changed() || self.pending.keys().any(|k| k.starts_with("Wkw-idrico!")),
        )?;
        Ok(settings)
    }
    fn load(
        &mut self,
        ui: &Ui,
        t: Arc<Template>,
        from: Option<&Run>,
        settings: &Settings,
        group: (usize, usize, u32),
        items: &[Item],
        study: &Study,
    ) {
        if let Some(res) = poll(ui, &mut self.loading) {
            match res {
                Ok(opts) => self.lists = opts,
                Err(e) => self.error = e,
            }
        }
        if self.current == Some(group) {
            return;
        }
        if self.current.is_some() {
            self.lists.clear()
        }
        self.current = Some(group);
        self.loading = None;
        let mut keys = vec![];
        for item in items {
            if let Ok(k) = t.input(&item.id()) {
                if let Some(ctrl @ (Control::Dropdown | Control::List)) = t.book.control(k) {
                    keys.push((item.id(), k, ctrl));
                }
            }
        }
        if keys.is_empty() {
            return;
        }
        let mut fields = from.map_or_else(|| settings.fields.clone(), |r| r.plan.fields.clone());
        let reverted: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, f)| matches!(f.edit, Edit::Revert))
            .map(|(key, _)| key.clone())
            .collect();
        let fallback = (!reverted.is_empty())
            .then(|| (study.project.clone(), study.selected, settings.clone()));
        for (addr, field) in &self.pending {
            if let Ok(Some(value)) = field.effective() {
                fields.insert(addr.clone(), value);
            }
        }
        match work(move || {
            if let Some((p, i, mut base)) = fallback {
                for key in &reverted {
                    base.fields.remove(key);
                }
                let original = kh::plan(&t, &p, &p.cases[i], &base).ok();
                for key in reverted {
                    if let Some(v) = original.as_ref().and_then(|b| b.fields.get(&key)) {
                        fields.insert(key, v.clone());
                    } else {
                        fields.remove(&key);
                    }
                }
            }
            let mut e = t.evaluate(&fields)?;
            Ok(keys
                .into_iter()
                .map(|(addr, k, ctrl)| (addr, choices(&mut e, k, ctrl).map_err(|e| e.to_string())))
                .collect())
        }) {
            Ok(job) => {
                self.loading = Some(job);
                ui.ctx().request_repaint();
            }
            Err(e) => self.error = e,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        l: Lang,
        t: Arc<Template>,
        from: Option<&Run>,
        page: usize,
        study: &Study,
    ) -> Option<Settings> {
        if let Some(res) = poll(ui, &mut self.submitting) {
            match res {
                Ok(next) => {
                    self.invalidate();
                    return Some(next);
                }
                Err(e) => self.error = e,
            }
        }
        let settings = Settings::for_case(&study.project, study.case());
        let mut forms = services::forms(page, l);
        let busy = self.submitting.is_some();
        let mut u = sub(ui, area, ("kh-services", page));
        let ui = &mut u;
        if busy {
            ui.disable();
        }
        ui.spacing_mut().interact_size.y = 32.;
        ui.spacing_mut().item_spacing = egui::vec2(8., 6.);
        let group = self.groups.entry(page).or_default();
        let has_rows = |i| !services::rows(&t, page, i).is_empty();
        let mut selected = 0;
        let available = ui.available_width();
        ui.horizontal_wrapped(|ui| {
            // Wrapped layouts report the full line width after the first
            // control. Reserve its actual width for the second selector.
            let paired = forms.len() > 1 && has_rows(*group) && available >= 330.;
            let width = if paired {
                (available * 0.55).clamp(170., 380.)
            } else {
                available.min(440.)
            };
            if forms.len() > 1 {
                ComboBox::from_id_salt(("kh-services-menu", page))
                    .width(width)
                    .truncate()
                    .height(440.)
                    .selected_text(&forms[*group].title)
                    .show_ui(ui, |ui| {
                        for (i, f) in forms.iter().enumerate() {
                            ui.selectable_value(group, i, &f.title);
                        }
                    });
            } else {
                heading(ui, &forms[0].title);
            }
            let rows = services::rows(&t, page, *group);
            if let Some(&first) = rows.first() {
                let record = if page == services::CUSTOM { 0 } else { *group };
                let initial = if page == services::CUSTOM
                    && from
                        .and_then(|r| r.plan.fields.get(&format!("{OBJECT}!I15")))
                        .and_then(Input::number)
                        == Some(4.)
                {
                    from.and_then(|r| r.plan.fields.get(&format!("{OBJECT}!I17")))
                        .and_then(Input::number)
                        .map_or(first, |n| n as u32)
                } else {
                    first
                };
                let row = self.rows.entry((page, record)).or_insert(initial);
                if !rows.contains(row) {
                    *row = first;
                }
                let label = |n: u32| {
                    let name = match page {
                        services::PLANT => l.t("Gerät", "Unità"),
                        services::AUXILIARY => l.t("Zeile", "Riga"),
                        services::CUSTOM => l.t("Station", "Stazione"),
                        services::BUDGET => l.t("Position", "Voce"),
                        services::EARTH => l.t("Bauteil", "Elemento"),
                        services::WATER if *group == 1 => l.t("Fläche", "Superficie"),
                        _ => l.t("Objekt", "Oggetto"),
                    };
                    let pos = if matches!(page, services::BUDGET | services::AUXILIARY) {
                        n
                    } else {
                        n - first + 1
                    };
                    let mut line = format!("{name} {pos}");
                    if page == services::WATER
                        && let Some(w) = from.and_then(|r| r.result.review.water.as_ref())
                    {
                        use kh::review::water::{fixture_label, site_label};
                        let label = if *group == 1 {
                            w.surfaces
                                .iter()
                                .find(|q| q.row == n)
                                .map(|q| site_label(q.kind, l))
                        } else {
                            w.fixtures
                                .iter()
                                .find(|q| q.row == n)
                                .map(|q| fixture_label(q.kind, l))
                        };
                        if let Some(name) = label {
                            line.push_str(&format!(" · {name}"));
                        }
                    }
                    if page == services::EARTH
                        && let Some(data) = from.and_then(|r| {
                            r.result
                                .review
                                .ground
                                .iter()
                                .find(|q| q.link.detail == Some(n as usize))
                        })
                    {
                        line.push_str(&format!(" · {}", data.link.assembly));
                    }
                    if page == services::CUSTOM {
                        let key = format!("{}!D{}", kh::station::SHEET, n + 5);
                        let input = self
                            .pending
                            .get(&key)
                            .and_then(|v| v.effective().ok().flatten())
                            .or_else(|| {
                                t.input(&key)
                                    .ok()
                                    .map(|k| projected(k, &t, from, &settings))
                            });
                        if let Some(Input::Text(desc)) = input {
                            line.push_str(&format!(" · {desc}"));
                        }
                    } else if page == services::BUDGET {
                        let sh = match *group {
                            1 => kh::economics::INVEST,
                            2 => kh::economics::OPERATE,
                            _ => kh::economics::COST,
                        };
                        if *group != 3 {
                            line = format!("{n} · {}", kh::economics::position(n, l));
                        }
                        let key = format!("{sh}!E{n}");
                        let input = self
                            .pending
                            .get(&key)
                            .and_then(|v| v.effective().ok().flatten())
                            .or_else(|| {
                                t.input(&key)
                                    .ok()
                                    .map(|k| projected(k, &t, from, &settings))
                            });
                        if let Some(Input::Text(desc)) = input {
                            line.push_str(&format!(" · {desc}"));
                        }
                    }
                    line
                };
                ComboBox::from_id_salt(("kh-services-index", page, *group))
                    .width(if paired {
                        (available - width - ui.spacing().item_spacing.x - 2.).clamp(122., 350.)
                    } else {
                        (available - 2.).clamp(122., 350.)
                    })
                    .truncate()
                    .height(380.)
                    .selected_text(label(*row))
                    .show_ui(ui, |ui| {
                        for &id in &rows {
                            ui.selectable_value(row, id, label(id));
                        }
                    });
                selected = *row;
            }
        });
        let index = *group;
        let form = &mut forms[index];
        if selected != 0 {
            services::detail(form, l, page, index, selected);
        }
        let group = (page, index, selected);
        if page == services::BUDGET {
            match index{
                0=>text(ui,l.t("Leere Preisfelder verwenden die Ansätze der Vorlage. Eine eingegebene Null bleibt null.","I prezzi vuoti usano i valori del modello. Lo zero esplicito rimane zero.")),
                1|2=> {
                    if index==2 && kh::economics::labour_only(selected) {
                        note(ui,l.t("ProCasaClima berücksichtigt hier nur Stunden × Stundensatz. Die übrigen Kosten und die Stundensumme fehlen in den Zwischensummen. Für weitere Beträge eine reguläre Position wählen.","Qui ProCasaClima considera solo ore × tariffa. Gli altri costi e le ore non entrano nei subtotali. Per altre spese scegliere una voce ordinaria."),true);
                    }
                    let name=kh::economics::position(selected,l);
                    let prefix=if index==1{l.t("Einmalig inkl. Abgaben","Una tantum incluse imposte")}else{l.t("Je Jahr","Per anno")};
                    text(ui,&format!("{name} · {prefix}"));
                }
                _=>text(ui,l.t("Gespeicherte Vergleichswerte bleiben bei Änderungen am Modell unverändert.","I valori di confronto salvati restano invariati dopo le modifiche al modello.")),
            }
        }
        if page == services::CUSTOM {
            text(ui,l.t("Erst die Stationsdaten übernehmen, dann den Ort bei Klimastandort und Nutzung wählen.","Applicare i dati della stazione, quindi scegliere il comune in Località climatica e uso."));
        }
        if page == services::AUTOMATION {
            if let Some(s) = from.and_then(|r| r.result.review.automation.as_ref()) {
                text(ui,l.t("Wirksame Klasse und Detailbewertung der letzten Berechnung. Den Einbau und die Fristen unter Anlagenprüfung → BACS prüfen.","Classe applicata e valutazione dettagliata dell’ultimo calcolo. Controllare installazione e scadenze in Verifica impianti → BACS."));
                for (i, active, detail) in s
                    .classes()
                    .filter(|(i, _, _)| index == 0 || *i + 1 == index)
                {
                    let (de, it) = services::automation::GROUPS[i];
                    pair(
                        ui,
                        l.t(de, it),
                        format!("{active}    /    {} {detail}", l.t("Detail", "Dettaglio")),
                    );
                }
                if index == 2 && s.value("V27") == "1" {
                    text(ui,l.t("Ohne Warmwasserspeicher bleiben die Auswahllisten leer. Den Speicher unter Anlagentechnik festlegen.","Senza accumulo ACS gli elenchi restano vuoti. Specificare l’accumulo in Impianti tecnici."));
                }
                if index == 4 && s.ventilation != Some(true) {
                    text(
                        ui,
                        l.t(
                            "Die Lüftungsregelung ist im Berechnungsblatt ausgeschaltet.",
                            "Il controllo della ventilazione è disattivato nel foglio di calcolo.",
                        ),
                    );
                }
            }
        }
        if page == services::AUXILIARY
            && index != 0
            && from.is_some_and(|r| r.result.review.supply.as_ref().is_some_and(|v| !v.detailed))
        {
            text(
                ui,
                l.t(
                    "Für Einzelgeräte unter Berechnungsart auf Detailliert wechseln.",
                    "Per i singoli apparecchi selezionare Dettagliato nel metodo di calcolo.",
                ),
            );
        }
        if page == services::PLANT
            && form
                .items
                .iter()
                .any(|i| i.sheet == kh::DHW && i.cell == "L8")
        {
            let key = format!("{OBJECT}!I6");
            let code = settings
                .fields
                .get(&key)
                .or_else(|| from.and_then(|r| r.plan.fields.get(&key)))
                .and_then(Input::number)
                .unwrap_or_default() as usize;
            let monthly = kh::usage::Kind::from_code(code).is_some();
            form.items.retain(|i| {
                i.sheet != kh::DHW
                    || match i.cell.as_str() {
                        "F7" => matches!(code, 2..=4),
                        "L8" => monthly,
                        "L10" => t
                            .book
                            .key(kh::DHW, "L10")
                            .ok()
                            .is_some_and(|k| t.book.control(k).is_some()),
                        _ => true,
                    }
            });
            if monthly {
                text(
                    ui,
                    l.t(
                        "Die Monatswerte für Warmwasser stehen unter Klimastandort und Nutzung.",
                        "I dati mensili per l’ACS sono in Località climatica e uso.",
                    ),
                );
            }
        }
        let attached = self.parcel.linked(&settings);
        if attached && page == services::WATER && index <= 1 {
            form.items.retain(|i| !kh::parcel::linked(&i.id()));
            text(
                ui,
                l.t(
                    "Flächen und Abläufe im Grundstücksplan bearbeiten.",
                    "Modifica le superfici e i deflussi in Planimetria.",
                ),
            );
        }
        self.load(ui, t.clone(), from, &settings, group, &form.items, study);
        if self.stale() {
            note(ui,l.t("Die Variante wurde inzwischen geändert. Den Entwurf prüfen und verwerfen, bevor Sie neu eingeben.","La variante è stata modificata. Controllare e annullare la bozza prima di reinserire i dati."),true);
        }
        if self.changed() {
            let (r, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.), egui::Sense::hover());
            if busy {
                fit(
                    ui.painter(),
                    r,
                    l.t("Eingaben prüfen …", "Verifica dati …"),
                    font(13.),
                    DIM,
                );
            } else {
                let w = (r.width() * 0.44).clamp(90., 142.);
                let a = boxat(r.right() - w, r.top(), w, 34.);
                let b = a.translate(egui::vec2(-w - 6., 0.));
                let free = b.left() - r.left() - 5.;
                if free > 50. {
                    fit(
                        ui.painter(),
                        boxat(r.left(), r.top(), free, 34.),
                        &format!(
                            "{} · {}",
                            l.t("Geändert", "Modificati"),
                            self.pending.len()
                                + self.water.len()
                                + usize::from(self.parcel.changed())
                        ),
                        bold(13.),
                        PET,
                    );
                }
                if btn(
                    ui,
                    b,
                    "kh-form-clear",
                    l.t("Verwerfen", "Annulla"),
                    "",
                    false,
                ) {
                    self.invalidate();
                    ui.ctx().request_repaint();
                }
                if !self.stale()
                    && btn(
                        ui,
                        a,
                        "kh-form-save",
                        l.t("Übernehmen", "Applica"),
                        if w > 124. { "Check" } else { "" },
                        true,
                    )
                {
                    match self.updated(settings.clone()).and_then(|next| {
                        let p = study.project.clone();
                        let i = study.selected;
                        let t = t.clone();
                        work(move || {
                            kh::plan(&t, &p, &p.cases[i], &next)?;
                            Ok(next)
                        })
                        .map_err(anyhow::Error::msg)
                    }) {
                        Ok(job) => {
                            self.submitting = Some(job);
                            ui.ctx().request_repaint();
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        ui.add_space(2.);
        let mut changes = vec![];
        ScrollArea::vertical()
            .id_salt(("kh-services-body", group))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                if page == services::EARTH
                    && let Some(run) = from
                {
                    ground::overview(ui, l, run, selected, self.changed());
                }
                if page == services::BUDGET && index == 1
                    && let Some(change) = quantities::show(
                        ui, l, selected, &form.items, from, &settings, &self.pending,
                    )
                {
                    changes.push(change);
                }
                let cooling = |a: &str| {
                    let id = format!("{}!{a}", kh::COOL);
                    let key = t.input(&id).ok()?;
                    match self.pending.get(&id) {
                        Some(f) => f.effective().ok().flatten().and_then(|v| v.number()),
                        None => projected(key, &t, from, &settings).number(),
                    }
                };
                for item in &form.items {
                    let id = item.id();
                    if item.sheet == kh::COOL
                        && !self.pending.contains_key(&id)
                        && !generation::available(&item.cell, cooling)
                    {
                        continue;
                    }
                    let Ok(k) = t.input(&id) else {
                        note(ui, &id, true);
                        continue;
                    };
                    let old = projected(k, &t, from, &settings);
                    let dirty = self.pending.get(&id);
                    let tag = if quantities::linked(item, dirty, &settings) {
                        "model-amount"
                    } else if dirty.is_some() && quantities::cost_row(item).is_some() {
                        "user"
                    } else {
                        origin(&id, from)
                    };
                    let ctrl = t.book.control(k);
                    let opts = self.lists.get(&id);
                    let locked = matches!(
                        tag,
                        "model"
                            | "model-amount"
                            | "type"
                            | "material"
                            | "environment"
                            | "pressure"
                            | "mechanical"
                            | "district"
                            | "solar"
                            | "sun"
                            | "opaque"
                            | "a11"
                            | "soil"
                    );
                    let revert = settings.fields.contains_key(&id);
                    let mut next = None;
                    let show_revert = dirty.is_some() || revert && !locked;
                    let mut undo = false;
                    let w = ui.available_width();
                    let stack = w < 460.;
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(w, if stack { 82. } else { 56. }),
                        egui::Sense::hover(),
                    );
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let name_width = if stack {
                        w - 18.
                    } else {
                        (w * 0.42).clamp(180., 370.)
                    };
                    let mark = if dirty.is_some() { PET } else { INK };
                    let p = ui.painter();
                    p.rect_filled(r, 0, if dirty.is_some() { MINT } else { WHITE });
                    line(p, r, r.bottom());
                    let x = r.left() + 10.;
                    let y = if stack { r.top() + 2. } else { r.top() + 7. };
                    let label = boxat(x, y, name_width - 8., 20.);
                    fit(p, label, &item.name, bold(13.), mark);
                    let desc = format!("{} · {}", item.cell, origin_name(l, tag));
                    fit(
                        p,
                        label.translate(egui::vec2(0., 18.)),
                        &desc,
                        font(11.5),
                        DIM,
                    );
                    ui.interact(
                        label,
                        ui.id().with(("kh-field-hint", &id)),
                        egui::Sense::hover(),
                    )
                    .on_hover_text(format!("{}\n{id}", item.name));
                    let x = if stack { x } else { x + name_width };
                    let y = if stack {
                        r.top() + 41.
                    } else {
                        r.center().y - 16.
                    };
                    let reset = boxat(r.right() - 37., y, 30., 32.);
                    let mut right = reset.left() - 6.;
                    if !item.unit.is_empty() {
                        let m = ui
                            .painter()
                            .layout_no_wrap(item.unit.to_string(), font(12.), DIM)
                            .size()
                            .x
                            + 12.;
                        right -= m;
                        fit(
                            ui.painter(),
                            boxat(right + 8., y, m, 32.),
                            &item.unit,
                            font(12.),
                            DIM,
                        );
                    }
                    let rect = boxat(x, y, right - x, 34.);
                    let mut u = sub(ui, rect, ("kh-field", &id));
                    if locked {
                        u.disable();
                    }
                    if let Some(v) = edit_field(
                        &mut u,
                        l,
                        item,
                        &old,
                        dirty,
                        ctrl,
                        opts,
                        self.loading.is_some(),
                    ) {
                        next = Some(v);
                    }
                    if show_revert {
                        let cap = if dirty.is_some() {
                            l.t("Änderung verwerfen", "Annulla modifica")
                        } else {
                            l.t("Vorgabe wiederherstellen", "Ripristina predefinito")
                        };
                        let resp = hit(ui, reset, ("kh-undo", &id), cap).on_hover_text(cap);
                        if resp.hovered() {
                            ui.painter().rect_filled(reset, 6, PALE);
                        }
                        icon(ui.painter(), reset.center(), "History", 16., PET);
                        if resp.clicked() {
                            if dirty.is_some() {
                                undo = true;
                            } else {
                                next = Some(Edit::Revert);
                            }
                        }
                    }
                    if next.is_some() || undo {
                        let change = if undo {
                            None
                        } else {
                            next.map(|edit| Field {
                                item: item.clone(),
                                edit,
                            })
                        };
                        let same = change.as_ref().is_some_and(|f| {
                            !matches!(f.edit, Edit::Text(_))
                                && f.effective().ok().flatten().as_ref() == Some(&old)
                        });
                        changes.push((id, if same { None } else { change }));
                    }
                }
                if page == services::WATER && index == 4 {
                    let manual = self.pending.keys().any(|k| kh::parcel::linked(k));
                    self.parcel.show(ui, l, study, &settings, from, manual);
                } else if page == services::WATER {
                    self.water_page(
                        ui,
                        l,
                        &settings,
                        from.and_then(|r| r.result.review.water.as_ref()),
                        index,
                        selected,
                    );
                }
                if self.loading.is_some() {
                    text(
                        ui,
                        l.t("Listen werden aktualisiert …", "Aggiornamento elenchi …"),
                    );
                }
            });
        if !changes.is_empty() {
            for (addr, edit) in changes {
                if let Some(field) = edit {
                    self.pending.insert(addr, field);
                } else {
                    self.pending.remove(&addr);
                }
            }
            self.current = None;
            self.error.clear();
            ui.ctx().request_repaint();
        }
        None
    }
}

fn edit_field(
    ui: &mut Ui,
    l: Lang,
    item: &Item,
    old: &Input,
    draft: Option<&Field>,
    control: Option<Control>,
    opts: Option<&Result<Vec<(Input, String)>, String>>,
    loading: bool,
) -> Option<Edit> {
    let w = ui.available_width();
    let value = match draft.map(|f| &f.edit) {
        Some(Edit::Set(v) | Edit::Link(v)) => v,
        Some(Edit::Revert) => {
            text(ui, l.t("Vorgabe übernehmen", "Ripristina predefinito"));
            return None;
        }
        _ => old,
    };
    let choices = if item.sheet == services::auxiliary::SHEET && item.cell == "L5"
        || item.sheet == services::automation::SHEET && item.cell == "V8"
    {
        Some(vec![
            (
                1,
                if item.cell == "V8" {
                    l.t("Vereinfacht", "Semplificato")
                } else {
                    l.t("Pauschal", "Semplificato")
                },
            ),
            (2, l.t("Detailliert", "Dettagliato")),
        ])
    } else {
        kh::production::options(item.sheet, &item.cell, l)
    };
    if let Some(options) = choices {
        let current = value.number();
        let mut next = None;
        ComboBox::from_id_salt("modes")
            .width(w)
            .truncate()
            .selected_text(
                options
                    .iter()
                    .find(|(i, _)| current == Some(*i as f64))
                    .map_or(l.t("Auswählen", "Seleziona"), |(_, name)| *name),
            )
            .show_ui(ui, |ui| {
                ui.set_max_width(w.max(200.).min(480.));
                for (i, key) in options {
                    let n = i as f64;
                    if ui.selectable_label(current == Some(n), key).clicked() {
                        next = Some(Edit::Set(Input::Number(n)));
                    }
                }
            });
        return next;
    }
    if matches!(control, Some(Control::Checkbox)) || item.kind == Kind::Flag {
        let mut yes = matches!(value, Input::Flag(true)) || value.number() == Some(1.);
        if ui
            .checkbox(
                &mut yes,
                if matches!(value, Input::Flag(true)) || value.number() == Some(1.) {
                    l.t("Ja", "Sì")
                } else {
                    l.t("Nein", "No")
                },
            )
            .changed()
        {
            return Some(Edit::Set(Input::Flag(yes)));
        }
    } else if matches!(control, Some(Control::List | Control::Dropdown)) {
        let choices = opts.and_then(|r| r.as_ref().ok());
        let current = choices.and_then(|options| options.iter().find(|(v, _)| v == value));
        let blank = l.t("Auswählen", "Seleziona");
        let caption = current
            .map(|(code, v)| {
                choices
                    .and_then(|v| water::caption(l, item, v, code))
                    .or_else(|| generation::caption(l, item, code))
                    .map(str::to_string)
                    .unwrap_or_else(|| v.clone())
            })
            .unwrap_or_else(|| match value {
                Input::Blank => blank.to_string(),
                _ if loading => value.display(),
                _ => format!("{} · {}", value.display(), l.t("prüfen", "verificare")),
            });
        let mut change = None;
        let response = ui
            .add_enabled_ui(!loading, |ui| {
                ComboBox::from_id_salt("choice")
                    .selected_text(&caption)
                    .width(w)
                    .height(350.)
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.set_max_width(w.max(200.).min(480.));
                        if ui
                            .selectable_label(
                                *value == Input::Blank,
                                l.t("Feld leeren", "Svuota campo"),
                            )
                            .clicked()
                        {
                            change = Some(Edit::Set(Input::Blank));
                        }
                        if let Some(options) = choices.filter(|v| !v.is_empty()) {
                            for (v, s) in options {
                                let name = water::caption(l, item, options, v)
                                    .or_else(|| generation::caption(l, item, v))
                                    .unwrap_or(s);
                                if ui
                                    .selectable_label(v == value, name)
                                    .on_hover_text(s)
                                    .clicked()
                                {
                                    change = Some(Edit::Set(v.clone()));
                                }
                            }
                        } else {
                            text(
                                ui,
                                l.t("Abhängige Felder prüfen", "Verificare i campi collegati"),
                            );
                        }
                    })
                    .response
            })
            .inner;
        response.on_hover_text(match opts {
            Some(Err(e)) => format!("{} · {e}", l.t("Auswahlliste prüfen", "Verificare elenco")),
            _ => caption,
        });
        return change;
    } else {
        let mut raw = match draft.map(|f| &f.edit) {
            Some(Edit::Text(input)) => input.clone(),
            _ if item.kind == Kind::Text => item.value(value),
            _ => item.value(value).replace('.', ","),
        };
        let invalid = if draft.is_some() {
            item.parse(&raw).err()
        } else {
            None
        };
        let edit = egui::TextEdit::singleline(&mut raw)
            .id_salt("input")
            .char_limit(2048)
            .desired_width(w)
            .text_color(if invalid.is_some() { RED } else { INK })
            .vertical_align(egui::Align::Center)
            .margin(egui::Margin::symmetric(8, 6));
        let response = ui.add_sized([w, 32.], edit);
        if response.changed() {
            return Some(Edit::Text(raw));
        }
        if let Some(e) = invalid {
            response.on_hover_text(e.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_changes() {
        let mut guide = Guide::default();
        let mut base = Settings::default();
        let heat = services::forms(services::PLANT, Lang::De).remove(0);
        let field = heat.items[1].clone();
        base.fields.insert(field.id(), 0.76.into());
        let next = |guide: &mut Guide, value: &str| {
            guide.pending.insert(
                field.id(),
                Field {
                    item: field.clone(),
                    edit: Edit::Text(value.into()),
                },
            );
            guide.updated(base.clone())
        };
        assert!(next(&mut guide, "110").is_err());
        assert_eq!(base.fields[&field.id()], Input::Number(0.76));
        assert_eq!(
            next(&mut guide, "95,5").unwrap().fields[&field.id()],
            Input::Number(0.955)
        );
        guide.pending.insert(
            field.id(),
            Field {
                item: field.clone(),
                edit: Edit::Revert,
            },
        );
        assert!(guide.updated(base.clone()).unwrap().fields.is_empty());
        guide.invalidate();
        assert_eq!(guide.updated(base.clone()).unwrap(), base);
    }
}
