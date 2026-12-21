//! Quantities, product references and reconciliation with Nature.
use super::*;
use egui::{Sense, vec2};
use kh::{
    environment::Part,
    materials::{Balance, Entry, Impact},
};
mod contributions;
mod details;

#[derive(Default)]
pub(super) struct View {
    tab: usize,
    key: String,
    filter: String,
    incomplete: bool,
    detail: Option<usize>,
    product: Option<String>,
    indicator: usize,
}
pub(super) enum Action {
    Proof(String),
    Input(String),
    Products,
    Overview,
}
impl View {
    pub(super) fn page(&mut self, ui: &mut Ui, mut r: Rect, l: Lang, run: &Run) -> Option<Action> {
        let Some(b) = run.result.review.materials.as_ref() else {
            empty(
                ui,
                r,
                "Layers",
                l.t("Ökobilanz fehlt", "Bilancio mancante"),
                l.t("Bitte neu rechnen.", "Ricalcolare."),
            );
            return None;
        };
        let key = &run.result.model_sha256;
        if self.key != *key {
            self.key = key.clone();
            self.detail = None;
            self.incomplete = false;
            self.product = None;
            self.filter.clear();
        }
        let mut u = sub(ui, r, "environment-detail");
        let labels = [
            l.t("Bilanz", "Bilancio"),
            l.t("Flächen", "Superfici"),
            l.t("Mengen", "Quantità"),
            l.t("Austausch", "Sostituzioni"),
            l.t("Prüfung", "Verifica"),
            l.t("Beiträge", "Contributi"),
        ];
        let before = self.tab;
        u.spacing_mut().interact_size.y = 34.;
        if r.width() < 610. {
            ComboBox::from_id_salt("balance-choose")
                .width(r.width() - 14.)
                .selected_text(labels[self.tab])
                .show_ui(&mut u, |ui| {
                    for (i, label) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.tab, i, *label);
                    }
                });
        } else {
            chip(&mut u, &labels, &mut self.tab, "balance-tabs");
        }
        if before != self.tab {
            self.detail = None;
            self.product = None;
        }
        r.min.y += 46.;
        if self.tab == 2 && self.detail.is_none() {
            self.items(ui, r, l, b);
            return None;
        }
        panel(ui.painter(), r);
        let mut inner = sub(ui, r.shrink(14.), "environment-detail-panel");
        ScrollArea::vertical().id_salt(("balance-scroll",key,self.tab,self.detail,&self.product,self.indicator)).auto_shrink([false,false]).show(&mut inner,|ui|{
            ui.set_min_width(ui.available_width());
            if let Some(i)=self.detail && let Some(entry)=b.entries.get(i){
                return self.detail(ui,l,entry)
            }
            if !b.problems.is_empty(){
                for msg in &b.problems{
                    if msg=="manual-envelope"{
                        note(ui,l.t("Die Hülle ist manuell erfasst. Die unabhängige Mengenrechnung benötigt zugeordnete Modellbauteile.","L’involucro è inserito manualmente. Il computo indipendente richiede elementi del modello assegnati."),true);
                    }else{
                        note(ui,&format!("{} · {msg}",l.t("Zuordnung prüfen","Verificare assegnazione")),true);
                    }
                }
            }
            match self.tab{
                1=>self.surfaces(ui,l,b),
                3=>self.cycles(ui,l,b),
                4=>self.checks(ui,l,b),
                5=>self.contributions(ui,l,b,run.result.review.products.as_ref()),
                _=>return self.summary(ui,l,b,&run.result.variant,run.result.review.products.is_some()),
            }
            None
        }).inner
    }
    fn summary(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
        variant: &str,
        with_icc: bool,
    ) -> Option<Action> {
        let missing = b.missing();
        let count = b.checks.iter().filter(|q| q.equal).count();
        let title = format!(
            "{} {variant}   ·   {} {}",
            l.t("Variante", "Variante"),
            b.period,
            l.t("Jahre", "anni")
        );
        heading(ui, &title);
        if with_icc
            && b.verified()
            && row(
                ui,
                "balance-impact",
                "Layers",
                l.t("ICC nach Produkt", "ICC per prodotto"),
            )
        {
            self.tab = 5;
            self.product = None;
        }
        if !missing.is_empty() {
            note(
                ui,
                &format!(
                    "{} {}. {}",
                    l.t(
                        "Unvollständige Produktdatensätze",
                        "Schede prodotto incomplete"
                    ),
                    missing.len(),
                    l.t(
                        "Die Gesamtwerte bleiben bis zur Ergänzung offen.",
                        "I totali restano in sospeso fino al completamento."
                    )
                ),
                true,
            );
            if row(
                ui,
                "balance-open",
                "Layers",
                l.t("Fehlende Kennwerte ergänzen", "Integra indicatori mancanti"),
            ) {
                self.tab = 2;
                self.filter.clear();
                self.incomplete = true;
            }
        }
        if b.verified() {
            pair(
                ui,
                l.t("Abgleich mit Nature", "Confronto con Nature"),
                format!(
                    "{count} / {}   ·   {}",
                    b.checks.len(),
                    l.t("gleich", "uguali")
                ),
            );
        } else if missing.is_empty() {
            if row(
                ui,
                "balance-incomplete",
                "info",
                l.t("Offene Prüfungen ansehen", "Vedi verifiche aperte"),
            ) {
                self.tab = 4;
            }
        }
        pair(
            ui,
            l.t(
                "Beheizte Nettogeschossfläche",
                "Superficie netta riscaldata",
            ),
            opt(l, b.heated, 2, "m²"),
        );
        pair(
            ui,
            l.t("Thermische Hülle", "Involucro disperdente"),
            opt(l, b.envelope, 2, "m²"),
        );
        ui.add_space(7.);
        heading(
            ui,
            l.t("Treibhauspotenzial", "Potenziale di riscaldamento globale"),
        );
        let start = b.production.map(|v| v.gwp);
        let total = b.lifecycle.map(|v| v.gwp);
        let extra = total.zip(start).map(|(x, y)| x - y);
        if let (Some(a), Some(d)) = (start, extra)
            && a >= 0.
            && d >= 0.
            && a + d > 0.
        {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.), Sense::hover());
            let cut = r.width() * (a / (a + d)) as f32;
            ui.painter().rect_filled(r, 2., INK);
            if cut > 0. {
                ui.painter()
                    .rect_filled(boxat(r.left(), r.top(), cut, r.height()), 2., PET);
            }
        }
        amount(
            ui,
            l,
            l.t("Herstellung · A1–A3", "Produzione · A1–A3"),
            start,
            PET,
        );
        amount(ui, l, l.t("Ersatz", "Sostituzioni"), extra, INK);
        pair(
            ui,
            l.t("Summe über 100 Jahre", "Totale su 100 anni"),
            opt(l, total, 2, "kg CO₂e"),
        );
        pair(
            ui,
            l.t("Je m² beheizter Nettofläche", "Per m² di superficie netta"),
            opt(l, b.specific, 2, "kg CO₂e/m²"),
        );
        if b.grouped() > 0 {
            ui.add_space(5.);
            note(ui,l.t("Für den Fenstertausch gilt in 1.3.7 die Lebensdauer des Glases. Rahmen oder Randverbund haben abweichende Angaben.","Per la sostituzione delle finestre la versione 1.3.7 usa la vita del vetro. Telaio o distanziatore hanno durate diverse."),true);
            if row(
                ui,
                "balance-lives",
                "History",
                l.t(
                    "Getrennten Austausch vergleichen",
                    "Confronta le sostituzioni separate",
                ),
            ) {
                self.tab = 3;
            }
        }
        if row(
            ui,
            "balance-products",
            "Layers",
            l.t("Produktdaten bearbeiten", "Modifica dati prodotto"),
        ) {
            return Some(Action::Products);
        }
        if row(
            ui,
            "balance-returns",
            "back",
            l.t("Zurück zu Nature und DLH", "Torna a Nature e DPP"),
        ) {
            return Some(Action::Overview);
        }
        None
    }
}
fn amount(ui: &mut Ui, l: Lang, name: &str, v: Option<f64>, color: egui::Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::hover());
    let p = ui.painter();
    p.circle_filled(r.left_center() + vec2(6., 0.), 4., color);
    let value = opt(l, v, 2, "kg CO₂e");
    let cut = r.width() - p.layout_no_wrap(value.clone(), bold(13.), INK).size().x - 25.;
    fit(
        p,
        boxat(r.left() + 18., r.top(), cut.max(1.), r.height()),
        name,
        font(13.),
        INK,
    );
    right(p, r.right(), r.center().y, value, bold(13.), INK);
}
fn desc(l: Lang, q: &Entry) -> String {
    if q.name.is_empty() {
        q.part.title(l).into()
    } else {
        q.name.clone()
    }
}
fn group(ui: &mut Ui, l: Lang, value: Option<Impact>) {
    for (name, unit, v) in [
        ("GWP", "kg CO₂e", value.map(|x| x.gwp)),
        (
            l.t("GWP Prozesse", "GWP processi"),
            "kg CO₂e",
            value.map(|x| x.process),
        ),
        ("AP", "kg SO₂e", value.map(|x| x.ap)),
        ("PENRT", "MJ", value.map(|x| x.penrt)),
    ] {
        pair(ui, name, opt(l, v, 3, unit));
    }
}
