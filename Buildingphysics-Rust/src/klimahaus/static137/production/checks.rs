use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Review,
    Missing,
    Failed,
}
impl Status {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Ok => l.t("Stimmt", "Verificato"),
            Self::Review => l.t("Prüfen", "Da verificare"),
            Self::Missing => l.t("Fehlt", "Mancante"),
            Self::Failed => l.t("Abweichung", "Scostamento"),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub key: String,
    pub code: String,
    pub observed: Option<f64>,
    pub expected: Option<f64>,
    pub status: Status,
}
impl Check {
    pub fn label(&self, l: Lang) -> String {
        let what = match self.key.as_str() {
            "usage" => l.t(
                "Lichtprofil und Gebäudenutzung",
                "Profilo e destinazione d’uso",
            ),
            "lighting" => l.t("Strombedarf Beleuchtung", "Fabbisogno illuminazione"),
            "carrier" => l.t(
                "Beleuchtung im Energieträgerblatt",
                "Illuminazione nei vettori energetici",
            ),
            "leni" => l.t(
                "Monatssumme des Standardprofils",
                "Somma dei mesi del profilo standard",
            ),
            "thermal" => l.t("Thermische Leistung", "Potenza termica"),
            "rating" => l.t("Gesamtwirkungsgrad", "Rendimento complessivo"),
            "curve" => l.t("Summe der 49 Abschnitte", "Somma dei 49 intervalli"),
            "supply" => l.t(
                "Wärme für Heizung und Warmwasser",
                "Calore per riscaldamento e ACS",
            ),
            "coverage" => l.t(
                "Deckungsanteil im Vergleichsklima",
                "Quota nel clima di confronto",
            ),
            "el-heat" => l.t(
                "Strom aus Wärmeerzeugung",
                "Elettricità con produzione di calore",
            ),
            "el-cool" => l.t(
                "Strom aus Kälteerzeugung",
                "Elettricità con produzione di freddo",
            ),
            "backup" => l.t("Zusatzkälte und Aufwand", "Integrazione e fabbisogno"),
            "consumption" => l.t("Kälte und Energiebedarf", "Freddo e fabbisogno"),
            "split" => l.t(
                "Angegebene Deckung der Kälte",
                "Copertura dichiarata del freddo",
            ),
            "sum" => l.t("Monatssumme", "Somma dei mesi"),
            "year" => l.t("Erzeugung und Jahreswert", "Produzione e valore annuo"),
            "balance" => l.t("Monatsbilanz der Kühlung", "Bilancio mensile del freddo"),
            "residual" => l.t("Ungedeckte Kälte", "Freddo non coperto"),
            "efficiency" => l.t("Wirkungsgrade prüfen", "Verificare i rendimenti"),
            _ => "",
        };
        format!("{} · {}", what, self.code)
    }
    fn numeric(key: &str, code: &str, a: Option<f64>, b: Option<f64>) -> Self {
        let status = match a.zip(b) {
            None => Status::Missing,
            Some((a, b)) if (a - b).abs() <= 1e-7 + 1e-9 * a.abs().max(b.abs()) => Status::Ok,
            _ => Status::Failed,
        };
        Self {
            key: key.into(),
            code: code.into(),
            observed: a,
            expected: b,
            status,
        }
    }
}
fn ratio(v: Option<f64>, r: Option<f64>) -> Option<f64> {
    let v = v?;
    if v == 0. {
        return Some(0.);
    }
    Some(v / r.filter(|x| *x > 0.)?)
}
fn electricity(q: Option<f64>, el: Option<f64>, th: Option<f64>) -> Option<f64> {
    Some(ratio(q, th)? * el?)
}
pub(super) fn run(b: &Balance) -> Vec<Check> {
    let n = Check::numeric;
    let l = &b.lighting;
    let mut usage = n(
        "usage",
        "M7",
        Some(l.profile as f64),
        l.suggested.map(f64::from),
    );
    if usage.status != Status::Ok {
        usage.status = Status::Review
    }
    let mut v = vec![
        usage,
        n("leni", "N13", l.standard.into_iter().sum(), l.leni),
        n(
            "lighting",
            "J12",
            l.annual,
            l.manual.or_else(|| l.expected()),
        ),
    ];
    if l.carrier.is_some() {
        v.push(n("carrier", "J12", l.carrier, l.annual));
    }
    let h = |k| b.num(HEAT, k);
    let c = |k| b.num(COOL, k);
    for (active, tag, el, th, scale) in [
        (b.heating, "J89 + J90", h("J89"), h("J90"), 100.),
        (b.cooling == 3, "J62 + J63", c("J62"), c("J63"), 1.),
    ] {
        if active {
            let mut eff = n(
                "efficiency",
                tag,
                el.zip(th).map(|(x, y)| (x + y) * 100. / scale),
                None,
            );
            eff.status = match el.zip(th) {
                None => Status::Missing,
                Some((x, y)) if x <= 0. || y <= 0. || x > scale || y > scale => Status::Failed,
                Some((x, y)) if x + y > scale + 1e-9 => Status::Review,
                _ => Status::Ok,
            };
            v.push(eff);
        }
    }
    if b.heating {
        v.push(n(
            "rating",
            "J91",
            h("J91"),
            h("J89").zip(h("J90")).map(|(e, t)| e + t),
        ));
        v.push(n(
            "thermal",
            "C7",
            b.point('C', 7),
            electricity(h("J88"), h("J90"), h("J89")),
        ));
        for (col, target) in [
            ('E', "E63"),
            ('F', "F63"),
            ('J', "J63"),
            ('M', "M63"),
            ('N', "N63"),
            ('Q', "Q63"),
        ] {
            v.push(n(
                "curve",
                target,
                CURVE.map(|r| b.point(col, r)).sum(),
                b.num(CHP, target),
            ));
        }
        for (k, a, col) in [('I', "C10", 'F'), ('J', "K10", 'N')] {
            v.push(n("curve", a, b.point(col, 63), b.num(CHP, a)));
            let get = |i| b.num(HEAT, &format!("{k}{i}"));
            let output = get(94).zip(get(95)).map(|(a, b)| a + b);
            if k == 'I' {
                v.push(n("supply", "J63", output, b.point('J', 63)))
            }
            v.push(n(
                "el-heat",
                &format!("{k}93"),
                get(93),
                electricity(output, h("J89"), h("J90")),
            ));
        }
        if b.coverage('I').is_some() && b.coverage('J').is_some() {
            let mut norm = n("coverage", "I / J", b.coverage('J'), b.coverage('I'));
            if norm.status == Status::Failed {
                norm.status = Status::Review
            }
            v.push(norm)
        }
    }
    for k in ['I', 'J'] {
        let get = |i| b.num(COOL, &format!("{k}{i}"));
        let (tag, output, energy, efficiency) = match b.cooling {
            1 => ("consumption", 45, 46, get(44)),
            2 => ("consumption", 54, 55, get(53)),
            3 => {
                v.push(n(
                    "el-cool",
                    &format!("{k}72"),
                    get(72),
                    electricity(ratio(get(71), get(69)), c("J62"), c("J63")),
                ));
                ("backup", 73, 75, get(70))
            }
            4 => ("backup", 89, 90, get(87)),
            5 => ("consumption", 98, 99, c("J96")),
            _ => continue,
        };
        v.push(n(
            tag,
            &format!("{k}{energy}"),
            get(energy),
            ratio(get(output), efficiency),
        ))
    }
    if b.monthly(false, 12, "QS").is_some() {
        for (side, row) in [(false, 170), (true, 188)] {
            v.push(n(
                "sum",
                &format!("QS{row}"),
                (0..12).map(|m| b.monthly(side, m, "QS")).sum(),
                b.monthly(side, 12, "QS"),
            ));
        }
        v.push(n("lighting", "QS170", b.monthly(false, 12, "QS"), l.annual));
    }
    if b.has_months() {
        for (side, code) in [(false, 'I'), (true, 'J')] {
            let last = if side { 188 } else { 170 };
            for &(col, index) in [("OV", 0), ("QH", 0)]
                .iter()
                .chain(months::columns(b.cooling))
            {
                let annual = b.monthly(side, 12, col);
                v.push(n(
                    "sum",
                    &format!("{col}{last}"),
                    (0..12)
                        .filter(|i| summer((i + 1) as u8))
                        .map(|i| b.monthly(side, i, col))
                        .sum(),
                    annual,
                ));
                if index > 0 {
                    let a = format!("{code}{index}");
                    v.push(n("year", &a, annual, b.num(COOL, &a)));
                }
            }
            let count = (0..12).filter(|&i| b.period(side, i).closed()).count();
            v.push(n(
                "balance",
                &format!("{code} · OV"),
                Some(count as f64),
                Some(12.),
            ));
            let mut u = n(
                "residual",
                &format!("QH{last}"),
                b.period(side, 12).unmet,
                Some(0.),
            );
            if u.status == Status::Failed && u.observed.is_some_and(|x| x > 0.) {
                u.status = Status::Review
            }
            v.push(u);
        }
    }
    if b.cooling == 5 && c("J93").is_some_and(|x| x < 1.) {
        v.push(Check {
            key: "split".into(),
            code: "J93".into(),
            observed: c("J93"),
            expected: Some(1.),
            status: Status::Review,
        });
    }
    v
}
