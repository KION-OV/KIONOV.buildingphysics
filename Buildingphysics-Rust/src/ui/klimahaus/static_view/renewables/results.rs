use super::*;
use fer::Basis;

pub(super) fn quotas(ui: &mut Ui, l: Lang, r: &Summary, q: &Survey) {
    heading(
        ui,
        l.t(
            "Anhang III · Wärmedienste",
            "Allegato III · Servizi termici",
        ),
    );
    text(
        ui,
        &format!(
            "{}   ·   {}   ·   {}",
            r.intervention.label(l),
            if r.public {
                l.t("Öffentlich", "Pubblico")
            } else {
                l.t("Privat", "Privato")
            },
            q.method.label(l)
        ),
    );
    if r.quotas.iter().all(|e| e.requirement.is_none()) {
        note(ui,l.t("Unter „Eingriff“ die staatliche Einstufung wählen und die Geltung prüfen.","Selezionare la classificazione nazionale in «Intervento» e verificarne l’applicabilità."),false);
    }
    for row in &r.quotas {
        let Some(req) = &row.requirement else {
            continue;
        };
        ui.add_space(6.);
        let state = req.state;
        let label = format!("{}   ·   {}", row.basis.code(), row.basis.label(l));
        let value = format!("{}   /   ≥ {} %", pct(l, req.value), l.num(req.minimum, 0));
        pair(ui, &label, &value);
        {
            ui.label(
                egui::RichText::new(state.label(l))
                    .font(bold(13.))
                    .color(match state {
                        Outcome::Met => PET,
                        Outcome::Review => DIM,
                        _ => WARN,
                    }),
            );
        }
        if let (Some(e), Some(p)) = (row.adjusted, row.eligible) {
            text(
                ui,
                &format!("{}   /   {}", energy(l, p), energy(l, e.total())),
            );
        }
    }
    if !r.issues.is_empty() {
        note(
            ui,
            &r.issues
                .iter()
                .map(|k| Summary::issue_text(k, l))
                .collect::<Vec<_>>()
                .join(" · "),
            true,
        );
    }
    ui.add_space(8.);
    heading(
        ui,
        l.t(
            "ProCasaClima 1.3.7 · Anzeige und Mengen",
            "ProCasaClima 1.3.7 · Valori ed energie",
        ),
    );
    for (basis, cell) in [(Basis::Water, "J36"), (Basis::Whole, "J39")] {
        if let Some(q) = r.quota(basis) {
            pair(
                ui,
                &format!("{}   ·   CO2!{cell}", basis.label(l)),
                format!(
                    "{}   /   {}",
                    pct(l, q.program),
                    pct(l, q.direct.and_then(Energy::percent))
                ),
            );
        }
    }
    for (basis, cell, status) in [
        (Basis::HeatingCooling, "T29", "T30"),
        (Basis::Water, "U29", "U30"),
    ] {
        let value = r.quota(basis).and_then(|q| q.program_minimum);
        pair(
            ui,
            &format!("{}   ·   CO2!{cell}", basis.code()),
            format!("{}   ·   {}", pct(l, value), r.program(status)),
        );
    }
    text(ui,l.t("Links steht der Programmwert, rechts der Quotient aus den Energiemengen. Der Gebäudewert enthält auch Licht und Hilfsenergie.","A sinistra il valore del programma, a destra il rapporto tra energie. Il dato edificio include illuminazione e ausiliari."));
    ui.add_space(8.);
    heading(
        ui,
        l.t("Direktwerte der Dienste", "Valori diretti dei servizi"),
    );
    for row in &r.quotas {
        if row.basis == Basis::Whole {
            continue;
        }
        pair(
            ui,
            row.basis.label(l),
            pct(l, row.direct.and_then(Energy::percent)),
        );
    }
    text(ui,l.t("Direktwerte enthalten den erneuerbaren Netzanteil und die Rückgewinnung nach Vorlage. Hilfsenergie ist separat. Für den Nachweis Verteilung und Anrechenbarkeit unter „Ansatz“ prüfen.","I valori diretti includono la quota rinnovabile di rete e il recupero secondo il modello. Ausiliari separati. Verificare ripartizione e ammissibilità in «Metodo»."));
}
impl Draft {
    pub(super) fn flows(&mut self, ui: &mut Ui, l: Lang, r: &Summary) {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.comparison, false, l.t("Standort", "Località"));
            ui.selectable_value(
                &mut self.comparison,
                true,
                l.t("Vergleichsklima", "Clima di confronto"),
            );
        });
        let p = if self.comparison {
            r.comparison.as_ref()
        } else {
            r.site.as_ref()
        };
        let Some(p) = p else {
            note(
                ui,
                &format!(
                    "{} · {}",
                    l.t("Bilanz offen", "Bilancio incompleto"),
                    r.missing.join(" · ")
                ),
                true,
            );
            return;
        };
        if self.comparison {
            text(ui,l.t("Zweiter Klimastandort der Vorlage. Für den staatlichen Referenzgebäudenachweis ist eine eigene Berechnung erforderlich.","Seconda località climatica del modello. Il calcolo nazionale dell’edificio di riferimento è separato."));
        }
        if !p.verified {
            note(
                ui,
                l.t(
                    "Energieträger und Summen stimmen nicht überein.",
                    "I vettori energetici e i totali non coincidono.",
                ),
                true,
            );
        }
        pair(
            ui,
            l.t("Primärenergie", "Energia primaria"),
            energy(l, p.primary.total()),
        );
        pair(
            ui,
            l.t("Davon erneuerbar", "Di cui rinnovabile"),
            energy(l, p.primary.renewable),
        );
        pair(
            ui,
            l.t("Emissionen", "Emissioni"),
            format!("{} kg CO₂e/a", l.num(p.emissions, 2)),
        );
        let mask = |i: usize| {
            fer::ALL
                .get(i)
                .map(|s| s.label(l))
                .unwrap_or_else(|| l.t("Rückgewinnung und Einspeisung", "Recuperi e cessione"))
        };
        ui.add_space(6.);
        ComboBox::from_id_salt("fer-service")
            .width(ui.available_width() - 10.)
            .selected_text(mask(self.service))
            .show_ui(ui, |ui| {
                for i in 0..=fer::ALL.len() {
                    ui.selectable_value(&mut self.service, i, mask(i));
                }
            });
        ui.add_space(5.);
        if let Some(row) = p.flows.get(self.service) {
            let k = row.service;
            if row.solar() > 0. {
                pair(
                    ui,
                    l.t("Solarwärme in EP ren", "Calore solare in EP ren"),
                    energy(l, row.solar()),
                );
            }
            pair(
                ui,
                l.t("Thermische Energie", "Energia termica"),
                energy(l, row.heat),
            );
            pair(
                ui,
                l.t("Elektrische Energie", "Energia elettrica"),
                energy(l, row.electricity),
            );
            pair(
                ui,
                l.t("Nicht erneuerbar", "Non rinnovabile"),
                energy(l, row.primary.nonrenewable),
            );
            pair(
                ui,
                l.t("Erneuerbar aus Energieträgern", "Rinnovabile da vettori"),
                energy(l, row.primary.renewable),
            );
            pair(
                ui,
                l.t("Umweltwärme und Rückgewinnung", "Ambiente e recuperi"),
                energy(l, p.recovery.for_service(k)),
            );
            if let Some(e) = p.direct(k) {
                pair(
                    ui,
                    l.t("Primärenergie gesamt", "Energia primaria totale"),
                    energy(l, e.total()),
                );
            }
            for x in &row.carriers {
                ui.add_space(6.);
                heading(
                    ui,
                    &format!("{}   ·   {}!P{}", x.label(l), kh::district::CARRIER, x.row),
                );
                pair(ui, l.t("Energiemenge", "Energia"), energy(l, x.kwh));
                pair(
                    ui,
                    "fp,nren   /   fp,ren",
                    format!(
                        "{}   /   {}",
                        l.num(x.factors.nonrenewable, 4),
                        l.num(x.factors.renewable, 4)
                    ),
                );
                pair(ui, "CO₂e", format!("{} kg/a", l.num(x.emissions, 3)));
            }
        } else {
            for (label, v) in p.recovery.sources(l) {
                pair(ui, label, energy(l, v));
            }
            pair(
                ui,
                l.t("Erneuerbar ohne Einspeisung", "Rinnovabile senza cessione"),
                energy(l, p.recovery.renewable),
            );
        }
    }
}
