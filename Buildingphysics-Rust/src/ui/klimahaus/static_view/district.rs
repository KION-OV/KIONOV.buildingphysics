use super::review::tri;
use super::*;
use crate::study::Study;
use egui::{TextEdit, vec2};
use kh::district::{self as net, Catalogue, Record, Selection, Summary, catalogue};
use std::collections::BTreeMap;
mod detail;

#[derive(Default)]
pub(super) struct Editor {
    drafts: BTreeMap<(String, usize, String), Draft>,
    list: Option<Catalogue>,
    attempted: bool,
    error: String,
    #[cfg(not(windows))]
    path: String,
}
#[derive(Default)]
struct Draft {
    base: Option<Option<Selection>>,
    selection: Option<Selection>,
    tab: usize,
    kw: String,
    query: String,
    clear: bool,
    issue: String,
}
impl Draft {
    fn reset(&mut self, cfg: &Settings) {
        self.base = Some(cfg.district.clone());
        self.selection = cfg.district.clone();
        self.kw = self
            .selection
            .as_ref()
            .map(|q| q.kw)
            .or_else(|| {
                cfg.fields
                    .get(&format!("{}!J188", kh::HEAT))
                    .and_then(Input::number)
            })
            .map(|x| x.to_string().replace('.', ","))
            .unwrap_or_default();
        self.clear = false;
        self.issue.clear();
    }
    fn dirty(&self) -> bool {
        self.base.as_ref().is_some_and(|s| s != &self.selection)
    }
    fn accept(&mut self, mut cfg: Settings) -> anyhow::Result<Settings> {
        if let Some(q) = &self.selection {
            anyhow::ensure!(q.verified()?, "ZIP / XLSX · {}", catalogue::VERSION);
            if self.clear {
                for addr in net::CELLS {
                    cfg.fields.remove(&format!("{}!{addr}", kh::HEAT));
                }
            }
            q.check_manual(&cfg)?;
        }
        cfg.district = self.selection.clone();
        self.reset(&cfg);
        Ok(cfg)
    }
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.drafts, |d, _| d.dirty())
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        run: Option<&Run>,
        refresh: &mut bool,
    ) -> Option<Settings> {
        if !self.attempted {
            self.attempted = true;
            match Catalogue::local() {
                Ok(q) => self.list = q,
                Err(e) => self.error = e.to_string(),
            }
        }
        let cfg = Settings::for_case(&s.project, s.case());
        let d = self
            .drafts
            .entry((s.project.uid.clone(), s.selected, s.case().name.clone()))
            .or_default();
        if d.base.is_none() || !d.dirty() && d.base.as_ref() != Some(&cfg.district) {
            d.reset(&cfg);
        }
        let conflict = d.base.as_ref() != Some(&cfg.district);
        let dirty = d.dirty();
        let mut title = boxat(r.left(), r.top(), r.width(), 34.);
        if dirty || conflict {
            let width = (r.width() * 0.32).min(135.);
            let save = boxat(r.right() - width, r.top(), width, 34.);
            let reset = save.translate(vec2(-width - 6., 0.));
            title.max.x = reset.left() - 6.;
            if btn(
                ui,
                reset,
                "district-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(&cfg);
                ui.ctx().request_repaint();
                return None;
            }
            if !conflict
                && btn(
                    ui,
                    save,
                    "district-apply",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                match d.accept(cfg.clone()) {
                    Ok(next) => return Some(next),
                    Err(e) => {
                        d.issue = e.to_string();
                        d.tab = 1;
                    }
                }
            }
        }
        let label = if dirty {
            l.t("Entwurf", "Bozza")
        } else {
            l.t("Fernwärme", "Teleriscaldamento")
        };
        let code = d
            .selection
            .as_ref()
            .map(|x| format!("   ·   COD {}", x.network.code))
            .unwrap_or_default();
        fit(
            ui.painter(),
            title,
            &format!("{label}   ·   {}{code}", s.case().name),
            bold(15.),
            if dirty { WARN } else { INK },
        );
        let mut body = r;
        body.min.y += 40.;
        let mut u = sub(ui, body, "district-page");
        u.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, LINE);
        u.spacing_mut().interact_size.y = 30.;
        chip(
            &mut u,
            &[
                l.t("Netz", "Rete"),
                l.t("Anschluss", "Allaccio"),
                l.t("Bilanz", "Bilancio"),
                l.t("Quelle", "Fonte"),
            ],
            &mut d.tab,
            "district-tabs",
        );
        if conflict {
            note(
                &mut u,
                l.t(
                    "Gespeicherte Eingabe geändert. Entwurf prüfen und verwerfen.",
                    "Valori salvati modificati. Verificare e annullare la bozza.",
                ),
                true,
            );
        }
        if !d.issue.is_empty() {
            note(&mut u, &d.issue, true);
        }
        if !self.error.is_empty() {
            note(&mut u, &self.error, true);
        }
        u.add_space(6.);
        let summary = run.and_then(|a| a.result.review.district.as_ref());
        ScrollArea::vertical().id_salt(("district-scroll",s.selected,d.tab)).auto_shrink([false,false]).show(&mut u,|ui|{
            ui.set_min_width(ui.available_width());
            match d.tab{
                0 if self.list.is_some()=>{
                    let place=run.map(|q|q.result.string("climate")).unwrap_or_default();
                    d.choose(ui,l,self.list.as_ref().unwrap(),&place);
                }
                1=>d.connection(ui,l,&cfg,run),
                2 if dirty=>note(ui,l.t("Netzdaten übernehmen, um die Bilanz neu zu berechnen.","Applicare le modifiche alla rete per ricalcolare il bilancio."),false),
                2=>detail::result(ui,l,summary),
                _=>{
                    heading(ui,l.t("Fernwärmenetze in Südtirol","Reti di teleriscaldamento in Alto Adige"));
                    ui.hyperlink_to(format!("{}   ·   {}",l.t("Liste der Agentur","Elenco dell’Agenzia"),catalogue::VERSION),catalogue::URL);
                    text(ui,l.t("Das ZIP oder die XLSX-Datei der Agentur einmal auswählen. Die Liste bleibt lokal auf diesem Gerät. Im Projekt wird die gewählte Zuordnung gespeichert.","Selezionare una volta il file ZIP o XLSX dell’Agenzia. L’elenco resta su questo dispositivo. Il progetto memorizza la riga scelta."));
                    if let Some(list)=&self.list{
                        pair(ui,l.t("Gemeindezuordnungen","Abbinamenti ai comuni"),list.0.len().to_string());
                        pair(ui,"SHA-256 · XLSX",format!("{}…{}",&catalogue::XLSX[..12],&catalogue::XLSX[56..]));
                    }
                    #[cfg(not(windows))]
                    ui.add(TextEdit::singleline(&mut self.path).desired_width(f32::INFINITY).hint_text(l.t("Lokaler Pfad zur Liste","Percorso locale elenco")));
                    if row(ui,"district-register","Folder",l.t("ZIP oder XLSX wählen","Scegli ZIP o XLSX")){
                        #[cfg(windows)]
                        let file=rfd::FileDialog::new().add_filter("ZIP / XLSX",&["zip","xlsx"]).pick_file();
                        #[cfg(not(windows))]
                        let file=Some(self.path.trim().trim_matches('"')).filter(|v|!v.is_empty()&&!v.starts_with("//")&&!v.contains("://")).map(PathBuf::from);
                        if let Some(file)=file {
                            match Catalogue::register(&file){
                                Ok(list)=>{self.list=Some(list);self.error.clear();d.tab=0;*refresh=true;ui.ctx().request_repaint();}
                                Err(e)=>self.error=e.to_string(),
                            }
                        }
                    }
                    text(ui,l.t("Gültigkeit und Zuordnung der Kennwerte beim Betreiber prüfen. Eine Effizienzeinstufung bestätigt weder den Anschluss noch den Deckungsanteil.","Confermare validità e attribuzione dei valori con il gestore. La qualifica di efficienza non attesta l’allacciamento né la quota coperta."));
                }
            }
        });
        None
    }
}
