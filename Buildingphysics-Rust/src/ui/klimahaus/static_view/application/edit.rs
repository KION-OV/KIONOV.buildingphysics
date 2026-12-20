use super::*;
fn select<T: Copy + PartialEq>(
    ui: &mut Ui,
    l: Lang,
    key: &str,
    title: &str,
    v: &mut Option<T>,
    list: &[T],
    label: impl Fn(T, Lang) -> String,
) {
    text(ui, title);
    ComboBox::from_id_salt(key)
        .width(ui.available_width() - 2.)
        .truncate()
        .height(440.)
        .selected_text(
            v.map(|q| label(q, l))
                .unwrap_or_else(|| l.t("Auswählen", "Seleziona").to_owned()),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(v, None, l.t("Offen", "Aperto"));
            for &q in list {
                ui.selectable_value(v, Some(q), label(q, l));
            }
        });
    ui.add_space(4.);
}
fn number(
    ui: &mut Ui,
    name: &str,
    v: &mut Option<f64>,
    initial: f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) {
    ui.horizontal_wrapped(|ui| {
        let mut chosen = v.is_some();
        if ui.checkbox(&mut chosen, name).changed() {
            *v = chosen.then_some(initial);
        }
        if let Some(q) = v {
            ui.add(egui::DragValue::new(q).speed(0.1).range(range).suffix(unit));
        }
    });
}
impl Draft {
    pub(super) fn procedure(&mut self, ui: &mut Ui, l: Lang, fields: &kh::Fields, cfg: &Settings) {
        let a = &mut self.data;
        let old = a.code;
        select(
            ui,
            l,
            "kh-code",
            l.t("Zertifizierungskodex", "Codice di certificazione"),
            &mut a.code,
            Code::ALL,
            |c, l| format!("{}   ·   {}", c.id(), c.title(l)),
        );
        if a.code != old {
            self.focus.clear();
            self.extra.select(match a.code {
                Some(Code::B3) => Some(Kind::B3),
                Some(Code::B4) => Some(Kind::B4),
                _ => None,
            });
            if a.code.is_none_or(|c| !c.standard()) {
                a.form = None;
                a.archive = false;
            }
        }
        let Some(c) = a.code else {
            text(
                ui,
                l.t(
                    "Das leere Agenturformular zeigt B2. Bitte das passende Verfahren auswählen.",
                    "Il modulo vuoto mostra B2. Selezionare la procedura pertinente.",
                ),
            );
            text(
                ui,
                l.t(
                    "Erneuerung und Betonbestätigung sind auch ohne Kodex verfügbar.",
                    "Rinnovo e dichiarazione del calcestruzzo sono disponibili anche senza codice.",
                ),
            );
            if ui
                .button(l.t("Zusatzblätter öffnen", "Apri moduli aggiuntivi"))
                .clicked()
            {
                self.tab = 6;
            }
            return;
        };
        if !c.new_building() {
            select(
                ui,
                l,
                "kh-prior",
                l.t("Bisheriger Ausweis", "Certificato precedente"),
                &mut a.existing,
                Certificate::ALL,
                |q, l| q.title(l).into(),
            );
            tri(
                ui,
                l,
                l.t("Mit Erweiterung", "Con ampliamento"),
                &mut a.extended,
            );
        }
        if c.standard() {
            select(
                ui,
                l,
                "kh-suap",
                l.t("Bauantrag über SUAP", "Domanda tramite SUAP"),
                &mut a.suap,
                &[Suap::Before, Suap::After],
                |q, l| q.title(l).into(),
            );
            let date = &cfg.audit.legal.application;
            if !date.is_empty() {
                pair(ui, l.t("Bauantrag", "Domanda edilizia"), date);
            }
        }
        if matches!(c, Code::S3 | Code::S4 | Code::B2) {
            number(
                ui,
                l.t("Erneuerte Hülle", "Involucro rinnovato"),
                &mut a.envelope_percent,
                0.,
                0.0..=100.,
                " %",
            );
            tri(
                ui,
                l,
                l.t(
                    "Anlagen erneuert oder ergänzt",
                    "Impianti sostituiti o integrati",
                ),
                &mut a.plants_changed,
            );
        }
        if c == Code::B3 {
            ui.horizontal_wrapped(|ui| {
                let mut active = a.built.is_some();
                if ui
                    .checkbox(&mut active, l.t("Baujahr", "Anno di costruzione"))
                    .changed()
                {
                    a.built = active.then_some(1991);
                }
                if let Some(v) = &mut a.built {
                    ui.add(egui::DragValue::new(v).range(1..=2200));
                }
            });
            tri(
                ui,
                l,
                l.t(
                    "Wesentliche Teile unsaniert",
                    "Parti essenziali non risanate",
                ),
                &mut a.unrenovated,
            );
        }
        tri(
            ui,
            l,
            l.t("Öffentliches Gebäude", "Edificio pubblico"),
            &mut a.public_building,
        );
        if c.tariff() <= 4 {
            let ngf = fields.get(&format!("{OBJECT}!F10")).and_then(Input::number);
            if let Some(n) = ngf {
                pair(
                    ui,
                    l.t("Nettogeschossfläche F10", "Superficie netta F10"),
                    format!("{} m²", l.num(n, 2)),
                );
            }
            number(
                ui,
                l.t("Tariffläche angeben", "Indicare superficie tariffaria"),
                &mut a.area,
                ngf.unwrap_or(0.),
                0.0..=1e8,
                " m²",
            );
        }
        ui.add_space(7.);
        if ui
            .button(l.t("Unterlagen anzeigen", "Vedi documenti"))
            .clicked()
        {
            self.tab = 5;
        }
        if matches!(c, Code::B3 | Code::B4)
            && ui
                .button(l.t("Fragebogen ausfüllen", "Compila questionario"))
                .clicked()
        {
            self.to_sheet(if c == Code::B3 { Kind::B3 } else { Kind::B4 });
        }
        if let Some(url) = kh::review::source_url(c.source()) {
            ui.hyperlink_to(l.t("Formular der Agentur", "Modulo dell’Agenzia"), url);
        }
    }
    pub(super) fn inputs(&mut self, ui: &mut Ui, l: Lang, stage: usize, fields: &kh::Fields) {
        if stage == 2 && self.data.code == Some(Code::B3) {
            text(ui,l.t("Die antragstellende Person und die Eigentümer stehen im Fragebogen für Klasse G.","Il richiedente e i proprietari si indicano nel questionario per la classe G."));
            if ui
                .button(l.t("Personen in B3 bearbeiten", "Modifica persone in B3"))
                .clicked()
            {
                self.to_sheet(Kind::B3);
            }
            return;
        }
        let a = &mut self.data;
        let wide = ui.available_width() >= 675.;
        if stage == 3 {
            select(
                ui,
                l,
                "kh-recipient",
                l.t("Rechnungsempfänger", "Destinatario della fattura"),
                &mut a.recipient,
                &[Recipient::Private, Recipient::Company, Recipient::Public],
                |q, l| q.title(l).into(),
            );
        } else if stage == 2 {
            ui.checkbox(
                &mut a.contact,
                l.t(
                    "Kontaktperson weicht vom Antragsteller ab",
                    "Referente diverso dal richiedente",
                ),
            );
        }
        let blocks: [&[Group]; 2] = match stage {
            1 => [&[Group::Project][..], &[Group::Schedule][..]],
            2 => [&[Group::Technician], &[Group::Contact]],
            _ => [
                &[Group::Private, Group::Company, Group::Public],
                &[Group::Address],
            ],
        };
        let mut group = |ui: &mut Ui, idx: usize| {
            for &g in blocks[idx] {
                if !g.active(a.contact, a.recipient)
                    || (a.code == Some(Code::B3) && g == Group::Schedule)
                {
                    continue;
                }
                ui.add_space(8.);
                tag(ui, g.title(l));
                for f in g.list() {
                    ui.push_id(f, |ui| {
                        let mut v = a.fields.get(&f).cloned().unwrap_or_default();
                        let hint = if f.general().is_some() && v.is_empty() {
                            a.field(fields, f)
                        } else {
                            String::new()
                        };
                        let name = f.label(l);
                        let label = if f.is_date() {
                            format!("{name} · {}", l.t("JJJJ-MM-TT", "AAAA-MM-GG"))
                        } else if !hint.is_empty() {
                            format!("{name} · {}", f.general().unwrap())
                        } else {
                            name.to_string()
                        };
                        text(ui, &label);
                        let editor = if f == Field::Note {
                            TextEdit::multiline(&mut v).desired_rows(5).char_limit(2000)
                        } else {
                            TextEdit::singleline(&mut v).char_limit(250)
                        };
                        if ui
                            .add(
                                editor
                                    .desired_width(f32::INFINITY)
                                    .hint_text(&hint)
                                    .margin(vec2(8., 6.)),
                            )
                            .changed()
                        {
                            if v.is_empty() {
                                a.fields.remove(&f);
                            } else {
                                a.fields.insert(f, v);
                            }
                        }
                    });
                }
                if g == Group::Public && a.code == Some(Code::B3) {
                    note(
                        ui,
                        l.t(
                            "Split Payment im Original prüfen.",
                            "Verificare lo split payment nel modulo originale.",
                        ),
                        true,
                    );
                } else if g == Group::Public {
                    note(ui,l.t("Split Payment bleibt offen. Auf Seite 3 widersprechen sich Feldwerte und Beschriftung.","Split payment da chiarire. A pagina 3 i valori non corrispondono alle etichette."),true);
                }
            }
        };
        if wide {
            ui.columns(2, |u| {
                group(&mut u[0], 0);
                group(&mut u[1], 1);
            });
        } else {
            group(ui, 0);
            group(ui, 1);
        }
        if stage != 3 {
            text(ui,l.t("Felder mit Zellnummer übernehmen die angezeigte Angabe aus den allgemeinen Daten. Änderungen gelten nur für das Ansuchen.","I campi con riferimento alla cella usano i dati generali visualizzati. Le modifiche valgono solo per la domanda."));
        }
        if stage == 3
            && !a
                .fields
                .keys()
                .all(|f| f.group().active(a.contact, a.recipient))
        {
            note(
                ui,
                l.t(
                    "Beim Übernehmen werden Angaben ausgeblendeter Gruppen entfernt.",
                    "Applicando la modifica, i dati dei gruppi nascosti vengono rimossi.",
                ),
                true,
            );
        }
        ui.add_space(10.);
        text(ui,l.t("Persönliche Daten werden in der Projektdatei und in der gewählten PDF-Kopie gespeichert.","I dati personali vengono salvati nel progetto e nella copia PDF selezionata."));
    }
}
