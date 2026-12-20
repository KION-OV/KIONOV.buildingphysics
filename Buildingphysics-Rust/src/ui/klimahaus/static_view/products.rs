//! Nature product claims, eligibility and attachments for the selected revision.
use super::*;
use crate::study::Study;
use egui::{RichText, vec2};
use kh::review::{
    Outcome,
    products::{
        self as pm, Certificate, Material, Origin, Position, Product, Proof, Requirement, Summary,
        Survey,
    },
};
use std::collections::{BTreeMap, BTreeSet};
mod details;

pub(super) enum Action {
    Save(Settings),
    Concrete,
    Amounts,
    Factors(String),
}
#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    base: Option<Survey>,
    data: Survey,
    scope: String,
    km: BTreeMap<String, [String; 4]>,
    tab: usize,
    focus: Option<String>,
    query: String,
    only_claims: bool,
    file: Attachment,
    proof: Option<Proof>,
    issue: String,
    clear: BTreeSet<String>,
}
fn key(study: &Study) -> (String, usize, String) {
    (
        study.project.uid.clone(),
        study.selected,
        study.case().name.clone(),
    )
}
impl Draft {
    fn invalid_km(&self) -> Option<&String> {
        self.km
            .iter()
            .find(|(_, v)| {
                v.iter()
                    .any(|s| !s.trim().is_empty() && distance(s).is_none())
            })
            .map(|(key, _)| key)
    }
    fn dirty(&self) -> bool {
        self.invalid_km().is_some()
            || !self.clear.is_empty()
            || self.base.as_ref().is_some_and(|v| v != &self.data)
    }
    fn reset(&mut self, cfg: &Settings, scope: &str) {
        self.data = cfg.audit.products.clone();
        self.base = Some(self.data.clone());
        self.scope = scope.into();
        self.clear.clear();
        self.km.clear();
        self.issue.clear();
        self.file = Attachment::default();
        self.proof = None;
    }
    fn focus(&mut self, key: Option<String>) {
        self.focus = key;
        self.file = Attachment::default();
        self.proof = None;
        self.issue.clear();
    }
}
fn distance(v: &str) -> Option<f64> {
    let s = v.trim().replace(',', ".");
    if !s.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    s.parse::<f64>().ok().filter(|x| (0.0..=21000.).contains(x))
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, _| d.dirty())
    }
    pub(super) fn show_score(&mut self, s: &Study) {
        let d = self.variants.entry(key(s)).or_default();
        d.tab = 0;
        d.focus(None);
    }

    pub(super) fn product(&mut self, s: &Study, product: &str) {
        let d = self.variants.entry(key(s)).or_default();
        d.tab = 1;
        d.focus(Some(product.into()));
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        s: &Study,
        run: &Run,
    ) -> Option<Action> {
        let mut cfg = Settings::for_case(&s.project, s.case());
        let d = self.variants.entry(key(s)).or_default();
        let review = &run.result.review;
        if !d.dirty() && (d.base.as_ref() != Some(&cfg.audit.products) || d.scope != review.scope) {
            d.reset(&cfg, &review.scope);
        }
        let dirty = d.dirty();
        let conflict = d.scope != review.scope || d.base.as_ref() != Some(&cfg.audit.products);
        if dirty || conflict {
            let width = (r.width() * 0.32).min(146.);
            let save = boxat(r.right() - width, r.top(), width, 35.);
            let reset = save.translate(vec2(-width - 6., 0.));
            if btn(
                ui,
                reset,
                "product-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(&cfg, &review.scope);
                return None;
            }
            if !conflict
                && btn(
                    ui,
                    save,
                    "product-apply",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                if let Some(key) = d.invalid_km().cloned() {
                    d.tab = 1;
                    d.focus(Some(key));
                    d.issue = l
                        .t(
                            "Entfernung zwischen 0 und 21.000 km eingeben oder das Feld leeren.",
                            "Inserire una distanza tra 0 e 21.000 km o cancellare il valore.",
                        )
                        .into();
                } else if let Err(e) = d.data.validate() {
                    d.issue = e.to_string();
                } else {
                    for k in &d.clear {
                        cfg.fields.remove(k);
                    }
                    cfg.audit.products = d.data.clone();
                    d.reset(&cfg, &review.scope);
                    return Some(Action::Save(cfg));
                }
            }
            fit(
                ui.painter(),
                boxat(r.left(), r.top(), reset.left() - r.left() - 5., 35.),
                if conflict {
                    l.t("Stand geändert", "Revisione diversa")
                } else {
                    l.t("Entwurf", "Bozza")
                },
                bold(14.),
                WARN,
            );
            r.min.y += 43.;
        }
        let Some(report) = &review.products else {
            let mut u = sub(ui, r, "nature-start");
            note(&mut u,l.t("Für diese Variante ist die Nature-Prüfung ausgeschaltet. Die folgende Auswahl ändert das Prüfziel in den Anforderungen. Die Nutzungs- und Gebäudedaten bleiben erhalten.","La verifica Nature non è attiva. La scelta seguente modifica l’obiettivo nei requisiti. I dati dell’edificio e d’uso restano invariati."),false);
            if !conflict
                && row(
                    &mut u,
                    "nature-start-action",
                    "Layers",
                    l.t(
                        "Nature als Prüfziel wählen",
                        "Seleziona Nature come obiettivo",
                    ),
                )
            {
                cfg.audit.target = kh::review::Target::Nature;
                return Some(Action::Save(cfg));
            }
            return None;
        };
        let mut u = sub(ui, boxat(r.left(), r.top(), r.width(), 38.), "nature-steps");
        let labels = [
            l.t("Punkte", "Punti"),
            l.t("Produkte", "Prodotti"),
            l.t("Gebäude", "Edificio"),
            l.t("Belege", "Allegati"),
        ];
        if chip(&mut u, &labels, &mut d.tab, "nature-tabs") {
            d.focus(None);
        }
        r.min.y += 44.;
        if d.tab == 1 && d.focus.is_none() {
            d.list(ui, l, r, report);
            return None;
        }
        panel(ui.painter(), r);
        let mut u = sub(ui, r.shrink(14.), "nature-claims");
        ScrollArea::vertical().id_salt(("nature-focus",&s.case().name,d.tab,d.focus.clone(),d.proof.map(|p|p.name(l)))).auto_shrink([false,false]).show(&mut u,|ui|{
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().interact_size.y=32.;
            if conflict{note(ui,l.t("Bestand oder Eingaben haben sich geändert. Vor Übernahme den Entwurf prüfen und neu beginnen.","I dati sono cambiati. Verificare e reinserire la bozza."),true);}
            if !d.issue.is_empty(){note(ui,&d.issue,true);}
            if dirty&&d.focus.is_none(){note(ui,l.t("Die Auswertung zeigt den letzten übernommenen Stand.","I risultati si riferiscono all’ultima versione applicata."),true);}
            if let Some(key)=d.focus.clone(){
                if let Some(position)=report.positions.iter().find(|q|q.key==key){
                    return d.detail(ui,l,position,run,cfg);
                }
                note(ui,l.t("Produkt ist dem aktuellen Modell nicht mehr zugeordnet.","Prodotto non più assegnato al modello attuale."),true);
                if row(ui,"nature-back","back",l.t("Zur Liste","Torna all’elenco")){d.focus(None);}
                return None;
            }
            match d.tab{
                2=>d.building(ui,l,report),
                3=>{d.files(ui,l,report);None}
                _=>d.score(ui,l,report),
            }
        }).inner
    }
}
impl Draft {
    fn list(&mut self, ui: &mut Ui, l: Lang, mut r: Rect, s: &Summary) {
        let mut u = sub(
            ui,
            boxat(r.left(), r.top(), r.width(), 35.),
            "nature-filter",
        );
        u.horizontal_centered(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width((r.width() - 175.).max(60.))
                    .hint_text(l.t("Produkt oder Material", "Prodotto o materiale")),
            );
            ui.checkbox(&mut self.only_claims, l.t("Nur Bonus", "Solo bonus"));
        });
        r.min.y += 42.;
        let query = self.query.trim().to_lowercase();
        let mut positions = s
            .positions
            .iter()
            .filter(|v| {
                (!self.only_claims || v.has_bonus())
                    && (query.is_empty() || v.title(l).to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();
        positions.sort_by_key(|v| (!v.has_bonus(), v.outcome() == Outcome::Met));
        if positions.is_empty() {
            empty(
                ui,
                r,
                "Layers",
                l.t("Keine Einträge", "Nessuna voce"),
                l.t(
                    "Zuordnung und Filter prüfen.",
                    "Verificare assegnazione e filtro.",
                ),
            );
            return;
        }
        let compact = r.width() < 560.;
        let mut cols = vec![
            (l.t("Bauteil", "Elemento"), 0.18),
            (
                l.t("Material", "Materiale"),
                if compact { 0.51 } else { 0.35 },
            ),
        ];
        if !compact {
            cols.push(("Bonus", 0.24));
        }
        cols.push((
            l.t("Prüfung", "Verifica"),
            if compact { 0.31 } else { 0.23 },
        ));
        let rows = positions
            .iter()
            .map(|q| {
                let mut v = vec![
                    q.product.clone(),
                    if q.name.is_empty() {
                        q.part.title(l).into()
                    } else {
                        q.name.clone()
                    },
                ];
                if !compact {
                    v.push(
                        match (q.certificate.is_empty(), q.regional.is_empty()) {
                            (true, true) => "–",
                            (true, false) => l.t("Regional", "Regionale"),
                            (false, true) => l.t("Zertifiziert", "Certificato"),
                            _ => l.t("Beides", "Entrambi"),
                        }
                        .into(),
                    );
                }
                let unsaved = self.invalid_km() == Some(&q.key)
                    || self.data.products.get(&q.key)
                        != self.base.as_ref().and_then(|b| b.products.get(&q.key));
                v.push(
                    if unsaved {
                        l.t("Entwurf", "Bozza")
                    } else {
                        q.outcome().label(l)
                    }
                    .into(),
                );
                v
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(ui, r, "nature-products", &cols, &rows, None) {
            self.focus(Some(positions[i].key.clone()));
        }
    }
    fn score(&mut self, ui: &mut Ui, l: Lang, b: &Summary) -> Option<Action> {
        heading(
            ui,
            l.t(
                "Nature-Punkte über 100 Jahre",
                "Punteggio Nature su 100 anni",
            ),
        );
        let points = |key| opt(l, b.score(key), 2, "P");
        pair(ui, l.t("Vor Bonus", "Prima dei bonus"), points("L34"));
        pair(
            ui,
            l.t("Ökologische Zertifizierung", "Certificazione ecologica"),
            points("K43"),
        );
        pair(
            ui,
            l.t("Regionale Herkunft", "Provenienza regionale"),
            points("K47"),
        );
        pair(
            ui,
            l.t(
                "Angerechnet · maximal 100 Punkte",
                "Applicati · massimo 100 punti",
            ),
            points("K49"),
        );
        pair(
            ui,
            l.t(
                "Endwert ICC · Grenze 250 Punkte",
                "ICC finale · limite 250 punti",
            ),
            points("L53"),
        );
        note(ui,l.t("ProCasaClima 1.3.7 streicht beim Lebenszyklus die Nachkommastellen vor und nach dem Bonus.","Nel ciclo di vita ProCasaClima 1.3.7 elimina i decimali prima e dopo il bonus."),false);
        if !b.reconciled || !b.unmapped.is_empty() || !b.unused.is_empty() {
            note(ui,l.t("Punktesumme oder Zuordnung prüfen. Ein Eintrag hinter dem Kontrollkästchen aktiviert den Bonus nicht.","Verificare punteggio e assegnazioni. Una voce sotto la casella non attiva il bonus."),true);
            for k in b.unmapped.iter().chain(&b.unused) {
                text(ui, k);
            }
        }
        if b.capped {
            note(
                ui,
                l.t(
                    "Der Bonus ist auf 100 Punkte begrenzt.",
                    "Bonus limitato a 100 punti.",
                ),
                false,
            );
        }
        let (done, total) = b.evidence();
        if b.pending() > 0 {
            note(
                ui,
                &format!(
                    "{} {}   ·   {} {done} / {total}. {}",
                    l.t("Produkte in Prüfung", "Prodotti da verificare"),
                    b.pending(),
                    l.t("Belege", "Allegati"),
                    l.t("Die Punkte sind vorläufig.", "I punti sono provvisori.")
                ),
                true,
            );
        }
        heading(ui, l.t("Produkte mit Bonus", "Prodotti con bonus"));
        pair(
            ui,
            l.t("Zertifiziert", "Certificati"),
            b.certificates().to_string(),
        );
        pair(ui, l.t("Regional", "Regionali"), b.regional().to_string());
        if let Some(t) = &b.tally {
            heading(
                ui,
                l.t(
                    "Kontrolle über die Hüllfläche",
                    "Verifica sulla superficie dell’involucro",
                ),
            );
            pair(
                ui,
                l.t("Hülle", "Involucro"),
                opt(l, Some(t.envelope), 4, "m²"),
            );
            for (name, q) in [
                (l.t("Zertifiziert", "Certificati"), &t.certified),
                (l.t("Regional", "Regionali"), &t.regional),
            ] {
                pair(
                    ui,
                    name,
                    format!(
                        "{} {}   ·   {}",
                        q.count,
                        l.t("Einsätze", "utilizzi"),
                        opt(l, Some(q.area), 4, "m²")
                    ),
                );
            }
            if !t.equal {
                note(
                    ui,
                    l.t(
                        "Anzahl, Fläche oder Punkte weichen vom Blatt Nature ab.",
                        "Numero, superficie o punti diversi dal foglio Nature.",
                    ),
                    true,
                );
            } else {
                pair(
                    ui,
                    l.t("Bestätigte Summe", "Somma verificata"),
                    opt(l, Some(t.total), 2, "P"),
                );
            }
            if t.secondary() > 0 {
                note(ui, pm::issue("secondary", l), false);
            }
        } else if b.applied() > 0 {
            note(
                ui,
                l.t(
                    "Für den Flächenabgleich die Modellzuordnung prüfen.",
                    "Verificare le assegnazioni del modello per il confronto delle aree.",
                ),
                true,
            );
        }
        if row(
            ui,
            "nature-claims",
            "Layers",
            l.t("Bonusangaben prüfen", "Verifica dati bonus"),
        ) {
            self.tab = 1;
            self.only_claims = b.applied() > 0;
            self.query.clear();
        }
        if row(
            ui,
            "nature-proof",
            "ClipboardList",
            l.t("Produktbelege zuordnen", "Associa allegati ai prodotti"),
        ) {
            self.tab = 3;
        }
        if row(
            ui,
            "nature-materials",
            "Table2",
            l.t("Mengen und Indikatoren", "Quantità e indicatori"),
        ) {
            return Some(Action::Amounts);
        }
        None
    }
}
