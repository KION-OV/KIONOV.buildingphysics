use super::*;
use district::CARRIER;
const CO: &str = "CO2";
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-7 + 1e-10 * b.abs()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Carrier {
    pub index: u8,
    pub row: u16,
    pub kwh: f64,
    pub factors: Energy,
    pub primary: Energy,
    pub emission_factor: f64,
    pub emissions: f64,
    pub verified: bool,
}
impl Carrier {
    pub fn label(&self, l: Lang) -> &'static str {
        match self.index {
            0 => l.t("Solarthermie", "Solare termico"),
            1 => l.t("PV-Eigenverbrauch", "Fotovoltaico utilizzato"),
            2 => l.t("Fernwärme", "Teleriscaldamento"),
            3 => l.t("Heizöl extra leicht", "Gasolio ultraleggero"),
            4 => l.t("Heizöl leicht", "Gasolio leggero"),
            5 => l.t("Flüssiggas", "GPL"),
            6 => l.t("Rapsöl", "Olio di colza"),
            7 => l.t("Erdgas", "Metano"),
            8 => l.t("Hackschnitzel", "Cippato"),
            9 => l.t("Scheitholz und Briketts", "Legna e bricchette"),
            10 => "Pellet",
            11 => l.t("Netzstrom", "Elettricità da rete"),
            _ => "–",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flow {
    pub service: Service,
    pub row: u16,
    pub heat: f64,
    pub electricity: f64,
    pub primary: Energy,
    pub emissions: f64,
    pub carriers: Vec<Carrier>,
    pub verified: bool,
}
impl Flow {
    pub fn solar(&self) -> f64 {
        self.carriers
            .iter()
            .filter(|x| x.index == 0)
            .map(|x| x.kwh)
            .sum()
    }
    pub fn grid(&self) -> f64 {
        self.carriers
            .iter()
            .filter(|x| x.index == 11)
            .map(|x| x.primary.renewable)
            .sum()
    }
    pub fn pv(&self) -> f64 {
        self.carriers
            .iter()
            .filter(|x| x.index == 1)
            .map(|x| x.kwh)
            .sum()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recovery {
    pub row: u16,
    pub exported: f64,
    pub pump: f64,
    pub combined: f64,
    pub dedicated: f64,
    pub active: f64,
    pub passive: f64,
    pub condenser: f64,
    pub water: f64,
    pub renewable: f64,
}
impl Recovery {
    pub fn for_service(&self, s: Service) -> f64 {
        match s {
            Service::Water => self.combined + self.dedicated + self.condenser + self.water,
            Service::Heating => self.pump + self.passive + self.active,
            _ => 0.,
        }
    }
    pub fn sources(&self, l: Lang) -> [(&'static str, f64); 8] {
        [
            (
                l.t("PV-Einspeisung · separat", "Fotovoltaico ceduto · separato"),
                self.exported,
            ),
            (
                l.t("Wärmepumpe Heizung", "Pompa di calore riscaldamento"),
                self.pump,
            ),
            (
                l.t("Wärmepumpe kombiniert · WW", "Pompa combinata · ACS"),
                self.combined,
            ),
            (
                l.t("Wärmepumpe nur Warmwasser", "Pompa dedicata ACS"),
                self.dedicated,
            ),
            (
                l.t("Thermodynamische Rückgewinnung", "Recupero termodinamico"),
                self.active,
            ),
            (
                l.t("Passive Rückgewinnung", "Recupero passivo"),
                self.passive,
            ),
            (
                l.t("Kondensator für Warmwasser", "Condensatore per ACS"),
                self.condenser,
            ),
            (
                l.t(
                    "Thermodynamische Rückgewinnung WW",
                    "Recupero termodinamico ACS",
                ),
                self.water,
            ),
        ]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Station {
    pub comparison: bool,
    pub flows: Vec<Flow>,
    pub recovery: Recovery,
    pub auxiliary: Option<Auxiliary>,
    pub primary: Energy,
    pub emissions: f64,
    pub emission_generation: f64,
    pub verified: bool,
}
impl Station {
    pub fn label(&self, l: Lang) -> &'static str {
        if self.comparison {
            l.t("Vergleichsklima", "Clima di confronto")
        } else {
            l.t("Standort", "Località")
        }
    }
    pub fn flow(&self, s: Service) -> Option<&Flow> {
        self.flows.iter().find(|f| f.service == s)
    }
    pub fn direct(&self, s: Service) -> Option<Energy> {
        let mut q = self.flow(s)?.primary;
        q.renewable += self.recovery.for_service(s);
        Some(q)
    }
}
/// Only formula cells can become reference positions. Multipliers that
/// are plain numbers are read locally and checked against the products.
struct Reader<'a, 'b> {
    t: &'a Template,
    calc: &'a mut Calculation<'b>,
    values: BTreeMap<String, Input>,
    missing: Vec<String>,
}
impl Reader<'_, '_> {
    fn read(&mut self, sh: &str, addr: &str) -> Option<Input> {
        let k = self.t.book.key(sh, addr).ok()?;
        let v = Input::from_value(self.calc.value(k)).ok()?;
        if self.t.book.is_formula(k) {
            self.values.insert(format!("{sh}!{addr}"), v.clone());
        }
        Some(v)
    }
    fn num(&mut self, sh: &str, col: char, row: u16) -> Option<f64> {
        let addr = format!("{col}{row}");
        let v = self
            .read(sh, &addr)
            .and_then(|v| v.number())
            .filter(|v| v.is_finite());
        if v.is_none() {
            self.missing.push(format!("{sh}!{addr}"))
        }
        v
    }
    fn carrier(&mut self, row: u16, index: u8, service: Service) -> Option<Carrier> {
        let mut n = |col| self.num(CARRIER, col, row);
        let kwh = n('P')?;
        let factors = Energy {
            nonrenewable: if index == 1 { 0. } else { n('Q')? },
            renewable: n('R')?,
        };
        let primary = Energy {
            nonrenewable: n('S')?,
            renewable: n('T')?,
        };
        let total = n('U')?;
        // Solar carriers and the unused cooling-network slot have no
        // emission column. Do not silently waive a populated network.
        let no_x = index < 2 || index == 2 && service == Service::Cooling;
        let (emission_factor, emissions) = if no_x { (0., 0.) } else { (n('V')?, n('X')?) };
        let prod = factors.scale(kwh);
        let verified = !(index == 2 && service == Service::Cooling && kwh != 0.)
            && kwh >= -1e-9
            && same(prod.nonrenewable, primary.nonrenewable)
            && same(prod.renewable, primary.renewable)
            && same(primary.total(), total)
            && same(emission_factor * kwh, emissions);
        Some(Carrier {
            index,
            row,
            kwh,
            factors,
            primary,
            emission_factor,
            emissions,
            verified,
        })
    }
    fn flow(&mut self, comparison: bool, idx: usize, row: u16) -> Option<Flow> {
        let service = ALL[idx];
        let j = idx as u16;
        let (a, b) = if comparison { ('K', 'L') } else { ('I', 'J') };
        let heat = self.num(CO, a, 8 + j)?;
        let electricity = self.num(CO, b, 8 + j)?;
        let primary = Energy {
            nonrenewable: self.num(CO, a, 17 + j)?,
            renewable: self.num(CO, a, 25 + j)?,
        };
        let emissions = self.num(CO, a, 54 + j)?;
        let mut list = Vec::new();
        let mut sum = Energy::default();
        let mut end = 0.;
        let mut kg = 0.;
        let mut verified = true;
        for k in 0..12u8 {
            let c = self.carrier(row - 12 + k as u16, k, service)?;
            sum = sum.plus(c.primary);
            // The final-energy columns exclude the useful solar heat.
            // Its renewable primary contribution remains in the carrier sum.
            if k != 0 {
                end += c.kwh;
            }
            kg += c.emissions;
            verified &= c.verified;
            if c.kwh != 0. || c.primary.total() != 0. || c.emissions != 0. || !c.verified {
                list.push(c)
            }
        }
        let s = self.num(CARRIER, 'S', row)?;
        let t = self.num(CARRIER, 'T', row)?;
        let u = self.num(CARRIER, 'U', row)?;
        let x = self.num(CARRIER, 'X', row + 1)?;
        verified &= same(heat + electricity, end)
            && same(sum.renewable, t)
            && same(t, primary.renewable)
            && same(sum.nonrenewable, s)
            && same(s, primary.nonrenewable)
            && same(u, primary.total())
            && same(x, kg)
            && same(x, emissions);
        Some(Flow {
            service,
            row,
            heat,
            electricity,
            primary,
            emissions,
            carriers: list,
            verified,
        })
    }
    fn station(&mut self, comparison: bool) -> Option<Station> {
        let (rows, a, b, row) = if comparison {
            ([33, 68, 103, 138, 173], 'K', 'L', 208)
        } else {
            ([15, 52, 87, 122, 157], 'I', 'J', 192)
        };
        let flows = rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| self.flow(comparison, i, row))
            .collect::<Option<Vec<_>>>()?;
        let mut n = |col| self.num(CARRIER, col, row);
        let recovery = Recovery {
            row,
            exported: n('C')?,
            pump: n('D')?,
            combined: n('E')?,
            dedicated: n('F')?,
            active: n('G')?,
            passive: n('H')?,
            condenser: n('I')?,
            water: n('J')?,
            renewable: n('T')?,
        };
        let rec_total = n('U')?;
        let rec = self.num(CO, a, 30)?;
        let heat = self.num(CO, a, 13)?;
        let electricity = self.num(CO, b, 13)?;
        let primary = Energy {
            nonrenewable: self.num(CO, a, 22)?,
            renewable: self.num(CO, a, 31)?,
        };
        let total = self.num(CO, a, 34)?;
        let emission_generation = self.num(CO, a, 59)?;
        let emissions = self.num(CO, a, 60)?;
        let sum = flows
            .iter()
            .fold(Energy::default(), |s, f| s.plus(f.primary));
        let verified = flows.iter().all(|f| f.verified)
            && same(heat, flows.iter().map(|q| q.heat).sum())
            && same(electricity, flows.iter().map(|q| q.electricity).sum())
            && same(rec, recovery.renewable)
            && same(rec, rec_total)
            && same(
                rec,
                THERMAL.into_iter().map(|s| recovery.for_service(s)).sum(),
            )
            && same(primary.nonrenewable, sum.nonrenewable)
            && same(primary.renewable, sum.renewable + rec)
            && same(primary.total(), total)
            && same(
                emissions,
                flows.iter().map(|f| f.emissions).sum::<f64>() + emission_generation,
            );
        let auxiliary = Auxiliary::read(
            self.t,
            self.calc,
            comparison,
            flows
                .iter()
                .find(|f| f.service == Service::Auxiliary)?
                .electricity,
        );
        Some(Station {
            auxiliary,
            comparison,
            flows,
            recovery,
            primary,
            emissions,
            emission_generation,
            verified,
        })
    }
    fn water(&mut self, site: Option<&Station>) -> Option<Energy> {
        let expected = site?.direct(Service::Water)?;
        let w = Energy {
            nonrenewable: self.num(CO, 'P', 37)?,
            renewable: self.num(CO, 'P', 38)?,
        };
        let total = self.num(CO, 'P', 39)?;
        if same(expected.nonrenewable, w.nonrenewable)
            && same(expected.renewable, w.renewable)
            && same(w.total(), total)
        {
            Some(w)
        } else {
            self.missing.push("CO2!P37:P39".into());
            None
        }
    }
}
pub(super) fn read(
    t: &Template,
    calc: &mut Calculation<'_>,
    m: &Audit,
    plant: Option<f64>,
    public: bool,
    tyrol: bool,
) -> Summary {
    let mut d = Reader {
        t,
        calc,
        values: BTreeMap::new(),
        missing: Vec::new(),
    };
    let site = d.station(false);
    let comparison = d.station(true);
    let water = d.water(site.as_ref());
    for addr in [
        "J36", "J37", "J39", "J40", "R29", "R30", "R43", "T29", "T30", "U29", "U30", "T33",
    ] {
        d.read(CO, addr);
    }
    Summary {
        site,
        comparison,
        values: d.values,
        missing: d.missing,
        water,
        quotas: vec![],
        program_plant: match plant {
            Some(1.) => Some(true),
            Some(2.) => Some(false),
            _ => None,
        },
        public,
        tyrol,
        intervention: m.legal.intervention,
        suggestion: m.renewables.renovation.proposed(),
        electrical: None,
        issues: vec![],
    }
}
