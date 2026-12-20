//! Global costs and the dated replacement ledger of the active variant.
use super::*;
use crate::study::Study;
use egui::{Align2, Sense, Stroke, pos2, vec2};
use kh::economics::{self as cost, Balance, COST, ECON};
mod calendar;
mod comparison;
mod details;
#[derive(Default)]
pub(super) struct View {
    tab: usize,
    year: Option<u32>,
    month: usize,
    other: Option<usize>,
    line: usize,
    message: String,
}
pub(super) enum Action {
    Edit(usize, u32),
    Apply(Settings),
    Overview,
}
fn money(l: Lang, q: Option<f64>) -> String {
    let Some(value) = q else {
        return "–".to_owned();
    };
    let raw = l.num(if value.abs() < 0.005 { 0. } else { value.abs() }, 2);
    let at = raw.find([',', '.']).unwrap_or(raw.len());
    let mut out = if value <= -0.005 {
        String::from("−")
    } else {
        String::new()
    };
    for (i, c) in raw.char_indices() {
        if i > 0 && i < at && (at - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    out.push_str(" €");
    out
}
fn rate(l: Lang, q: Option<f64>) -> String {
    opt(l, q.map(|v| v * 100.), 3, "%")
}
fn emphasized(ui: &mut Ui, name: &str, val: &str) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 36.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 5., MINT);
    let cut = (w - p.layout_no_wrap(val.into(), bold(14.), PET).size().x - 25.).max(w * 0.35);
    fit(
        p,
        boxat(r.left() + 9., r.top(), cut - 10., r.height()),
        name,
        bold(13.),
        INK,
    );
    let p = p.with_clip_rect(p.clip_rect().intersect(boxat(
        r.left() + cut,
        r.top(),
        w - cut,
        r.height(),
    )));
    right(&p, r.right() - 9., r.center().y, val, bold(14.), PET);
}
impl View {
    pub(super) fn comparing(&self) -> bool {
        self.tab == 5
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        r: Rect,
        study: &Study,
        run: &Run,
        overview: &overview::Overview,
        pending: bool,
    ) -> Option<Action> {
        let b = run.result.review.economics.as_ref()?;
        let variant = &study.case().name;
        let mut u = sub(ui, r, "cost-page");
        let labels = [
            l.t("Bilanz", "Bilancio"),
            l.t("Investition", "Investimenti"),
            l.t("Betrieb", "Esercizio"),
            l.t("Ersatz", "Sostituzioni"),
            l.t("Strom", "Elettricità"),
            l.t("Varianten", "Varianti"),
            l.t("Prüfung", "Verifica"),
            l.t("Stände", "Storico"),
        ];
        let (title, _) = u.allocate_exact_size(vec2(r.width(), 34.), Sense::hover());
        let edit = boxat(title.right() - 130., title.top(), 130., 32.);
        let years = b
            .years
            .map(|n| format!("{n} {}", l.t("Jahre", "anni")))
            .unwrap_or_default();
        fit(
            u.painter(),
            boxat(title.left(), title.top(), title.width() - 136., 34.),
            &format!("{variant}   ·   {years}   ·   {}", money(l, b.total)),
            bold(15.),
            INK,
        );
        if btn(
            &mut u,
            edit,
            "cost-form",
            l.t("Bearbeiten", "Modifica"),
            "Pencil",
            false,
        ) {
            return Some(Action::Edit(
                match self.tab {
                    1 => 1,
                    2 => 2,
                    7 => 3,
                    _ => 0,
                },
                0,
            ));
        }
        u.spacing_mut().interact_size.y = 30.;
        if r.width() < 764. {
            ComboBox::from_id_salt("cost-select")
                .width(r.width() - 12.)
                .selected_text(labels[self.tab])
                .show_ui(&mut u, |ui| {
                    for (i, k) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.tab, i, *k);
                    }
                });
        } else {
            chip(&mut u, &labels, &mut self.tab, "cost-tabs");
        }
        u.add_space(6.);
        ScrollArea::vertical().id_salt(("cost-scroll",variant,self.tab)).auto_shrink([false,false]).show(&mut u,|ui|{
 ui.set_min_width(ui.available_width());
 if !b.complete() && self.tab!=6 {
 let msg=if b.items.is_empty() && b.running.is_empty(){
 l.t("Investitionen und Betriebskosten fehlen. Der angezeigte Betrag ist eine Teilsumme.","Mancano investimenti e costi di esercizio. L’importo è parziale.")
 }else{l.t("Kosten sind unvollständig. Offene Positionen unter Prüfung ansehen.","Costi incompleti. Consultare le voci aperte in Verifica.")};
 note(ui,msg,true);
 }
 match self.tab{
 0=>return self.balance(ui,l,b),
 1|2=>return self.items(ui,l,b),
 3=>self.calendar(ui,l,b),
 4=>self.electricity(ui,l,b),
 5=>return self.cases(ui,l,b,study,overview),
 7=>return self.history(ui,l,b,study,pending),
 _=>return self.checks(ui,l,b),
 }
 None
 }).inner
    }
    fn balance(&mut self, ui: &mut Ui, l: Lang, b: &Balance) -> Option<Action> {
        heading(ui, l.t("Eigentümer", "Proprietario"));
        pair(
            ui,
            l.t("Erstinvestition", "Investimento iniziale"),
            money(l, b.initial),
        );
        pair(
            ui,
            l.t("Ersatzkäufe", "Sostituzioni"),
            money(l, b.replacements),
        );
        pair(
            ui,
            l.t("Restwert am Ende", "Valore residuo finale"),
            money(l, b.residual),
        );
        emphasized(
            ui,
            l.t("Barwert Eigentümer", "Valore attuale proprietario"),
            &money(l, b.owner),
        );
        ui.add_space(6.);
        heading(ui, l.t("Nutzer", "Occupante"));
        pair(
            ui,
            l.t("Betrieb und Wartung", "Esercizio e manutenzione"),
            money(l, b.operation),
        );
        pair(ui, l.t("Energie", "Energia"), money(l, b.energy));
        pair(
            ui,
            l.t("Vergütung und Förderung", "Ricavi e incentivi"),
            money(l, b.credits),
        );
        emphasized(
            ui,
            l.t("Barwert Nutzer", "Valore attuale occupante"),
            &money(l, b.user),
        );
        ui.add_space(7.);
        emphasized(ui, l.t("Gesamtkosten", "Costi globali"), &money(l, b.total));
        pair(
            ui,
            l.t("Je m² Nettogrundfläche", "Per m² di superficie netta"),
            opt(l, b.specific, 2, "€/m²"),
        );
        pair(
            ui,
            l.t("Gleichwertige Jahresrate", "Annualità equivalente"),
            opt(l, b.annuity, 2, "€/a"),
        );
        pair(ui, l.t("Realzins", "Tasso reale"), rate(l, b.real_rate));
        text(ui,l.t("Beträge als Barwert im Ausgangsjahr. Die Jahresrate verteilt den Barwert auf gleich hohe Zahlungen zum Jahresende.","Valori attuali all’anno iniziale. L’annualità ripartisce il valore attuale in rate costanti a fine anno."));
        if row(
            ui,
            "cost-overview",
            "Table2",
            l.t("Wirtschaftlichkeit öffnen", "Apri analisi economica"),
        ) {
            return Some(Action::Overview);
        }
        heading(
            ui,
            l.t(
                "Zinsen und Preisentwicklung",
                "Tassi e variazioni dei prezzi",
            ),
        );
        for (r, a, t) in [
            (21, "Inflation", "Inflazione"),
            (22, "Marktzins", "Tasso di mercato"),
            (26, "Produkte", "Prodotti"),
            (27, "Arbeit", "Manodopera"),
            (28, "Fossile Energie", "Energia fossile"),
            (29, "Biomasse", "Biomassa"),
            (30, "Strom", "Elettricità"),
            (31, "Wartung", "Manutenzione"),
            (32, "Sonstige Kosten", "Altri costi"),
        ] {
            pair(ui, l.t(a, t), rate(l, b.parameter(r)));
        }
        heading(ui, l.t("Energiepreise", "Prezzi dell’energia"));
        for (id, a, t) in [
            (3, "Fernwärme", "Teleriscaldamento"),
            (4, "Heizöl extraleicht", "Olio extra leggero"),
            (5, "Heizöl leicht", "Olio leggero"),
            (6, "Flüssiggas", "GPL"),
            (7, "Rapsöl", "Olio di colza"),
            (8, "Erdgas", "Gas naturale"),
            (9, "Hackschnitzel", "Cippato"),
            (10, "Stückholz und Briketts", "Legna e bricchette"),
            (11, "Pellets", "Pellet"),
            (12, "Strom", "Elettricità"),
        ] {
            let source = if b.num(ECON, &format!("D{id}")).is_some() {
                l.t("Eingabe", "Inserito")
            } else {
                l.t("Vorlage", "Modello")
            };
            pair(
                ui,
                &format!("{} · {source}", l.t(a, t)),
                opt(l, b.parameter(id), 4, "€/kWh"),
            );
        }
        None
    }
}
