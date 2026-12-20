use super::*;
use panel::parking::{Report, Scope, Survey as Parking};

impl Draft {
    pub(super) fn parking(&mut self, ui: &mut Ui, l: Lang, cfg: &Settings, data: Option<&Balance>) {
        heading(ui, l.t("Überdachte Parkplätze", "Parcheggi coperti"));
        pair(ui, "Art. 4.4 d", &cfg.audit.legal.application);
        text(ui,l.t("Ab 1. Januar 2030 gilt für neue, überdachte und direkt angrenzende Parkplätze die Vorgabe von 50 W/m². Bei Neubau oder größerer Renovierung kann die Leistung gemeinsam bereitgestellt werden.","Dal 1º gennaio 2030 per i nuovi parcheggi coperti e direttamente adiacenti si applicano 50 W/m². Nelle nuove costruzioni o nelle ristrutturazioni importanti è possibile il computo congiunto."));
        let Some(q) = self.data.parking.as_mut() else {
            if row(
                ui,
                "carport-new",
                "Plus",
                l.t("Parkplatz prüfen", "Verifica parcheggio"),
            ) {
                self.data.parking = Some(Parking::default());
            }
            return;
        };
        tri(
            ui,
            l,
            l.t(
                "Neu, überdacht und direkt angrenzend",
                "Nuovo, coperto e direttamente adiacente",
            ),
            &mut q.adjacent,
        );
        if q.adjacent == Some(true) {
            fer_optional(
                ui,
                l,
                l.t(
                    "Überbaute Fläche des Parkplatzes",
                    "Superficie coperta del parcheggio",
                ),
                &mut q.area_m2,
                "m²",
                0.0001,
                1e9,
            );
            fer_optional(
                ui,
                l,
                l.t("Auf dem Parkplatz installiert", "Installata sul parcheggio"),
                &mut q.kw,
                "kWp",
                0.,
                1e8,
            );
            tri(
                ui,
                l,
                l.t(
                    "Leistung bereits in G42 enthalten",
                    "Potenza già inclusa in G42",
                ),
                &mut q.included,
            );
            tri(
                ui,
                l,
                l.t(
                    "Gemeinsam mit dem Gebäude anrechnen",
                    "Computo congiunto con l’edificio",
                ),
                &mut q.joint,
            );
            tri(
                ui,
                l,
                l.t(
                    "Versorgt das Gebäude für Nature",
                    "Alimenta l’edificio per Nature",
                ),
                &mut q.feeds,
            );
            if cfg.audit.has("solar_technical") {
                fer_optional(
                    ui,
                    l,
                    l.t("Technisch möglich am Parkplatz", "Fattibile sul parcheggio"),
                    &mut q.feasible_kw,
                    "kWp",
                    0.,
                    1e8,
                );
                text(ui,l.t("Bei gemeinsamer Prüfung die technisch mögliche Leistung des Gebäudes separat unter Anforderungen eintragen.","Nel computo congiunto indicare la potenza tecnicamente possibile dell’edificio separatamente nei requisiti."));
            }
            if q.included == Some(true)
                && q.kw.is_some_and(|k| k > 0.)
                && self.data.arrays.iter().any(|a| a.kind == Kind::Pv)
            {
                note(ui,l.t("Die Dachbelegung ordnet alle Module dem Gebäude zu. Den Anteil am Parkplatz separat im Plan belegen und die Zuordnung prüfen.","La disposizione assegna tutti i moduli al tetto dell’edificio. Documentare la parte sul parcheggio in pianta e controllare l’attribuzione."),true);
            }
        }
        text(
            ui,
            l.t(
                "Quelle zu Lage und Leistung",
                "Fonte per posizione e potenza",
            ),
        );
        ui.add(
            TextEdit::singleline(&mut q.reference)
                .char_limit(500)
                .desired_width(f32::INFINITY),
        );
        if q.adjacent == Some(false) && q.validate().is_err() {
            note(
                ui,
                l.t(
                    "Angaben zum Parkplatz sind noch vorhanden.",
                    "Sono presenti dati del parcheggio.",
                ),
                true,
            );
            if ui
                .button(l.t(
                    "Angaben zum Parkplatz entfernen",
                    "Rimuovi dati del parcheggio",
                ))
                .clicked()
            {
                *q = Parking {
                    adjacent: Some(false),
                    reference: q.reference.clone(),
                    ..Default::default()
                };
            }
        }
        if ui
            .button(l.t("Prüfung entfernen", "Rimuovi verifica"))
            .clicked()
        {
            self.data.parking = None;
            return;
        }
        if self.dirty() {
            text(
                ui,
                l.t(
                    "Übernehmen, um die Leistung neu zu prüfen.",
                    "Applicare per aggiornare la verifica della potenza.",
                ),
            );
        } else if let Some(r) = data.and_then(|s| s.parking.as_ref()) {
            show(ui, l, r);
        }
    }
}

fn show(ui: &mut Ui, l: Lang, r: &Report) {
    heading(ui, r.scope.label(l));
    if r.conflict {
        note(
            ui,
            l.t(
                "Der angegebene Anteil am Parkplatz übersteigt G42.",
                "La quota sul parcheggio supera G42.",
            ),
            true,
        );
    }
    if r.joint_refused {
        note(
            ui,
            l.t(
                "Eingriffsart prüfen. Die Leistung ist getrennt ausgewertet.",
                "Verificare il tipo d’intervento. Le potenze sono valutate separatamente.",
            ),
            true,
        );
    }
    if !matches!(r.scope, Scope::Separate | Scope::Joint) {
        return;
    }
    note(ui, r.outcome.label(l), r.outcome != Outcome::Met);
    for (label, unit, v) in r.rows(l) {
        pair(ui, label, num(l, v, 6, unit));
    }
    text(ui,l.t("Zusätzliche Leistung außerhalb von G42 ändert den berechneten Jahresertrag nicht. Erzeugung und Einbauorte im Plan nachweisen.","La potenza aggiuntiva fuori da G42 non modifica la produzione annua calcolata. Documentare la produzione e i punti di installazione in pianta."));
}
