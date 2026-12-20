//! Agentur für Energie Südtirol – KlimaHaus, Fernwärmeliste 01.12.2026.
//! The application carries no operator list. Only a selected row goes into
//! the project. Verify the local public source again before every comparison.
use super::*;
use std::io::{Cursor, Read};

pub const XLSX: &str = "463b12e037101bdd504736544ca3094550015eaeac8317026181cd13c16ecc51";
pub const ARCHIVE: &str = "b6c10745bb4eb24ddc8e5ecb1540b4a61618161e30eb322008539dfaafe7997c";
pub const VERSION: &str = "01.12.2026";
pub const SHEET: &str = "Tabella reti tlr - FW-Tabelle";
pub const URL: &str = "https://www.klimahaus.it/de/reti-di-teleriscaldamento-dellalto-adige-fernwaermenetze-in-suedtirol--10-1365.html";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub sha256: String,
    pub row: u16,
    pub code: u16,
    pub name: String,
    pub operator: String,
    pub town: String,
    /// Last three digits of the ISTAT code in province 021.
    pub municipality: u8,
    pub fuel: u8,
    pub co2: f64,
    pub certified_co2: bool,
    pub nren: f64,
    pub ren: f64,
    /// Only present for operator-specific certificates (K, L, M).
    pub total: Option<f64>,
    pub efficient: bool,
}
impl Record {
    pub fn location(&self) -> String {
        format!("COD {} · {} · {}", self.code, self.town, self.row)
    }
    pub fn co2_cell(&self) -> String {
        format!("{}{}", if self.certified_co2 { 'H' } else { 'G' }, self.row)
    }
    pub fn primary_cells(&self) -> String {
        let n = self.row;
        if self.total.is_some() {
            format!("K{n}:M{n}")
        } else {
            format!("I{n}:J{n}")
        }
    }
    pub fn sum(&self) -> f64 {
        self.nren + self.ren
    }
    pub fn residual(&self) -> Option<f64> {
        self.total.map(|v| self.sum() - v)
    }
    pub fn consistent(&self) -> bool {
        // Three values rounded independently to the nearest 0.001.
        self.residual().is_none_or(|d| d.abs() <= 0.0015 + 1e-10)
    }
    pub fn verify(&self) -> Result<()> {
        let text = |s: &str| {
            !s.trim().is_empty()
                && s.chars().count() <= 350
                && !s.chars().any(|c| c.is_control())
                && !s.trim_start().starts_with(['=', '+', '-', '@'])
        };
        let rate = |x: f64| (0.0..=10.0).contains(&x);
        ensure!(
            self.sha256 == XLSX
                && (5..=77).contains(&self.row)
                && self.code > 0
                && text(&self.name)
                && text(&self.operator)
                && text(&self.town)
                && town_code(&self.town) == Some(self.municipality)
                && matches!(self.fuel,2..=4|7..=10)
                && rate(self.co2)
                && rate(self.nren)
                && rate(self.ren)
                && self.sum() > 0.
                && self.total.is_none_or(|v| rate(v) && v > 0.)
                && (self.total.is_some() || self.nren == 1.5 && self.ren == 0.),
            "Fernwärme · Teleriscaldamento · 01.12.2026 · COD {} · {}",
            self.code,
            self.row
        );
        Ok(())
    }
}
fn town_code(s: &str) -> Option<u8> {
    use review::radon::find;
    if let Some(q) = find(s) {
        return Some(q.0);
    }
    let (a, b) = s.split_once(" - ")?;
    match (find(a), find(b)) {
        (Some(t), None) | (None, Some(t)) => Some(t.0),
        (Some(x), Some(y)) if x.0 == y.0 => Some(x.0),
        _ if s == "Welsberg - Monguelfo" => Some(52),
        _ => None,
    }
}
fn primary(s: &str) -> Result<u8> {
    Ok(
        match s
            .split('/')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "gas metano" => 2,
            "olio combustibile con cogenerazione" => 3,
            "gas metano con cogenerazione" => 4,
            "legna con caldaia a gas metano per i picchi" => 7,
            "legna con caldaia ad olio per i picchi" => 8,
            "legna con caldaia ad olio di colza per i picchi" => 9,
            "termovalorizzazione" => 10,
            _ => bail!("Energieträger / Vettore · {s}"),
        },
    )
}
#[derive(Clone, Debug)]
pub struct Catalogue(pub Vec<Record>);
pub(super) fn unwrap(data: &[u8]) -> Result<Vec<u8>> {
    match store::hash(data).as_str() {
        XLSX => Ok(data.to_vec()),
        ARCHIVE => {
            let mut z = zip::ZipArchive::new(Cursor::new(data))?;
            let mut buf = Vec::new();
            z.by_name("Tabella Reti Teleriscaldamento Versione 01.12.2026.xlsx")?
                .take(52423)
                .read_to_end(&mut buf)?;
            ensure!(store::hash(&buf) == XLSX, "SHA-256 · XLSX");
            Ok(buf)
        }
        _ => bail!(
            "Originale ZIP- oder XLSX-Liste vom 01.12.2026 wählen / Scegliere l’elenco originale ZIP o XLSX del 01.12.2026"
        ),
    }
}
fn file() -> PathBuf {
    store::local()
        .join("KlimaHaus")
        .join("Fernwaerme")
        .join(format!("{XLSX}.bin"))
}
impl Catalogue {
    fn parse(data: &[u8]) -> Result<Self> {
        ensure!(store::hash(data) == XLSX, "SHA-256 · 01.12.2026 · XLSX");
        let b = Book::read(Cursor::new(data))?;
        let mut rows = Vec::new();
        for row in 5..=77 {
            let at = |col: char| -> Result<Value> {
                let key = b.key(SHEET, &format!("{col}{row}"))?;
                // Seven emissions factors within the pinned agency list
                // convert g/kWh to kg/kWh. Recalculate and cross-check.
                if b.is_formula(key) {
                    ensure!(col == 'H', "XLSX · {col}{row}");
                    let actual = b.calculation().value(key);
                    ensure!(
                        actual.number().is_some() && actual.same(&b.stored(key), 1e-12, 1e-12),
                        "XLSX · {col}{row}"
                    );
                    return Ok(actual);
                }
                Ok(b.stored(key))
            };
            let text = |col| -> Result<String> {
                match at(col)? {
                    Value::Text(s) => Ok(s.trim().to_owned()),
                    _ => bail!("XLSX · {col}{row}"),
                }
            };
            let num = |col| -> Result<Option<f64>> {
                match at(col)? {
                    Value::Number(x) => Ok(Some(x)),
                    Value::Empty => Ok(None),
                    _ => bail!("XLSX · {col}{row}"),
                }
            };
            let (co2, certified_co2) = match (num('G')?, num('H')?) {
                (Some(n), None) => (n, false),
                (None, Some(n)) => (n, true),
                _ => bail!("G:H · {row}"),
            };
            let (nren, ren, total) = match (num('I')?, num('J')?, num('K')?, num('L')?, num('M')?) {
                (Some(n), Some(r), None, None, None) => (n, r, None),
                (None, None, Some(n), Some(r), Some(t)) => (n, r, Some(t)),
                _ => bail!("I:M · {row}"),
            };
            let town = text('D')?;
            let code = num('A')?.context("COD")?;
            ensure!(
                (1.0..65536.0).contains(&code) && code.fract() == 0.,
                "COD · {row}"
            );
            let record = Record {
                sha256: XLSX.into(),
                row,
                code: code as u16,
                name: text('B')?,
                operator: text('C')?,
                municipality: town_code(&town).with_context(|| format!("D{row} · {town}"))?,
                town,
                fuel: primary(&text('F')?)?,
                co2,
                certified_co2,
                nren,
                ren,
                total,
                efficient: match text('N')?.as_str() {
                    "Sì/ Ja" => true,
                    "No/ Nein" => false,
                    _ => bail!("N{row}"),
                },
            };
            record.verify()?;
            rows.push(record);
        }
        Ok(Self(rows))
    }
    pub fn register(path: &Path) -> Result<Self> {
        let raw = unwrap(&store::read(path, 2)?)?;
        let list = Self::parse(&raw)?;
        let target = file();
        std::fs::create_dir_all(target.parent().context("KlimaHaus")?)?;
        if !target.exists() {
            store::write(&target, &raw)?;
        }
        ensure!(
            store::file_hash(&target)? == XLSX,
            "SHA-256 · {}",
            target.display()
        );
        Ok(list)
    }
    pub fn local() -> Result<Option<Self>> {
        let file = file();
        if !file.try_exists()? {
            return Ok(None);
        }
        Self::parse(&store::read(&file, 1)?).map(Some)
    }
    pub fn get(&self, row: u16, code: u16) -> Result<&Record> {
        self.0
            .iter()
            .find(|r| r.row == row && r.code == code)
            .with_context(|| format!("COD {code} · {row}"))
    }
}
