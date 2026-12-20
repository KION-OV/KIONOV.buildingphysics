//! Photo evidence for the working drawings. The user selects an explicit
//! construction type or position before assigning an external catalogue ID.
use crate::{
    klimahaus::static137::{
        Settings,
        review::{
            Record,
            photos::{self, Index, KEY, Row, Subject},
        },
    },
    model::{Case, Lang},
    store,
    ui::{
        pages::{band, empty, table},
        style::*,
    },
};
use anyhow::{Context, Result, ensure};
use egui::{ComboBox, Rect, ScrollArea, Ui};
use std::collections::BTreeMap;
use std::path::PathBuf;
mod form;

#[derive(Default)]
pub(super) struct Editor {
    tab: usize,
    scope: String,
    signature: String,
    index: Index,
    filter: String,
    editing: Option<Draft>,
    info: String,
    warning: bool,
    cached: Option<(String, std::sync::Arc<Vec<Row>>)>,
}
#[derive(Default)]
struct Draft {
    previous: Option<usize>,
    original: String,
    subject: Subject,
    anchor: String,
    filter: String,
    code: String,
    number: u32,
    note: String,
    ruler: Option<bool>,
    files: Vec<PathBuf>,
    #[cfg(not(windows))]
    paths: String,
}
impl Draft {
    fn new() -> Self {
        Self {
            number: 1,
            ..Default::default()
        }
    }
    fn opened(index: &Index, i: usize, d: &Record, same: bool) -> Self {
        let mut draft = Self {
            previous: Some(i),
            original: d.sha256.clone(),
            ..Self::new()
        };
        if let Some(b) = index.get(d).or_else(|| d.photo.clone()) {
            draft.subject = b.subject;
            // Never relink a new construction by a previous sheet number.
            if same || d.photo.is_some() {
                draft.anchor = index.selector(&b).unwrap_or_default();
            }
            draft.code = b.code;
            draft.number = b.number;
            draft.note = b.note;
            draft.ruler = b.ruler;
        } else if let Some((code, n)) = d.name.rsplit_once('.').and_then(|(s, _)| photos::parse(s))
        {
            draft.code = code.to_owned();
            draft.number = n;
        }
        draft
    }
    fn stem(&self, index: &Index) -> String {
        let id = if self.code.trim().is_empty() {
            index
                .origin(self.subject, &self.anchor)
                .map_or("", |s| s.detail.as_str())
        } else {
            self.code.trim()
        };
        format!("{id}#{}", self.number)
    }
    fn binding(&self, index: &Index) -> Result<photos::Binding> {
        let anchor = self.subject.fixed().unwrap_or(&self.anchor);
        let mut b = index.binding(anchor, &self.stem(index))?;
        ensure!(b.subject == self.subject, "Zuordnung / Collegamento");
        b.note = self.note.trim().into();
        b.ruler = self.ruler;
        index.verify(&b)?;
        Ok(b)
    }
    fn accept(&self, cfg: &mut Settings, index: &Index, scope: &str) -> Result<()> {
        let first = self.binding(index)?;
        // Only the study change is atomic. Verified source copies remain local.
        let mut a = cfg.audit.clone();
        if let Some(i) = self.previous {
            let mut r = a
                .evidence
                .get(KEY)
                .and_then(|v| v.get(i))
                .filter(|r| r.sha256 == self.original)
                .cloned()
                .context("Auswahl / Selezione")?;
            r.scope = scope.into();
            photos::register(&mut a, index, r, first, Some(i))?;
        } else {
            ensure!(
                !self.files.is_empty() && self.files.len() <= 2000,
                "Datei wählen / Scegliere file"
            );
            for (n, file) in self.files.iter().enumerate() {
                let mut link = first.clone();
                link.number += n as u32;
                let r = Record::import(file, scope)?;
                photos::register(&mut a, index, r, link, None)?;
            }
        }
        a.validate()?;
        cfg.audit = a;
        Ok(())
    }
}
fn records(cfg: &Settings) -> &[Record] {
    cfg.audit
        .evidence
        .get(KEY)
        .map(Vec::as_slice)
        .unwrap_or_default()
}
fn matches(search: &str, parts: &[&str]) -> bool {
    let haystack = parts.join(" ").to_lowercase();
    search
        .split_whitespace()
        .all(|w| haystack.contains(&w.to_lowercase()))
}
fn types(index: &Index) -> BTreeMap<&str, usize> {
    let mut by = BTreeMap::new();
    for s in &index.lines {
        *by.entry(s.detail.as_str()).or_default() += 1;
    }
    by
}
impl Editor {
    fn update(&mut self, c: &Case, scope: &str) {
        if self.tab == 0 {
            return;
        }
        let id = store::fingerprint(&(scope, &c.ham_details));
        if self.signature != id {
            self.cached = None;
            self.scope = scope.into();
            self.signature = id;
            self.index = Index::new(c);
            self.filter.clear();
            self.editing = None;
            self.info.clear();
        }
    }
    pub(super) fn escape(&mut self) -> bool {
        if self.tab == 0 {
            return false;
        }
        if self.tab == 1 && self.editing.take().is_some() {
            self.info.clear();
        } else if !self.filter.is_empty() {
            self.filter.clear();
        } else {
            self.tab = 0;
        }
        true
    }
    fn rows(&mut self, cfg: &Settings, verify: bool) -> std::sync::Arc<Vec<Row>> {
        let token = store::fingerprint(&(&self.signature, records(cfg)));
        if !verify
            && let Some((previous, rows)) = &self.cached
            && previous == &token
        {
            return rows.clone();
        }
        let rows =
            std::sync::Arc::new(photos::rows(&self.index, records(cfg), &self.scope, verify));
        self.cached = Some((token, rows.clone()));
        rows
    }
    pub(super) fn focus(&mut self) {
        self.tab = 1;
    }
    pub(super) fn display(&self) -> bool {
        self.tab != 0
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: &mut Rect,
        c: &Case,
        scope: &str,
        cfg: &Settings,
        l: Lang,
    ) {
        let before = self.tab;
        band(
            ui,
            r,
            "kh-evidence-tabs",
            &[
                l.t("Unterlagen", "Elenco documenti"),
                l.t("Baustellenfotos", "Foto cantiere"),
                l.t("Anschlussliste", "Elenco nodi"),
            ],
            &mut self.tab,
        );
        if before != self.tab {
            self.filter.clear();
            self.info.clear();
        }
        if self.tab == 0 {
            return;
        }
        self.update(c, scope);
        if self.tab == 1 && self.editing.is_some() {
            self.form(ui, *r, cfg, l);
            return;
        }
        let rows = self.rows(cfg, false);
        let top = boxat(r.left(), r.top(), r.width(), 34.);
        let mut u = sub(ui, top, "kh-photo-actions");
        let filter = if self.tab == 1 {
            l.t("Datei, Anschluss oder Notiz", "File, nodo o nota")
        } else {
            l.t("Detailnummer", "Codice dettaglio")
        };
        let width = if self.tab == 1 {
            top.width() - 180.
        } else {
            top.width()
        };
        u.add_sized(
            [width.max(80.), 32.],
            egui::TextEdit::singleline(&mut self.filter).hint_text(filter),
        );
        if self.tab == 1
            && btn(
                ui,
                boxat(top.right() - 169., top.top(), 169., 33.),
                "kh-new-photo",
                l.t("Fotos zuordnen", "Associa foto"),
                "Plus",
                true,
            )
        {
            self.editing = Some(Draft::new());
            self.info.clear();
        }
        r.min.y += 46.;
        if self.tab == 2 {
            self.list(ui, *r, l, &rows);
            return;
        }
        if rows.is_empty() {
            empty(
                ui,
                *r,
                "FileText",
                l.t("Noch keine Fotos", "Nessuna foto"),
                l.t(
                    "Ein Foto zuordnen oder zuerst einen Anschlusstyp wählen.",
                    "Associare una foto o scegliere prima un nodo.",
                ),
            );
            return;
        }
        let mut ids = Vec::new();
        let mut data = Vec::new();
        for (i, p) in rows.iter().enumerate() {
            if !matches(
                &self.filter,
                &[
                    &p.name,
                    &p.filename,
                    &p.detail,
                    &p.position,
                    &p.target(l),
                    p.binding.as_ref().map_or("", |b| b.note.as_str()),
                    &p.surfaces.join(" "),
                    &p.rooms.join(" "),
                ],
            ) {
                continue;
            }
            ids.push(i);
            data.push(vec![
                if p.filename.is_empty() {
                    p.name.clone()
                } else {
                    p.filename.clone()
                },
                p.target(l),
                p.status(l).into(),
            ]);
        }
        if data.is_empty() {
            empty(
                ui,
                *r,
                "Search",
                l.t("Kein Treffer", "Nessun risultato"),
                l.t("Suchbegriff ändern.", "Modificare la ricerca."),
            );
            return;
        }
        if let Some(i) = table(
            ui,
            *r,
            "kh-photo-table",
            &[
                (l.t("Fotodatei", "Foto"), 0.35),
                (l.t("Bezug", "Riferimento"), 0.33),
                ("Status", 0.32),
            ],
            &data,
            None,
        ) {
            let id = ids[i];
            let d = &records(cfg)[id];
            self.editing = Some(Draft::opened(&self.index, id, d, d.scope == scope));
            self.info.clear();
        }
    }
    fn list(&mut self, ui: &mut Ui, r: Rect, l: Lang, rows: &[Row]) {
        let mut data = vec![];
        for (key, n) in types(&self.index) {
            if !matches(&self.filter, &[key]) {
                continue;
            }
            let count = rows
                .iter()
                .filter(|v| v.issue.is_none() && v.detail == key)
                .count();
            let placed = rows
                .iter()
                .filter(|v| v.issue.is_none() && v.detail == key && !v.position.is_empty())
                .map(|r| &r.position)
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            data.push(vec![
                key.to_owned(),
                n.to_string(),
                count.to_string(),
                placed.to_string(),
            ]);
        }
        if data.is_empty() {
            empty(
                ui,
                r,
                "Search",
                l.t("Keine Anschlüsse", "Nessun nodo"),
                l.t(
                    "Suchbegriff und Modell prüfen.",
                    "Verificare ricerca e modello.",
                ),
            );
            return;
        }
        if let Some(i) = table(
            ui,
            r,
            "kh-photo-types",
            &[
                (l.t("Detail", "Dettaglio"), 0.26),
                (l.t("Positionen", "Posizioni"), 0.24),
                (l.t("Fotos", "Foto"), 0.19),
                (l.t("Mit Ortsbezug", "Con posizione"), 0.31),
            ],
            &data,
            None,
        ) {
            let key = data[i][0].clone();
            let number = rows
                .iter()
                .filter_map(|r| r.binding.as_ref())
                .filter(|b| b.code == key)
                .map(|b| b.number)
                .max()
                .unwrap_or(0)
                + 1;
            self.tab = 1;
            self.filter.clear();
            self.editing = Some(Draft {
                anchor: key,
                number,
                ..Draft::new()
            });
            self.info.clear();
        }
    }
    pub(super) fn side(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        scope: &str,
        cfg: &mut Settings,
    ) -> bool {
        self.update(c, scope);
        heading(ui, l.t("Fotodokumentation", "Documentazione fotografica"));
        if self.tab == 1 && self.editing.is_some() {
            let d = self.editing.as_ref().unwrap();
            let target = d.stem(&self.index);
            if !target.starts_with('#') {
                text(ui, &target);
            }
            if action(
                ui,
                "kh-photo-save",
                l.t("Zuordnung übernehmen", "Applica collegamento"),
                "Check",
                true,
            ) {
                match d.accept(cfg, &self.index, scope) {
                    Ok(()) => {
                        self.editing = None;
                        self.filter.clear();
                        self.info = l
                            .t(
                                "Zuordnung übernommen. Projekt speichern.",
                                "Collegamento applicato. Salvare il progetto.",
                            )
                            .into();
                        self.warning = false;
                        return true;
                    }
                    Err(e) => {
                        self.info = e.to_string();
                        self.warning = true;
                    }
                }
            }
            if let Some(i) = d.previous
                && let Some(r) = records(cfg).get(i)
            {
                if row(
                    ui,
                    "kh-photo-check",
                    "Check",
                    l.t("Prüfsumme vergleichen", "Verifica impronta"),
                ) {
                    match r.file() {
                        Ok(_) => {
                            self.info = format!("SHA256 · {}", r.sha256);
                            self.warning = false;
                        }
                        Err(e) => {
                            self.info = e.to_string();
                            self.warning = true;
                        }
                    }
                }
                if row(
                    ui,
                    "kh-photo-detach",
                    "minus",
                    l.t("Zuordnung lösen", "Scollega documento"),
                ) {
                    if let Some(list) = cfg.audit.evidence.get_mut(KEY) {
                        list.remove(i);
                        if list.is_empty() {
                            cfg.audit.evidence.remove(KEY);
                        }
                    }
                    self.editing = None;
                    self.info = l
                        .t(
                            "Zuordnung gelöst. Original und lokale Kopie bleiben erhalten.",
                            "Collegamento rimosso. Restano l’originale e la copia locale.",
                        )
                        .into();
                    self.warning = false;
                    return true;
                }
            }
            if row(
                ui,
                "kh-photo-cancel",
                "History",
                l.t("Abbrechen", "Annulla"),
            ) {
                self.editing = None;
                self.info.clear();
            }
        } else {
            let rows = self.rows(cfg, false);
            let accepted = rows.iter().filter(|v| v.issue.is_none()).count();
            let places = rows
                .iter()
                .filter(|v| v.issue.is_none() && !v.position.is_empty())
                .map(|r| &r.position)
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            pair(ui, l.t("Zugeordnet", "Associate"), accepted.to_string());
            pair(
                ui,
                l.t("Zu klären", "Da verificare"),
                (rows.len() - accepted).to_string(),
            );
            pair(
                ui,
                l.t("Fotografierte Positionen", "Posizioni fotografate"),
                format!("{} / {}", places, self.index.lines.len()),
            );
            if self.tab == 2 {
                text(ui,l.t("Eine Zeile wählen, um ein Foto diesem Typ zuzuordnen. Die Anzahl ist keine Pflichtquote.","Scegliere una riga per collegare una foto al tipo. Il conteggio non è una quota obbligatoria."));
            }
            if !rows.is_empty()
                && row(
                    ui,
                    "kh-photo-verify",
                    "Check",
                    l.t("Alle Dateien prüfen", "Verifica tutti i file"),
                )
            {
                let full = self.rows(cfg, true);
                let excluded = full
                    .iter()
                    .filter(|p| p.issue.is_some())
                    .collect::<Vec<_>>();
                self.info = if excluded.is_empty() {
                    l.t(
                        "Alle Dateien und Zuordnungen geprüft. Inhalt offen.",
                        "File e riferimenti verificati. Contenuto da controllare.",
                    )
                    .into()
                } else {
                    format!(
                        "{} {} · {} · {}",
                        excluded.len(),
                        l.t("zurückgestellt", "escluse"),
                        excluded[0].name,
                        excluded[0].status(l)
                    )
                };
                self.warning = !excluded.is_empty();
            }
        }
        if !self.info.is_empty() {
            note(ui, &self.info, self.warning);
        }
        ui.add_space(6.);
        text(ui,l.t("Die Projektmappe enthält die Aufnahmen in einem Ordner je Variante. Das Fotoverzeichnis verknüpft Positionen mit den Lageplänen.","Il dossier raccoglie le foto in una cartella per variante. L’elenco collega le posizioni alle tavole."));
        text(
            ui,
            l.t(
                "KlimaHaus · Anlage 8 · Tabelle 2, Seite 9",
                "CasaClima · Allegato 8 · Tabella 2, pagina 9",
            ),
        );
        false
    }
}
