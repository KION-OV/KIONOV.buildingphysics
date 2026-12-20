use super::*;
impl View {
    pub(super) fn surfaces(&self, ui: &mut Ui, l: Lang, b: &Balance) {
        heading(
            ui,
            l.t(
                "Flächen der thermischen Hülle",
                "Superfici dell’involucro disperdente",
            ),
        );
        pair(ui, l.t("Brutto", "Lorda"), opt(l, b.envelope, 4, "m²"));
        pair(
            ui,
            l.t("Abzug der Öffnungen", "Detrazione aperture"),
            opt(l, b.openings, 4, "m²"),
        );
        pair(ui, l.t("Opak", "Opaca"), opt(l, b.opaque, 4, "m²"));
        ui.add_space(6.);
        text(ui,l.t("Pro Fläche stehen Bruttomaß, Öffnungen und verbleibende Fläche in m². Ein Klick zeigt Aufbau und Herkunft.","Per ciascuna superficie sono indicati lordo, aperture e netto in m². Selezionare per visualizzare stratigrafia e origine."));
        for q in &b.surfaces {
            let title = format!(
                "{}   ·   {} − {} = {} m²",
                q.id,
                l.num(q.gross, 4),
                l.num(q.openings, 4),
                l.num(q.net, 4)
            );
            egui::CollapsingHeader::new(egui::RichText::new(title).font(font(13.)).color(INK))
                .id_salt(("area", &q.field))
                .show(ui, |ui| {
                    text(ui, &format!("{} · {}", q.assembly, q.field));
                });
        }
    }
    pub(super) fn items(&mut self, ui: &mut Ui, mut r: Rect, l: Lang, b: &Balance) {
        let mut u = sub(
            ui,
            boxat(r.left(), r.top(), r.width(), 34.),
            "materials-filter",
        );
        u.horizontal_centered(|ui| {
            let short = l.t("Nur offene", "Solo incompleti");
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .desired_width((r.width() - 174.).max(60.))
                    .hint_text(l.t(
                        "Bauteil, Material oder Öffnung",
                        "Elemento, materiale o apertura",
                    )),
            );
            ui.checkbox(&mut self.incomplete, short);
        });
        r.min.y += 42.;
        let query = self.filter.trim().to_lowercase();
        let mut entries = b
            .entries
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                (!self.incomplete || !q.complete())
                    && (query.is_empty()
                        || format!("{} {} {}", q.key, desc(l, q), q.location)
                            .to_lowercase()
                            .contains(&query))
            })
            .collect::<Vec<_>>();
        entries.sort_by_key(|(_, q)| (q.complete(), q.part != Part::Layer));
        if entries.is_empty() {
            empty(
                ui,
                r,
                "Layers",
                l.t("Keine Einträge", "Nessuna voce"),
                l.t(
                    "Filter oder Zuordnung prüfen.",
                    "Verificare il filtro o le assegnazioni.",
                ),
            );
            return;
        }
        let brief = r.width() < 562.;
        let data = entries
            .iter()
            .map(|(_, q)| {
                let mut cells = vec![
                    if q.part == Part::Layer {
                        q.product.clone()
                    } else {
                        q.location.clone()
                    },
                    desc(l, q),
                    opt(l, Some(q.quantity), 3, &q.unit),
                ];
                if !brief {
                    cells.push(if q.complete() {
                        opt(l, q.lifecycle.map(|v| v.gwp), 2, "")
                    } else {
                        l.t("Offen", "In sospeso").into()
                    });
                } else if !q.complete() {
                    cells[1] = format!("{} · {}", l.t("Offen", "Manca"), cells[1]);
                }
                cells
            })
            .collect::<Vec<_>>();
        let mut cols = vec![
            ("ID", 0.17),
            (
                l.t("Material", "Materiale"),
                if brief { 0.51 } else { 0.39 },
            ),
            (l.t("Menge", "Quantità"), if brief { 0.32 } else { 0.23 }),
        ];
        if !brief {
            cols.push(("100 a · kg CO₂e", 0.21));
        }
        if let Some(i) = table(ui, r, "balance-quantities", &cols, &data, None) {
            self.detail = Some(entries[i].0);
        }
    }
    pub(super) fn detail(&mut self, ui: &mut Ui, l: Lang, q: &Entry) -> Option<Action> {
        if row(
            ui,
            "balance-back",
            "back",
            l.t("Zurück zur Liste", "Torna all’elenco"),
        ) || ui.input(|a| a.key_pressed(egui::Key::Escape))
        {
            self.detail = None;
            return None;
        }
        heading(ui, &format!("{} · {}", q.product, desc(l, q)));
        text(ui, &q.location);
        if !q.complete() {
            note(
                ui,
                l.t(
                    "Kennwerte oder Nutzungsdauer fehlen.",
                    "Indicatori o durata mancanti.",
                ),
                true,
            );
        }
        if row(
            ui,
            "balance-claim",
            "ClipboardList",
            l.t("Produktnachweise", "Documenti prodotto"),
        ) {
            return Some(Action::Proof(q.key.clone()));
        }
        if row(
            ui,
            "balance-edit",
            "Pencil",
            l.t("Produktdaten bearbeiten", "Modifica dati prodotto"),
        ) {
            return Some(Action::Input(q.key.clone()));
        }
        if q.source.is_empty() {
            text(ui, l.t("Keine Quelle hinterlegt.", "Fonte non indicata."));
        } else {
            text(ui, &q.source);
        }
        text(ui, &q.fields.join("   "));
        if q.part == Part::Layer {
            pair(
                ui,
                l.t("Nettofläche", "Superficie netta"),
                opt(l, q.area, 4, "m²"),
            );
            pair(
                ui,
                l.t("Schichtdicke", "Spessore"),
                opt(l, q.thickness_mm, 2, "mm"),
            );
            pair(
                ui,
                l.t("Flächenanteil", "Quota di superficie"),
                opt(l, q.share.map(|v| v * 100.), 2, "%"),
            );
            pair(
                ui,
                l.t("Rohdichte", "Massa volumica"),
                opt(l, q.density, 2, "kg/m³"),
            );
        } else if q.area.is_some() {
            pair(
                ui,
                l.t("Öffnungsfläche", "Superficie dell’apertura"),
                opt(l, q.area, 4, "m²"),
            );
        }
        pair(
            ui,
            l.t("Menge", "Quantità"),
            opt(l, Some(q.quantity), 4, &q.unit),
        );
        life(ui, l, q);
        for (name, data) in [
            (
                l.t("Herstellung · A1–A3", "Produzione · A1–A3"),
                q.production,
            ),
            (
                l.t(
                    "Mit Ersatz über 100 Jahre",
                    "Incluse sostituzioni in 100 anni",
                ),
                q.lifecycle,
            ),
        ] {
            heading(ui, name);
            group(ui, l, data);
        }
        if q.grouped() {
            heading(ui, l.t("Getrennter Austausch", "Sostituzioni separate"));
            group(ui, l, q.separate);
        }
        None
    }
    pub(super) fn cycles(&mut self, ui: &mut Ui, l: Lang, b: &Balance) {
        heading(
            ui,
            l.t("Fenster und ihre Einzelteile", "Finestre e componenti"),
        );
        text(ui,l.t("Im Wert für das Gebäude zählt das gesamte Fenster im Austauschzyklus des Glases. Die zweite Rechnung verwendet für jedes Teil die eigene Nutzungsdauer. Ein Austausch genau am Ende der 100 Jahre entfällt.","Nel totale per l’edificio si sostituisce la finestra intera con il vetro. Il secondo calcolo usa la durata di ogni componente. Le sostituzioni alla scadenza dei 100 anni sono escluse."));
        pair(
            ui,
            l.t(
                "Fenster gemeinsam · Gebäude",
                "Finestre complete · edificio",
            ),
            opt(l, b.specific, 2, "kg CO₂e/m²"),
        );
        pair(
            ui,
            l.t("Einzelteile · Gebäude", "Componenti · edificio"),
            opt(l, b.separate_specific, 2, "kg CO₂e/m²"),
        );
        pair(
            ui,
            l.t("Differenz im Gebäude", "Differenza nell’edificio"),
            opt(
                l,
                b.separate.zip(b.lifecycle).map(|(x, y)| x.gwp - y.gwp),
                2,
                "kg CO₂e",
            ),
        );
        ui.add_space(6.);
        heading(
            ui,
            l.t("Nutzungsdauer je Produkt", "Vita utile per prodotto"),
        );
        text(
            ui,
            l.t(
                "Erklärte und angesetzte Dauer in Jahren. Die Auswahl zeigt den Rechenweg.",
                "Durata dichiarata e applicata in anni. Selezionare per vedere il calcolo.",
            ),
        );
        let mut seen = std::collections::BTreeSet::new();
        let mut entries = b.entries.iter().enumerate().collect::<Vec<_>>();
        entries.sort_by_key(|(_, q)| (!q.grouped(), q.part == Part::Layer));
        for (i, q) in entries {
            let id = (
                &q.key,
                q.applied_years.map(f64::to_bits),
                q.declared_years.map(f64::to_bits),
            );
            if !seen.insert(id) {
                continue;
            }
            let title = format!(
                "{}   →   {}   ·   {} · {}",
                opt(l, q.declared_years, 1, "a"),
                opt(l, q.applied_years, 1, "a"),
                q.product,
                desc(l, q)
            );
            if row(ui, &format!("life-{i}"), "History", &title) {
                self.detail = Some(i);
            }
        }
    }
    pub(super) fn checks(&self, ui: &mut Ui, l: Lang, b: &Balance) {
        heading(
            ui,
            l.t("Mengenrechnung und Blatt Nature", "Computo e foglio Nature"),
        );
        text(ui,l.t("Vergleich der eigenen Mengenrechnung mit den lokal berechneten Werten der Vorlage. Für die neu gerechnete Excel-Datei den Excel-Abgleich öffnen.","Confronto tra il computo indipendente e i risultati del modello calcolati localmente. Per il file ricalcolato in Excel usare Confronto Excel."));
        for c in &b.checks {
            let (sign, col) = if c.equal {
                ("=", GREEN)
            } else if c.expected.is_none() || c.actual.is_none() {
                ("–", WARN)
            } else {
                ("≠", WARN)
            };
            let title = format!("{}   {}   ·   {}", sign, c.cell, c.title(l));
            ui.label(egui::RichText::new(title).font(bold(13.)).color(col));
            let amount = format!(
                "{}    {}    {}   {}",
                opt(l, c.expected, 4, ""),
                sign,
                opt(l, c.actual, 4, ""),
                c.unit()
            );
            text(ui, &amount);
            if let Some(delta) = c
                .expected
                .zip(c.actual)
                .map(|(a, b)| a - b)
                .filter(|_| !c.equal)
            {
                pair(
                    ui,
                    l.t("Abweichung", "Scarto"),
                    opt(l, Some(delta), 6, c.unit()),
                );
            }
            ui.add_space(5.);
        }
    }
}
fn life(ui: &mut Ui, l: Lang, q: &Entry) {
    pair(
        ui,
        l.t("Nutzungsdauer laut Angabe", "Durata dichiarata"),
        opt(l, q.declared_years, 2, "a"),
    );
    pair(
        ui,
        l.t("Angesetzte Nutzungsdauer", "Durata applicata"),
        opt(l, q.applied_years, 2, "a"),
    );
    pair(
        ui,
        l.t("Ersatz in 100 Jahren", "Sostituzioni in 100 anni"),
        opt(l, q.replacements.map(f64::from), 0, ""),
    );
    if q.grouped() {
        pair(
            ui,
            l.t("Bei getrenntem Austausch", "Con sostituzione separata"),
            opt(l, q.separate_replacements.map(f64::from), 0, ""),
        );
    }
}
