//! Choose the ventilated plane on a specific revision and physical boundary.
use super::*;
use crate::{library::components::Spec, study::Study};
use egui::{RichText, vec2};
use kh::{
    boundary::{self, Boundary},
    cladding::{self as cl, Selection},
};
use std::collections::BTreeMap;
mod details;

type Key = (String, usize, String);
fn key(s: &Study) -> Key {
    (s.project.uid.clone(), s.selected, s.case().name.clone())
}
#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<Key, Draft>,
}
#[derive(Default)]
struct Draft {
    base: Option<Settings>,
    data: Settings,
    tab: usize,
    focus: Option<String>,
    err: String,
    add: details::Form,
}
impl Draft {
    fn changed(&self) -> bool {
        self.base.as_ref().is_some_and(|v| v != &self.data)
    }
    fn dirty(&self) -> bool {
        self.changed() || self.add.open
    }
    fn reset(&mut self, cfg: &Settings) {
        self.base = Some(cfg.clone());
        self.data = cfg.clone();
        self.err.clear();
        self.add = Default::default();
    }
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, _| d.dirty())
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        s: &Study,
        run: Option<&Run>,
    ) -> Option<Settings> {
        let cfg = Settings::for_case(&s.project, s.case());
        let d = self.variants.entry(key(s)).or_default();
        if !d.dirty() && d.base.as_ref() != Some(&cfg) {
            d.reset(&cfg);
        }
        let conflict = d.base.as_ref() != Some(&cfg);
        let c = s.case();
        let data = run.and_then(|v| v.result.review.cladding.as_ref());
        let mut uses = boundary::uses(c, &cfg)
            .into_iter()
            .filter(|(_, b)| cl::supported(*b))
            .collect::<Vec<_>>();
        let name = |(id, b): &(String, Boundary)| b.key(id);
        uses.sort_by_key(|(id, b)| !b.code(id, &cfg).is_ok_and(cl::ventilated));
        if d.dirty() || conflict {
            let w = (r.width() * 0.32).min(155.);
            let save = boxat(r.right() - w, r.top(), w, 35.);
            let reset = save.translate(vec2(-w - 6., 0.));
            if btn(
                ui,
                reset,
                "cladding-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(&cfg);
                return None;
            }
            if !conflict
                && !d.add.open
                && btn(
                    ui,
                    save,
                    "cladding-save",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                if let Err(e) = cl::validate(c, &d.data) {
                    d.err = e.to_string();
                } else {
                    let mut next = d.data.clone();
                    next.reference = None;
                    next.surfaces_confirmed = false;
                    d.reset(&next);
                    return Some(next);
                }
            }
            fit(
                ui.painter(),
                boxat(r.left(), r.top(), reset.left() - r.left() - 5., 35.),
                if conflict {
                    l.t("Stand geändert", "Revisione diversa")
                } else if d.add.open {
                    l.t("Schicht ergänzen", "Completa strato")
                } else {
                    l.t("Entwurf", "Bozza")
                },
                bold(14.),
                WARN,
            );
            r.min.y += 43.;
        }
        let mut u = sub(ui, boxat(r.left(), r.top(), r.width(), 38.), "cladding-nav");
        let labels = [
            l.t("Übersicht", "Riepilogo"),
            l.t("Schichten", "Strati"),
            l.t("Ergänzungen", "Integrazioni"),
        ];
        if d.add.open {
            tag(
                &mut u,
                l.t("Material der Bekleidung", "Materiale del rivestimento"),
            );
        } else {
            chip(&mut u, &labels, &mut d.tab, "cladding-tabs");
        }
        r.min.y += 44.;
        let ix = uses
            .iter()
            .position(|v| Some(&name(v)) == d.focus.as_ref())
            .unwrap_or_default();
        if !uses.is_empty() && !d.add.open {
            d.focus = Some(name(&uses[ix]));
        }
        let ext = d
            .data
            .cladding
            .keys()
            .filter(|k| cfg.envelope_manual || !uses.iter().any(|v| &name(v) == *k))
            .cloned()
            .collect::<Vec<_>>();
        if !ext.is_empty() || cfg.envelope_manual || uses.is_empty() {
            let mut u = sub(ui, r, "cladding-correction");
            note(&mut u,l.t("Hinterlüftung braucht eine Außenfläche aus dem Modell. Zuordnung und Bauteilrevision prüfen.","Serve una superficie esterna del modello. Verificare associazione e revisione dell’elemento."),true);
            for k in ext {
                if row(
                    &mut u,
                    &k,
                    "X",
                    &format!(
                        "{} · {k}",
                        l.t("Verwaisten Eintrag lösen", "Rimuovi voce non associata")
                    ),
                ) {
                    d.data.cladding.remove(&k);
                }
            }
            return None;
        }
        if d.tab == 0 {
            let summary = data;
            let mut top = sub(
                ui,
                boxat(r.left(), r.top(), r.width(), 62.),
                "cladding-info",
            );
            text(&mut top,l.t("U in W/(m²K). Aufbau wählen und die Schichtgrenze für hinterlüftete Bauteile festlegen.","U in W/(m²K). Scegliere la stratigrafia e definire il confine termico per gli elementi ventilati."));
            r.min.y += 56.;
            let compact = r.width() < 602.;
            let cols = if compact {
                vec![
                    (l.t("Bauteil", "Elemento"), 0.29),
                    ("U · BP", 0.23),
                    ("U · PCC", 0.23),
                    (l.t("Prüfung", "Verifica"), 0.25),
                ]
            } else {
                vec![
                    (l.t("Bauteil", "Elemento"), 0.20),
                    (l.t("Typ", "Tipo"), 0.30),
                    ("KIONOV", 0.14),
                    ("ProCasaClima", 0.18),
                    (l.t("Prüfung", "Verifica"), 0.18),
                ]
            };
            let rows = uses
                .iter()
                .map(|(id, b)| {
                    let key = b.key(id);
                    let result = summary.and_then(|s| s.rows.iter().find(|q| q.key == key));
                    let code = b.code(id, &d.data).unwrap_or_default();
                    let mut row = vec![key.clone()];
                    if !compact {
                        row.push(boundary::title(code, l).into());
                    }
                    row.push(opt(
                        l,
                        result.and_then(|q| q.resistance.map(|r| r.u)),
                        4,
                        "",
                    ));
                    row.push(opt(l, result.and_then(|q| q.program), 3, ""));
                    let dirty = cfg.cladding.get(&key) != d.data.cladding.get(&key)
                        || cfg.types.get(&key) != d.data.types.get(&key);
                    row.push(
                        if dirty {
                            l.t("Entwurf", "Bozza")
                        } else if let Some(q) = result {
                            if q.check() {
                                l.t("Gleich", "Uguale")
                            } else {
                                l.t("Prüfen", "Verificare")
                            }
                        } else {
                            "–"
                        }
                        .into(),
                    );
                    row
                })
                .collect::<Vec<_>>();
            if let Some(i) = table(ui, r, "ventilated-parts", &cols, &rows, Some(ix)) {
                d.focus = Some(name(&uses[i]));
                d.tab = 1;
            }
            return None;
        }
        panel(ui.painter(), r);
        let mut u = sub(ui, r.shrink(14.), "cladding-pane");
        let (id, b) = &uses[ix];
        let k = b.key(id);
        let spec = &c.parts.products[id];
        ScrollArea::vertical().id_salt(("cladding-detail",&c.name,d.tab,&d.focus,d.add.open)).auto_shrink([false,false]).show(&mut u,|ui|{
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().interact_size.y=32.;
            if !d.add.open{
                if row(ui,"cladding-back","back",l.t("Zur Übersicht","Torna al riepilogo"))||ui.input(|a|a.key_pressed(egui::Key::Escape)){
                    d.tab=0;return;
                }
            }
            heading(ui,&format!("{} · {id}",b.title(l)));
            if conflict{note(ui,l.t("Stand geändert. Entwurf vor der weiteren Bearbeitung verwerfen.","Revisione cambiata. Eliminare la bozza prima di proseguire."),true);}
            if !d.err.is_empty(){note(ui,&d.err,true);}
            let result=data.and_then(|s|s.rows.iter().find(|v|v.key==k));
            if d.tab==2{
                d.extras(ui,l,c,spec,&k,*b,id);
            }else{
                d.section(ui,l,*b,id,spec,result);
            }
            if d.changed(){note(ui,l.t("Bei Übernahme die Hüllmaße und den Vergleich mit Excel erneut prüfen.","Dopo l’applicazione verificare di nuovo le misure e il confronto con Excel."),true);}
        });
        None
    }
}
