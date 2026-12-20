//! Inventory of shutter boxes and entrance doors in the heated envelope.
//! A retained box and a replaced window are independent choices.
use super::*;
use boundary::Boundary;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Unknown,
    Absent,
    New,
    Retained,
}
impl Status {
    pub const ALL: [Self; 4] = [Self::Unknown, Self::Absent, Self::New, Self::Retained];
    pub fn label(self, l: Lang, window: bool) -> &'static str {
        match self {
            Self::Unknown => l.t("Bestand offen", "Da rilevare"),
            Self::Absent if window => l.t("Kein Kasten", "Nessun cassonetto"),
            Self::Absent => l.t("Keine Eingangstür", "Non è una porta d’ingresso"),
            Self::New => l.t("Neu oder ersetzt", "Nuovo o sostituito"),
            Self::Retained => l.t("Bleibt bestehen", "Mantenuto"),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Opening {
    pub status: Status,
    pub joints: Option<bool>,
    pub inner_hatch: Option<bool>,
    pub hatch_tight: Option<bool>,
    pub insulated: Option<bool>,
    pub sides: Option<bool>,
    pub sill: Option<bool>,
    pub tight: Option<bool>,
    pub reference: String,
    /// Sliding or balcony door, or door with low threshold (bottom detail).
    pub special_sill: bool,
    /// KlimaHaus QualitätsFenster or QualitätsTür. Proof is reviewed separately.
    pub certified: bool,
}
impl Opening {
    pub fn evaluate(&self, window: bool) -> Option<Outcome> {
        match self.status {
            Status::New | Status::Absent => None,
            Status::Unknown => Some(Outcome::Missing),
            Status::Retained => {
                let needs = if window {
                    [
                        self.joints,
                        match self.inner_hatch {
                            Some(false) => Some(true),
                            Some(true) => self.hatch_tight,
                            None => None,
                        },
                        Some(true),
                    ]
                } else {
                    [self.sides, self.sill, self.tight]
                };
                Some(if needs.contains(&Some(false)) {
                    Outcome::Failed
                } else if needs.contains(&None) {
                    Outcome::Missing
                } else {
                    Outcome::Met
                })
            }
        }
    }
    pub fn validate(&self, key: &str) -> Result<()> {
        let win = key.starts_with("F-");
        ensure!(
            (win || key.starts_with("T-"))
                && key
                    .get(2..)
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|x| x.to_string() == &key[2..])
                && self.reference.len() <= 500
                && !self.reference.chars().any(char::is_control)
                && (win && self.sides.is_none() && self.sill.is_none() && self.tight.is_none()
                    || !win
                        && self.joints.is_none()
                        && self.inner_hatch.is_none()
                        && self.hatch_tight.is_none()
                        && self.insulated.is_none())
                && (self.inner_hatch == Some(true) || self.hatch_tight.is_none())
                && (win || self.status != Status::Absent || !self.certified),
            "Kasten oder Tür / Cassonetto o porta · {key}"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    pub window: bool,
    pub room: usize,
    pub wall: u32,
    pub status: Status,
    pub outcome: Option<Outcome>,
    pub retrofit: bool,
}
pub fn inventory(c: &Case, audit: &Audit) -> Vec<Entry> {
    let mut list = BTreeMap::new();
    for f in &c.model.faces {
        let Some((kind, room)) = Boundary::face(c, f, false) else {
            continue;
        };
        if !matches!(kind, Boundary::Wall | Boundary::Partition) {
            continue;
        }
        for o in &f.openings {
            let window = o.window();
            if !window && o.kind != "door" {
                continue;
            }
            let key = format!("{}-{}", if window { "F" } else { "T" }, o.id);
            let d = audit.openings.get(&key).cloned().unwrap_or_default();
            list.entry(key.clone()).or_insert(Entry {
                key,
                window,
                room: room + 1,
                wall: f.wall,
                status: d.status,
                outcome: d.evaluate(window),
                retrofit: window && d.status == Status::Retained && d.insulated == Some(false),
            });
        }
    }
    list.into_values().collect()
}
pub(super) fn audit(a: &mut Assess<'_>, c: &Case, repair: bool) {
    if !repair && a.cfg.openings.is_empty() {
        return;
    }
    let mut list = inventory(c, a.cfg);
    if !repair {
        for item in &mut list {
            item.outcome = None;
            item.retrofit = false;
        }
    }
    let stale = a
        .cfg
        .openings
        .keys()
        .filter(|k| !list.iter().any(|e| &e.key == *k))
        .cloned()
        .collect::<Vec<_>>();
    if !stale.is_empty() {
        a.test(
            "openings-stale",
            "5.4.2–3",
            "Öffnung nicht mehr in der beheizten Hülle",
            "Apertura non più nell’involucro riscaldato",
            stale.join(", "),
            Outcome::Review,
        );
    }
    if repair {
        for window in [true, false] {
            let group = list
                .iter()
                .filter(|q| q.window == window)
                .collect::<Vec<_>>();
            if group.is_empty() {
                continue;
            }
            let mut retained = 0;
            let mut missing = Vec::new();
            for q in &group {
                if q.status == Status::Unknown {
                    missing.push(q.key.clone());
                    continue;
                }
                let Some(state) = q.outcome else { continue };
                retained += 1;
                let id = format!("r-seal-{}", q.key.to_ascii_lowercase());
                let (ch, de, it) = if window {
                    ("5.4.2", "Fugen und Revisionsöffnung", "Giunti e ispezione")
                } else {
                    (
                        "5.4.3",
                        "Dichtungen, Schwelle und Luftdichtheit",
                        "Guarnizioni, soglia e tenuta",
                    )
                };
                a.test(
                    &id,
                    ch,
                    &format!("{} · {de}", q.key),
                    &format!("{} · {it}", q.key),
                    format!("R{} · W-{}", q.room, q.wall),
                    state,
                );
                if q.retrofit {
                    a.test(
                        &format!("{id}-upgrade"),
                        ch,
                        "Wärmedämmung des Kastens nachrüsten, empfohlen",
                        "Consigliato migliorare l’isolamento del cassonetto",
                        q.key.clone(),
                        Outcome::Review,
                    );
                }
            }
            let (id, ch, de, it) = if window {
                (
                    "r-box-count",
                    "5.4.2",
                    "Bestand der Rollladenkästen erfasst",
                    "Censimento dei cassonetti",
                )
            } else {
                (
                    "r-door-count",
                    "5.4.3",
                    "Bestand der Eingangstüren erfasst",
                    "Censimento delle porte d’ingresso",
                )
            };
            a.test(
                id,
                ch,
                de,
                it,
                if missing.is_empty() {
                    format!("{retained} / {}", group.len())
                } else {
                    missing.join(", ")
                },
                if missing.is_empty() {
                    Outcome::Met
                } else {
                    Outcome::Missing
                },
            );
        }
    }
    a.report.openings = list;
}
pub(super) fn write(dir: &Path, cfg: &Audit, r: &Review, l: Lang) -> Result<()> {
    if r.openings.is_empty() {
        return Ok(());
    }
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Bestandsoeffnungen.csv"))?;
    csv.write_record([
        "ID",
        l.t("Raum", "Locale"),
        l.t("Wand", "Parete"),
        l.t("Bauteil", "Elemento"),
        l.t("Bestand", "Stato"),
        l.t("Einbaufugen dicht", "Giunti a tenuta"),
        l.t("Revision innen", "Ispezione interna"),
        l.t("Revision dicht", "Ispezione a tenuta"),
        l.t("Gut gedämmt", "Ben isolato"),
        l.t("Dichtung an drei Seiten", "Guarnizioni su tre lati"),
        l.t("Schwelle", "Soglia"),
        l.t("Tür luftdicht", "Porta a tenuta"),
        l.t("Nachrüstung empfohlen", "Isolamento consigliato"),
        l.t("Besonderer unterer Anschluss", "Nodo inferiore speciale"),
        l.t("Qualitätssiegel", "Sigillo di qualità"),
        l.t("Prüfung", "Verifica"),
        l.t("Beleg", "Documento"),
    ])?;
    let flag = |x: Option<bool>| match x {
        Some(true) => l.t("Ja", "Sì"),
        Some(false) => l.t("Nein", "No"),
        _ => "",
    };
    for q in &r.openings {
        let d = cfg.openings.get(&q.key).cloned().unwrap_or_default();
        let live = d.status == Status::Retained;
        csv.write_record([
            q.key.as_str(),
            &format!("R{}", q.room),
            &format!("W-{}", q.wall),
            if q.window {
                l.t("Rollladenkasten", "Cassonetto")
            } else {
                l.t("Tür", "Porta")
            },
            q.status.label(l, q.window),
            flag(d.joints.filter(|_| live)),
            flag(d.inner_hatch.filter(|_| live)),
            flag(d.hatch_tight.filter(|_| live)),
            flag(d.insulated.filter(|_| live)),
            flag(d.sides.filter(|_| live)),
            flag(d.sill.filter(|_| live)),
            flag(d.tight.filter(|_| live)),
            flag((q.window && live).then_some(q.retrofit)),
            flag(Some(d.special_sill)),
            flag(Some(d.certified)),
            q.outcome.map(|v| v.label(l)).unwrap_or("–"),
            &d.reference,
        ])?;
    }
    csv.flush()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_hatch_is_not_a_leak() {
        let mut d = Opening {
            status: Status::Retained,
            joints: Some(true),
            inner_hatch: Some(false),
            insulated: Some(false),
            ..Default::default()
        };
        assert_eq!(d.evaluate(true), Some(Outcome::Met));
        d.inner_hatch = Some(true);
        assert_eq!(d.evaluate(true), Some(Outcome::Missing));
        d.hatch_tight = Some(false);
        assert_eq!(d.evaluate(true), Some(Outcome::Failed));
        d.status = Status::New;
        assert_eq!(d.evaluate(true), None);
    }
    #[test]
    fn door_threshold_and_three_seals_are_independent() {
        let mut d = Opening {
            status: Status::Retained,
            sides: Some(true),
            sill: Some(true),
            tight: Some(true),
            ..Default::default()
        };
        assert_eq!(d.evaluate(false), Some(Outcome::Met));
        d.sill = Some(false);
        d.tight = None;
        assert_eq!(d.evaluate(false), Some(Outcome::Failed));
        d.sill = Some(true);
        assert_eq!(d.evaluate(false), Some(Outcome::Missing));
        assert!(d.validate("F-20").is_err());
        assert!(d.validate("T-13").is_ok());
    }
}
