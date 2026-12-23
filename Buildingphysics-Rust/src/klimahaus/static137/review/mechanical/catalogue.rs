//! Read the public product tables as data. Never load add-ins, execute
//! macros, follow external connections, or interpolate a product test point.
use super::*;
use std::io::Cursor;
pub const URL: &str = "https://www.klimahaus.it/de/liste-wohnraumlueftungsgeraete--10-1179.html";
const TABS: [(&str, Kind); 4] = [
    ("Type 1_ducted", Kind::Central),
    ("Type 2_non DUCTED", Kind::Continuous),
    ("Type 3_non DUCTED ALT", Kind::Alternating),
    ("Type 4_DUCTED-HP", Kind::Pump),
];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub title: String,
    pub sha256: String,
    pub kind: Kind,
    pub row: u32,
    pub position: u32,
    pub reference: f64,
    pub maximum: Option<f64>,
    pub flow: Option<f64>,
    pub recovery: Option<f64>,
    pub latent: Option<f64>,
    pub specific: f64,
    pub recirculation: Option<f64>,
    pub pump_flow: Option<f64>,
    /// Heating capacity, electric input (kW) at -7, 2 and 7 °C.
    pub heat: Option<[[f64; 2]; 3]>,
}
impl Point {
    pub fn location(&self) -> String {
        let tab = TABS.iter().find(|t| t.1 == self.kind).map_or("–", |t| t.0);
        format!("{tab} · {}.{}", self.row, self.position)
    }
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.sha256.len() == 64
                && self.sha256.bytes().all(|q| q.is_ascii_hexdigit())
                && text_ok(&self.title)
                && !self.title.trim().is_empty()
                && self.kind != Kind::Unknown
                && self.row >= 5
                && self.position > 0,
            "Geräteliste / Elenco VMC"
        );
        let flow = |v: f64| v.is_finite() && v > 0. && v <= 1e9;
        let rate = |v: f64| (0.0..=100.).contains(&v);
        ensure!(
            flow(self.reference)
                && self.maximum.is_none_or(flow)
                && self.flow.is_none_or(flow)
                && self.pump_flow.is_none_or(flow)
                && self.recirculation.is_none_or(|v| (0.0..=1e9).contains(&v))
                && self.specific.is_finite()
                && self.specific > 0.
                && self.specific <= 100.
                && self.recovery.is_none_or(rate)
                && self.latent.is_none_or(rate)
                && self
                    .heat
                    .as_ref()
                    .is_none_or(|v| v.iter().flatten().all(|n| flow(*n))),
            "Messpunkt / Punto di prova · {}",
            self.location()
        );
        ensure!(
            self.kind == Kind::Pump || self.recovery.is_some() && self.heat.is_none(),
            "Prüfwert / Valore di prova · {}",
            self.location()
        );
        Ok(())
    }
}
#[derive(Default)]
pub struct Catalogue {
    pub points: Vec<Point>,
    pub skipped: Vec<String>,
    pub products: usize,
}
fn series(s: &str) -> Vec<Option<f64>> {
    if matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "" | "--" | "n|a" | "n/a" | "npd" | "n.d." | "-"
    ) {
        return vec![];
    }
    s.split(['|', '/'])
        .map(|p| {
            p.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        })
        .collect()
}
fn at(v: &[Option<f64>], i: usize, n: usize) -> Option<f64> {
    if v.len() != n {
        return None;
    }
    v.get(i).copied().flatten()
}
fn entry(q: &[String], kind: Kind, row: u32, sha: &str) -> Vec<Point> {
    let s = |column: u8| series(&q[(column - b'A') as usize]);
    let one = |column: u8| at(&s(column), 0, 1);
    let hp = kind == Kind::Pump;
    let Some(reference) = one(b'G') else {
        return vec![];
    };
    let (mut air, heat, humidity, power) = if hp {
        let mut air = s(b'I');
        if air.is_empty() {
            air = s(b'J');
        }
        (air, s(b'K'), vec![], s(b'L'))
    } else {
        (s(b'H'), s(b'I'), s(b'J'), s(b'K'))
    };
    if air.is_empty() && power.len() == 1 {
        air.push(None);
    }
    let n = air.len();
    let mut list = vec![];
    for i in 0..n {
        let Some(specific) = at(&power, i, n) else {
            continue;
        };
        let heat_point = |pos: usize, count: usize| -> Option<[[f64; 2]; 3]> {
            let mut out = [[0.; 2]; 3];
            for (p, cell) in [b'Q', b'P', b'O'].into_iter().enumerate() {
                out[p] = [at(&s(cell), pos, count)?, at(&s(cell + 3), pos, count)?];
            }
            Some(out)
        };
        let single_hp = hp && s(b'O').len() == 1 && s(b'R').len() == 1;
        let rec = at(&heat, i, n);
        if !heat.is_empty() && rec.is_none() {
            continue;
        }
        let point = Point {
            title: format!("{} · {}", q[0], q[1]),
            sha256: sha.to_owned(),
            kind,
            row,
            position: (i + 1) as u32,
            reference,
            maximum: one(b'F'),
            flow: at(&air, i, n),
            recovery: rec,
            latent: at(&humidity, i, n),
            specific,
            recirculation: if hp { one(b'H') } else { None },
            pump_flow: if hp {
                if single_hp {
                    one(b'N')
                } else {
                    at(&s(b'N'), i, n)
                }
            } else {
                None
            },
            heat: if hp {
                if single_hp {
                    heat_point(0, 1)
                } else {
                    heat_point(i, n)
                }
            } else {
                None
            },
        };
        if point.validate().is_ok() {
            list.push(point);
        }
    }
    list
}
impl Catalogue {
    pub fn read(path: &Path) -> Result<Self> {
        Self::parse(&store::read(path, 64)?)
    }
    fn parse(data: &[u8]) -> Result<Self> {
        let sha = store::hash(data);
        let book = Book::read(Cursor::new(data))?;
        let mut calc = book.calculation();
        let mut catalog = Self::default();
        for (tab, kind) in TABS {
            let Some(sheet) = book.sheet_id(tab) else {
                continue;
            };
            let mut text = |col: char, r: u32| -> Result<String> {
                Ok(match calc.value(book.key(tab, &format!("{col}{r}"))?) {
                    Value::Text(v) => v.split_whitespace().collect::<Vec<_>>().join(" "),
                    Value::Number(v) => v.to_string(),
                    _ => String::new(),
                })
            };
            let hp = kind == Kind::Pump;
            ensure!(
                text('G', 3)?.replace(' ', "").to_ascii_lowercase() == "qvref"
                    && text(if hp { 'L' } else { 'K' }, 3)?.contains("SPI")
                    && text(if hp { 'L' } else { 'K' }, 4)?.contains("Wh/m"),
                "Spalten der Geräteliste prüfen / Verificare colonne VMC · {tab}"
            );
            let rows = book
                .cells()
                .filter(|k| k.sheet == sheet && k.row >= 5 && k.col == 2)
                .map(|k| k.row)
                .collect::<BTreeSet<_>>();
            ensure!(rows.len() <= 15000, "Tabelle / Tabella · {tab}");
            for row in rows {
                if text('A', row)?.is_empty() || text('B', row)?.is_empty() {
                    continue;
                }
                let mut q = vec![String::new(); 20];
                for c in if hp { "ABFGHIJKLNOPQRST" } else { "ABFGHIJK" }.chars() {
                    q[(c as u8 - b'A') as usize] = text(c, row)?;
                }
                let mut v = entry(&q, kind, row, &sha);
                if v.is_empty() {
                    catalog.skipped.push(format!("{tab} · {row}"));
                } else {
                    catalog.products += 1;
                    catalog.points.append(&mut v);
                }
            }
        }
        ensure!(
            !catalog.points.is_empty(),
            "Keine passenden Prüfpunkte / Nessun punto di prova compatibile"
        );
        Ok(catalog)
    }
}

pub(crate) fn file(hash: &str) -> Result<PathBuf> {
    ensure!(
        hash.len() == 64 && hash.bytes().all(|v| v.is_ascii_hexdigit()),
        "SHA-256 · VMC"
    );
    Ok(store::local()
        .join("KlimaHaus")
        .join("Lueftungslisten")
        .join(format!("{hash}.bin")))
}
fn indexed(hash: &str) -> bool {
    let index: Vec<serde_json::Value> =
        serde_json::from_slice(include_bytes!("../../../../../KlimaHaus-Quellen.json"))
            .expect("Source index");
    index.iter().filter(|v| v["id"] == "1179").any(|v| {
        ["files", "previous"]
            .iter()
            .filter_map(|&key| v[key].as_array())
            .flatten()
            .any(|f| f["sha256"] == hash)
    })
}
impl Catalogue {
    pub fn register(path: &Path) -> Result<Self> {
        Self::register_checked(path, None)
    }
    pub(crate) fn register_checked(path: &Path, required: Option<&[&str]>) -> Result<Self> {
        let bytes = store::read(path, 64)?;
        let sha = store::hash(&bytes);
        ensure!(
            required.is_none_or(|pins| pins.contains(&sha.as_str())),
            "Die Geräteliste passt nicht zum Beispiel. / Elenco VMC non compatibile con l’esempio."
        );
        let list = Self::parse(&bytes)?;
        let target = file(&sha)?;
        let dir = target.parent().context("VMC")?;
        std::fs::create_dir_all(dir)?;
        if !target.exists() {
            store::write(&target, &bytes)?;
        }
        ensure!(
            store::file_hash(&target)? == sha,
            "Prüfsumme / Impronta · VMC"
        );
        Ok(list)
    }
    fn compare(&self, p: &Point) -> Outcome {
        if !self.points.contains(p) {
            return Outcome::Failed;
        }
        if indexed(&p.sha256) {
            Outcome::Met
        } else {
            Outcome::Review
        }
    }
}
#[derive(Default)]
pub(in crate::klimahaus) struct Sources(BTreeMap<String, Option<Catalogue>>);
impl Sources {
    pub(in crate::klimahaus) fn check(&mut self, point: &Point) -> Outcome {
        let hash = &point.sha256;
        self.0
            .entry(hash.clone())
            .or_insert_with(|| Catalogue::read(&file(hash).ok()?).ok())
            .as_ref()
            .map_or(Outcome::Missing, |v| v.compare(point))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_checked_ventilation_lists_stay_traceable() {
        assert!(indexed(
            "df7f4e6ac2e005a703910633d18ab9695df07fcd5af9b3caa461d36ba630ab24"
        ));
        assert!(indexed(
            "580c2562257315c70ab311d89058f4706353a3ca00e6b53166e3d78e20297911"
        ));
        assert!(!indexed(&"0".repeat(64)));
    }
    #[test]
    fn ambiguous_values_are_not_repeated() {
        assert_eq!(
            series("0,44 | 0.45 / 0.77"),
            vec![Some(0.44), Some(0.45), Some(0.77)]
        );
        assert!(series("N|A").is_empty());
        assert_eq!(at(&[Some(0.44)], 1, 2), None);
        assert!(file("../").is_err());
    }
    #[test]
    #[ignore = "requires local list for provenance checks"]
    fn check_public_product_and_changed_point() -> Result<()> {
        let p = std::env::var("KIONOV_KH_VMC")?;
        let list = Catalogue::register(Path::new(&p))?;
        let mut sources = Sources::default();
        for point in &list.points {
            let check: Point = serde_json::from_slice(&serde_json::to_vec(point)?)?;
            assert_eq!(sources.check(&check), Outcome::Met, "{}", point.location());
        }
        let mut fake = list.points[0].clone();
        fake.specific += 0.1;
        assert_eq!(sources.check(&fake), Outcome::Failed);
        fake.sha256 = "0".repeat(64);
        assert_eq!(sources.check(&fake), Outcome::Missing);
        Ok(())
    }
}

/// Select a public table row and measurement number, preserving all other
/// geometry, operating hours and user-entered design data in this case.
pub fn select(
    s: &mut Study,
    name: &str,
    device: u8,
    path: &Path,
    kind: u8,
    row: u32,
    position: u32,
) -> Result<()> {
    ensure!(
        (1..=ventilation::UNITS as u8).contains(&device) && (1..=4).contains(&kind),
        "VMC · {device} / {kind}"
    );
    let target = TABS[kind as usize - 1].1;
    ensure!(
        services::thermo(device as usize - 1) == (target == Kind::Pump),
        "VMC · {device} / {kind}"
    );
    let mut cases = s
        .project
        .cases
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == name);
    let Some((index, c)) = cases.next() else {
        bail!("Variante · {name}")
    };
    ensure!(cases.next().is_none(), "Variante · {name}");
    let mut cfg = Settings::for_case(&s.project, c);
    let book = Catalogue::register(path)?;
    let selection = book
        .points
        .into_iter()
        .find(|p| p.row == row && p.position == position && p.kind == target)
        .with_context(|| format!("VMC · {kind} / {row}.{position}"))?;
    let item = cfg.audit.mechanical.devices.entry(device).or_default();
    item.kind = target;
    item.source = Source::Catalogue;
    item.point = Some(selection);
    cfg.audit.validate()?;
    s.project.cases[index].kh_static = Some(cfg);
    Ok(())
}
