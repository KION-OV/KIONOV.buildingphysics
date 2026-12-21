//! Contribution of each product revision and each material position.
use super::*;
use kh::materials::{Contributions, ICC_OFFSET, ProductImpact};
use kh::review::products::Summary;

#[derive(Clone, Copy)]
struct Indicator(usize);
impl Indicator {
    fn unit(self, l: Lang) -> &'static str {
        match self.0 {
            1 => "kg CO₂e",
            2 => "kg SO₂e",
            3 => "MJ",
            _ => l.t("Punkte", "punti"),
        }
    }
    fn value(self, impact: Impact, net: f64) -> f64 {
        match self.0 {
            1 => impact.gwp,
            2 => impact.ap,
            3 => impact.penrt,
            _ => impact.contribution(net).expect("checked contribution"),
        }
    }
    fn number(self, l: Lang, v: f64) -> String {
        l.num(v, if self.0 == 2 { 3 } else { 2 })
    }
}

impl View {
    pub(super) fn contributions(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
        products: Option<&Summary>,
    ) {
        let Some(s) = b.contributions(products) else {
            heading(ui, l.t("Beiträge zum ICC", "Contributi all’ICC"));
            if products.is_none() {
                note(
                    ui,
                    l.t(
                        "Für die Punkte je Produkt wird eine Berechnung mit Nature benötigt.",
                        "Per i punti per prodotto serve un calcolo con Nature.",
                    ),
                    true,
                );
            } else if !b.verified() {
                note(ui,l.t("Zuerst die Mengen, Nutzungsdauern und den Abgleich der Umweltwerte vervollständigen.","Completare prima quantità, vite utili e confronto degli indicatori ambientali."),true);
                if row(
                    ui,
                    "contributions-check",
                    "Layers",
                    l.t("Prüfung öffnen", "Apri verifica"),
                ) {
                    self.tab = 4;
                }
            } else {
                note(ui,l.t("Die Punkte aus der Mengenrechnung stimmen noch nicht mit allen Nature-Feldern überein. Nettofläche und Produktbonus prüfen.","I punti del computo non corrispondono ancora a tutte le celle Nature. Verificare superficie netta e bonus dei prodotti."),true);
            }
            return;
        };
        let product = self
            .product
            .as_ref()
            .and_then(|code| s.groups.iter().find(|g| g.product == *code));
        if let Some(g) = product {
            if row(
                ui,
                "icc-back",
                "back",
                l.t("Alle Produkte", "Tutti i prodotti"),
            ) || ui.input(|a| a.key_pressed(egui::Key::Escape))
            {
                self.product = None;
                return;
            }
            heading(
                ui,
                &format!(
                    "{}   ·   {} {}",
                    g.product,
                    g.members.len(),
                    if g.members.len() == 1 {
                        l.t("Position", "voce")
                    } else {
                        l.t("Positionen", "voci")
                    }
                ),
            );
        } else {
            heading(ui, &s.title(l));
            text(ui,l.t("100 Jahre · Je Produkt ist die größte Position genannt. Produktnachweise getrennt prüfen.","100 anni · Per prodotto è indicata la voce di maggior peso. Verificare a parte i documenti dei prodotti."));
        }
        chip(
            ui,
            &["ICC", "GWP", "AP", "PENRT"],
            &mut self.indicator,
            "icc-indicator",
        );
        let metric = Indicator(self.indicator);
        if let Some(g) = product {
            self.member_list(ui, l, b, &s, g, metric);
        } else {
            self.product_list(ui, l, b, &s, metric);
        }
    }
    fn product_list(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
        s: &Contributions,
        metric: Indicator,
    ) {
        let mut order = s
            .groups
            .iter()
            .map(|g| (g, metric.value(g.lifecycle, s.net)))
            .collect::<Vec<_>>();
        order.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.product.cmp(&b.product)));
        let scale = Scale::new(order.iter().map(|(_, v)| *v));
        let total = order.iter().map(|(_, v)| v).sum::<f64>();
        pair(
            ui,
            l.t("Beiträge gesamt", "Totale contributi"),
            format!("{} {}", metric.number(l, total), metric.unit(l)),
        );
        if metric.0 == 0 {
            text(
                ui,
                &format!(
                    "{} {}   ·   L34  {}   ·   Bonus  {}",
                    l.t("Konstanten", "Costanti"),
                    l.num(ICC_OFFSET, 0),
                    l.num(s.before_bonus, 0),
                    l.num(s.bonus, 2)
                ),
            );
        }
        ui.add_space(5.);
        for (i, (g, v)) in order.into_iter().enumerate() {
            let main = g.members.iter().map(|&i| &b.entries[i]).max_by(|a, b| {
                let get = |e: &Entry| metric.value(e.lifecycle.unwrap(), s.net).abs();
                get(a).total_cmp(&get(b))
            });
            let note = main.map(|e| desc(l, e)).unwrap_or_default();
            if scale.bar(ui, i, &g.product, &note, &metric.number(l, v), v) {
                self.product = Some(g.product.clone());
            }
        }
        if metric.0 == 0 {
            ui.add_space(6.);
            heading(ui, l.t("Rechenweg", "Calcolo"));
            pair(
                ui,
                l.t("Beheizte Nettofläche", "Superficie netta riscaldata"),
                opt(l, Some(s.net), 2, "m²"),
            );
            for (name, v) in ["L26 · PENRT", "L28 · GWP", "L30 · AP"]
                .into_iter()
                .zip(s.indices)
            {
                pair(ui, name, l.num(v, 4));
            }
            pair(
                ui,
                l.t("Mittelwert", "Media"),
                l.num(s.gross + ICC_OFFSET, 4),
            );
            pair(ui, "L34", l.num(s.before_bonus, 0));
            pair(ui, "K49 · Bonus", l.num(s.bonus, 4));
            pair(ui, "L53 · ICC", l.num(s.icc, 0));
            text(ui,l.t("Die Rechnung kürzt die Nachkommastellen am Mittelwert und nach dem Bonus. Die Konstanten und der Bonus gelten einmal für das Gebäude.","Il calcolo tronca prima la media, poi la somma con il bonus. Le costanti e il bonus si applicano una volta all’edificio."));
        }
    }
    fn member_list(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        b: &Balance,
        s: &Contributions,
        g: &ProductImpact,
        metric: Indicator,
    ) {
        let first = metric.value(g.production, s.net);
        let all = metric.value(g.lifecycle, s.net);
        for (label, v) in [
            (l.t("Herstellung · A1–A3", "Produzione · A1–A3"), first),
            (l.t("Ersatz", "Sostituzioni"), all - first),
            (l.t("100 Jahre", "100 anni"), all),
        ] {
            pair(
                ui,
                label,
                format!("{} {}", metric.number(l, v), metric.unit(l)),
            );
        }
        let mut entries = g
            .members
            .iter()
            .map(|&i| (i, metric.value(b.entries[i].lifecycle.unwrap(), s.net)))
            .collect::<Vec<_>>();
        entries.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
        let scale = Scale::new(entries.iter().map(|(_, x)| *x));
        ui.add_space(6.);
        for (i, v) in entries {
            let e = &b.entries[i];
            if scale.bar(
                ui,
                i,
                &desc(l, e),
                &format!(
                    "{}  ·  {}",
                    e.location,
                    opt(l, Some(e.quantity), 2, &e.unit)
                ),
                &metric.number(l, v),
                v,
            ) {
                self.detail = Some(i);
            }
        }
    }
}

// One scale for all visible rows. Credits extend left of the common zero.
struct Scale {
    left: f64,
    right: f64,
}
impl Scale {
    fn new(values: impl Iterator<Item = f64>) -> Self {
        values.fold(
            Self {
                left: 0.,
                right: 0.,
            },
            |mut limits, x| {
                limits.left = limits.left.min(x);
                limits.right = limits.right.max(x);
                limits
            },
        )
    }
    fn bar(
        &self,
        ui: &mut Ui,
        key: usize,
        title: &str,
        subtitle: &str,
        amount: &str,
        v: f64,
    ) -> bool {
        let w = ui.available_width();
        let value_width = ui
            .painter()
            .layout_no_wrap(amount.into(), bold(13.), INK)
            .size()
            .x;
        let tight = w < ui
            .painter()
            .layout_no_wrap(title.into(), bold(13.), INK)
            .size()
            .x
            + value_width
            + 55.;
        let (r, _) = ui.allocate_exact_size(vec2(w, if tight { 72. } else { 53. }), Sense::hover());
        let response = hit(
            ui,
            r,
            ("material-bar", key),
            &format!("{title} · {subtitle} · {amount}"),
        )
        .on_hover_text(format!("{title} · {subtitle}"));
        let p = ui.painter();
        if response.hovered() {
            p.rect_filled(r, 6., MINT);
        }
        let start = r.left() + 6.;
        let x = r.right() - 28.;
        let width = (x - start).max(1.);
        let y = r.top();
        let value_y = if tight { y + 50. } else { y + 11. };
        fit(
            p,
            boxat(
                start,
                y,
                if tight {
                    width
                } else {
                    width - value_width - 8.
                },
                22.,
            ),
            title,
            bold(13.),
            INK,
        );
        fit(
            p,
            boxat(start, y + 20., width, 19.),
            subtitle,
            font(12.),
            DIM,
        );
        right(
            p,
            x,
            value_y,
            amount,
            bold(13.),
            if v < 0. { INK } else { PET },
        );
        icon(p, r.right_center() - vec2(12., 0.), "ArrowRight", 15., DIM);
        let base = r.bottom() - 9.;
        p.rect_filled(boxat(start, base, width, 5.), 2., PALE);
        let span = self.right - self.left;
        if span > 0. {
            let at = |q: f64| start + width * ((q - self.left) / span).clamp(0., 1.) as f32;
            let zero = at(0.);
            let end = at(v);
            if end != zero {
                p.rect_filled(
                    boxat(end.min(zero), base, (end - zero).abs(), 5.),
                    2.,
                    if v < 0. { INK } else { PET },
                );
            }
            if self.left < 0. {
                p.rect_filled(boxat(zero - 0.5, base - 2., 1., 9.), 0., DIM);
            }
        }
        response.clicked()
    }
}
