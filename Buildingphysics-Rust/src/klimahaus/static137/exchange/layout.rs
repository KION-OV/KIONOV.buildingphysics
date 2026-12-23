//! Two different, read-only exchange formats are produced by 1.3.7.
//! A missing sheet alone must never reclassify a damaged Excel export.
use super::*;

pub(super) const COSTS: &str = "Costi-Benefici";
pub(super) const INVEST_LABEL: &str = "Investition-Investimenti";
pub(super) const PUBLIC_RECORD: &str = "E42";
const REGULATION: &str = "Dati gen_DLH6";
pub(super) const DISTRICT_RENEWABLE: &str = "Heizanlagen - Riscaldamento!K189";
pub(super) const DISTRICT_EFFICIENT: &str = "Heizanlagen - Riscaldamento!L191";
pub(super) const PUBLIC: &str = "Objektdaten - dati dell'oggetto!J6";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Excel,
    Launcher,
}
impl Layout {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Excel => l.t("Excel · 17 Blätter", "Excel · 17 fogli"),
            Self::Launcher => l.t("Launcher · 16 Blätter", "Launcher · 16 fogli"),
        }
    }

    pub(super) fn detect(book: &Book, version: &str) -> Result<Self> {
        let read = |sheet: &str, addr: &str| -> Result<Value> {
            let k = book.key(sheet, addr)?;
            ensure!(!book.is_formula(k), "XLSX · {sheet}!{addr}");
            Ok(book.stored(k))
        };
        let present = book.sheet_id(REGULATION).is_some();
        let marker = read(VERSION_SHEET, "C3")?;
        let labels = [
            read(VERSION_SHEET, "A1")?,
            read(DATA, "A2")?,
            read(COSTS, "A1")?,
        ];
        let valid = match (book.sheets().len(), present) {
            (16, false)
                if version == VERSION
                    && marker == Value::Number(1.)
                    && labels.iter().all(Value::is_empty)
                    && read(VERSION_SHEET, "B3")?.is_empty() =>
            {
                Self::Launcher
            }
            (17, true)
                if version.split([':', ' ']).next_back() == Some(VERSION)
                    && marker.is_empty()
                    && labels == [VERSION_SHEET.into(), GENERAL.into(), economics::ECON.into()]
                    && read(VERSION_SHEET, "B3")?
                        .to_string()
                        .split([':', ' '])
                        .next_back()
                        == Some(VERSION) =>
            {
                Self::Excel
            }
            _ => bail!(
                "XLSX · Aufbau und Version prüfen / Verificare struttura e versione · {version}"
            ),
        };
        if valid == Self::Excel {
            // These are literal record identifiers. Check them before using
            // the first slab row or the number of parking spaces.
            for (sheet, cell, marker) in [
                (ground::SHEET, "A3", ground::SHEET),
                (REGULATION, "A13", review::mobility::SHEET),
                (REGULATION, "B13", "Numero posti auto"),
            ] {
                ensure!(
                    read(sheet, cell)? == Value::from(marker),
                    "Excel 1.3.7 · {sheet}!{cell} · {marker}"
                );
            }
            // Column A is the exporter’s block identifier, not a worksheet
            // reference. Reject shifted or mixed blocks before reading values.
            for (rows, label) in [
                (1..=26, economics::ECON),
                (27..=546, INVEST_LABEL),
                (547..=1896, economics::OPERATE),
                (1897..=1976, economics::COST),
            ] {
                for n in rows {
                    ensure!(
                        read(COSTS, &format!("A{n}"))? == Value::from(label),
                        "Excel 1.3.7 · {COSTS}!A{n} · {label}"
                    );
                }
            }
            let flag = read(DATA, PUBLIC_RECORD)?;
            ensure!(
                read(DATA, "A42")? == Value::from(OBJECT)
                    && (flag.is_empty() || matches!(flag, Value::Bool(_))),
                "Excel 1.3.7 · {DATA}!{PUBLIC_RECORD}"
            );
        }
        // A report marker may follow the four blocks. It does not create
        // new input slots. In particular there is no B13 or editable F
        // below a merged E in the ten total-cost records.
        let costs = book.sheet_id(COSTS).context(COSTS)?;
        for k in book.cells().filter(|k| k.sheet == costs) {
            let ok = match (k.col, k.row) {
                (1, 1..=1976) => valid == Self::Excel,
                (1, _) => valid == Self::Excel && book.stored(k) == Value::from("Report"),
                (2, 13) => false,
                (2, 546) if valid == Self::Launcher => matches!(book.stored(k), Value::Error(_)),
                (2, 1..=1896) => true,
                (2, 1897..=1976) => (k.row - 1897) % 8 != 1,
                _ => false,
            };
            ensure!(
                ok,
                "XLSX · {} · Belegung prüfen / Verificare valore",
                book.label(k)
            );
        }
        Ok(valid)
    }
    pub(super) fn destination(self, key: &str) -> Option<(&'static str, String)> {
        if let Some((sheet, cell)) = self.slab_or_parking(key) {
            return Some((sheet, cell.to_owned()));
        }
        // In the 16-sheet format C97 is the electric heating switch. The
        // district qualification and renewable factor have no proven slot.
        // Leave the unobserved auxiliary field H197 unmapped as well.
        if self == Self::Launcher
            && let Some((HEAT, cell)) = key.rsplit_once('!')
        {
            return match cell {
                "K189" | "L191" | "H197" => None,
                "L197" => Some((HEAT, "C97".into())),
                "J198" => Some((HEAT, "C98".into())),
                _ => super::destination(key),
            };
        }
        if key == PUBLIC && self == Self::Excel {
            return Some((DATA, PUBLIC_RECORD.to_owned()));
        }
        if economic(key) {
            let (page, addr) = key.rsplit_once('!')?;
            let (col, row) = addr.split_at(addr.find(|c: char| c.is_ascii_digit())?);
            return cost_record(self, page, col, row.parse().ok()?)
                .map(|i| (COSTS, format!("B{i}")));
        }
        super::destination(key)
    }

    // Verified against two ESPORTA files. The 16-sheet format, G6/G7,
    // the M14 label and later rows have no verified counterpart here.
    pub(super) fn slab_or_parking(self, key: &str) -> Option<(&'static str, &'static str)> {
        if self != Self::Excel {
            return None;
        }
        let (page, addr) = key.rsplit_once('!')?;
        if page == review::mobility::SHEET && addr == "C5" {
            return Some((REGULATION, "C13"));
        }
        if page != ground::SHEET {
            return None;
        }
        let slot = match addr {
            "B14" => "B3",
            "C14" => "C3",
            "D14" => "D3",
            "E14" => "E3",
            "F14" => "F3",
            "G14" => "G3",
            "K14" => "K3",
            "L14" => "L3",
            _ => return None,
        };
        Some((ground::SHEET, slot))
    }
}
// The workbook's currency format causes ESPORTA to round some, but
// not all, values to cents. This is diagnostic only. Never relax equality
// or infer the original number from an already rounded record.
pub(super) fn cent_rounding(key: &str, original: &Value, sent: &Value) -> bool {
    let (Value::Number(a), Value::Number(b)) = (original, sent) else {
        return false;
    };
    if !a.is_finite() || !b.is_finite() || (a - b).abs() <= 1e-8 || (a - b).abs() > 0.0050000001 {
        return false;
    }
    let Some((sheet, cell)) = key.rsplit_once('!') else {
        return false;
    };
    let Some((col, row)) = cell.split_at_checked(1) else {
        return false;
    };
    let Ok(r) = row.parse::<usize>() else {
        return false;
    };
    let money = match sheet {
        economics::OPERATE => "FGHIJMN".contains(col) && !matches!(r, 11 | 15 | 20 | 23 | 26),
        economics::COST => col == "K",
        _ => false,
    };
    money
        && cost_record(Layout::Excel, sheet, col, r).is_some()
        && ((a * 100.).round() / 100. - b).abs() <= 1e-9
}
pub(super) fn economic(key: &str) -> bool {
    key.rsplit_once('!').is_some_and(|(s, _)| {
        matches!(
            s,
            economics::ECON | economics::INVEST | economics::OPERATE | economics::COST
        )
    })
}

// Two independent 1.3.7 writers. Excel includes D22, the launcher
// omits it and starts investments one slot earlier. B546 is an error
// only in the launcher layout. Operating costs start at B547 in both.
fn cost_record(layout: Layout, page: &str, col: &str, row: usize) -> Option<usize> {
    let column = |columns: &str| (col.len() == 1).then(|| columns.find(col)).flatten();
    let offset = |groups: &[(usize, usize, usize)]| {
        groups
            .iter()
            .copied()
            .find(|&(a, b, _)| (a..=b).contains(&row))
    };
    match page {
        economics::ECON => Some(match (col, row) {
            ("D", 3..=12) => row - 2,
            ("D", 14 | 15) => row - 3,
            ("D", 17) => 14,
            ("E", 14) => 15,
            ("E", 17) => 16,
            ("D", 26..=32) => row - 9,
            ("D", 20 | 21) => row + 4,
            ("D", 22) if layout == Layout::Excel => 26,
            _ => return None,
        }),
        economics::INVEST => {
            let (first, last, base) = offset(&[
                (7, 10, 26),
                (12, 14, 42),
                (16, 19, 67),
                (21, 22, 83),
                (24, 25, 91),
                (27, 32, 99),
                (40, 60, 123),
                (63, 83, 207),
                (86, 106, 291),
                (109, 125, 375),
                (128, 143, 443),
                (146, 158, 507),
            ])?;
            let shift = usize::from(layout == Layout::Excel);
            if col == "I" {
                // Lifetimes of the last block occupy the gap after the windows.
                let start = if first == 146 {
                    54
                } else {
                    base + 3 * (last - first + 1)
                };
                Some(shift + start + row - first)
            } else {
                Some(shift + base + 3 * (row - first) + column("EFG")?)
            }
        }
        economics::OPERATE => {
            let (first, _, base) = offset(&[
                (7, 32, 547),
                (40, 60, 807),
                (63, 83, 1017),
                (86, 106, 1227),
                (109, 125, 1437),
                (128, 143, 1607),
                (146, 158, 1767),
            ])?;
            Some(base + 10 * (row - first) + column("EFGHIJKLMN")?)
        }
        economics::COST if (45..=54).contains(&row) && col != "F" => {
            Some(1897 + 8 * (row - 45) + column("EFGHIJKL")?)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "three local 1.3.7 ESPORTA files with independent marker values"]
    fn all_excel_cost_slots_from_three_official_exports() -> Result<()> {
        let template = Template::load(None)?;
        let mut series = Vec::new();
        for n in 1..=3 {
            let path = std::env::var_os(format!("KIONOV_KH_MARKER_{n}")).context("ESPORTA")?;
            let export = open_xlsx(Path::new(&path))?;
            assert_eq!(export.layout, Layout::Excel);
            assert_eq!(export.project, "KIONOV Hof R Kontrolle A");
            series.push(export.book);
        }
        let invest: BTreeSet<_> = template
            .book
            .inputs()
            .filter(|&k| {
                template.allowed_input(k)
                    && template.book.sheets()[k.sheet as usize] == economics::INVEST
                    && k.col == 5
            })
            .map(|k| k.row)
            .collect();
        assert_eq!(invest.len(), 130);
        let mut used = BTreeSet::new();
        let mut fingerprints = BTreeSet::new();
        let mut rounded = 0;
        for key in template
            .book
            .inputs()
            .filter(|&k| template.allowed_input(k))
        {
            let name = template.book.label(key);
            let Some((COSTS, address)) = Layout::Excel.destination(&name) else {
                continue;
            };
            let sheet = &template.book.sheets()[key.sheet as usize];
            let j = [
                economics::ECON,
                economics::INVEST,
                economics::OPERATE,
                economics::COST,
            ]
            .iter()
            .position(|&s| s == sheet)
            .unwrap();
            let row = key.row;
            let col = key.col;
            assert!(used.insert(address.clone()), "{name}");
            let mut signature = Vec::new();
            for (i, b) in series.iter().enumerate() {
                let v = b.stored(b.key(COSTS, &address)?);
                signature.push(v.to_string());
                let r = f64::from(row);
                let c = f64::from(col);
                let expected = match (j, col, row) {
                    (0, 5, 14) => Value::Number(8.),
                    (0, 5, 17) => Value::Number(9.),
                    (0, 4, 20) => Value::Number([25., 30., 30.][i]),
                    (0, 4, _) => Value::Number((100. + r) / 10000.),
                    (_, 5, _) => Value::from(format!("Kontrolle {j} Zeile {row:03}").as_str()),
                    (1, 9, _) => {
                        let at = invest.iter().position(|&k| k == row).unwrap();
                        let ix = at / [1, 9, 81][i] % 9;
                        Value::Number([10., 15., 20., 25., 30., 40., 50., 75., 100.][ix])
                    }
                    (1, 6, _) => Value::Number(110. + r / 1000.),
                    (1, 7, _) => Value::Number(120. + r / 1000.),
                    _ if i > 0 => Value::Number(j as f64 * 1000. + 10. * c + r / 100.),
                    _ => {
                        let currency = matches!((j, col), (2, 6..=10 | 13 | 14) | (3, 11))
                            && !(j == 2 && matches!(row, 11 | 15 | 20 | 23 | 26));
                        let prior = j as f64 * 100. + c;
                        if currency && row % 10 != 0 {
                            rounded += 1;
                        }
                        Value::Number(
                            prior
                                + if currency {
                                    f64::from((row + 5) / 10) / 100.
                                } else {
                                    r / 1000.
                                },
                        )
                    }
                };
                assert!(
                    expected.same(&v, 1e-10, 1e-10),
                    "{name} -> {address}, {} · {expected} != {v}",
                    i + 1
                );
            }
            assert!(fingerprints.insert(signature), "{name}");
        }
        assert_eq!((used.len(), fingerprints.len(), rounded), (1965, 1965, 821));
        Ok(())
    }

    #[test]
    fn report_currency_rounding_only_for_observed_fields() {
        let rounded =
            |s: &str, x: f64, y: f64| cent_rounding(s, &Value::Number(x), &Value::Number(y));
        for id in [
            "Betrieb-Esercizio!F7",
            "Betrieb-Esercizio!N158",
            "Gesamtkosten-Costi globali!K45",
        ] {
            assert!(rounded(id, 206.007, 206.01));
            assert!(!rounded(id, 206.007, 206.00));
            assert!(!rounded(id, 206.007, 206.007));
            assert!(!rounded(id, 206.007, 206.009));
        }
        for id in [
            "Betrieb-Esercizio!K7",
            "Betrieb-Esercizio!L7",
            "Betrieb-Esercizio!G11",
            "Betrieb-Esercizio!N33",
            "Gesamtkosten-Costi globali!J45",
            proof::RATE,
        ] {
            assert!(!rounded(id, 206.007, 206.01), "{id}");
        }
    }

    #[test]
    fn excel_raft_and_parking_slots_do_not_extend_to_other_rows_or_the_launcher() {
        let slots = [
            ("B14", "B3"),
            ("C14", "C3"),
            ("D14", "D3"),
            ("E14", "E3"),
            ("F14", "F3"),
            ("G14", "G3"),
            ("K14", "K3"),
            ("L14", "L3"),
        ];
        let mut keys = BTreeSet::new();
        for (src, dest) in slots {
            let key = format!("{}!{src}", ground::SHEET);
            assert_eq!(
                Layout::Excel.destination(&key),
                Some((ground::SHEET, dest.into()))
            );
            assert!(keys.insert(dest));
            assert!(Layout::Launcher.destination(&key).is_none());
        }
        let spaces = format!("{}!C5", review::mobility::SHEET);
        assert_eq!(
            Layout::Excel.destination(&spaces),
            Some((REGULATION, "C13".into()))
        );
        assert!(Layout::Launcher.destination(&spaces).is_none());
        for layout in [Layout::Excel, Layout::Launcher] {
            for addr in [
                "G6", "G7", "M14", "A14", "B13", "H14", "B15", "L21", "G19", "M20",
            ] {
                assert!(
                    layout
                        .destination(&format!("{}!{addr}", ground::SHEET))
                        .is_none()
                );
            }
            assert!(
                layout
                    .destination(&format!("{}!C6", review::mobility::SHEET))
                    .is_none()
            );
        }
    }

    #[test]
    fn heating_has_two_distinct_verified_layouts() {
        for (addr, excel, launcher) in [
            ("J189", Some("C95"), Some("C95")),
            ("K189", None, None),
            ("J190", Some("C96"), Some("C96")),
            ("L191", Some("C97"), None),
            ("L197", Some("C98"), Some("C97")),
            ("J198", Some("C99"), Some("C98")),
            ("H197", Some("D98"), None),
        ] {
            let name = format!("{HEAT}!{addr}");
            for (layout, expected) in [(Layout::Excel, excel), (Layout::Launcher, launcher)] {
                assert_eq!(
                    layout.destination(&name),
                    expected.map(|v| (HEAT, v.to_owned())),
                    "{name}"
                );
            }
        }
        assert!(Layout::Launcher.destination(PUBLIC).is_none());
        assert_eq!(
            Layout::Excel.destination(PUBLIC),
            Some(("Daten", "E42".into()))
        );
    }
    #[test]
    fn cost_slots_are_bounded_and_distinct() {
        for layout in [Layout::Excel, Layout::Launcher] {
            check_slots(layout);
        }
    }

    fn check_slots(layout: Layout) {
        let excel = layout == Layout::Excel;
        let mut by_index = BTreeMap::new();
        for sheet in [
            economics::ECON,
            economics::INVEST,
            economics::OPERATE,
            economics::COST,
        ] {
            for col in 'A'..='Z' {
                for row in 1..=170 {
                    if let Some(i) = cost_record(layout, sheet, &col.to_string(), row) {
                        let name = format!("{sheet}!{col}{row}");
                        assert_eq!(layout.destination(&name), Some((COSTS, format!("B{i}"))));
                        assert_eq!(by_index.insert(i, name), None, "B{i}");
                    }
                }
            }
        }
        assert_eq!(by_index.len(), 1964 + usize::from(excel));
        if excel {
            assert_eq!(by_index[&26], proof::RATE);
        } else {
            assert!(layout.destination(proof::RATE).is_none());
        }
        for n in 1..=1976 {
            assert_eq!(
                by_index.contains_key(&n),
                n != 13 && (excel || n != 546) && !(n >= 1898 && (n - 1898) % 8 == 0),
                "B{n}"
            );
        }
        for (page, cell, n) in [
            (economics::ECON, "D20", 24),
            (economics::ECON, "D21", 25),
            (economics::INVEST, "E7", 26),
            (economics::INVEST, "I14", 53),
            (economics::INVEST, "I146", 54),
            (economics::INVEST, "I154", 62),
            (economics::INVEST, "I158", 66),
            (economics::INVEST, "G158", 545),
            (economics::OPERATE, "E7", 547),
            (economics::OPERATE, "N158", 1896),
            (economics::COST, "E45", 1897),
            (economics::COST, "L54", 1976),
        ] {
            let n = n + usize::from(excel && page == economics::INVEST);
            assert_eq!(by_index[&n], format!("{page}!{cell}"));
        }
        for id in [
            "Investition-Investimento!I61",
            "Investition-Investimento!I11",
            "Betrieb-Esercizio!N33",
            "Gesamtkosten-Costi globali!F45",
            "Betrieb-Esercizio!EE7",
        ] {
            assert!(layout.destination(id).is_none(), "{id}");
        }
    }
}
