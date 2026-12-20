//! Account for the individual lines that were actually sent to the two
//! input sheets. A missing value is never a measured zero. The result is a
//! sum of unweighted linear losses, not a component of annual energy in kWh.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Posting {
    pub ground: bool,
    pub row: usize,
    pub ids: Vec<String>,
    pub length_m: f64,
    pub linear_w_k: f64,
    pub input_m: Option<f64>,
    pub input_psi: Option<f64>,
    pub agrees: bool,
}

fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-7_f64.max(a.abs() * 1e-9)
}

impl Posting {
    pub fn sheet(&self) -> &'static str {
        if self.ground { ground::SHEET } else { BRIDGE }
    }
    pub fn addresses(&self) -> [String; 2] {
        let (length, psi) = if self.ground { ('L', 'K') } else { ('D', 'E') };
        [length, psi].map(|col| format!("{col}{}", self.row))
    }
    fn reconcile(&mut self, fields: &BTreeMap<String, Input>) {
        let number = |cell: &str| {
            fields
                .get(&format!("{}!{cell}", self.sheet()))
                .and_then(Input::number)
        };
        let [length, psi] = self.addresses();
        let actual_length = number(&length);
        let actual_psi = number(&psi);
        self.input_m = actual_length;
        self.input_psi = actual_psi;
        self.agrees = self.length_m > 0.
            && actual_length.zip(actual_psi).is_some_and(|(m, k)| {
                close(self.length_m, m)
                    && close(self.linear_w_k / self.length_m, k)
                    && close(self.linear_w_k, m * k)
            });
    }

    /// Match the correction of one ground row, including its inputs.
    /// A blank cell, a second possible match or a stale assignment
    /// must never look like a checked correction of zero.
    pub(crate) fn corrected_ground(&self, readings: &[ground::Reading]) -> Option<(usize, f64)> {
        if !self.ground || !self.agrees {
            return None;
        }
        let mut candidates = readings
            .iter()
            .filter(|r| r.link.detail == Some(self.row) && !r.link.wall);
        let r = candidates.next()?;
        if candidates.next().is_some()
            || !r.matched
            || !close(r.length?, self.input_m?)
            || !close(r.coefficient?, self.input_psi?)
            || !close(r.uncorrected?, self.input_w_k()?)
        {
            return None;
        }
        Some((
            r.link.bridge_index()?,
            r.bridge_conductance.filter(|n| n.is_finite())?,
        ))
    }

    pub(crate) fn corrected_label(row: usize, l: Lang) -> String {
        let q = l.t("Erdreich wirksam", "Terreno corretto");
        format!("{q} · {BRIDGE}!G{row}")
    }

    pub fn input_w_k(&self) -> Option<f64> {
        self.input_m
            .zip(self.input_psi)
            .map(|(m, k)| m * k)
            .filter(|v| v.is_finite())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Balance {
    pub postings: Vec<Posting>,
    pub assigned: usize,
    pub assumed: usize,
    pub fallback: usize,
    pub modeled: usize,
    pub omitted: usize,
    pub missing: usize,
    pub unrelated: Vec<String>,
    pub exterior_w_k: Option<f64>,
    pub ground_w_k: Option<f64>,
}

impl Link {
    fn contribution(&self) -> Option<(usize, f64)> {
        if matches!(self.origin, Origin::None | Origin::Resolved) {
            return None;
        }
        self.row
            .zip(self.psi)
            .filter(|(_, v)| v.is_finite() && self.metres.is_finite() && self.metres > 0.)
    }
}

// Count only the lines that never reached an input row. An explicit
// exemption or a posted row with a discrepancy has its own status.
fn ground_gap(rows: &[Row], l: Lang) -> Option<String> {
    let mut count = 0;
    let mut length = Some(0.);
    let mut needs_psi = false;
    let mut needs_row = false;
    for r in rows {
        let q = &r.link;
        if !q.ground || q.origin == Origin::Resolved || q.contribution().is_some() {
            continue;
        }
        count += 1;
        length = length
            .filter(|_| q.metres.is_finite() && q.metres > 0.)
            .map(|v| v + q.metres);
        needs_psi |= q.origin == Origin::None || !q.psi.is_some_and(f64::is_finite);
        needs_row |= q.row.is_none();
    }
    if count == 0 {
        return None;
    }
    let span = length
        .map(|v| format!("{} m", l.num(v, 2)))
        .unwrap_or_else(|| l.t("Länge prüfen", "Verificare la lunghezza").into());
    let mut msg = format!(
        "{} · {count} · {span}.",
        l.t("Fehlende Erdanschlüsse", "Nodi controterra mancanti")
    );
    if needs_row {
        msg.push_str(l.t(
            " Unter „Eingaben“ Bodenart und Gründung prüfen. Für die Detailrechnung Typ 11 mit passender Erdreichzeile wählen.",
            " Nei dati di input verificare tipo di pavimento e fondazione. Per il calcolo analitico scegliere il tipo 11 con la riga del terreno corrispondente."
        ));
    }
    if needs_psi {
        msg.push_str(l.t(
            " Den ψ-Wert am Anschluss prüfen.",
            " Verificare il valore ψ del nodo.",
        ));
    }
    Some(msg)
}

impl Summary {
    pub fn ground_gap(&self, l: Lang) -> Option<String> {
        ground_gap(&self.rows, l)
    }
}

impl Balance {
    pub fn total(&self) -> Option<f64> {
        match (self.exterior_w_k, self.ground_w_k) {
            (Some(x), Some(y)) => Some(x + y),
            (x, y) => x.or(y),
        }
    }
    pub fn mismatches(&self) -> usize {
        self.postings.iter().filter(|v| !v.agrees).count()
    }
    pub fn partial(&self) -> bool {
        self.missing > 0 || !self.unrelated.is_empty() || self.mismatches() > 0
    }

    pub(super) fn read(rows: &[Row], fields: &BTreeMap<String, Input>) -> Option<Self> {
        if rows.is_empty() {
            return None;
        }
        let mut b = Self::default();
        let mut by_row = BTreeMap::new();
        for r in rows {
            let q = &r.link;
            match q.origin {
                Origin::Demo => b.assumed += 1,
                Origin::Fallback => b.fallback += 1,
                Origin::Model => b.modeled += 1,
                Origin::Resolved => {
                    b.omitted += 1;
                    continue;
                }
                Origin::None => {}
            }
            let Some((row, k)) = q.contribution() else {
                b.missing += 1;
                continue;
            };
            let entry = by_row.entry((q.ground, row)).or_insert_with(|| Posting {
                ground: q.ground,
                row,
                ids: vec![],
                length_m: 0.,
                linear_w_k: 0.,
                input_m: None,
                input_psi: None,
                agrees: false,
            });
            entry.ids.push(q.id.clone());
            entry.length_m += q.metres;
            entry.linear_w_k += q.metres * k;
        }
        let mut inspect = |ground: bool, row: usize, sheet: &str, columns: [char; 2]| {
            if !by_row.contains_key(&(ground, row))
                && columns.iter().any(|col| {
                    fields
                        .get(&format!("{sheet}!{col}{row}"))
                        .is_some_and(|v| !matches!(v, Input::Blank))
                })
            {
                b.unrelated.push(format!(
                    "{sheet}!{}{} / {}{}",
                    columns[0], row, columns[1], row
                ));
            }
        };
        for row in 12..=42 {
            inspect(false, row, BRIDGE, ['D', 'E']);
        }
        for row in ground::lines() {
            inspect(true, row, ground::SHEET, ['L', 'K']);
        }
        for mut entry in by_row.into_values() {
            entry.reconcile(fields);
            if let Some(value) = entry.input_w_k().filter(|_| entry.agrees) {
                b.assigned += entry.ids.len();
                let dst = if entry.ground {
                    &mut b.ground_w_k
                } else {
                    &mut b.exterior_w_k
                };
                *dst = Some(dst.unwrap_or(0.) + value);
            }
            b.postings.push(entry);
        }
        Some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(id: &str, m: f64, k: f64, ground: bool, row: usize) -> Row {
        let (_, mut link, _) = super::super::tests::sample();
        link.ground = ground;
        link.id = id.into();
        link.metres = m;
        link.psi = Some(k);
        link.origin = Origin::Model;
        link.row = Some(row);
        Row {
            link,
            work: Work::New,
            method: Method::Unknown,
            minimum: Some(17.),
            surface: None,
            f_rsi: None,
            required_rsi: 0.25,
            outcome: Outcome::Missing,
            reasons: vec![],
        }
    }

    #[test]
    fn only_a_unique_matching_ground_record_can_supply_the_corrected_value() {
        let fields = BTreeMap::from([
            (format!("{}!L14", ground::SHEET), Input::Number(38.9)),
            (format!("{}!K14", ground::SHEET), Input::Number(1.)),
        ]);
        let model = [line("J-1", 38.9, 1., true, 14)];
        let mut p = Balance::read(&model, &fields).unwrap().postings.remove(0);
        let mut r: ground::Reading = serde_json::from_value(serde_json::json!({
            "link": { "keys": [], "assembly": "P", "row": 8, "detail": 14, "area": 95.,
                      "buried_walls": [], "wall": false, "over_basement": false },
            "matched": true, "length": 38.9, "coefficient": 1.,
            "uncorrected": 38.9, "bridge_conductance": 11.072
        }))
        .unwrap();
        let reading =
            |p: &Posting, r: &ground::Reading| p.corrected_ground(std::slice::from_ref(r));
        assert_eq!(reading(&p, &r), Some((47, 11.072)));
        assert_eq!(p.input_w_k(), Some(38.9));
        assert_eq!(p.corrected_ground(&[r.clone(), r.clone()]), None);
        assert_eq!(p.corrected_ground(&[]), None);
        r.bridge_conductance = None;
        assert_eq!(reading(&p, &r), None);
        r.bridge_conductance = Some(0.);
        assert_eq!(reading(&p, &r), Some((47, 0.)));
        r.link.detail = Some(19);
        assert_eq!(reading(&p, &r), None);
        r.link.detail = Some(14);
        r.length = Some(19.45);
        r.coefficient = Some(2.);
        assert_eq!(reading(&p, &r), None);
        r.length = Some(38.9);
        r.coefficient = Some(1.);
        r.matched = false;
        assert_eq!(reading(&p, &r), None);
        r.matched = true;
        p.agrees = false;
        assert_eq!(reading(&p, &r), None);
        p.agrees = true;
        p.ground = false;
        assert_eq!(reading(&p, &r), None);
    }

    #[test]
    fn fallback_alone_does_not_assign_a_ground_row() {
        let mut missing = line("J-1", 38.9, 1., true, 14);
        missing.link.origin = Origin::Fallback;
        missing.link.row = None;
        let mut solved = line("J-2", 7., 1., true, 14);
        solved.link.origin = Origin::Resolved;
        let mut outside = line("J-3", 9., 1., false, 14);
        outside.link.row = None;
        let mut rows = vec![missing, solved, outside, line("J-4", 1.1, 0.1, true, 15)];
        let balance = Balance::read(&rows, &BTreeMap::new()).unwrap();
        assert_eq!(
            (
                balance.fallback,
                balance.missing,
                balance.omitted,
                balance.mismatches()
            ),
            (1, 2, 1, 1)
        );
        for (l, expected) in [(Lang::De, "Typ 11"), (Lang::It, "tipo 11")] {
            let msg = ground_gap(&rows, l).unwrap();
            assert!(msg.contains("1 · 38,90 m") && msg.contains(expected) && !msg.contains('ψ'));
        }
        rows[0].link.row = Some(14);
        assert!(ground_gap(&rows, Lang::De).is_none());
        rows[0].link.psi = None;
        let msg = ground_gap(&rows, Lang::De).unwrap();
        assert!(msg.contains("38,90 m") && !msg.contains("Typ 11") && msg.contains('ψ'));
    }

    #[test]
    fn separate_sheets_same_row_and_weighted_ground_coefficient() {
        let mut a = line("J-1", 3., 0.035, false, 14);
        a.link.origin = Origin::Demo;
        let b = line("J-2", 1., -0.1, true, 14);
        let c = line("J-3", 4., 0.15, true, 14);
        let mut d = line("J-4", 1., 1., true, 14);
        d.link.psi = None;
        d.link.origin = Origin::None;
        let mut f = line("J-5", 1., 1., false, 14);
        f.link.origin = Origin::Resolved;
        let fields = BTreeMap::from([
            (format!("{BRIDGE}!D14"), Input::Number(3.)),
            (format!("{BRIDGE}!E14"), Input::Number(0.035)),
            (format!("{}!L14", ground::SHEET), Input::Number(5.)),
            (format!("{}!K14", ground::SHEET), Input::Number(0.1)),
        ]);
        let data = Balance::read(&[a, b, c, d, f], &fields).unwrap();
        assert_eq!(
            (
                data.assigned,
                data.omitted,
                data.missing,
                data.assumed,
                data.modeled
            ),
            (3, 1, 1, 1, 2)
        );
        assert_eq!(data.postings.len(), 2);
        assert!(data.partial() && data.postings.iter().all(|v| v.agrees));
        assert_eq!(data.postings[1].ids, ["J-2", "J-3"]);
        assert_eq!(data.ground_w_k, Some(0.5));
        assert!((data.total().unwrap() - 0.605).abs() < 1e-10);
        assert!(data.unrelated.is_empty());
    }
    #[test]
    fn equal_product_with_different_length_and_coefficient_is_still_a_mismatch() {
        let mut a = line("J-1", 2., 1., false, 12);
        a.link.origin = Origin::Fallback;
        let b = line("J-2", 1., 0., false, 13);
        let mut fields = BTreeMap::from([
            (format!("{BRIDGE}!D12"), Input::Number(4.)),
            (format!("{BRIDGE}!E12"), Input::Number(0.5)),
            (format!("{BRIDGE}!D13"), Input::Number(1.)),
            (format!("{BRIDGE}!E13"), Input::Number(0.)),
            (format!("{BRIDGE}!D14"), Input::Number(10.)),
        ]);
        let rows = [a, b];
        let data = Balance::read(&rows, &fields).unwrap();
        assert_eq!((data.assigned, data.fallback, data.mismatches()), (1, 1, 1));
        assert_eq!(data.total(), Some(0.));
        assert_eq!(data.unrelated.len(), 1);
        assert!(data.partial());
        fields.remove(&format!("{BRIDGE}!E13"));
        let missing = Balance::read(&rows, &fields).unwrap();
        assert_eq!(missing.total(), None);
        assert_eq!(missing.mismatches(), 2);
        assert!(Balance::read(&[], &fields).is_none());
    }
}
