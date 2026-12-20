use super::*;
use Outcome::{Met, Missing, Review as Pending};
fn yn(v: Option<bool>) -> String {
    match v {
        Some(true) => "✓",
        Some(false) => "×",
        None => "–",
    }
    .to_owned()
}
impl Reading {
    pub(super) fn add(
        &mut self,
        code: &str,
        section: &str,
        labels: (&str, &str),
        value: String,
        outcome: Option<Outcome>,
    ) {
        self.checks.push(Finding {
            id: format!("vmc-{}-{code}", self.number),
            section: section.into(),
            de: labels.0.into(),
            it: labels.1.into(),
            value,
            outcome,
        });
    }
    fn flag(
        &mut self,
        code: &str,
        section: &str,
        labels: (&str, &str),
        value: Option<bool>,
        required: bool,
    ) {
        self.add(
            code,
            section,
            labels,
            yn(value),
            required.then(|| observed(value)),
        );
    }
    pub(super) fn evaluate(&mut self, g: &Summary, q: &Unit, c: &Case, active: bool, m: &Audit) {
        if !active {
            self.add(
                "active",
                "B.1",
                ("Gerät ohne aktive Zeile", "Unità senza riga attiva"),
                self.title.clone(),
                Some(Pending),
            );
            return;
        }
        let hp = self.kind == Kind::Pump;
        let need_flow = self.count.is_some_and(|n| n > 0. && n.fract() == 0.)
            && self.volume.is_some_and(|v| v > 0.)
            && self.flow.is_some_and(|v| v > 0.);
        self.add(
            "flow",
            "B.1",
            (
                "Anzahl, Bemessungsvolumenstrom und Volumen",
                "Numero, portata di progetto e volume",
            ),
            format!(
                "{} · {} m³/h · {} m³",
                val(self.count),
                val(self.flow),
                val(self.volume)
            ),
            Some(if need_flow { Met } else { Missing }),
        );
        if !q.zones.is_empty() {
            self.add(
                "rooms",
                "B.3",
                (
                    "Zugeordnete Räume des belüfteten Volumens",
                    "Locali del volume ventilato",
                ),
                format!("{} · {} m³", q.zones.len(), val(q.volume(c))),
                Some(observed(
                    q.volume(c)
                        .zip(self.volume)
                        .map(|(x, y)| (x - y).abs() < 0.005),
                )),
            );
        }
        if self.kind == Kind::Unknown {
            self.add(
                "type",
                "6.6",
                ("Geräteart klären", "Indicare il tipo di apparecchio"),
                "–".into(),
                Some(Missing),
            );
        }
        if q.source == Source::Unknown {
            self.add(
                "source",
                "B.2",
                (
                    "Geräteliste, Prüfbericht oder Ersatzwerte angeben",
                    "Indicare elenco, prova o valori convenzionali",
                ),
                "–".into(),
                Some(Missing),
            );
        }
        let i = self.number as usize - 1;
        if self.kind != Kind::Unknown
            && self.kind != Kind::Alternating
            && m.indoor.alternating.contains(&self.number)
        {
            self.add(
                "kind",
                "B.3",
                (
                    "Umschaltbetrieb in Nature widerspricht der Geräteart",
                    "Flusso alternato Nature incompatibile con il tipo",
                ),
                "–".into(),
                Some(Pending),
            );
        }
        if q.source == Source::Catalogue {
            let point = q.selected();
            let conflict = point.is_some_and(|p| {
                [(p.maximum, "vent_max"), (Some(p.reference), "vent_ref")]
                    .iter()
                    .any(|(stored, base)| {
                        stored
                            .zip(m.value(&ventilation::name(base, i)))
                            .is_some_and(|(x, y)| (x - y).abs() > 1e-6)
                    })
            });
            self.add(
                "capacity-source",
                "B.2",
                (
                    "Messpunkt und manuelle Volumenströme abgleichen",
                    "Verificare punto di prova e portate manuali",
                ),
                point.map_or("–".into(), |p| p.location()),
                Some(if point.is_none() {
                    Missing
                } else if conflict {
                    Pending
                } else {
                    Met
                }),
            );
            if let Some(p) = point {
                let target = self
                    .flow
                    .zip(self.count)
                    .and_then(|(v, n)| (n > 0.).then(|| v / n / self.kind.factor()));
                let same = p.flow.zip(target).map(|(x, y)| (x - y).abs() < 0.005);
                self.add(
                    "test-flow",
                    "B.2",
                    (
                        "Prüf- und Auslegungsstrom je Gerät",
                        "Portata di prova e di progetto per apparecchio",
                    ),
                    format!("{} / {} m³/h", val(p.flow), val(target)),
                    Some(if same == Some(true) { Met } else { Pending }),
                );
                if hp
                    && p.pump_flow
                        .zip(p.flow)
                        .is_some_and(|(a, b)| (a - b).abs() > 0.005)
                {
                    self.add(
                        "pump-flow",
                        "B.2",
                        (
                            "Prüfpunkte für Wärmerückgewinnung und Wärmepumpe abgleichen",
                            "Confrontare le portate di prova di recupero e pompa di calore",
                        ),
                        format!("{} / {} m³/h", val(p.flow), val(p.pump_flow)),
                        Some(Pending),
                    );
                }
                if hp && p.heat.is_none() {
                    self.add(
                        "pump-test",
                        "B.2",
                        (
                            "Leistungsdaten der Wärmepumpe prüfen",
                            "Verificare i dati della pompa di calore",
                        ),
                        "–".into(),
                        Some(Pending),
                    );
                }
            }
        }
        if q.source == Source::Special {
            let eligible = if q.special == Some(true) || self.maximum.is_some_and(|v| v >= 600.) {
                Some(true)
            } else {
                self.maximum.zip(q.special).map(|_| false)
            };
            self.flag(
                "special",
                "B.2",
                (
                    "Prototyp, Sonderanfertigung oder mindestens 600 m³/h",
                    "Prototipo, unità su misura o almeno 600 m³/h",
                ),
                eligible,
                true,
            );
        }
        let exchanger = if hp {
            q.exchanger
                .or_else(|| self.recovery.filter(|v| *v > 0.).map(|_| true))
        } else {
            Some(true)
        };
        let ratio = self.recovery.filter(|v| *v > 0.);
        if exchanger != Some(false) {
            self.add(
                "heat",
                "B.1",
                (
                    "Temperaturverhältnis der Zuluft",
                    "Rapporto di temperatura dell’aria immessa",
                ),
                format!("{} %", val(ratio)),
                Some(
                    if ratio.is_some()
                        && (!hp || q.source != Source::DefaultValues || q.exchanger == Some(true))
                    {
                        Met
                    } else {
                        Missing
                    },
                ),
            );
        } else if ratio.is_some() {
            self.add(
                "hr-contradiction",
                "B.1",
                (
                    "Wärmetauscher und Rückgewinnung abgleichen",
                    "Verificare scambiatore e recupero",
                ),
                format!("{} %", val(ratio)),
                Some(Pending),
            );
        }
        if !hp {
            let fallback = q.source == Source::DefaultValues;
            let state = match (q.enthalpy, self.latent) {
                (Some(false), Some(x)) if x > 0. => Pending,
                (Some(false), _) => Met,
                (None, _) if fallback => Missing,
                (_, Some(x)) if x > 0. => Met,
                _ => Missing,
            };
            self.add(
                "humidity",
                "B.2",
                (
                    "Feuchterückgewinnung oder rein sensibler Tauscher",
                    "Recupero di umidità o solo sensibile",
                ),
                format!("{} %", val(self.latent)),
                Some(state),
            );
        } else {
            let complete = self.stations.len() == 3
                && self.stations.iter().all(|(_, q, p)| *q > 0. && *p > 0.);
            self.add(
                "heat-pump",
                "B.2",
                (
                    "Wärmepumpe bei −7, 2 und 7 °C",
                    "Pompa di calore a −7, 2 e 7 °C",
                ),
                if q.source == Source::DefaultValues {
                    "−10 %".into()
                } else {
                    format!("{} / 3", self.stations.len())
                },
                Some(if complete { Met } else { Missing }),
            );
        }
        self.add(
            "sfp",
            "B.1",
            ("Spezifische Leistungsaufnahme", "Assorbimento specifico"),
            format!("{} Wh/m³", val(self.specific)),
            Some(if self.specific.is_some_and(|v| v > 0.) {
                Met
            } else {
                Missing
            }),
        );
        let valid = self
            .hours
            .zip(self.expected)
            .map(|(v, t)| v > 0. && t > 0. && (v - t).abs() < 1e-7);
        let state = if q.hours == Hours::Sensors && q.sensors != Some(true) {
            observed(q.sensors)
        } else if q.hours == Hours::Manual
            && self.hours == Some(12.)
            && self.expected != Some(12.)
            && q.sensors == Some(true)
        {
            Pending
        } else {
            observed(valid)
        };
        self.add(
            "hours",
            "B.3",
            (
                "Betriebszeit und zulässiger Ansatz",
                "Ore di esercizio e valore previsto",
            ),
            format!("{} / {} h", val(self.hours), val(self.expected)),
            Some(state),
        );
        if self.kind == Kind::Alternating {
            self.add(
                "pair",
                "B.3",
                (
                    "Umschaltbetrieb mit mindestens zwei Geräten",
                    "Flusso alternato con almeno due apparecchi",
                ),
                val(self.count),
                Some(observed(self.count.map(|n| n >= 2.))),
            );
        }
        if self.kind == Kind::Alternating || q.gross_flow.is_some() {
            self.add(
                "design",
                "B.3",
                (
                    "Zuluftsumme und Bemessung",
                    "Somma di immissione e progetto",
                ),
                format!(
                    "{} × {} = {} m³/h",
                    val(q.gross_flow),
                    num(self.kind.factor()),
                    val(self.flow)
                ),
                Some(if q.gross_flow.is_none() {
                    Pending
                } else if self.kind == Kind::Unknown {
                    Missing
                } else {
                    observed(
                        q.gross_flow
                            .zip(self.flow)
                            .map(|(q, v)| (q * self.kind.factor() - v).abs() < 1e-6),
                    )
                }),
            );
        }
        match self.stage {
            Stage::Installed => self.installed(g, q),
            Stage::Retained if !g.dwelling => self.existing(q),
            Stage::Unknown => self.add(
                "stage",
                "7.7",
                (
                    "Bestand oder neues Gerät klären",
                    "Precisare se esistente o nuovo",
                ),
                "–".into(),
                Some(Missing),
            ),
            _ => {}
        }
    }
    fn installed(&mut self, g: &Summary, q: &Unit) {
        let section = if self.kind.central() {
            "6.6.1"
        } else {
            "6.6.2"
        };
        if self.kind == Kind::Unknown {
            return;
        }
        if self.kind.central() {
            if g.zone.trim() != "F" {
                let b = if self.bypass == Some(true) || q.bypass == Some(true) {
                    Some(true)
                } else {
                    q.bypass
                };
                let status = if g.zone.trim().is_empty() {
                    Pending
                } else {
                    observed(b)
                };
                self.add(
                    "bypass",
                    section,
                    (
                        "Sommerbypass oder gleichwertige Technik",
                        "Bypass estivo o tecnica equivalente",
                    ),
                    yn(b),
                    Some(status),
                );
            }
        } else {
            if self.kind == Kind::Continuous {
                self.flag(
                    "lamellae",
                    section,
                    (
                        "Gegenläufige Lamellen innen und außen",
                        "Alette contrapposte interne ed esterne",
                    ),
                    q.opposed,
                    true,
                );
            }
            if q.multizone != Some(false) {
                self.flag(
                    "rooms-test",
                    section,
                    (
                        "Gesonderter Bericht für Mehrraumnutzung",
                        "Prova specifica per utilizzo in più locali",
                    ),
                    q.multizone.and(q.extra_test),
                    true,
                );
            }
            self.add(
                "noise",
                section,
                (
                    "Schallleistung bei mindestens einer Stufe",
                    "Potenza sonora ad almeno una velocità",
                ),
                format!("{} / ≤ 24 dB(A)", val(q.noise)),
                None,
            );
        }
        if g.dwelling {
            self.add(
                "levels",
                section,
                (
                    "Variable Luftmenge und mindestens drei Stufen",
                    "Portata variabile con almeno tre velocità",
                ),
                format!("{} / ≥ 3", val(q.levels.map(|v| v as f64))),
                Some(observed(q.levels.map(|v| v >= 3))),
            );
            self.flag(
                "panel",
                section,
                (
                    "Direkt am Bedienfeld regelbar",
                    "Regolabile direttamente dal pannello",
                ),
                q.panel,
                true,
            );
            let available = self
                .reference
                .zip(self.count)
                .map(|(r, n)| r * n * self.kind.factor());
            self.add(
                "capacity",
                section,
                (
                    "Bemessung bis zum Referenzvolumenstrom",
                    "Progetto entro la portata di riferimento",
                ),
                format!("{} / ≤ {} m³/h", val(self.flow), val(available)),
                None,
            );
            self.add(
                "rate",
                section,
                (
                    "Außenluftwechsel im Normalbetrieb",
                    "Ricambio in funzionamento normale",
                ),
                format!(
                    "{} / ≥ 0,4 1/h",
                    val(self
                        .flow
                        .zip(self.volume)
                        .filter(|(_, v)| *v > 0.)
                        .map(|(q, v)| q / v))
                ),
                None,
            );
        }
        self.add(
            "away",
            section,
            ("Luftwechsel bei Abwesenheit", "Ricambio in assenza"),
            format!(
                "{} / ≥ 0,2 1/h",
                val(q
                    .away
                    .zip(self.volume)
                    .filter(|(_, v)| *v > 0.)
                    .map(|(q, v)| q / v))
            ),
            None,
        );
        self.flag(
            "automatic",
            section,
            (
                "Regelung nach CO₂ oder Anwesenheit",
                "Regolazione per CO₂ o presenza",
            ),
            q.automatic,
            false,
        );
        self.flag(
            "balanced",
            section,
            (
                "Zu- und Abluft abgeglichen",
                "Immissione ed estrazione bilanciate",
            ),
            q.balanced,
            false,
        );
    }
    fn existing(&mut self, q: &Unit) {
        let h = "7.7.1";
        match q.previous_recovery {
            Some(false) => {
                self.flag(
                    "retrofit",
                    h,
                    (
                        "Rückgewinnung nachgerüstet mit Bypass",
                        "Recupero installato con bypass",
                    ),
                    if self.bypass == Some(true) {
                        Some(true)
                    } else {
                        q.bypass
                    },
                    true,
                );
                let limit = q.counter_cross.map(|v| if v { 80. } else { 60. });
                self.add(
                    "balanced-point",
                    h,
                    (
                        "Rückgewinnung bei ausgeglichenem Massenstrom",
                        "Recupero alla portata massica bilanciata",
                    ),
                    format!("{} / ≥ {} %", val(q.balanced_point), val(limit)),
                    Some(observed(q.balanced_point.zip(limit).map(|(r, l)| r >= l))),
                );
            }
            Some(true) => self.flag(
                "operational",
                h,
                (
                    "Funktion der Rückgewinnung überprüft",
                    "Verifica del recupero esistente",
                ),
                q.recovery_checked,
                true,
            ),
            None => self.add(
                "prior",
                h,
                (
                    "Bisherige Rückgewinnung klären",
                    "Chiarire il recupero preesistente",
                ),
                "–".into(),
                Some(Missing),
            ),
        }
        self.flag(
            "ducts",
            h,
            ("Zugängliche Kanäle gedämmt", "Canali accessibili isolati"),
            q.insulated,
            true,
        );
        self.flag(
            "energy",
            h,
            (
                "Energieeffizienzbericht vorhanden",
                "Rapporto di efficienza energetica disponibile",
            ),
            q.energy_report,
            true,
        );
    }
}
impl Summary {
    pub(super) fn coverage(&mut self, q: &Survey) {
        if !self.dwelling || !self.new || self.rows.is_empty() {
            return;
        }
        let local = self
            .rows
            .iter()
            .any(|r| matches!(r.kind, Kind::Continuous | Kind::Alternating));
        if !local && (self.usage != 3 || q.all_building == Some(false)) {
            return;
        }
        let expected = self.units;
        let devices = self.rows.iter().map(|r| r.count).sum::<Option<f64>>();
        let installed = q
            .equipped
            .or_else(|| (self.usage == 2 && devices.is_some_and(|v| v >= 1.)).then_some(1));
        let state = if devices.zip(installed).is_some_and(|(n, u)| n < u as f64) {
            Pending
        } else if !local && q.all_building.is_none() {
            Missing
        } else {
            observed(installed.zip(expected).map(|(i, e)| i == e))
        };
        self.checks.push(Finding {
            id: "vmc-units".into(),
            section: if local { "6.6.2" } else { "6.6.1" }.into(),
            de: if local {
                "Lüftungsgerät je Wohneinheit"
            } else {
                "Rückgewinnung im gesamten Haus nur bei Ausstattung jeder Wohnung"
            }
            .into(),
            it: if local {
                "Almeno un’unità VMC per alloggio"
            } else {
                "Recupero esteso all’edificio con VMC in ogni alloggio"
            }
            .into(),
            value: format!(
                "{} / {}",
                val(installed.map(|n| n as f64)),
                val(expected.map(|n| n as f64))
            ),
            outcome: Some(state),
        });
    }
}
