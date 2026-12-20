use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResultRow {
    pub id: u32,
    pub kind: Kind,
    pub floor: Option<usize>,
    pub zone: Option<usize>,
    pub room: String,
    pub unit: String,
    pub source: String,
    pub common: bool,
    pub night: bool,
    pub open: bool,
    pub separate: bool,
    pub exposed: bool,
    pub db: Option<f64>,
    pub limit: String,
    pub result: Outcome,
    pub placement: Outcome,
    pub reasons: Vec<String>,
}

impl ResultRow {
    pub(super) fn evaluate(c: &Case, audit: &Audit, cat: Category, m: &Measurement) -> Self {
        let survey = &audit.sound;
        let found = c
            .model
            .zones
            .iter()
            .enumerate()
            .find(|(i, z)| z.id == m.room && daylight::heated(c, *i));
        let detached = survey.detached_for(cat);
        let mut reasons: Vec<String> = Vec::new();
        let receiver = audit
            .indoor
            .units
            .iter()
            .find(|q| q.zones.contains(&m.room));
        let unit = receiver
            .map(|u| format!("U{}", u.id))
            .unwrap_or_else(|| m.unit.trim().to_owned());
        let facade = m.kind == Kind::Facade;
        if found.is_none() {
            reasons.push("room".into())
        }
        if unit.is_empty() && !detached {
            reasons.push("unit".into())
        }
        if cat.residential() && !m.night {
            reasons.push("night".into())
        }
        if facade {
            if cat.residential() && !m.open {
                reasons.push("open".into())
            }
            if !survey.facades.iter().any(|q| q.trim() == m.source.trim()) {
                reasons.push("type".into());
            }
        } else if detached {
            reasons.push("scope".into());
        } else if m.common {
            if !survey
                .sources
                .iter()
                .any(|q| q.kind == m.kind && q.name.trim() == m.source.trim())
            {
                reasons.push("source".into());
            }
        } else {
            if m.source.trim().is_empty() {
                reasons.push("source".into())
            }
            if cat.residential() && (!m.separate || m.source.trim().eq_ignore_ascii_case(&unit)) {
                reasons.push("separate".into())
            }
            if (cat.residential() || cat == Category::Hospitality) && !m.exposed {
                reasons.push("exposed".into())
            }
        }
        let limit = cat.limits(m.kind).filter(|_| !detached || facade);
        Self {
            id: m.id,
            kind: m.kind,
            floor: found.map(|(_, z)| z.floor),
            zone: found.map(|(i, _)| i + 1),
            room: found.map(|(_, z)| z.name.clone()).unwrap_or_default(),
            unit,
            source: m.source.trim().into(),
            common: m.common,
            night: m.night,
            open: m.open,
            separate: m.separate,
            exposed: m.exposed,
            db: m.db,
            limit: limit.map(Limit::text).unwrap_or_default(),
            result: limit.map(|n| n.check(m.db)).unwrap_or(Outcome::Review),
            placement: if limit.is_none() {
                Outcome::Review
            } else if reasons.is_empty() {
                Outcome::Met
            } else {
                Outcome::Missing
            },
            reasons,
        }
    }
    pub(super) fn counted(&self) -> bool {
        self.placement == Outcome::Met && self.db.is_some()
    }
    pub fn notes(&self, l: Lang) -> String {
        self.reasons
            .iter()
            .map(|q| match q.as_str() {
                "room" => l.t("Empfangsraum prüfen", "Verificare il locale ricevente"),
                "unit" => l.t("Empfangseinheit angeben", "Indicare unità ricevente"),
                "night" => l.t("Schlafbereich bestätigen", "Confermare zona notte"),
                "open" => l.t("Öffnungszustand bestätigen", "Confermare aperture"),
                "type" => l.t("Fassadentyp zuordnen", "Indicare tipo di facciata"),
                "source" => l.t("Quelle zuordnen", "Indicare sorgente"),
                "separate" => l.t(
                    "Andere Wohneinheit bestätigen",
                    "Confermare abitazione diversa",
                ),
                "exposed" => l.t(
                    "Höchste Belastung bestätigen",
                    "Confermare massima esposizione",
                ),
                _ => l.t("Geltungsbereich prüfen", "Verificare campo di applicazione"),
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }
}
pub(in crate::klimahaus::static137::review) fn export(
    dir: &Path,
    audit: &Audit,
    r: &Review,
    l: Lang,
) -> Result<()> {
    if r.sound.is_empty() {
        return Ok(());
    }
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Schallmessungen.csv"))?;
    list.write_record([
        "ID",
        l.t("Bericht", "Relazione"),
        l.t("Geschoss", "Piano"),
        l.t("Raum", "Locale"),
        l.t("Bezeichnung", "Nome"),
        l.t("Empfangseinheit", "Unità ricevente"),
        l.t("Prüfung", "Prova"),
        l.t("Aufbau oder Quelle", "Tipo o sorgente"),
        l.t("Gemeinsam oder außen", "Comune o esterna"),
        l.t("Schlafbereich", "Zona notte"),
        l.t("Öffnungen", "Aperture"),
        l.t("Andere Einheit", "Altra unità"),
        l.t("Größte Belastung", "Massima esposizione"),
        l.t("Messwert", "Misura"),
        l.t("Grenzwert", "Limite"),
        l.t("Einheit", "Unità"),
        l.t("Wertprüfung", "Esito misura"),
        l.t("Zuordnung", "Assegnazione"),
        l.t("Offene Punkte", "Da verificare"),
    ])?;
    let yes = |v: bool| {
        if v {
            l.t("Ja", "Sì").to_owned()
        } else {
            String::new()
        }
    };
    for q in &r.sound {
        list.write_record([
            format!("M{}", q.id),
            audit.sound.report.clone(),
            q.floor.map(|n| n.to_string()).unwrap_or_default(),
            q.zone.map(|n| format!("R{n}")).unwrap_or_default(),
            q.room.clone(),
            q.unit.clone(),
            q.kind.label(l).to_owned(),
            q.source.clone(),
            yes(q.common),
            yes(q.night),
            yes(q.open),
            yes(q.separate),
            yes(q.exposed),
            q.db.map(|v| l.num(v, 2)).unwrap_or_default(),
            q.limit.clone(),
            q.kind.unit().into(),
            q.result.label(l).into(),
            q.placement.label(l).into(),
            q.notes(l),
        ])?;
    }
    list.flush()?;
    Ok(())
}
