//! Production, lighting and monthly coverage on one variant.
use super::*;
use egui::{Align2, Sense, Stroke, pos2, vec2};
use kh::{
    COOL, HEAT, LIGHT,
    production::{self as plant, Balance, Pair, Status},
};
mod chart;

pub(super) struct View {
    tab: usize,
    month: usize,
    point: Option<usize>,
    climate: usize,
}
impl Default for View {
    fn default() -> Self {
        Self {
            tab: 0,
            month: 6,
            point: None,
            climate: 0,
        }
    }
}
fn num(l: Lang, q: Option<f64>, d: usize, unit: &str) -> String {
    q.map(|x| format!("{} {unit}", l.num(x, d)))
        .unwrap_or_else(|| "–".into())
}
fn kwh(l: Lang, q: Option<f64>) -> String {
    num(l, q, 2, "kWh")
}
fn comparison(ui: &mut Ui, l: Lang, rows: Vec<Pair>) {
    let w = ui.available_width();
    let compact = w < 490.;
    let draw = |ui: &mut Ui, label: &str, a: String, b: String, header: bool| {
        let height = if !header && compact { 49. } else { 30. };
        let (r, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
        let p = ui.painter();
        if header {
            p.rect_filled(r, 4, MINT);
        }
        let col = if compact {
            w * 0.49
        } else {
            (w * 0.265).min(188.)
        };
        let top = if compact && !header {
            r.top() + 21.
        } else {
            r.top()
        };
        if !(compact && header) {
            fit(
                p,
                boxat(
                    r.left() + 6.,
                    r.top(),
                    if compact { w - 10. } else { w - 2. * col - 14. },
                    if compact { 22. } else { height },
                ),
                label,
                font(13.),
                DIM,
            );
        }
        for (x, v) in [(r.right() - col, &a), (r.right(), &b)] {
            right(
                p,
                x - 8.,
                (r.bottom() + top) * 0.5,
                v,
                bold(13.),
                if header { PET } else { INK },
            );
        }
        if !header {
            line(p, r, r.bottom());
        }
    };
    draw(
        ui,
        l.t("Jahreswerte", "Valori annui"),
        l.t("Standort", "Località").into(),
        l.t("Vergleichsklima", "Clima di confronto").into(),
        true,
    );
    for (label, u, a, b) in rows {
        draw(
            ui,
            label,
            num(l, a, if u.is_empty() { 4 } else { 2 }, u),
            num(l, b, if u.is_empty() { 4 } else { 2 }, u),
            false,
        )
    }
}
impl View {
    pub(super) fn show_gap(&mut self, gap: &plant::CoolingGap) {
        self.tab = 4;
        self.climate = usize::from(gap.comparison);
        self.month = gap.first_month.unwrap_or(4);
    }

    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        r: Rect,
        run: Option<&Run>,
        variant: &str,
    ) -> Option<(&'static str, &'static str)> {
        let mut u = sub(ui, r, "production-page");
        let tabs = [
            l.t("Beleuchtung", "Illuminazione"),
            l.t("KWK", "Cogenerazione"),
            l.t("Lastkurve", "Curva di carico"),
            l.t("Kälte", "Freddo"),
            l.t("Monate", "Mesi"),
            l.t("Prüfung", "Verifica"),
        ];
        let (title, _) = u.allocate_exact_size(vec2(r.width(), 34.), Sense::hover());
        let edit = boxat(title.right() - 126., title.top(), 126., 32.);
        fit(
            u.painter(),
            boxat(
                title.left(),
                title.top(),
                title.width() - 131.,
                title.height(),
            ),
            &format!(
                "{}   ·   {variant}",
                l.t("Licht, KWK und Kälte", "Luce, cogenerazione e freddo")
            ),
            bold(15.),
            INK,
        );
        if self.tab != 5
            && btn(
                &mut u,
                edit,
                "production-form",
                l.t("Bearbeiten", "Modifica"),
                "Pencil",
                false,
            )
        {
            return Some(match self.tab {
                0 => (LIGHT, "M7"),
                1 if run
                    .and_then(|r| r.result.review.production.as_ref())
                    .is_some_and(|b| !b.heating && b.cooling == 3) =>
                {
                    (COOL, "L38")
                }
                1 | 2 => (HEAT, "L86"),
                _ => (COOL, "L38"),
            });
        }
        u.spacing_mut().interact_size.y = 30.;
        if r.width() < 678. {
            ComboBox::from_id_salt("production-tabs-compact")
                .width(r.width() - 12.)
                .selected_text(tabs[self.tab])
                .show_ui(&mut u, |ui| {
                    for (i, k) in tabs.iter().enumerate() {
                        ui.selectable_value(&mut self.tab, i, *k);
                    }
                });
        } else {
            chip(&mut u, &tabs, &mut self.tab, "production-tabs");
        }
        u.add_space(6.);
        let mut focus = None;
        ScrollArea::vertical()
            .id_salt(("production-scroll", variant, self.tab))
            .auto_shrink([false, false])
            .show(&mut u, |ui| {
                ui.set_min_width(ui.available_width());
                let Some(b) = run.and_then(|q| q.result.review.production.as_ref()) else {
                    text(
                        ui,
                        l.t(
                            "Für die Einzelwerte die Statik berechnen.",
                            "Calcolare il bilancio statico per i valori di dettaglio.",
                        ),
                    );
                    return;
                };
                if !b.verified() && self.tab != 5 {
                    note(
                        ui,
                        l.t(
                            "Einzelwerte sind offen. Betroffene Felder unter Prüfung ansehen.",
                            "Dati incompleti. Controllare i campi nella scheda Verifica.",
                        ),
                        true,
                    );
                }
                match self.tab {
                    0 => self.lighting(ui, l, b),
                    1 => self.heating(ui, l, b),
                    2 => self.duration(ui, l, b),
                    3 => self.cooling(ui, l, b),
                    4 => focus = self.months(ui, l, b),
                    _ => self.checks(ui, l, b),
                }
            });
        focus
    }
    fn lighting(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        let x = &b.lighting;
        pair(
            ui,
            l.t("Strombedarf im Jahr", "Consumo annuo"),
            num(l, x.annual, 2, "kWh/a"),
        );
        if let Some(q) = x.manual {
            note(
                ui,
                &format!(
                    "{}   {}",
                    l.t("Manueller Jahreswert in I12", "Valore annuo manuale in I12"),
                    kwh(l, Some(q))
                ),
                false,
            );
        }
        if x.suggested != Some(x.profile) {
            let msg = if x.suggested.is_some() {
                format!(
                    "{}   {}",
                    l.t(
                        "Abweichende Nutzung. Vorschlag für die Beleuchtung",
                        "Destinazione differente. Profilo suggerito"
                    ),
                    x.proposal(l)
                )
            } else {
                l.t(
                    "Für diese Nutzung das Lichtprofil fachlich zuordnen.",
                    "Per questa destinazione verificare la scelta del profilo.",
                )
                .to_owned()
            };
            note(ui, &msg, true)
        }
        pair(ui, l.t("Nutzungsprofil", "Profilo d’uso"), x.name(l));
        pair(ui, l.t("Steuerung", "Controllo"), x.control(l));
        pair(ui, l.t("Leuchten", "Lampade"), x.lamps(l));
        heading(
            ui,
            l.t(
                "Strom in der Monatsbilanz",
                "Elettricità nel bilancio mensile",
            ),
        );
        chart::bars(ui, l, &mut self.month, |i| {
            [b.monthly(false, i, "QS"), None, None]
        });
        pair(
            ui,
            &format!(
                "{} {:02}",
                l.t("Standard im Monat", "Standard del mese"),
                self.month + 1
            ),
            kwh(l, x.monthly(self.month)),
        );
        pair(
            ui,
            l.t("Ansatz im gewählten Monat", "Valore del mese scelto"),
            kwh(l, b.monthly(false, self.month, "QS")),
        );
        if x.manual.is_some() {
            text(ui,l.t("Das Diagramm zeigt die Aufteilung des Jahreswerts aus der Monatsbilanz. Der Standardwert LENI bleibt zum Vergleich sichtbar.","Il grafico riporta il dato annuo ripartito nel bilancio mensile. Il LENI standard rimane visibile per confronto."));
        }
        heading(ui, l.t("Vergleich der Jahreswerte", "Confronto annuo"));
        for (label, u, q) in x.rows(l) {
            pair(ui, label, num(l, q, 3, u))
        }
        pair(
            ui,
            l.t("Energieträgerblatt", "Vettori energetici"),
            num(l, x.carrier, 3, "kWh/a"),
        );
        text(
            ui,
            "ProCasaClima 1.3.7   ·   Beleu-Illumin   ·   M7 / M8 / M11 / I12 / J12 / N13",
        );
    }
    fn heating(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        if !b.active() {
            text(
                ui,
                l.t(
                    "Keine Kraft-Wärme-Kopplung angesetzt.",
                    "Nessun cogeneratore attivo.",
                ),
            );
            return;
        }
        comparison(
            ui,
            l,
            vec![(
                l.t("Erzeugter KWK-Strom", "Elettricità da cogenerazione"),
                "kWh/a",
                b.electricity('I'),
                b.electricity('J'),
            )],
        );
        if b.heating {
            heading(ui, l.t("Heizung und Warmwasser", "Riscaldamento e ACS"));
            pair(
                ui,
                l.t("Elektrische Leistung", "Potenza elettrica"),
                num(l, b.num(HEAT, "J88"), 3, "kW"),
            );
            pair(
                ui,
                l.t("Thermische Leistung", "Potenza termica"),
                num(l, b.point('C', 7), 3, "kW"),
            );
            self.efficiency(ui, l, b, true);
            comparison(ui, l, b.heat_rows(l));
            text(ui,l.t("Für den Deckungsanteil zählt die Summe der gelieferten Wärme für Heizung und Warmwasser. Im Vergleichsklima kann sie von der separat berechneten Lastkurve abweichen.","Per la copertura si somma il calore fornito per riscaldamento e ACS. Nel clima di confronto il totale può essere diverso dalla curva di carico separata."));
        }
        if b.cooling == 3 {
            heading(
                ui,
                l.t("Absorptionskälte", "Refrigerazione ad assorbimento"),
            );
            self.efficiency(ui, l, b, false);
            comparison(ui, l, b.cool_rows(l));
            if !b.heating {
                text(
                    ui,
                    l.t(
                        "Die Wirkungsgrade für die Kälteerzeugung unter Kälte bearbeiten.",
                        "Modificare i rendimenti per il raffrescamento nella scheda Freddo.",
                    ),
                );
            }
        }
    }
    fn efficiency(&self, ui: &mut Ui, l: Lang, b: &Balance, heat: bool) {
        let (el, th) = if heat {
            (b.num(HEAT, "J89"), b.num(HEAT, "J90"))
        } else {
            (
                b.num(COOL, "J62").map(|v| v * 100.),
                b.num(COOL, "J63").map(|v| v * 100.),
            )
        };
        for (k, v) in [
            (l.t("Elektrischer Wirkungsgrad", "Rendimento elettrico"), el),
            (l.t("Thermischer Wirkungsgrad", "Rendimento termico"), th),
            (
                l.t("Gesamtwirkungsgrad", "Rendimento complessivo"),
                el.zip(th).map(|(x, y)| x + y),
            ),
        ] {
            pair(ui, k, num(l, v, 2, "%"))
        }
    }
    fn duration(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        if !b.heating {
            text(
                ui,
                l.t(
                    "Die Lastkurve gehört zum BHKW für Heizung und Warmwasser.",
                    "La curva riguarda il cogeneratore per riscaldamento e ACS.",
                ),
            );
            return;
        }
        chip(
            ui,
            &[
                l.t("Standort", "Località"),
                l.t("Vergleichsklima", "Clima di confronto"),
            ],
            &mut self.climate,
            "curve-side",
        );
        let comp = self.climate == 1;
        let [x, y, z, t, f] = if comp {
            ['L', 'O', 'P', 'Q', 'N']
        } else {
            ['D', 'G', 'H', 'J', 'F']
        };
        heading(
            ui,
            l.t("Geordnete Wärmeleistung", "Curva di durata termica"),
        );
        chart::lines(ui, l, b, [x, y, z], &mut self.point);
        text(ui,l.t("Dunkel ist die Gebäudelast, türkis die KWK-Leistung. Einen der 49 Abschnitte im Diagramm wählen.","Carico in blu e potenza del cogeneratore in turchese. Selezionare uno dei 49 intervalli."));
        let r = self.point.unwrap_or(35);
        pair(
            ui,
            l.t("Abschnitt", "Intervallo"),
            format!("{} / 49   ·   BHKW {r}", r - 13),
        );
        for (tag, c, unit) in [
            (
                l.t("Stunden der Lastkurve", "Ore della curva di durata"),
                y,
                "h",
            ),
            (l.t("Gebäudelast", "Carico termico"), x, "kW"),
            (l.t("KWK-Leistung", "Potenza cogeneratore"), z, "kW"),
            (
                l.t("Wärmebedarf im Abschnitt", "Fabbisogno del tratto"),
                f,
                "kWh",
            ),
            (
                l.t("KWK-Wärme im Abschnitt", "Calore prodotto nel tratto"),
                t,
                "kWh",
            ),
        ] {
            pair(ui, tag, num(l, b.point(c, r), 3, unit));
        }
        pair(
            ui,
            l.t("KWK-Wärme im Jahr laut Kurve", "Calore annuo da curva"),
            kwh(l, b.point(t, 63)),
        );
    }
    fn cooling(&self, ui: &mut Ui, l: Lang, b: &Balance) {
        heading(ui, b.cooling_title(l));
        if b.cooling == 0 {
            return;
        }
        if b.unmet() {
            note(ui,l.t("Ein Teil des Kältebedarfs bleibt ungedeckt. Unter Monate die Leistung der Kältemaschinen prüfen.","Parte del fabbisogno resta scoperta. Verificare le potenze nella scheda Mesi."),true);
        }
        for (mode, addr) in [(3, "J58"), (4, "J78"), (5, "J93")] {
            if mode == b.cooling {
                pair(
                    ui,
                    l.t("Vorgegebener Anteil", "Quota impostata"),
                    num(l, b.num(COOL, addr).map(|x| x * 100.), 2, "%"),
                );
            }
        }
        if b.cooling == 3 {
            self.efficiency(ui, l, b, false);
        }
        comparison(ui, l, b.cool_rows(l));
        if b.cooling == 4 {
            pair(
                ui,
                l.t("Solarwärme für Kälte", "Calore solare per il freddo"),
                kwh(l, b.period(false, 12).thermal),
            );
        }
        text(
            ui,
            "ProCasaClima 1.3.7   ·   Kühlanlagen - Raffrescamento   ·   L38",
        );
    }
    fn months(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
    ) -> Option<(&'static str, &'static str)> {
        if !b.has_months() {
            text(ui, b.cooling_title(l));
            return None;
        }
        chip(
            ui,
            &[
                l.t("Standort", "Località"),
                l.t("Vergleichsklima", "Clima di confronto"),
            ],
            &mut self.climate,
            "cold-side",
        );
        let side = self.climate == 1;
        heading(ui, b.cooling_title(l));
        chart::bars(ui, l, &mut self.month, |i| {
            if !plant::summer((i + 1) as u8) {
                return [None; 3];
            }
            let v = b.period(side, i);
            [v.produced, v.backup, v.unmet]
        });
        text(ui,l.t("Türkis zeigt die Hauptanlage, Blau die Zusatzanlage und Orange den ungedeckten Bedarf. Monat im Diagramm wählen.","Turchese per l’impianto principale, blu per l’integrazione e arancio per la quota scoperta. Selezionare un mese."));
        heading(
            ui,
            &format!("{} {:02}", l.t("Monat", "Mese"), self.month + 1),
        );
        if !plant::summer((self.month + 1) as u8) {
            note(ui,l.t("Außerhalb Mai bis September. Die folgenden Rechenwerte zählen nicht zur Jahreskälte.","Fuori da maggio a settembre. Questi dati di calcolo sono esclusi dal totale annuo."),false);
        }
        if let Some(cap) = b.capacity(side, self.month) {
            let r = cap.row;
            let source = format!("N{r} · {}{r} · {}{r}", cap.factor_column, cap.limit_column);
            heading(ui, &cap.monthly_totals(l));
            text(
                ui,
                &format!(
                    "{} · {}",
                    l.t("Obergrenze Hauptanlage", "Limite impianto principale"),
                    cap.formula(l)
                ),
            );
            if let Some(trial) = cap.trial(l) {
                heading(ui, &trial);
            }
            text(ui, cap.explanation(l));
            pair(ui, l.t("Monatsblatt", "Foglio mensile"), source);
            if cap.cell == "J42"
                && action(
                    ui,
                    "kh-cooling-electrical",
                    l.t(
                        "Elektrische Leistung J42 prüfen",
                        "Verifica la potenza elettrica J42",
                    ),
                    "Pencil",
                    false,
                )
            {
                return Some((COOL, "J42"));
            }
            ui.separator();
        }
        let labels = [
            l.t("Kältebedarf", "Fabbisogno di freddo"),
            l.t("Hauptanlage", "Impianto principale"),
            l.t("Zusatzanlage", "Integrazione"),
            l.t("Ungedeckte Kälte", "Freddo non coperto"),
            l.t("Erzeugter KWK-Strom", "Elettricità da cogenerazione"),
            l.t("Energiebedarf Hauptanlage", "Energia impianto principale"),
            l.t("Energiebedarf Zusatzanlage", "Energia integrazione"),
            l.t("Wärme am Absorber", "Calore all’assorbitore"),
        ];
        for (k, q) in labels.into_iter().zip(b.period(side, self.month).values()) {
            if q.is_some() {
                pair(ui, k, kwh(l, q))
            }
        }
        pair(
            ui,
            l.t("Im Jahr ungedeckt", "Quota annua non coperta"),
            kwh(l, b.period(side, 12).unmet),
        );
        None
    }
    fn checks(&self, ui: &mut Ui, l: Lang, b: &Balance) {
        let list = |ok| {
            b.checks
                .iter()
                .filter(move |c| (c.status == Status::Ok) == ok)
        };
        if b.missing.is_empty() && list(false).count() == 0 {
            note(
                ui,
                l.t(
                    "Alle geprüften Summen stimmen mit den Einzelwerten überein.",
                    "Tutti i totali verificati corrispondono alle singole voci.",
                ),
                false,
            );
        }
        for k in &b.missing {
            pair(ui, k, l.t("Fehlt", "Mancante"))
        }
        for c in list(false).chain(list(true)) {
            pair(ui, &c.label(l), c.status.label(l));
            if c.status != Status::Ok {
                let a = num(l, c.observed, 4, "");
                let v = num(l, c.expected, 4, "");
                text(
                    ui,
                    &format!(
                        "{}    {a}   /   {v}",
                        l.t("Wert und Vergleich", "Valore e confronto")
                    ),
                );
            }
        }
    }
}
