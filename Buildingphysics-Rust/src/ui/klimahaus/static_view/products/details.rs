use super::*;
fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    l: Lang,
    k: &str,
    v: &mut T,
    choices: &[T],
    label: impl Fn(T, Lang) -> &'static str,
) {
    ComboBox::from_id_salt(k)
        .width((ui.available_width() - 12.).max(40.))
        .selected_text(label(*v, l))
        .show_ui(ui, |ui| {
            for &c in choices {
                ui.selectable_value(v, c, label(c, l));
            }
        });
}
fn line(ui: &mut Ui, text: &str, v: &mut String, n: usize) {
    ui.label(RichText::new(text).color(DIM).font(font(13.)));
    ui.add(
        egui::TextEdit::singleline(v)
            .char_limit(n)
            .desired_width((ui.available_width() - 12.).max(60.)),
    );
}
fn pick(ui: &mut Ui, l: Lang, id: &str, title: &str, v: &mut Option<bool>) {
    ui.push_id(id, |ui| {
        ui.horizontal_wrapped(|ui| {
            let w = (ui.available_width() - 195.).max(170.);
            ui.add_sized(
                [w, 30.],
                egui::Label::new(RichText::new(title).color(INK).font(font(13.))).wrap(),
            );
            ui.selectable_value(v, None, l.t("Offen", "Aperto"));
            ui.selectable_value(v, Some(true), l.t("Ja", "Sì"));
            ui.selectable_value(v, Some(false), l.t("Nein", "No"));
        });
    });
}
fn certificate(ui: &mut Ui, l: Lang, q: &mut Product, km: &mut [String; 4]) {
    heading(
        ui,
        l.t(
            "Zertifizierung und Herkunft",
            "Certificazione e provenienza",
        ),
    );
    let old = q.material;
    choice(
        ui,
        l,
        "material-type",
        &mut q.material,
        &Material::ALL,
        Material::name,
    );
    if old != q.material {
        q.distances = [None; 4];
        *km = Default::default();
    }
    let locations = q.material.sites(l);
    for v in q.distances.iter_mut().skip(locations.len()) {
        *v = None;
    }
    choice(
        ui,
        l,
        "certificate",
        &mut q.certificate,
        &Certificate::ALL,
        Certificate::name,
    );
    if q.certificate != Certificate::None {
        line(
            ui,
            l.t(
                "Produkt oder Werk und Zertifikat",
                "Prodotto o sito e certificato",
            ),
            &mut q.certification,
            350,
        );
        if !q.qualifies() {
            note(ui, pm::issue("wood", l), true);
        }
    }
    ui.checkbox(
        &mut q.regional,
        l.t("Regionale Herkunft ansetzen", "Richiedi bonus regionale"),
    );
    if !q.regional {
        for (s, v) in km.iter_mut().zip(&q.distances) {
            if v.is_none() {
                s.clear();
            }
        }
    }
    if q.regional {
        if let Some(limit) = q.material.limit() {
            pair(
                ui,
                l.t("Radius um die Baustelle", "Raggio dal cantiere"),
                opt(l, Some(limit), 0, "km"),
            );
            for (i, (site, value)) in locations.into_iter().zip(&mut q.distances).enumerate() {
                ui.push_id(("km", i), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let w = (ui.available_width() - 154.).max(85.);
                        ui.add_sized(
                            [w, 32.],
                            egui::Label::new(RichText::new(site).color(INK).font(font(13.))).wrap(),
                        );
                        let field = &mut km[i];
                        let valid = field.trim().is_empty() || distance(field).is_some();
                        let resp = ui.add(
                            egui::TextEdit::singleline(field)
                                .char_limit(20)
                                .desired_width(86.)
                                .text_color(if valid { INK } else { WARN })
                                .hint_text(l.t("Offen", "Aperto")),
                        );
                        if resp.changed() {
                            *value = distance(field);
                        }
                        ui.label("km");
                    });
                });
            }
        }
        let state = q.distance_check();
        if state != Outcome::Met {
            note(
                ui,
                &format!("{} · {}", state.label(l), pm::issue("distance", l)),
                true,
            );
        }
    }
}
fn epd(ui: &mut Ui, l: Lang, q: &mut Product) {
    heading(
        ui,
        l.t(
            "Quelle der Herstellungswerte",
            "Fonte dei dati di produzione",
        ),
    );
    choice(
        ui,
        l,
        "product-type",
        &mut q.origin,
        &Origin::ALL,
        Origin::name,
    );
    if q.origin.epd() {
        text(ui,l.t("Nur A1–A3 in der Funktionseinheit des Produkts. Umrechnungsfaktoren der EPD beachten.","Solo A1–A3 nell’unità funzionale del prodotto. Rispettare i fattori di conversione dell’EPD."));
        line(
            ui,
            l.t("Ausgestellt · JJJJ-MM-TT", "Rilascio · AAAA-MM-GG"),
            &mut q.issued,
            10,
        );
        line(
            ui,
            l.t("Gültig bis · JJJJ-MM-TT", "Valida fino al · AAAA-MM-GG"),
            &mut q.expires,
            10,
        );
        pick(
            ui,
            l,
            "valid",
            l.t(
                "Akkreditierte unabhängige Prüfung",
                "Verifica indipendente accreditata",
            ),
            &mut q.independent,
        );
        if q.origin == Origin::EpdA2 {
            pick(
                ui,
                l,
                "ghg",
                l.t("GWP-GHG mit +A1-Konformität", "GWP-GHG conforme a +A1"),
                &mut q.a2_ghg,
            );
            note(ui,l.t("Aus +A2 nur PENRT sowie das entsprechend bestätigte GWP-GHG übernehmen. Für AP und fehlende Werte die Datenbankquelle angeben.","Da +A2 usare solo PENRT e GWP-GHG se conforme. Per AP e i dati mancanti indicare la fonte in banca dati."),false);
        }
    }
    line(
        ui,
        if q.origin == Origin::Equivalent {
            l.t(
                "Vergleichsmaterial und Dichte",
                "Materiale analogo e densità",
            )
        } else {
            l.t(
                "Verweis auf die Materialdatenbank",
                "Riferimento in banca dati",
            )
        },
        &mut q.reference,
        350,
    );
    pick(
        ui,
        l,
        "storage",
        l.t("Material speichert CO₂", "Materiale con stoccaggio di CO₂"),
        &mut q.storage,
    );
    if q.storage == Some(true) {
        line(
            ui,
            l.t(
                "Datenbankeintrag für Prozess-GWP",
                "Fonte del GWP di processo in banca dati",
            ),
            &mut q.process_source,
            350,
        );
    }
}
impl Draft {
    pub(super) fn detail(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        p: &Position,
        run: &Run,
        mut cfg: Settings,
    ) -> Option<Action> {
        if row(
            ui,
            "nature-item-back",
            "back",
            l.t("Zurück zur Liste", "Torna all’elenco"),
        ) || ui.input(|a| a.key_pressed(egui::Key::Escape))
        {
            self.focus(None);
            return None;
        }
        heading(ui, &p.title(l));
        if let Some(kind) = self.proof {
            heading(ui, kind.name(l));
            if self.dirty() {
                note(
                    ui,
                    l.t(
                        "Zuerst den Entwurf übernehmen oder verwerfen.",
                        "Applicare o annullare prima la bozza.",
                    ),
                    true,
                );
            } else {
                let id = kind.id(&p.key);
                if self
                    .file
                    .show(ui, l, &id, &run.result.review.scope, &mut cfg)
                {
                    return Some(Action::Save(cfg));
                }
            }
            return None;
        }
        if !self.dirty() {
            for (k, v) in &p.issues {
                note(ui, pm::issue(k, l), *v != Outcome::Review);
            }
        }
        let mut data = self.data.products.get(&p.key).cloned().unwrap_or_default();
        let fields = run
            .plan
            .products
            .iter()
            .filter(|v| v.key == p.key && kh::environment::required(v, &run.plan.fields))
            .filter_map(pm::bonus_fields)
            .collect::<Vec<_>>();
        let mut manual = fields
            .iter()
            .flatten()
            .filter(|k| cfg.fields.contains_key(*k))
            .collect::<Vec<_>>();
        manual.retain(|k| !self.clear.contains(*k));
        if !manual.is_empty() {
            note(ui,l.t("Manuell belegte Bonusfelder. Zum Verwalten über das Produkt die bisherigen Einträge entfernen.","Caselle bonus compilate a mano. Eliminare i valori per gestirli dal prodotto."),true);
            if row(
                ui,
                "remove-manual",
                "History",
                l.t(
                    "Manuelle Bonusfelder zurücksetzen",
                    "Azzera caselle bonus manuali",
                ),
            ) {
                self.clear.extend(manual.into_iter().cloned());
            }
        }
        if !fields.is_empty() {
            let km = self.km.entry(p.key.clone()).or_insert_with(|| {
                data.distances.map(|v| {
                    v.map(|d| d.to_string().replace('.', ","))
                        .unwrap_or_default()
                })
            });
            certificate(ui, l, &mut data, km);
            text(
                ui,
                &fields
                    .iter()
                    .map(|v| v.join(" · "))
                    .collect::<Vec<_>>()
                    .join("   /   "),
            );
        } else {
            text(ui, pm::issue("not-supported", l));
        }
        epd(ui, l, &mut data);
        if data.empty() {
            self.data.products.remove(&p.key);
        } else {
            self.data.products.insert(p.key.clone(), data);
        }
        if !self.dirty() {
            if row(
                ui,
                "nature-factors",
                "Pencil",
                l.t("Kennwerte bearbeiten", "Modifica indicatori"),
            ) {
                return Some(Action::Factors(p.key.clone()));
            }
            if !p.documents.is_empty() {
                heading(ui, l.t("Produktbelege", "Allegati del prodotto"));
                for file in &p.documents {
                    let label = format!("{} · {}", file.kind.name(l), file.current);
                    if row(ui, &file.id, "FileText", &label) {
                        self.proof = Some(file.kind);
                    }
                }
            }
        }
        if self.data.products.contains_key(&p.key)
            && row(
                ui,
                "clear-product",
                "History",
                l.t("Produktprüfung zurücksetzen", "Azzera verifica prodotto"),
            )
        {
            self.data.products.remove(&p.key);
            self.km.remove(&p.key);
            self.issue.clear();
        }
        None
    }
    pub(super) fn building(&mut self, ui: &mut Ui, l: Lang, b: &Summary) -> Option<Action> {
        heading(
            ui,
            l.t(
                "Umfang der Hülle · Nature 2.3",
                "Ambito dell’involucro · Nature 2.3",
            ),
        );
        for k in Requirement::ALL {
            if k == Requirement::Ozone {
                heading(
                    ui,
                    l.t(
                        "Ausschlüsse im gesamten Gebäude · Nature 2.7",
                        "Esclusioni per l’intero edificio · Nature 2.7",
                    ),
                );
                text(ui,l.t("Auch unbeheizte Räume, Innenausstattung und Außengestaltung prüfen.","Verificare anche ambienti non riscaldati, arredi interni e sistemazioni esterne."));
            }
            let mut answer = self.data.checks.get(&k).copied();
            pick(ui, l, k.id(), k.title(l), &mut answer);
            if let Some(v) = answer {
                self.data.checks.insert(k, v);
            } else {
                self.data.checks.remove(&k);
            }
        }
        heading(ui, l.t("Beton", "Calcestruzzo"));
        pick(
            ui,
            l,
            "concrete",
            l.t(
                "Ortbeton oder Fertigteile vorhanden",
                "Presenti getti in opera o prefabbricati",
            ),
            &mut self.data.concrete,
        );
        if self.data.concrete == Some(true)
            && row(
                ui,
                "nature-weights",
                "FileText",
                l.t(
                    "Lieferbestätigung und Recyclinganteile",
                    "Conferma di fornitura e quote riciclate",
                ),
            )
        {
            return Some(Action::Concrete);
        }
        if !self.dirty() {
            pair(
                ui,
                l.t("Geprüfte Angaben", "Dati verificati"),
                format!(
                    "{} / {}",
                    b.tests.iter().filter(|v| v.answer.is_some()).count(),
                    b.tests.len()
                ),
            );
        }
        None
    }
    pub(super) fn files(&mut self, ui: &mut Ui, l: Lang, b: &Summary) {
        heading(
            ui,
            l.t(
                "Belege zum aktuellen Stand",
                "Allegati della revisione attuale",
            ),
        );
        text(ui,l.t("Erst die Produktangaben abschließen. Änderungen am technischen Stand machen eine erneute Zuordnung erforderlich.","Completare prima i dati di prodotto. Una modifica tecnica richiede di associare nuovamente gli allegati."));
        let (done, all) = b.evidence();
        pair(
            ui,
            l.t("Zugeordnet", "Associati"),
            format!("{done} / {all}"),
        );
        if all == 0 {
            text(
                ui,
                l.t(
                    "Bei EPD oder Bonusangaben erscheinen hier die erforderlichen Produktbelege.",
                    "Le voci per gli allegati compaiono dopo aver specificato EPD o bonus.",
                ),
            );
        }
        for pos in &b.positions {
            if pos.documents.is_empty() {
                continue;
            }
            heading(ui, &pos.title(l));
            for q in &pos.documents {
                let state = if q.unavailable > 0 {
                    l.t("Datei prüfen", "Verifica file")
                } else if q.current > 0 {
                    l.t("Prüfen", "Verificare")
                } else if q.previous > 0 {
                    l.t("Veraltet", "Scaduto")
                } else {
                    l.t("Offen", "Mancante")
                };
                if row(
                    ui,
                    &q.id,
                    "FileText",
                    &format!("{state}   ·   {}", q.kind.name(l)),
                ) {
                    self.focus(Some(pos.key.clone()));
                    self.proof = Some(q.kind);
                }
            }
        }
    }
}
