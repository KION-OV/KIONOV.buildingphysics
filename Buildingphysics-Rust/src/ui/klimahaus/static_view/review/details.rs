use super::*;
use review::seals::{self, Opening, Status};
use sun::tri;
pub(super) mod balance;
mod thermal;
mod transfer;
#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    pub(super) start_at_top: bool,
    selected: usize,
    thermal: thermal::Editor,
    transfer: transfer::Editor,
}
impl Editor {
    pub(super) fn overview_key(&self) -> usize {
        self.thermal.overview_key()
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &crate::model::Case,
        cfg: &Settings,
        a: &mut review::Audit,
        run: &Run,
    ) {
        let small = ui.available_width() < 635.;
        chip(
            ui,
            &[
                if small {
                    l.t("Kästen", "Cassonetti")
                } else {
                    l.t("Rollladenkästen", "Cassonetti")
                },
                if small {
                    l.t("Türen", "Porte")
                } else {
                    l.t("Eingangstüren", "Porte d’ingresso")
                },
                l.t("Anschlüsse", "Nodi"),
                if small {
                    l.t("Temperatur", "Temperatura")
                } else {
                    l.t("Temperaturen", "Temperature")
                },
                l.t("U-Werte", "Valori U"),
                l.t("Bilanz", "Bilancio"),
            ],
            &mut self.page,
            "seal-groups",
        );
        if self.thermal.focus(
            ui,
            l,
            c,
            cfg,
            a,
            run,
            &mut self.page,
            &mut self.start_at_top,
        ) {
            return;
        }
        if self.page != 3 {
            self.thermal.group = None;
        }
        if self.thermal.overview(ui, l, c, cfg, a, run, self.page) {
            return;
        }
        if self.page == 5 {
            if let Some(key) = balance::show(ui, l, run, &mut a.joints) {
                self.page = 3;
                self.thermal.restrict(key);
                self.start_at_top = true;
                ui.ctx().request_repaint();
            }
            return;
        }
        if self.thermal.group.is_some()
            && row(
                ui,
                "joint-ledger",
                "back",
                l.t("Zur Wärmebrückenbilanz", "Bilancio dei ponti termici"),
            )
        {
            self.thermal.group = None;
            self.page = 5;
            ui.ctx().request_repaint();
            return;
        }
        if self.page == 4 {
            self.transfer.show(ui, l, run);
            return;
        }
        if self.page >= 2 {
            self.thermal.show(ui, l, c, cfg, a, run, self.page == 3);
            return;
        }
        let window = self.page == 0;
        let items = seals::inventory(c, a)
            .into_iter()
            .filter(|q| q.window == window)
            .collect::<Vec<_>>();
        let count = items.iter().filter(|q| q.status != Status::Unknown).count();
        let repair = a.target == Target::Renovation;
        ui.add_space(8.);
        if items.is_empty() {
            text(
                ui,
                l.t(
                    "Keine passende Öffnung in der beheizten Hülle.",
                    "Nessuna apertura pertinente nell’involucro riscaldato.",
                ),
            );
            return;
        }
        let status = |q: &seals::Entry| {
            format!(
                "{} · R{} · W-{} · {}",
                q.key,
                q.room,
                q.wall,
                q.status.label(l, q.window)
            )
        };
        self.selected = self.selected.min(items.len() - 1);
        ui.horizontal_wrapped(|ui| {
            let title = if window {
                l.t("Fenster erfasst", "Finestre rilevate")
            } else {
                l.t("Türen erfasst", "Porte rilevate")
            };
            text(ui, &format!("{} / {} · {title}", count, items.len()));
            if count != items.len()
                && ui
                    .button(l.t("Nächste offene Position", "Prossima posizione aperta"))
                    .clicked()
            {
                self.selected = (1..=items.len())
                    .map(|i| (i + self.selected) % items.len())
                    .find(|i| items[*i].status == Status::Unknown)
                    .unwrap_or_default();
            }
        });
        egui::ComboBox::from_id_salt(("seal-list", window))
            .width(ui.available_width() - 12.)
            .selected_text(status(&items[self.selected]))
            .show_ui(ui, |ui| {
                for (i, q) in items.iter().enumerate() {
                    ui.selectable_value(&mut self.selected, i, status(q));
                }
            });
        let item = &items[self.selected];
        let key = &item.key;
        let mut d = a.openings.get(key).cloned().unwrap_or_default();
        let old = d.clone();
        ui.push_id(key,|ui|{
            if !repair{
                text(ui,l.t("Bestandsprüfung unter Annahmen mit KlimaHaus R aktivieren. Angaben zum Anschluss gelten auch im Neubau.","Per la verifica dell’esistente selezionare CasaClima R nelle ipotesi. I dati del nodo valgono anche per il nuovo."));
            }
            heading(ui,if window{l.t("5.4.2 · Kasten am Fenster","5.4.2 · Cassonetto della finestra")}else{l.t("5.4.3 · Eingangstür","5.4.3 · Porta d’ingresso")});
            egui::ComboBox::from_id_salt("retain").width(ui.available_width()-12.).selected_text(d.status.label(l,window)).show_ui(ui,|ui|{
                for v in Status::ALL{ui.selectable_value(&mut d.status,v,v.label(l,window));}
            });
            if d.status==Status::Retained{
                if window{
                    tri(ui,l,l.t("Einbaufugen luftdicht","Giunti di posa a tenuta"),&mut d.joints);
                    tri(ui,l,l.t("Revisionsöffnung zum Raum","Ispezione verso l’interno"),&mut d.inner_hatch);
                    if d.inner_hatch==Some(true){
                        tri(ui,l,l.t("Revisionsöffnung luftdicht","Ispezione a tenuta"),&mut d.hatch_tight);
                    }else{d.hatch_tight=None;}
                    tri(ui,l,l.t("Ausreichend gedämmt","Adeguatamente isolato"),&mut d.insulated);
                    if d.insulated==Some(false){text(ui,l.t("Wärmedämmung nachrüsten ist empfohlen.","Si consiglia di migliorare l’isolamento."));}
                }else{
                    tri(ui,l,l.t("Dichtung beidseitig und oben","Guarnizioni ai due lati e in alto"),&mut d.sides);
                    tri(ui,l,l.t("Bodenschwelle vorhanden","Soglia presente"),&mut d.sill);
                    tri(ui,l,l.t("Tür luftdicht","Porta a tenuta"),&mut d.tight);
                }
                if repair{
                    pair(ui,l.t("Luftdichtheit nach Angabe","Tenuta dichiarata"),d.evaluate(window).unwrap_or(Outcome::Missing).label(l));
                }
            }
            if window&&count!=items.len()&&row(ui,"seal-unused","Check",l.t("Übrige offene Fenster ohne Kasten erfassen","Indica senza cassonetto le altre finestre da rilevare")){
                for q in &items{if q.key!=*key&&q.status==Status::Unknown{a.openings.entry(q.key.clone()).or_default().status=Status::Absent}}
            }
            heading(ui,l.t("Unterer Anschluss und Gütesiegel","Nodo inferiore e sigillo"));
            ui.checkbox(&mut d.special_sill,if window{l.t("Schiebe- oder Fenstertür","Porta scorrevole o portafinestra")}else{l.t("Schiebetür oder niedrige Schwelle","Porta scorrevole o soglia bassa")});
            if window||d.status!=Status::Absent{
                ui.checkbox(&mut d.certified,if window{l.t("KlimaHaus QualitätsFenster","Finestra Qualità CasaClima")}else{l.t("KlimaHaus QualitätsTür","Porta Qualità CasaClima")});
            }else{d.certified=false;}
            field(ui,l.t("Bauteilnachweis oder Foto","Documento o foto dell’elemento"),&mut d.reference);
        });
        if d != old {
            if d == Opening::default() {
                a.openings.remove(key);
            } else {
                a.openings.insert(key.clone(), d);
            }
        }
    }
}
