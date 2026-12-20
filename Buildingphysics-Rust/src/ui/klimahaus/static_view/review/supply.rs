use super::generator::form::{choice, opt};
use super::sun::tri;
use super::*;
use review::{
    generator::Stage,
    supply::{Machine, Scope, Summary, Survey, Use},
};

#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    pub(super) service: usize,
    device: u32,
    filter: usize,
}
pub(super) fn count(
    ui: &mut Ui,
    l: Lang,
    name: &str,
    v: &mut Option<usize>,
    min: usize,
    max: usize,
) {
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            let mut active = v.is_some();
            if ui
                .checkbox(&mut active, "")
                .on_hover_text(l.t("Angabe ein- oder ausschalten", "Attiva o disattiva il dato"))
                .changed()
            {
                *v = active.then_some(min);
            }
            let w = (ui.available_width() - if active { 121. } else { 0. }).max(48.);
            let label = egui::Label::new(egui::RichText::new(name).color(DIM).font(font(13.)))
                .truncate()
                .halign(egui::Align::LEFT)
                .sense(egui::Sense::click());
            if ui.add_sized([w, 30.], label).on_hover_text(name).clicked() && !active {
                *v = Some(min);
            }
            if let Some(n) = v {
                ui.add_sized(
                    [110., 30.],
                    egui::DragValue::new(n)
                        .speed(1.)
                        .range(min..=max)
                        .clamp_existing_to_range(false),
                );
            }
        });
    });
}
fn proof(ui: &mut Ui, l: Lang, v: &mut String) {
    field(ui, l.t("Beleg oder Begründung", "Prova o motivazione"), v);
}
impl Editor {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        run: &Run,
        settings: &Settings,
    ) {
        let Some(s) = run.result.review.supply.as_ref() else {
            return;
        };
        let cfg = &mut a.supply;
        ui.horizontal_wrapped(|ui| {
            for (i, key) in [
                l.t("Bilanz", "Bilancio"),
                l.t("Regelung", "Regolazione"),
                l.t("Leitungen", "Tubazioni"),
                l.t("Speicher", "Accumuli"),
                l.t("Hilfsgeräte", "Ausiliari"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.page, i, key);
            }
        });
        if *cfg != settings.audit.supply
            || a.target != settings.audit.target
            || a.generators != settings.audit.generators
        {
            note(
                ui,
                l.t(
                    "Bilanz und Prüfungen zeigen die zuletzt übernommenen Daten.",
                    "Bilancio e verifiche mostrano gli ultimi dati applicati.",
                ),
                false,
            );
        }
        ui.add_space(6.);
        match self.page {
            0 => {
                pair(
                    ui,
                    l.t("Hilfsenergie", "Energia ausiliaria"),
                    if s.detailed {
                        l.t("Detailliert", "Dettagliato")
                    } else {
                        l.t("Pauschal", "Semplificato")
                    },
                );
                for (id, key) in [
                    (46, Use::Heat.name(l)),
                    (87, Use::Cool.name(l)),
                    (103, Use::Water.name(l)),
                    (108, l.t("Solarthermie", "Solare termico")),
                    (125, l.t("Lüftung", "Ventilazione")),
                ] {
                    let n = |col: char| {
                        s.indicators
                            .get(&format!("{col}{id}"))
                            .map_or("–".to_owned(), |v| l.num(*v, 2))
                    };
                    pair(ui, key, format!("I · {}     J · {} kWh/a", n('I'), n('J')));
                }
                text(ui,l.t("I und J sind die beiden Standortspalten in ProCasaClima. Leistungen und Laufzeiten unter Hilfsenergie bearbeiten.","I e J indicano le due colonne climatiche di ProCasaClima. Modificare potenze e orari in Energia ausiliaria."));
                generator::findings(ui, l, &s.checks, &mut self.filter);
            }
            1 => control(ui, l, s, cfg),
            2 | 3 => {
                let tank = self.page == 3;
                if tank && self.service == 1 {
                    self.service = 0;
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, k) in Use::ALL.into_iter().enumerate() {
                        if !tank || k != Use::Cool {
                            ui.selectable_value(&mut self.service, i, k.name(l));
                        }
                    }
                });
                let key = Use::ALL[self.service];
                ui.push_id((key.code(), tank), |ui| {
                    if tank {
                        storage(ui, l, s, cfg, key);
                    } else {
                        pipes(ui, l, s, cfg, key);
                    }
                });
            }
            _ => self.machines(ui, l, s, cfg),
        }
    }
    fn machines(&mut self, ui: &mut Ui, l: Lang, s: &Summary, q: &mut Survey) {
        tri(
            ui,
            l,
            l.t("Alle Hilfsgeräte erfasst", "Censimento ausiliari completo"),
            &mut q.complete,
        );
        if self.device == 0 {
            self.device = s.machines.first().map_or(18, |v| v.row);
        }
        let label = |r: u32| {
            let mut k = Machine::label(r, l);
            if let Some(n) = s.machines.iter().find(|x| x.row == r).and_then(|v| v.watts) {
                k.push_str(&format!(" · {} W", l.num(n, 1)));
            } else if q.machines.contains_key(&r) {
                k.push_str(" · ✓");
            }
            k
        };
        ComboBox::from_id_salt("auxiliary-device")
            .width(ui.available_width() - 10.)
            .selected_text(label(self.device))
            .height(300.)
            .show_ui(ui, |ui| {
                for active in [true, false] {
                    for r in 18..=99 {
                        if Machine::role(r).is_some()
                            && (q.machines.contains_key(&r)
                                || s.machines.iter().any(|v| v.row == r))
                                == active
                        {
                            ui.selectable_value(&mut self.device, r, label(r));
                        }
                    }
                }
            });
        let r = self.device;
        let Some((_, fan)) = Machine::role(r) else {
            return;
        };
        let m = s.machines.iter().find(|x| x.row == r && x.active);
        let mut v = q.machines.get(&r).cloned().unwrap_or_default();
        let initial = v.clone();
        ui.push_id(r,|ui|{
            if let Some(m)=m{
                let desc=match m.automatic{Some(true)=>l.t("Variabel","Variabile"),Some(false)=>l.t("Konstant","Costante"),_=>"–"};
                pair(ui,l.t("Drehzahl","Velocità"),desc);
                if let Some(h)=m.hours{pair(ui,l.t("Betriebszeit","Funzionamento"),format!("{} h",l.num(h,1)));}
            }else{
                note(ui,if s.detailed{l.t("Keine wirksame Leistung in dieser Zeile. Angaben unter Hilfsenergie prüfen.","Riga senza potenza attiva. Verificare Energia ausiliaria.")}else{l.t("Bei pauschaler Bilanz dienen die Angaben der Geräteprüfung.","Con bilancio semplificato i dati servono per la verifica del dispositivo.")},false);
            }
            if !s.new{choice(ui,l,"stage",&mut v.stage,Stage::ALL,Stage::label);}
            if !fan{
                if v.stage==Stage::Retained&&!s.new{tri(ui,l,l.t("Hauptsteigleitung","Montante principale"),&mut v.riser);}
                opt(ui,l,l.t("Energieeffizienzindex","Indice di efficienza energetica"),&mut v.eei,"EEI",0.001,100.);
                tri(ui,l,l.t("Kennzeichnung nach 622/2012","Marcatura secondo 622/2012"),&mut v.marked);
                if !s.new{
                    tri(ui,l,l.t("Effizienzklasse A","Classe di efficienza A"),&mut v.class_a);
                    if matches!(r,91..=93){tri(ui,l,l.t("Zeitschaltung mit täglicher Unterbrechung","Temporizzatore con arresto giornaliero"),&mut v.timer);}
                }
            }else if m.is_none(){tri(ui,l,l.t("Modulierender Ventilator","Ventilatore modulante"),&mut v.modulated);}
            proof(ui,l,&mut v.reference);
        });
        if v != initial {
            q.machines.insert(r, v);
        }
        if q.machines.contains_key(&r)
            && row(
                ui,
                "kh-aux-drop",
                "History",
                l.t("Gerätebeleg entfernen", "Rimuovi dati del dispositivo"),
            )
        {
            q.machines.remove(&r);
        }
    }
}

fn control(ui: &mut Ui, l: Lang, s: &Summary, q: &mut Survey) {
    choice(
        ui,
        l,
        "scope",
        &mut q.scope,
        &[
            Scope::Unknown,
            Scope::Building,
            Scope::Unit,
            Scope::CentralUnit,
        ],
        Scope::label,
    );
    if matches!(q.scope, Scope::Building | Scope::Unknown) {
        tri(
            ui,
            l,
            l.t("Zentralheizung", "Impianto centralizzato"),
            &mut q.central,
        );
    }
    count(ui, l, l.t("Geschosse", "Piani"), &mut q.floors, 1, 9999);
    count(
        ui,
        l,
        l.t("Wärmemengenzähler", "Contatori di calore"),
        &mut q.meter_count,
        0,
        100000,
    );
    if !s.new {
        tri(
            ui,
            l,
            l.t("Wärmeerzeuger ersetzt", "Generatore sostituito"),
            &mut q.replacement,
        );
        tri(
            ui,
            l,
            l.t(
                "Verteiler an jedem Heizkörper",
                "Ripartitori su ogni radiatore",
            ),
            &mut q.allocators,
        );
        tri(
            ui,
            l,
            l.t(
                "Heizkörper direkt an Steigleitungen",
                "Radiatori collegati direttamente alle colonne",
            ),
            &mut q.direct,
        );
        tri(
            ui,
            l,
            l.t(
                "Wärmeabgabe mit geringer Trägheit",
                "Terminali a bassa inerzia",
            ),
            &mut q.inertia_low,
        );
        if s.repair {
            ui.checkbox(
                &mut q.documented_exception,
                l.t(
                    "Technisches Hindernis dokumentiert",
                    "Impedimento tecnico documentato",
                ),
            );
        }
    } else {
        tri(
            ui,
            l,
            l.t(
                "Lastabhängiger Vorlauf je Erzeuger",
                "Mandata secondo il carico per generatore",
            ),
            &mut q.load_control,
        );
    }
    tri(
        ui,
        l,
        l.t(
            "Witterungs- oder Rücklaufregelung mit Außenfühler",
            "Regolazione climatica o sul ritorno con sonda esterna",
        ),
        &mut q.sensor_north,
    );
    tri(
        ui,
        l,
        l.t(
            "Raumfühler und zwei Temperaturstufen in 24 h",
            "Sonda ambiente e due livelli in 24 ore",
        ),
        &mut q.schedule,
    );
    tri(
        ui,
        l,
        l.t(
            "Wochen- oder Monatsprogramm",
            "Programma settimanale o mensile",
        ),
        &mut q.weekly,
    );
    tri(
        ui,
        l,
        l.t(
            "Automatische Regelung je Raum oder Zone",
            "Regolazione automatica per locale o zona",
        ),
        &mut q.local,
    );
    tri(
        ui,
        l,
        l.t("Zusätzliche Luftheizung", "Ulteriore riscaldamento ad aria"),
        &mut q.air,
    );
    tri(
        ui,
        l,
        l.t("Zusätzliche Befeuchtung", "Umidificazione aggiuntiva"),
        &mut q.humidity,
    );
    if s.humidity || q.humidity == Some(true) {
        tri(
            ui,
            l,
            l.t(
                "Abschaltung über Feuchtefühler",
                "Arresto mediante sensore di umidità",
            ),
            &mut q.humidistat,
        );
    }
    proof(ui, l, &mut q.reference);
}
fn pipes(ui: &mut Ui, l: Lang, s: &Summary, q: &mut Survey, k: Use) {
    let mut v = q.pipes.get(&k).cloned().unwrap_or_default();
    let initial = v.clone();
    tri(
        ui,
        l,
        l.t("Leitungen vorhanden", "Tubazioni presenti"),
        &mut v.present,
    );
    if v.present != Some(false) {
        if !s.new {
            choice(ui, l, "stage", &mut v.stage, Stage::ALL, Stage::label);
        }
        tri(
            ui,
            l,
            l.t("Alle Leitungen gedämmt", "Tutte le condotte isolate"),
            &mut v.all_pipes,
        );
        if !s.new && v.stage == Stage::Retained {
            tri(
                ui,
                l,
                l.t(
                    "Zugängliche Leitungen gedämmt",
                    "Condotte accessibili isolate",
                ),
                &mut v.accessible,
            );
        }
        tri(
            ui,
            l,
            l.t(
                "Hydraulischer Abgleich geprüft",
                "Bilanciamento idraulico verificato",
            ),
            &mut v.balanced,
        );
        proof(ui, l, &mut v.reference);
    }
    if v != initial {
        if v == Default::default() {
            q.pipes.remove(&k);
        } else {
            q.pipes.insert(k, v);
        }
    }
}
fn storage(ui: &mut Ui, l: Lang, s: &Summary, q: &mut Survey, k: Use) {
    let mut v = q.tanks.get(&k).cloned().unwrap_or_default();
    let initial = v.clone();
    if let Some(site) = s.sites.get(&k) {
        pair(ui, l.t("Aufstellung", "Posizione"), site.name(l));
    } else {
        text(
            ui,
            l.t(
                "Kein aktiver Speicher. Aufstellung und Dicke in der Anlagentechnik wählen.",
                "Nessun accumulo attivo. Impostare posizione e spessore in Impianti tecnici.",
            ),
        );
    }
    if !s.new {
        choice(ui, l, "stage", &mut v.stage, Stage::ALL, Stage::label);
        tri(
            ui,
            l,
            l.t("Speicher der Solaranlage", "Accumulo dell’impianto solare"),
            &mut v.solar,
        );
    }
    let mm = s.thickness.get(&k).copied();
    if let Some(n) = mm {
        pair(
            ui,
            l.t("Dämmstärke im Rechenblatt", "Spessore isolante nel foglio"),
            format!("{} mm", l.num(n, 1)),
        );
    }
    opt(
        ui,
        l,
        l.t("Wärmeleitfähigkeit", "Conduttività termica"),
        &mut v.lambda,
        "W/(m·K)",
        0.0001,
        100.,
    );
    opt(
        ui,
        l,
        l.t("Dämmstärke laut Datenblatt", "Spessore da scheda tecnica"),
        &mut v.mm,
        "mm",
        0.,
        10000.,
    );
    opt(
        ui,
        l,
        l.t("Deklarierter Widerstand", "Resistenza dichiarata"),
        &mut v.resistance,
        "m²K/W",
        0.,
        10000.,
    );
    if let Some((mm, lm)) = mm.or(v.mm).zip(v.lambda).filter(|(_, lm)| *lm > 0.) {
        pair(
            ui,
            l.t("Berechnet aus Dicke und λ", "Calcolo con spessore e λ"),
            format!("{} m²K/W", l.num(mm * 0.001 / lm, 3)),
        );
    }
    proof(ui, l, &mut v.reference);
    if v != initial {
        if v == Default::default() {
            q.tanks.remove(&k);
        } else {
            q.tanks.insert(k, v);
        }
    }
    if q.tanks.contains_key(&k)
        && row(
            ui,
            "kh-tank-drop",
            "History",
            l.t("Speicherbeleg entfernen", "Rimuovi dati dell’accumulo"),
        )
    {
        q.tanks.remove(&k);
    }
}
