use super::generator::form::{choice, opt};
use super::sun::tri;
use super::supply::count;
use super::*;
use review::generator::Stage;
use review::mechanical::{Catalogue, Hours, Kind, Reading, Source, Summary, Unit};
use std::sync::mpsc::Receiver;
mod source;
#[derive(Default)]
pub(super) struct Editor {
    pub(super) device: u8,
    pub(super) page: usize,
    filter: usize,
    query: String,
    #[cfg(not(windows))]
    path: String,
    catalogue: Option<Catalogue>,
    loader: Option<Receiver<Result<Catalogue, String>>>,
    error: String,
}
fn number(l: Lang, v: Option<f64>) -> String {
    v.map_or("–".to_owned(), |v| l.num(v, 3))
}
impl Editor {
    pub(super) fn clear(&mut self) {
        self.device = 0;
        self.page = 0;
        self.error.clear();
        self.filter = 0;
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &crate::model::Case,
        a: &mut review::Audit,
        run: &Run,
        cfg: &Settings,
    ) {
        let Some(s) = run.result.review.mechanical.as_ref() else {
            return;
        };
        let current = a == &cfg.audit;
        let devices = &mut a.mechanical.devices;
        if self.device == 0 {
            self.device = s.rows.first().map_or(1, |r| r.number);
        }
        let label = |n: u8| {
            let i = n as usize - 1;
            let name = devices
                .get(&n)
                .map(Unit::title)
                .filter(|x| !x.is_empty())
                .unwrap_or_default();
            let kind = if kh::services::thermo(i) {
                l.t("Mit Wärmepumpe", "Con pompa di calore")
            } else {
                l.t("Lüftungsgerät", "Unità VMC")
            };
            let desc = if name.is_empty() { kind } else { &name };
            let rate = s
                .rows
                .iter()
                .find(|r| r.number == n)
                .and_then(|r| r.flow)
                .map_or_else(String::new, |v| {
                    let source = if current {
                        ""
                    } else {
                        l.t("Bilanz ", "Bilancio ")
                    };
                    format!(" · {source}{} m³/h", l.num(v, 1))
                });
            format!("V{n} · G{} · {desc}{rate}", kh::services::VENT_ROWS[i] + 1)
        };
        ComboBox::from_id_salt("kh-vent-id")
            .selected_text(label(self.device))
            .width(ui.available_width() - 10.)
            .truncate()
            .height(340.)
            .show_ui(ui, |ui| {
                for n in 1..=review::ventilation::UNITS as u8 {
                    ui.selectable_value(&mut self.device, n, label(n));
                }
            });
        ui.horizontal_wrapped(|ui| {
            for (i, key) in [
                l.t("Bilanz", "Bilancio"),
                l.t("Messpunkt", "Punto di prova"),
                l.t("Luftmenge", "Portata"),
                l.t("Ausstattung", "Dotazione"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.page, i, key);
            }
        });
        let id = self.device;
        let v = s.rows.iter().find(|r| r.number == id);
        let mut d = devices.get(&id).cloned().unwrap_or_default();
        let other = devices
            .iter()
            .filter(|(k, _)| **k != id)
            .flat_map(|(_, d)| d.zones.iter().cloned())
            .collect::<std::collections::BTreeSet<_>>();
        let old = d.clone();
        let i = id as usize - 1;
        let hp = kh::services::thermo(i);
        ui.push_id((id,self.page),|ui|{
            match self.page{
                0=>{
                    if a.mechanical!=cfg.audit.mechanical{note(ui,l.t("Bilanz nach dem Übernehmen aktualisieren.","Applicare le modifiche per aggiornare il bilancio."),false);}
                    if let Some(v)=v{overview(ui,l,v,s,&mut self.filter);}
                    else{text(ui,l.t("Anzahl und Nutzung unter Anlagentechnik → Lüftung angeben. Hier Messpunkt und Luftmenge wählen.","Impostare numero e utilizzo in Impianti tecnici → Ventilazione. Scegliere qui punto di prova e portata."));}
                }
                1=>self.source(ui,l,&mut d,hp,i,&mut a.measures),
                2=>{
                    if let Some(v) = v {
                        let row = kh::services::VENT_ROWS[i] + 1;
                        let manual = cfg.fields.contains_key(&format!("{}!G{row}", kh::AIR));
                        nature_control(ui,l,&mut d,v,current,manual);
                    }
                    air(ui,l,c,&other,&mut d,s,v);
                }
                _=>{
                    if s.dwelling&&s.new{
                        count(ui,l,l.t("Wohnungen mit Gerät","Alloggi dotati di VMC"),&mut a.mechanical.equipped,0,100000);
                        tri(ui,l,l.t("Rückgewinnung für das gesamte Haus angesetzt","Recupero esteso a tutto l’edificio"),&mut a.mechanical.all_building);
                    }
                    details(ui,l,&mut d,s,hp);
                }
            }
        });
        if d != old {
            if hp {
                d.kind = Kind::Pump;
            }
            a.mechanical.devices.insert(id, d);
        }
        if self.page != 0
            && a.mechanical.devices.contains_key(&id)
            && row(
                ui,
                "kh-vmc-reset",
                "History",
                l.t(
                    "Geräteprüfung und Ableitungen entfernen",
                    "Rimuovi verifica e dati derivati",
                ),
            )
        {
            a.mechanical.devices.remove(&id);
        }
    }
}
fn overview(ui: &mut Ui, l: Lang, v: &Reading, s: &Summary, filter: &mut usize) {
    pair(ui, l.t("Bauart", "Tipo"), v.kind.label(l));
    pair(ui, l.t("Quelle", "Fonte"), v.source.label(l));
    pair(
        ui,
        l.t("Bemessung", "Progetto"),
        format!("{} m³/h · {} m³", number(l, v.flow), number(l, v.volume)),
    );
    let rate = v
        .flow
        .zip(v.volume)
        .filter(|(_, v)| *v > 0.)
        .map(|(f, v)| f / v);
    pair(
        ui,
        l.t("Luftwechsel im Betrieb", "Ricambio in esercizio"),
        format!("{} 1/h · {} h/d", number(l, rate), number(l, v.hours)),
    );
    pair(
        ui,
        l.t("Wärme und Feuchte", "Calore e umidità"),
        format!("{} % · {} %", number(l, v.recovery), number(l, v.latent)),
    );
    pair(
        ui,
        l.t("Spezifische Leistung", "Potenza specifica"),
        format!("{} Wh/m³", number(l, v.specific)),
    );
    if !v.stations.is_empty() {
        for (key, out, power) in &v.stations {
            pair(
                ui,
                key,
                format!("{} / {} kW", l.num(*out, 3), l.num(*power, 3)),
            );
        }
    }
    let mut list = v.checks.clone();
    list.extend_from_slice(&s.checks);
    generator::findings(ui, l, &list, filter);
}
fn nature_control(ui: &mut Ui, l: Lang, d: &mut Unit, v: &Reading, current: bool, manual: bool) {
    let Some(air) = &v.nature else { return };
    let Some(volume) = v.volume else { return };
    if !current {
        if let Some(q) = d.gross_flow.filter(|_| d.kind() != Kind::Unknown)
            && d.kind() == v.kind
            && let Some(start) = v.flow
            && (q * d.kind().factor() - start).abs() > 1e-8
        {
            pair(
                ui,
                l.t("Entwurf · Zuluft", "Bozza · immissione"),
                format!("{} m³/h", l.num(q * d.kind().factor(), 2)),
            );
            text(ui, l.t(
                "Nach dem Übernehmen die Raumzuordnung und das Stundenmodell gesondert prüfen.",
                "Dopo l’applicazione verificare separatamente i locali associati e il modello orario.",
            ));
        }
        return;
    }
    let val = |q| l.num(q, 3);
    pair(
        ui,
        l.t("Nature · Mindeststrom", "Nature · portata minima"),
        format!("{} m³ × 0,4 1/h ≈ {} m³/h", val(volume), val(air.minimum)),
    );
    if let Some(reference) = air.effective_reference {
        pair(
            ui,
            l.t(
                "Wirksamer Referenzstrom",
                "Portata di riferimento effettiva",
            ),
            format!("{} m³/h", val(reference)),
        );
    }
    if air.shortfall > 0. {
        pair(
            ui,
            l.t("Fehlende Zuluft", "Portata mancante"),
            format!("{} m³/h", air.shortfall_label(l)),
        );
        if let Some(gross) = air.trial_gross {
            let flow = l.num(gross, 0);
            let name = match l {
                Lang::De => format!("{flow} m³/h als Entwurf einsetzen"),
                Lang::It => format!("Inserisci {flow} m³/h nella bozza"),
            };
            if manual {
                text(
                    ui,
                    l.t(
                        "Die Luftmenge steht unter Anlagentechnik. Dort die Zuluft prüfen.",
                        "La portata è nei dati impianto. Verificare lì la portata di immissione.",
                    ),
                );
            } else if d.kind() == v.kind && d.kind() != Kind::Unknown {
                if row(ui, "kh-vmc-trial", "Pencil", &name) {
                    d.gross_flow = Some(gross);
                }
                text(ui, air.caution(l, v.kind));
            } else {
                text(
                    ui,
                    l.t(
                        "Zuerst die Geräteart unter Messpunkt prüfen.",
                        "Verificare prima il tipo di unità in Punto di prova.",
                    ),
                );
            }
        } else {
            text(
                ui,
                l.t(
                    "Anzahl, Geräteart, Referenz- und Maximalvolumenstrom prüfen.",
                    "Verificare quantità, tipo e portate di riferimento e massima.",
                ),
            );
        }
    }
}

fn air(
    ui: &mut Ui,
    l: Lang,
    c: &crate::model::Case,
    other: &std::collections::BTreeSet<String>,
    d: &mut Unit,
    s: &Summary,
    v: Option<&Reading>,
) {
    let before = if d.kind() == Kind::Alternating {
        l.t(
            "Gesamte Zuluft vor Halbierung",
            "Somma di immissione prima della riduzione",
        )
    } else {
        l.t(
            "Zuluftsumme bei normaler Nutzung",
            "Somma di immissione in uso normale",
        )
    };
    opt(ui, l, before, &mut d.gross_flow, "m³/h", 0., 1e9);
    choice(ui, l, "hours", &mut d.hours, Hours::ALL, Hours::label);
    if d.hours == Hours::Sensors {
        tri(
            ui,
            l,
            l.t(
                "Sensoren zur Regelung in jedem Raum",
                "Sensori di regolazione in ogni locale",
            ),
            &mut d.sensors,
        );
    } else if !matches!(s.usage, 1 | 2 | 3 | 15) {
        opt(
            ui,
            l,
            l.t("Nutzungszeit", "Tempo di utilizzo"),
            &mut d.occupied,
            "h/d",
            0.,
            24.,
        );
    }
    let hours = d.expected(s.usage);
    if let Some(h) = hours {
        pair(
            ui,
            l.t("Ansatz nach B.3", "Valore B.3"),
            format!("{} h", l.num(h, 1)),
        );
    }
    opt(
        ui,
        l,
        l.t("Gesamtstrom bei Abwesenheit", "Portata totale in assenza"),
        &mut d.away,
        "m³/h",
        0.,
        1e9,
    );
    let qty = d
        .gross_flow
        .filter(|_| d.kind() != Kind::Unknown)
        .map(|v| v * d.kind().factor())
        .or_else(|| v.and_then(|v| v.flow));
    if let Some(n) = qty {
        pair(
            ui,
            l.t("Bemessungsvolumenstrom", "Portata di progetto"),
            format!("{} m³/h", l.num(n, 1)),
        );
    }
    ui.separator();
    text(ui,l.t("Belüftetes Nettovolumen der Einheit mit Zu- oder Abluft. Jedes Raumvolumen nur einmal zuordnen. Ohne Auswahl gilt der Wert der Anlagentechnik.","Volume netto dell’unità con immissione o estrazione. Assegnare ogni volume una sola volta. Senza selezione vale il dato degli impianti."));
    if let Some(vol) = d.volume(c) {
        let rate = qty.map(|v| v / vol);
        pair(
            ui,
            l.t("Auswahl", "Selezione"),
            format!("{} m³ · {} 1/h", l.num(vol, 2), number(l, rate)),
        );
    } else if !d.zones.is_empty() {
        note(
            ui,
            l.t(
                "Zuordnung der Räume prüfen.",
                "Controllare l’assegnazione dei locali.",
            ),
            true,
        );
    }
    let mut ids = std::collections::BTreeSet::new();
    for (i, z) in c.model.zones.iter().enumerate() {
        if !review::daylight::heated(c, i) {
            continue;
        }
        let mut yes = d.zones.contains(&z.id);
        let taken = other.contains(&z.id);
        if !taken {
            ids.insert(z.id.clone());
        }
        let mut title = format!("R{} · {} · {} m³", i + 1, z.name, l.num(z.volume, 2));
        if taken {
            title.push_str(l.t(" · zugeordnet", " · assegnato"));
        }
        if ui
            .add_enabled(!taken || yes, egui::Checkbox::new(&mut yes, title))
            .changed()
        {
            if yes {
                d.zones.insert(z.id.clone());
            } else {
                d.zones.remove(&z.id);
            }
        }
    }
    if row(
        ui,
        "vmc-living",
        "Pencil",
        l.t(
            "Alle freien beheizten Räume wählen",
            "Scegli tutti i locali riscaldati liberi",
        ),
    ) {
        d.zones = ids;
    }
    if !d.zones.is_empty()
        && row(
            ui,
            "vmc-free",
            "History",
            l.t("Raumauswahl entfernen", "Rimuovi selezione dei locali"),
        )
    {
        d.zones.clear();
    }
}
fn details(ui: &mut Ui, l: Lang, d: &mut Unit, s: &Summary, hp: bool) {
    if !s.new {
        choice(ui, l, "stage", &mut d.stage, Stage::ALL, Stage::label);
    }
    if !s.new && d.stage == Stage::Retained {
        if !s.dwelling {
            tri(
                ui,
                l,
                l.t(
                    "Rückgewinnung vor dem Eingriff",
                    "Recupero prima dell’intervento",
                ),
                &mut d.previous_recovery,
            );
            if d.previous_recovery == Some(true) {
                tri(
                    ui,
                    l,
                    l.t(
                        "Funktion der Rückgewinnung geprüft",
                        "Funzione del recupero verificata",
                    ),
                    &mut d.recovery_checked,
                );
            } else {
                tri(
                    ui,
                    l,
                    l.t(
                        "Kreuz-Gegenstrom-Wärmetauscher",
                        "Scambiatore a flussi incrociati e controcorrente",
                    ),
                    &mut d.counter_cross,
                );
                opt(
                    ui,
                    l,
                    l.t(
                        "Rückgewinnung bei ausgeglichenem Massenstrom",
                        "Recupero a portata massica bilanciata",
                    ),
                    &mut d.balanced_point,
                    "%",
                    0.,
                    100.,
                );
                tri(
                    ui,
                    l,
                    l.t("Nachgerüsteter Bypass", "Bypass integrato successivamente"),
                    &mut d.bypass,
                );
            }
            tri(
                ui,
                l,
                l.t("Zugängliche Kanäle gedämmt", "Canali accessibili isolati"),
                &mut d.insulated,
            );
            tri(
                ui,
                l,
                l.t(
                    "Energieeffizienzbericht vorhanden",
                    "Rapporto di efficienza energetica disponibile",
                ),
                &mut d.energy_report,
            );
        }
        return;
    }
    if hp || d.kind().central() {
        tri(
            ui,
            l,
            l.t(
                "Zusätzliche gleichwertige Freikühlung",
                "Tecnologia equivalente per il raffrescamento libero",
            ),
            &mut d.bypass,
        );
    } else if matches!(d.kind(), Kind::Continuous | Kind::Alternating) {
        if d.kind() == Kind::Continuous {
            tri(
                ui,
                l,
                l.t(
                    "Lamellen innen und außen gegenläufig",
                    "Alette interne ed esterne contrapposte",
                ),
                &mut d.opposed,
            );
        }
        tri(
            ui,
            l,
            l.t(
                "Dezentrales Gerät mit Mehrraumnutzung",
                "Unità decentralizzata in più locali",
            ),
            &mut d.multizone,
        );
        if d.multizone == Some(true) {
            tri(
                ui,
                l,
                l.t(
                    "Zusatzbericht zur Mehrraumnutzung",
                    "Rapporto aggiuntivo per uso in più locali",
                ),
                &mut d.extra_test,
            );
        }
        opt(
            ui,
            l,
            l.t("Niedrigste Schallleistung", "Potenza sonora minima"),
            &mut d.noise,
            "dB(A)",
            0.,
            250.,
        );
    }
    if s.dwelling {
        count(
            ui,
            l,
            l.t(
                "Regelbare Geschwindigkeitsstufen",
                "Livelli di velocità selezionabili",
            ),
            &mut d.levels,
            0,
            9999,
        );
        tri(
            ui,
            l,
            l.t(
                "Direkt am Bedienfeld regelbar",
                "Regolabile direttamente dal pannello",
            ),
            &mut d.panel,
        );
    }
    tri(
        ui,
        l,
        l.t(
            "Regelung nach CO₂ oder Anwesenheit",
            "Regolazione per CO₂ o presenza",
        ),
        &mut d.automatic,
    );
    tri(
        ui,
        l,
        l.t(
            "Zu- und Abluft abgeglichen",
            "Immissione ed estrazione bilanciate",
        ),
        &mut d.balanced,
    );
}
