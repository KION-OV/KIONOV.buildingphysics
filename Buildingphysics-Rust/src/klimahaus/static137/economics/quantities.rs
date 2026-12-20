//! Optional links from investment quantities to measured model components.
//! Calculate with full precision. Rounding happens only when displaying.
use super::*;
use boundary::Boundary;
use review::sun;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Wall,
    Door,
    Window,
    Blind,
    Roof,
    Raft,
    Collector,
    Pv,
}

impl Basis {
    /// For linked rows the price must match the stated unit. For instance,
    /// linking G154 means that the adjacent F154 price is per kWp.
    pub fn at(row: u32) -> Option<Self> {
        Some(match row {
            7..=10 => Self::Wall,
            12 => Self::Door,
            13 => Self::Window,
            14 => Self::Blind,
            16..=19 => Self::Roof,
            21 | 22 => Self::Raft,
            140 => Self::Collector,
            154 => Self::Pv,
            _ => return None,
        })
    }

    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Wall => l.t(
                "Außenwand ohne Öffnungen",
                "Pareti esterne al netto dei fori",
            ),
            Self::Door => l.t("Außentüren", "Porte esterne"),
            Self::Window => l.t("Außenfenster mit Rahmen", "Finestre esterne con telaio"),
            Self::Blind => l.t(
                "Fenster mit Außensonnenschutz",
                "Finestre con schermatura esterna",
            ),
            Self::Roof => l.t(
                "Dachfläche der Hülle",
                "Superficie di copertura disperdente",
            ),
            Self::Raft => l.t("Bodenplatte im Erdreich", "Platea controterra"),
            Self::Collector => l.t("Nettokollektorfläche", "Superficie netta collettori"),
            Self::Pv => l.t("PV-Spitzenleistung", "Potenza di picco FV"),
        }
    }

    pub fn unit(self) -> &'static str {
        if self == Self::Pv { "kWp" } else { "m²" }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Quantity {
    pub row: u32,
    pub basis: Basis,
    /// Gross exterior surfaces are positive and deductions negative.
    pub parts: BTreeMap<String, f64>,
}

impl Quantity {
    pub fn total(&self) -> f64 {
        self.parts.values().sum()
    }
}

#[derive(Default, Clone, Debug)]
pub struct Quantities {
    measures: BTreeMap<Basis, BTreeMap<String, f64>>,
    pub linked: Vec<Quantity>,
    invalid: bool,
}

impl Quantities {
    fn add(&mut self, basis: Basis, key: &str, v: f64) {
        if key.is_empty()
            || !v.is_finite()
            || self
                .measures
                .entry(basis)
                .or_default()
                .insert(key.into(), v)
                .is_some()
        {
            self.invalid = true;
        }
    }

    pub(in crate::klimahaus::static137) fn surface(
        &mut self,
        boundary: Boundary,
        key: &str,
        area: f64,
    ) {
        let basis = match boundary {
            Boundary::Wall => Basis::Wall,
            Boundary::Roof | Boundary::Slope => Basis::Roof,
            Boundary::Soil => Basis::Raft,
            _ => return,
        };
        if area <= 0. {
            self.invalid = true;
            return;
        }
        self.add(basis, key, area);
    }

    fn subtract(
        &mut self,
        host: &str,
        key: &str,
        windows: bool,
        area: f64,
        shade: Option<sun::Kind>,
    ) {
        if !(area.is_finite() && area > 0.)
            || !self
                .measures
                .get(&Basis::Wall)
                .is_some_and(|walls| walls.contains_key(host))
        {
            self.invalid = true;
            return;
        }
        self.add(Basis::Wall, key, -area);
        if windows {
            self.add(Basis::Window, key, area);
            if shade == Some(sun::Kind::Exterior) {
                self.add(Basis::Blind, key, area);
            }
        } else {
            self.add(Basis::Door, key, area);
        }
    }

    pub fn get(&self, row: u32) -> Option<Quantity> {
        let basis = Basis::at(row)?;
        if self.invalid {
            return None;
        }
        let parts = self.measures.get(&basis)?.clone();
        let value = Quantity { row, basis, parts };
        let total = value.total();
        (total.is_finite() && total > 0.).then_some(value)
    }

    fn collect(&mut self, p: &Plan, s: &Settings) {
        if p.manual
            || p.issues.iter().any(|issue| {
                ["material-", "geometry-", "boundary-opening-"]
                    .iter()
                    .any(|prefix| issue.starts_with(prefix))
            })
        {
            self.measures.clear();
        } else {
            let mut covered = s.audit.sun.complete;
            let mut used = BTreeMap::<&str, f64>::new();
            for q in p.transfers.iter().filter(|v| !v.buffer) {
                let shade = q
                    .key
                    .strip_prefix("F-")
                    .and_then(|v| v.parse::<u32>().ok())
                    .and_then(|id| s.audit.sun.windows.get(&id))
                    .map(|d| d.kind);
                if q.window && matches!(shade, None | Some(sun::Kind::Unknown)) {
                    covered = false;
                }
                let area = q.width * q.height;
                *used.entry(&q.wall).or_default() += area;
                self.subtract(&q.wall, &q.key, q.window, area, shade);
            }
            if !covered {
                self.measures.remove(&Basis::Blind);
            }
            let valid = used.iter().all(|(host, area)| {
                self.measures
                    .get(&Basis::Wall)
                    .and_then(|q| q.get(*host))
                    .is_some_and(|gross| *area <= gross + 1e-8)
            });
            if !valid || self.invalid {
                self.invalid = false;
                self.measures.clear();
            }
        }
        // Only use the installation actually submitted to the calculation.
        // No template defaults, roof projections or production estimates.
        for (i, array) in s.solar.arrays.iter().enumerate() {
            let key = format!("{}-{}", array.kind.code(), i + 1);
            if array.kind == solar::Kind::Pv {
                if let Some(kw) = array.kw() {
                    self.add(Basis::Pv, &key, kw);
                }
            } else {
                self.add(Basis::Collector, &key, array.surface());
            }
        }
        for (basis, cell) in [(Basis::Pv, "G42"), (Basis::Collector, "G7")] {
            let n = |cell: &str| {
                p.fields
                    .get(&format!("{SOLAR}!{cell}"))
                    .and_then(Input::number)
            };
            let qty = n(cell)
                .zip(if basis == Basis::Pv {
                    Some(1.)
                } else {
                    n("G8")
                })
                .map(|(v, k)| v * k);
            if let Some(parts) = self.measures.get(&basis)
                && !qty.is_some_and(|v| (parts.values().sum::<f64>() - v).abs() < 1e-8)
            {
                self.measures.remove(&basis);
            }
        }
    }
}

pub(in crate::klimahaus::static137) fn feed(
    t: &Template,
    p: &mut Plan,
    s: &Settings,
) -> Result<()> {
    let mut m = std::mem::take(&mut p.quantities);
    m.collect(p, s);
    for &row in &s.model_amounts {
        let q = m.get(row).with_context(|| {
            format!("G{row} · Modellmenge prüfen oder lösen / Verificare o scollegare la quantità")
        })?;
        let addr = format!("G{row}");
        let target = format!("{INVEST}!{addr}");
        ensure!(
            !s.fields.contains_key(&target),
            "{target} · Modellmenge und Handeingabe / Quantità collegata e dato manuale"
        );
        t.input(&target)?;
        p.add(INVEST, &addr, q.total(), "model-amount");
        m.linked.push(q);
    }
    p.quantities = m;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glazing_and_door_subtracted_once_with_blinds_measured_on_whole_window() {
        let mut m = Quantities::default();
        m.surface(Boundary::Wall, "W-1", 15.);
        m.surface(Boundary::Wall, "W-2", 21.);
        m.surface(Boundary::Roof, "D-3", 32.);
        m.surface(Boundary::Slope, "D-4-1", 13.);
        m.surface(Boundary::Soil, "D-5", 40.);
        m.surface(Boundary::Overhang, "D-6", 18.);
        m.surface(Boundary::Partition, "P-7", 10.);
        m.subtract("W-1", "F-9", true, 4.25, Some(sun::Kind::Exterior));
        m.subtract("W-1", "T-8", false, 2.1, None);
        m.subtract("W-2", "F-7", true, 1.5, Some(sun::Kind::Interior));
        for (row, n) in [
            (7, 28.15),
            (9, 28.15),
            (12, 2.1),
            (13, 5.75),
            (14, 4.25),
            (18, 45.),
            (22, 40.),
        ] {
            let q = m.get(row).unwrap();
            assert!((q.total() - n).abs() < 1e-8);
            assert_eq!(q.basis.unit(), "m²");
        }
        let wall = m.get(9).unwrap();
        assert_eq!(wall.parts["F-9"], -4.25);
        assert_eq!(wall.parts.len(), 5);
        assert!(m.get(154).is_none());
        assert_eq!(Basis::at(154).unwrap().unit(), "kWp");
        assert!(Basis::at(56).is_none());
    }
    #[test]
    fn duplicate_or_missing_assignment_never_supplies_a_partial_quantity() {
        let mut m = Quantities::default();
        m.surface(Boundary::Wall, "W-4", 1.);
        m.subtract("W-4", "F-1", true, 0.5, None);
        assert!(m.get(14).is_none());
        m.subtract("W-4", "F-1", true, 0.5, None);
        assert!(m.get(13).is_none() && m.get(9).is_none());
        let mut m = Quantities::default();
        m.surface(Boundary::Wall, "W-4", 4.);
        m.subtract("W-5", "T-2", false, 2., None);
        assert!(m.get(9).is_none() && m.get(12).is_none());
    }
}

#[test]
#[ignore = "uses the two local residential designs and the licensed 1.3.7 template"]
fn linked_investments_take_off_project_and_follow_changed_pv() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(|| -> Result<()> {
            let study = Study::open(Path::new(&std::env::var("KIONOV_KH_LOCAL_DESIGN")?))?;
            let t = Template::load(None)?;
            let p = &study.project;
            for (i, c) in p.cases.iter().enumerate() {
                let b = i == 1;
                let mut s = Settings::for_case(p, c);
                let mut input = vec![
                    (9, if b { 248.767228 } else { 246.40678 }),
                    (12, 2.475),
                    (13, if b { 44.0675 } else { 43.7675 }),
                    (18, 95.3296),
                    (22, 95.3296),
                    (154, if b { 5.6 } else { 4.0 }),
                ];
                if b {
                    input.push((14, 44.0675));
                }
                s.model_amounts.extend(input.iter().map(|(r, _)| *r));
                let acquire = |s: &Settings| crate::klimahaus::static137::plan(&t, p, c, s);
                let active = acquire(&s)?;
                assert_eq!(active.quantities.linked.len(), input.len());
                let addr = |row| format!("{INVEST}!G{row}");
                for (row, want) in input {
                    let got = active.fields[&addr(row)].number().unwrap();
                    assert!(
                        (got - want).abs() < 1e-8,
                        "case {i} G{row} got {got} vs {want}"
                    );
                }
                assert!(active.quantities.get(140).is_none());
                assert_eq!(active.quantities.get(14).is_some(), b);
                s.solar.arrays[0].peak_w = Some(420.);
                let more = acquire(&s)?;
                let peak = more.fields[&addr(154)].number().unwrap();
                assert!((peak - if b { 5.88 } else { 4.2 }).abs() < 1e-8);
                assert_eq!(active.fields[&addr(9)], more.fields[&addr(9)]);
                let roundtrip: Settings = serde_json::from_slice(&serde_json::to_vec(&s)?)?;
                assert_eq!(roundtrip.model_amounts, s.model_amounts);
                s.fields.insert(addr(9), Input::Number(160.));
                assert!(acquire(&s).is_err());
                s.fields.remove(&addr(9));
                for row in [140, 56] {
                    s.model_amounts.insert(row);
                    assert!(acquire(&s).is_err());
                    s.model_amounts.remove(&row);
                }
            }
            Ok(())
        })?
        .join()
        .expect("investment calculation")
}
