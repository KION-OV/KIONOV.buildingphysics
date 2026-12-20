use super::*;

/// One row per energy service and calculation station. P is the energy
/// on the carrier side. It is not the useful heating requirement (HWB).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub row: u16,
    pub dhw: bool,
    pub comparison: bool,
    pub values: BTreeMap<String, f64>,
    pub verified: bool,
}
impl Balance {
    pub fn value(&self, c: char) -> Option<f64> {
        self.values.get(&format!("{c}{}", self.row)).copied()
    }
    pub fn label(&self, l: Lang) -> String {
        format!(
            "{} · {}",
            if self.dhw {
                l.t("Warmwasser", "ACS")
            } else {
                l.t("Heizung", "Riscaldamento")
            },
            if self.comparison {
                l.t("Vergleich", "Confronto")
            } else {
                l.t("Standort", "Località")
            }
        )
    }
    fn check(&self, source: Option<&Record>) -> bool {
        let v = |c| self.value(c).unwrap_or(f64::NAN);
        let same = |x: f64, y: f64| (x - y).abs() <= 1e-8 + 1e-9 * y.abs();
        let e = v('P');
        self.values.len() == 8
            && self.values.values().all(|n| n.is_finite() && *n >= 0.)
            && same(v('S'), e * v('Q'))
            && same(v('T'), e * v('R'))
            && same(v('U'), v('S') + v('T'))
            && same(v('X'), e * v('V'))
            && source
                .is_none_or(|q| same(v('Q'), q.nren) && same(v('R'), q.ren) && same(v('V'), q.co2))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub assigned: Option<Selection>,
    pub source: Outcome,
    pub site: Outcome,
    pub climate: String,
    pub fuel: Option<u8>,
    pub kw: Option<f64>,
    pub efficient: Option<bool>,
    pub rows: Vec<Balance>,
    pub indicators: BTreeMap<String, Input>,
    pub others: Vec<String>,
    pub dedicated: bool,
}
impl Summary {
    pub fn sum(&self, col: char) -> Option<f64> {
        self.rows
            .iter()
            .filter(|r| !r.comparison)
            .try_fold(0., |sum, row| row.value(col).map(|v| v + sum))
    }
    pub fn verified(&self) -> bool {
        self.rows.len() == 4
            && self.rows.iter().all(|q| q.verified)
            && self.kw.is_some_and(|x| x > 0.)
            && self.assigned.as_ref().is_none_or(|s| {
                s.network.consistent()
                    && self.source == Outcome::Met
                    && s.connected != Some(false)
                    && self.site == Outcome::Met
            })
    }
    /// Preliminary compatibility only. Full coverage still requires a
    /// separate operator declaration even for a single efficient network.
    pub fn potential(&self, dhw: bool) -> bool {
        self.verified()
            && self.efficient == Some(true)
            && self.others.is_empty()
            && self
                .rows
                .iter()
                .any(|q| !q.dhw && !q.comparison && q.value('P').is_some_and(|x| x > 0.))
            && (!dhw
                || !self.dedicated
                    && self
                        .rows
                        .iter()
                        .any(|q| q.dhw && !q.comparison && q.value('P').is_some_and(|x| x > 0.)))
    }
}
pub(in super::super) fn read(
    t: &Template,
    plan: &Plan,
    settings: &Settings,
    result: &ResultSet,
    calc: &mut Calculation<'_>,
    tyrol: bool,
) -> Option<Summary> {
    let mut get = |sh: &str, addr: &str| {
        t.book
            .key(sh, addr)
            .ok()
            .map(|k| calc.value(k))
            .unwrap_or_default()
    };
    let flag = |x: Value| match x {
        Value::Bool(b) => Some(b),
        Value::Number(n) if n == 0. || n == 1. => Some(n == 1.),
        _ => None,
    };
    if flag(get(HEAT, "L186")) != Some(true) {
        return None;
    }
    let assigned = settings.district.clone();
    let climate = result.string("climate");
    let (source, site) = if let Some(q) = &assigned {
        let here = review::radon::climate_station(&climate).map(|q| q.0);
        let matches = tyrol && here == Some(q.network.municipality);
        let place = if matches {
            Outcome::Met
        } else if here.is_some() || !tyrol {
            Outcome::Failed
        } else {
            Outcome::Missing
        };
        let source = if plan.issues.iter().any(|s| s == "district-source") {
            Outcome::Missing
        } else {
            Outcome::Met
        };
        (source, place)
    } else {
        (Outcome::Review, Outcome::Review)
    };
    let mut rows = Vec::new();
    for row in [5, 23, 77, 93] {
        let mut b = Balance {
            row,
            dhw: row >= 77,
            comparison: matches!(row, 23 | 93),
            values: BTreeMap::new(),
            verified: false,
        };
        for col in "PQRSTUVX".chars() {
            let addr = format!("{col}{row}");
            if let Some(n) = get(CARRIER, &addr).number() {
                b.values.insert(addr, n);
            }
        }
        b.verified = b.check(assigned.as_ref().map(|q| &q.network));
        rows.push(b);
    }
    let mut indicators = BTreeMap::new();
    for addr in ["J36", "J39", "P37", "P38", "P39", "R43", "T33"] {
        if let Ok(v) = Input::from_value(get("CO2", addr)) {
            indicators.insert(addr.into(), v);
        }
    }
    let others = [
        ("L86", "BHKW"),
        ("L114", "WP-H"),
        ("L136", "K1"),
        ("L161", "K2"),
        ("L197", "EL"),
    ]
    .into_iter()
    .filter_map(|(addr, id)| (flag(get(HEAT, addr)) == Some(true)).then(|| id.to_owned()))
    .collect();
    Some(Summary {
        assigned,
        source,
        site,
        climate,
        rows,
        kw: get(HEAT, "J188").number(),
        fuel: get(HEAT, "L187").number().map(|v| v as u8),
        efficient: flag(get(HEAT, "L191")),
        indicators,
        others,
        dedicated: get(DHW, "L24").number() == Some(2.),
    })
}
pub(in super::super) fn write(dir: &Path, s: Option<&Summary>, l: Lang) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Fernwaerme.csv"))?;
    csv.write_record([
        l.t("Dienst", "Servizio"),
        l.t("Blatt", "Foglio"),
        l.t("Zeile", "Riga"),
        "P kWh/a",
        "Q fp,nren",
        "R fp,ren",
        "S kWh/a",
        "T kWh/a",
        "U kWh/a",
        "V kg CO₂e/kWh",
        "X kg CO₂e/a",
        l.t("Bilanz", "Bilancio"),
    ])?;
    for r in &s.rows {
        let mut data = vec![r.label(l), CARRIER.into(), r.row.to_string()];
        data.extend(
            "PQRSTUVX"
                .chars()
                .map(|c| r.value(c).map(|x| x.to_string()).unwrap_or_default()),
        );
        data.push(if r.verified {
            "OK".into()
        } else {
            l.t("Prüfen", "Verificare").into()
        });
        csv.write_record(data)?;
    }
    csv.flush()?;
    let Some(sel) = &s.assigned else {
        return Ok(());
    };
    let r = &sel.network;
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Fernwaermenetz.csv"))?;
    out.write_record([
        l.t("Merkmal", "Parametro"),
        l.t("Wert", "Valore"),
        l.t("Tabelle", "Tabella"),
        "ProCasaClima 1.3.7",
    ])?;
    let mut add =
        |what: &str, v: String, from: &str, to: &str| out.write_record([what, &v, from, to]);
    let at = |c| format!("{c}{}", r.row);
    let yn = |b: bool| {
        if b {
            l.t("Ja", "Sì")
        } else {
            l.t("Nein", "No")
        }
    };
    add("XLSX", catalogue::VERSION.into(), catalogue::SHEET, "")?;
    add("SHA-256", r.sha256.clone(), catalogue::URL, "")?;
    add("COD", r.code.to_string(), &at('A'), "")?;
    add(l.t("Netz", "Rete"), r.name.clone(), &at('B'), "")?;
    add(
        l.t("Betreiber", "Gestore"),
        r.operator.clone(),
        &at('C'),
        "",
    )?;
    add(l.t("Gemeinde", "Comune"), r.town.clone(), &at('D'), "")?;
    add("ISTAT", format!("021{:03}", r.municipality), "", "")?;
    add(
        l.t("Energieträger", "Vettore"),
        r.fuel.to_string(),
        &at('F'),
        "L187",
    )?;
    add("kW", sel.kw.to_string(), "", "J188")?;
    add(
        "fp,nren",
        r.nren.to_string(),
        &at(if r.total.is_some() { 'K' } else { 'I' }),
        "J189",
    )?;
    add(
        "fp,ren",
        r.ren.to_string(),
        &at(if r.total.is_some() { 'L' } else { 'J' }),
        "K189",
    )?;
    if let Some(v) = r.total {
        add(
            l.t("Gesamt laut Liste", "Totale elenco"),
            v.to_string(),
            &at('M'),
            "",
        )?;
    }
    add(
        "fp,nren + fp,ren",
        r.sum().to_string(),
        &r.primary_cells(),
        "",
    )?;
    add("kg CO₂e/kWh", r.co2.to_string(), &r.co2_cell(), "J190")?;
    add(
        l.t("Effizient", "Efficiente"),
        yn(r.efficient).into(),
        &at('N'),
        "L191",
    )?;
    add(
        l.t("Anschluss", "Allacciamento"),
        sel.connected.map(yn).unwrap_or("–").into(),
        &sel.reference,
        "",
    )?;
    add(
        l.t("Original", "Originale"),
        s.source.label(l).into(),
        "",
        "",
    )?;
    add(
        l.t("Standort", "Località"),
        s.site.label(l).into(),
        &s.climate,
        "",
    )?;
    add(
        l.t("Summenprüfung", "Verifica somma"),
        yn(r.consistent()).into(),
        &r.primary_cells(),
        "",
    )?;
    out.flush()?;
    Ok(())
}
