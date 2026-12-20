use super::*;
use Outcome::{Exception, Missing, Review as Pending};
impl Reading {
    pub(super) fn note(
        &mut self,
        id: &str,
        section: &str,
        de: &str,
        it: &str,
        value: String,
        outcome: Option<Outcome>,
    ) {
        self.checks.push(Finding {
            id: format!("gen-{}-{id}", self.id),
            section: section.into(),
            de: de.into(),
            it: it.into(),
            value,
            outcome,
        });
    }
    pub(super) fn require(&mut self, id: &str, section: &str, de: &str, it: &str, v: Option<bool>) {
        self.note(
            id,
            section,
            de,
            it,
            match v {
                Some(true) => "✓",
                Some(false) => "×",
                None => "–",
            }
            .into(),
            Some(observed(v)),
        );
    }
    pub(super) fn limit(
        &mut self,
        id: &str,
        section: &str,
        de: &str,
        it: &str,
        actual: Option<f64>,
        op: &str,
        limit: Option<f64>,
        unit: &str,
        mandatory: bool,
    ) {
        let ok = actual.zip(limit).map(|(x, y)| match op {
            ">" => x > y,
            "≥" => x >= y,
            "<" => x < y,
            "≤" => x <= y,
            _ => false,
        });
        self.note(
            id,
            section,
            de,
            it,
            format!("{}  /  {op} {} {unit}", val(actual), val(limit))
                .trim()
                .into(),
            mandatory.then(|| observed(ok)),
        );
    }
}

fn resistance(d: &mut Reading, q: &Choice, s: &Summary) {
    let h = if s.new { "6.1 · T12" } else { "7.1.2 · T25" };
    let water = d.kind == Kind::WaterHeater;
    let ch = if s.new { "6.1 · T14" } else { "7.1.2 · T26" };
    let mandatory = s.new || s.repair;
    if !water && q.only.is_some() && q.only != d.only {
        d.note(
            "single",
            h,
            "Anzahl der aktiven Heizsysteme und Angabe abgleichen",
            "Confrontare il numero di impianti attivi e il dato dichiarato",
            "–".into(),
            Some(Pending),
        );
    }
    if water {
        let outside = q.outdoors.map(|v| !v);
        if mandatory {
            d.require(
                "inside",
                ch,
                "Aufstellung innerhalb des Gebäudes",
                "Installazione al coperto",
                outside,
            );
        }
        d.limit(
            "insulation",
            ch,
            "Dämmung des Warmwasserspeichers",
            "Isolamento accumulo ACS",
            q.insulation,
            "≥",
            q.heated.map(|v| if v { 0.8 } else { 1.6 }),
            "m²K/W",
            mandatory,
        );
        d.limit(
            "dhw-cop",
            ch,
            "Alternative Warmwasser-Wärmepumpe nach EN 16147",
            "Alternativa con pompa di calore ACS secondo EN 16147",
            q.water_cop,
            "≥",
            Some(2.6),
            "",
            false,
        );
        d.note(
            "dhw-solar",
            ch,
            "Alternativ Solarthermie, Wärmerückgewinnung oder PV mit Steuerung",
            "In alternativa solare termico, recupero o FV con centralina",
            "".into(),
            None,
        );
    } else if mandatory && d.only != Some(false) {
        d.limit(
            "specific",
            h,
            "Elektroheizung als einziges System, spezifische Heizlast",
            "Riscaldamento elettrico unico, potenza specifica",
            s.heating_load,
            "<",
            Some(15.),
            "W/m²",
            true,
        );
        d.require(
            "priority",
            h,
            "Elektronische Prioritätsregelung",
            "Controllo elettronico delle priorità",
            q.priority,
        );
    }
}
fn one(d: &mut Reading, q: &Choice, s: &Summary, cfg: &Survey) {
    let section = if s.new { "6.1" } else { "7.1" };
    if extra(&d.id) {
        d.note(
            "model",
            section,
            "Zusatzgerät mit der Energiebilanz abgleichen",
            "Confrontare il generatore aggiuntivo con il bilancio",
            q.title.clone(),
            Some(Pending),
        );
    }
    if s.new && q.stage == Stage::Retained {
        d.note(
            "stage",
            section,
            "Bestehendes Gerät im Neubau klären",
            "Chiarire il generatore esistente nel nuovo edificio",
            "–".into(),
            Some(Pending),
        );
    }
    if d.kind == Kind::Unknown {
        d.note(
            "kind",
            section,
            "Geräteart klären",
            "Precisare il tipo di generatore",
            "–".into(),
            Some(Missing),
        );
        return;
    }
    if !s.new
        && cfg.single_central
        && !matches!(d.id.as_str(), WATER | "K-W" | "EL-W")
        && d.stage != Stage::Installed
    {
        d.note(
            "unit",
            "7.1",
            "Einzelwohnung, zentrale Erzeugung und Eingriff nur an der Hülle prüfen",
            "Verificare unità singola, generatore centralizzato e intervento sul solo involucro",
            cfg.reference.clone(),
            Some(Exception),
        );
        return;
    }
    if d.stage == Stage::Unknown {
        d.note(
            "stage",
            section,
            "Bestehend oder ausgetauscht",
            "Esistente o sostituito",
            "–".into(),
            Some(Missing),
        );
        return;
    }
    if d.stage == Stage::Retained {
        if d.kind.boiler() || d.kind == Kind::Stove {
            if s.repair {
                combustion::existing(d, q);
            }
        } else if d.kind == Kind::WaterHeater {
            d.limit(
                "insulation",
                "7.1.1 · T19",
                "Bestehenden Speicher dämmen",
                "Coibentare l’accumulo esistente",
                q.insulation,
                "≥",
                Some(0.8),
                "m²K/W",
                false,
            );
        } else if d.kind.pump() {
            d.note(
                "pressure",
                "7.1.1 · T19",
                "Füllmenge und Druck mit Hersteller abgleichen",
                "Controllare quantità e pressione secondo il produttore",
                "".into(),
                None,
            );
        }
        return;
    }
    if d.kind.pump() {
        pump::check(d, q, s);
    } else if d.kind.boiler() || d.kind == Kind::Stove {
        if matches!(d.kind, Kind::Biomass | Kind::Stove) {
            combustion::biomass(d, q, s.new, s.repair);
        } else if s.repair {
            combustion::boiler(d, q);
        } else if s.new {
            d.note(
                "fossil",
                "6.1",
                "Energieträger und rechtliche Zulässigkeit gesondert klären",
                "Verificare vettore e ammissibilità normativa",
                "–".into(),
                Some(Pending),
            );
        }
    } else if matches!(d.kind, Kind::Resistance | Kind::WaterHeater) {
        resistance(d, q, s);
    } else if d.kind == Kind::District {
        d.note(
            "district",
            section,
            "Netz und Versorgerkennwerte belegen",
            "Documentare rete e dati del fornitore",
            q.reference.clone(),
            Some(Pending),
        );
    }
    if !s.new && d.kind != Kind::District {
        d.note(
            "water",
            "7.2 · T27",
            "Filter und chemische Behandlung nach UNI 8065",
            "Filtrazione e trattamento chimico UNI 8065",
            if q.treatment == Some(true) {
                "✓"
            } else {
                "–"
            }
            .into(),
            None,
        );
        if q.firing.is_some_and(|v| v > 100.) && q.hardness.is_some_and(|h| h >= 15.) {
            d.note(
                "soften",
                "7.2 · T27",
                "Zusätzliche Enthärtung",
                "Addolcimento aggiuntivo",
                format!(
                    "{} °fH · {}",
                    val(q.hardness),
                    if q.softened == Some(true) {
                        "✓"
                    } else {
                        "–"
                    }
                ),
                None,
            );
        }
    }
}
pub(in super::super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    p: &Plan,
    s: &Settings,
    r: &ResultSet,
    new: bool,
    repair: bool,
) {
    let cfg = &s.audit.generators;
    let mut list = read::entries(t, p, s, new);
    let mut result = Summary {
        new,
        repair,
        zone: r.string("zone"),
        heating_load: r.num("heat_load_m2"),
        ..Default::default()
    };
    let section = if new { "6.1" } else { "7.1" };
    if !new && cfg.central_change {
        a.test(
            "gen-disconnect",
            "7",
            "Trennung bei Wechsel zu Einzelanlagen",
            "Distacco nel passaggio ad autonomo",
            cfg.reference.clone(),
            observed(cfg.disconnected),
        );
        if cfg.single_central {
            a.test(
                "gen-scope",
                "7",
                "Eingriff an der Zentralanlage klären",
                "Chiarire l’intervento sul centralizzato",
                "–".into(),
                Pending,
            );
        }
    }
    for d in &mut list {
        let q = cfg.units.get(&d.id).cloned().unwrap_or_default();
        one(d, &q, &result, cfg);
        for f in &d.checks {
            if let Some(state) = f.outcome {
                a.test(
                    &f.id,
                    &f.section,
                    &format!("{} · {}", d.id, f.de),
                    &format!("{} · {}", d.id, f.it),
                    f.value.clone(),
                    state,
                );
            }
        }
        if d.checks.iter().any(|f| f.outcome.is_some()) && d.stage != Stage::Unknown {
            let report = if d.stage == Stage::Retained && d.kind.boiler() {
                (
                    "Energieeffizienzbericht",
                    "Rapporto di efficienza energetica",
                )
            } else if d.kind.pump() {
                ("Prüf- und Leistungsdaten", "Prove e prestazioni")
            } else {
                ("Geräteunterlagen", "Documenti del generatore")
            };
            a.doc(
                &format!("gen-{}-report", d.id),
                section,
                &format!("{} · {}", d.id, report.0),
                &format!("{} · {}", d.id, report.1),
            );
        }
    }
    result.orphan = cfg
        .units
        .keys()
        .filter(|k| !list.iter().any(|d| d.id == **k))
        .cloned()
        .collect();
    if !result.orphan.is_empty() {
        a.test(
            "gen-absent",
            section,
            "Ausgeschalteten Geräten zugeordnete Angaben",
            "Dati associati a generatori disattivati",
            result.orphan.join(" · "),
            Pending,
        );
    }
    if list.is_empty() && (new || repair) {
        a.test(
            "gen-none",
            section,
            "Wärmeerzeugung oder Verzicht klären",
            "Precisare la generazione o la sua assenza",
            "–".into(),
            Missing,
        );
    }
    // Preserve legacy evidence from studies created before per-device
    // assessment. Recommendations never enter the compliance totals.
    let mut legacy = Reading {
        id: "R".into(),
        ..Default::default()
    };
    if repair && a.cfg.has("condensing") {
        legacy.limit(
            "return",
            "7.1.2 · T21",
            "Rücklauftemperatur",
            "Temperatura di ritorno",
            a.cfg.value("return_temperature"),
            "≤",
            Some(if a.cfg.has("high_temp") { 45. } else { 35. }),
            "°C",
            false,
        );
    }
    if repair && a.cfg.has("water_hp") {
        legacy.limit(
            "dhw",
            "7.1.2 · T26",
            "COP der Warmwasser-Wärmepumpe",
            "COP pompa di calore ACS",
            a.cfg.value("dhw_cop"),
            "≥",
            Some(2.6),
            "",
            false,
        );
    }
    if !legacy.checks.is_empty() {
        list.push(legacy);
    }
    result.units = list;
    a.report.generators = Some(result);
}
