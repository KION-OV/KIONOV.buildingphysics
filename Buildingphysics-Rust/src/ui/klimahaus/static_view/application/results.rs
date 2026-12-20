use super::*;
pub(super) fn summary(ui: &mut Ui, l: Lang, q: &Report, a: &Application) {
    let Some(fee) = &q.fee else { return };
    tag(ui, l.t("Geschätzte Kosten", "Stima dei costi"));
    let tariff = if fee.tariff == 2 {
        "1 + 2".into()
    } else {
        fee.tariff.to_string()
    };
    pair(ui, l.t("Tarif", "Tariffa"), tariff);
    if fee.tariff <= 4 {
        pair(
            ui,
            l.t("Fläche über 500 m²", "Oltre 500 m²"),
            fee.excess
                .map(|v| format!("{} m²", l.num(v, 2)))
                .unwrap_or_else(|| "–".into()),
        );
    }
    if fee.tariff == 2 {
        pair(
            ui,
            l.t("Energetische Prüfung", "Certificazione energetica"),
            Fee::amount(fee.standard_cents),
        );
        pair(ui, "Nature", Fee::amount(fee.nature_cents));
    }
    pair(ui, l.t("Netto", "Netto"), Fee::amount(fee.net_cents));
    text(
        ui,
        l.t(
            "Ohne MwSt., Messungen und Zusatzleistungen. Die Agentur bestätigt den Betrag.",
            "IVA, misure e servizi extra esclusi. L’Agenzia conferma il costo.",
        ),
    );
    ui.horizontal_wrapped(|ui| {
        for (id, name) in [
            ("16724", "167/2024"),
            ("79825", "798/2025"),
            ("1301", l.t("Tarife", "Tariffe")),
        ] {
            if let Some(url) = kh::review::source_url(id) {
                ui.hyperlink_to(name, url);
            }
        }
    });
    ui.add_space(11.);
    tag(ui, l.t("Projektabgleich", "Controllo progetto"));
    let mut matched = 0;
    for entry in &q.checks {
        if entry.outcome == Outcome::Met {
            matched += 1;
            continue;
        }
        if matches!(entry.id.as_str(), "missing" | "template" | "recipient") {
            continue;
        }
        let warn = entry.outcome == Outcome::Failed;
        ui.horizontal_top(|ui| {
            ui.colored_label(if warn { WARN } else { DIM }, if warn { "!" } else { "·" });
            ui.add(egui::Label::new(entry.label(l)).wrap());
        });
    }
    pair(
        ui,
        l.t("Übereinstimmend", "Corrispondenze"),
        matched.to_string(),
    );
    if a.code.is_some_and(|c| c.standard()) {
        pair(
            ui,
            l.t("Offene Datenfelder", "Dati mancanti"),
            q.missing_fields.len().to_string(),
        );
        pair(
            ui,
            l.t("Formular", "Modulo"),
            if q.form_ready {
                FORM_VERSION
            } else {
                l.t("Offen", "Aperto")
            },
        );
    }
}
impl Draft {
    pub(super) fn report(&mut self, cfg: &Settings, run: &Run) -> Report {
        let mut next = cfg.clone();
        next.application = self.data.clone();
        next.application.normalize();
        let available =
            next.application.form.is_some() && *self.available.get_or_insert_with(app::registered);
        app::assess_with_form(&next, &run.plan.fields, &run.result, available)
    }
    pub(super) fn documents(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        cfg: &mut Settings,
        run: &Run,
    ) -> bool {
        let Some(_) = self.data.code else {
            note(
                ui,
                l.t(
                    "Zuerst das Verfahren auswählen.",
                    "Selezionare prima la procedura.",
                ),
                false,
            );
            return false;
        };
        let dirty = self.dirty();
        let mut docs = self.data.requirements(l);
        docs.sort_by_key(|r| r.phase);
        let status = &run.result.review;
        let mut changed = false;
        if dirty {
            note(
                ui,
                l.t(
                    "Entwurf vor der Zuordnung übernehmen.",
                    "Applicare la bozza prima di associare gli allegati.",
                ),
                true,
            );
        }
        let mut phase = 0;
        for d in docs {
            if phase != d.phase {
                phase = d.phase;
                ui.add_space(9.);
                tag(
                    ui,
                    match phase {
                        1 => l.t("Antrag", "Domanda"),
                        2 => l.t("Ausführung", "Esecuzione"),
                        _ => l.t("Abschluss", "Conclusione"),
                    },
                );
            }
            let id = d.id.as_str();
            let list = cfg
                .audit
                .evidence
                .get(id)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let scope = app::scope(id, &status.scope, &status.application_scope);
            let fresh = list
                .iter()
                .all(|q| q.scope == scope && app::valid_type(id, &q.name));
            let attached = !list.is_empty();
            let count = list.len();
            let work = matches!(
                id,
                "doc-05" | "doc-06" | "doc-07" | "app-result" | "app-final"
            ) || id == "doc-01" && self.data.form.is_some()
                || match id {
                    "app-b3" => Some(Kind::B3),
                    "app-b4" => Some(Kind::B4),
                    _ => None,
                }
                .is_some_and(|k| {
                    self.data.sheets.get(&k).is_some_and(|s| {
                        s.form.is_some()
                            && app::supplement::assess(k, s, &self.data, &run.plan.fields)
                                .may_fill()
                    })
                });
            let open = self.focus == d.id;
            let xlsx = run
                .result
                .exports
                .iter()
                .find(|q| list.iter().any(|d| q.sha256 == d.sha256));
            let bad = xlsx.is_some_and(|q| q.issue.is_some() || !q.errors.is_empty());
            ui.push_id(id,|ui|{
          let label=app::state(l,d.conditional,work,attached,!fresh,bad);
          let w=ui.available_width();
          let wide=w>=630.;
          let h=if wide{31.}else{48.};
          let (r,_)=ui.allocate_exact_size(vec2(w,h),egui::Sense::hover());
          let press=hit(ui,r,id,&d.title);
          let p=ui.painter();
          if open || press.hovered(){p.rect_filled(r,6,MINT);}
          let x=r.left();
          let y=r.top();
          let t=if wide{31.}else{25.};
          fit(p,boxat(x+7.,y,22.,t),&d.letter,bold(13.),PET);
          fit(p,boxat(x+32.,y,w-if wide{228.}else{58.},t),&d.title,font(13.5),INK);
          let rect=if wide{boxat(r.right()-189.,y,168.,t)}else{boxat(x+32.,y+23.,w-63.,21.)};
          fit(p,rect,label,font(12.5),if bad||!fresh{WARN}else{DIM});
          icon(p,r.right_center()-vec2(12.,0.),if open{"minus"}else{"Plus"},15.,PET);
          p.hline(r.x_range(),r.bottom(),egui::Stroke::new(1_f32,LINE));
          if press.on_hover_text(&d.title).clicked(){
              self.focus=if open{String::new()}else{d.id.clone()};
          }
          if !open{return}
          if let Some(q)=xlsx{for (k,v) in &q.errors{note(ui,&format!("{k}  {v}"),true);}}
          ui.horizontal_wrapped(|ui|{
             ui.hyperlink_to(l.t("Quelle öffnen","Apri fonte"),d.source());
             ui.label(format!("{id}  ·  {}",count));
          });
          if matches!(id,"doc-04"|"doc-20"){
             text(ui,l.t("Die Exportdatei unter „ProCasaClima und XLSX“ mit den Eingaben abgleichen und zuordnen.","Confrontare e associare il file in «ProCasaClima e XLSX»."));
          }else if id=="doc-18"{
             text(ui,l.t("Unter „Nachweise“ die Baustellenfotos den Anschlüssen und Positionen zuordnen.","Associare le foto di cantiere ai nodi e alle posizioni nella sezione documenti."));
          }else if id=="app-dates"{
             text(ui,l.t("Die beiden Termine beim Bauvorhaben eintragen.","Inserire le date nella sezione Intervento."));
          }else if !dirty{
             if self.file.show(ui,l,id,scope,cfg){
                match cfg.audit.validate(){Ok(())=>changed=true,Err(e)=>self.issue=e.to_string()}
             }
          }
          ui.add_space(9.);
       });
        }
        text(ui,l.t("Anzahl und Zuordnung im Projekt. Beim Export werden Dateiinhalt und Prüfsumme geprüft.","Conteggio e associazioni nel progetto. L’esportazione verifica formato e impronta."));
        changed
    }
}
