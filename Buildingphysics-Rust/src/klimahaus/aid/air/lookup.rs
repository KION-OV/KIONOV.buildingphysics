//! The official planning kit and the November VMC register are different
//! sources. A reference keyed by model name must agree with the verified
//! test point, device type and units before a paste range can be offered.
use super::*;
use kionov_rechenblatt::Book;
use static137::review::mechanical::{Kind, Point};
use std::io::{Cursor, Read};
use std::path::PathBuf;

pub(super) struct Row {
    pub number: u32,
    pub status: String,
    pub kind: Kind,
    pub maximum: Option<f64>,
    pub reference: Option<f64>,
    pub listed: Option<f64>,
    pub key: String,
    pub title: String,
}
pub(super) struct Lookup {
    pub rows: Vec<Row>,
}

fn normalized(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn name(row: &str) -> String {
    normalized(&row.replace(" · ", " - "))
}
fn matching(a: Option<f64>, b: Option<f64>) -> bool {
    a.zip(b)
        .is_some_and(|(x, y)| x > 0. && y > 0. && (x - y).abs() <= 1e-8)
}

impl Row {
    pub fn compatible(&self, point: &Point, l: Lang) -> Result<()> {
        ensure!(
            self.status == "aktuell",
            "{}",
            l.t(
                "Eintrag in der Zeichenhilfe ist abgelaufen oder gestrichen.",
                "Voce della guida scaduta o eliminata."
            )
        );
        ensure!(
            normalized(&self.key) == normalized(&self.title),
            "{}",
            l.t(
                "Auswahlliste und Gerätetabelle nennen verschiedene Modelle.",
                "Modelli diversi nell’elenco a discesa e nella tabella delle unità."
            )
        );
        ensure!(
            matching(self.reference, self.listed),
            "{}",
            l.t(
                "Auswahlliste und Gerätetabelle nennen verschiedene Referenzluftströme.",
                "Portate di riferimento diverse nell’elenco a discesa e nella tabella delle unità."
            )
        );
        ensure!(
            self.kind != Kind::Unknown && self.kind == point.kind,
            "{}",
            l.t(
                "Geräteart in der Zeichenhilfe prüfen.",
                "Verificare il tipo di unità nella guida."
            )
        );
        ensure!(
            matching(self.maximum, point.maximum),
            "{}",
            l.t(
                "Der maximale Volumenstrom stimmt mit der Geräteliste nicht überein oder fehlt.",
                "Portata massima assente o diversa dall’elenco delle unità."
            )
        );
        // The helper already lists the halved flow of alternating devices.
        ensure!(
            matching(self.listed, Some(point.reference * point.kind.factor())),
            "{}",
            l.t(
                "Wirksamen Referenzluftstrom mit der Geräteliste abgleichen.",
                "Confrontare la portata di riferimento effettiva con l’elenco delle unità."
            )
        );
        Ok(())
    }
}
impl Lookup {
    fn parse(raw: &[u8], l: Lang) -> Result<Self> {
        ensure!(store::hash(raw)==super::super::source_pin(l),"{}",l.t(
       "Die ZIP-Datei stimmt nicht mit der geprüften Sprachfassung der Zeichenhilfe überein.",
       "Il file ZIP non corrisponde alla versione linguistica verificata della guida."));
        let mut zip = zip::ZipArchive::new(Cursor::new(raw))?;
        let i = zip
            .file_names()
            .position(|v| v.ends_with(".xlsm"))
            .context("XLSM")?;
        let mut data = vec![];
        zip.by_index(i)?
            .take(4 * 1024 * 1024)
            .read_to_end(&mut data)?;
        let b = Book::read(Cursor::new(data))?;
        ensure!(b.sheets().len() > 9, "VMC");
        let mut rows = vec![];
        for number in 2..=244 {
            let get = |tab: usize, col: char| -> Result<kionov_rechenblatt::Value> {
                Ok(
                    b.stored(b.key(&b.sheets()[tab], &format!("{col}{number}"))?)
                        .clone(),
                )
            };
            let val = |tab, col| -> Result<Option<f64>> {
                Ok(get(tab, col)?.number().filter(|x| *x > 0. && x.is_finite()))
            };
            let title = get(5, 'C')?.to_string();
            let key = get(9, 'J')?.to_string();
            let status = get(5, 'I')?.to_string();
            let kind = match get(5, 'E')?.to_string().as_str() {
                "ducted" => Kind::Central,
                "non ducted cont" => Kind::Continuous,
                "non ducted alt" => Kind::Alternating,
                "Multifunctional unit" => Kind::Pump,
                _ => Kind::Unknown,
            };
            ensure!(
                !key.trim().is_empty() && !title.trim().is_empty(),
                "VMC · {number}"
            );
            rows.push(Row {
                number,
                status,
                kind,
                maximum: val(5, 'G')?,
                reference: val(5, 'H')?,
                listed: val(9, 'K')?,
                title,
                key,
            });
        }
        Ok(Self { rows })
    }
    pub fn find(&self, point: &Point, l: Lang) -> Result<&Row> {
        let s = name(&point.title);
        let mut matches = self
            .rows
            .iter()
            .filter(|v| normalized(&v.title) == s || normalized(&v.key) == s);
        let row = matches.next().context(l.t(
            "Modell fehlt in der Zeichenhilfe.",
            "Modello assente nella guida.",
        ))?;
        ensure!(
            matches.next().is_none(),
            "{}",
            l.t("Modellname ist nicht eindeutig.", "Nome modello ambiguo.")
        );
        Ok(row)
    }
    pub(super) fn read(l: Lang) -> Result<Self> {
        let key = l.t("KIONOV_KH_AID_DE", "KIONOV_KH_AID_IT");
        let path = std::env::var_os(key)
            .map(PathBuf::from)
            .unwrap_or_else(|| local(l));
        ensure!(path.is_file(),"{}",l.t(
        "Für den Geräteabgleich die deutsche ZIP-Datei der Zeichenhilfe unter Pläne → DXF-Hilfe auswählen.",
        "Per verificare le unità selezionare lo ZIP italiano della guida in Tavole → Guida DXF."));
        Self::parse(&store::read(&path, 6)?, l)
    }
}

fn local(l: Lang) -> PathBuf {
    store::local()
        .join("KlimaHaus")
        .join("Zeichenhilfe")
        .join(format!("{}.zip", super::super::source_pin(l)))
}

pub(crate) fn register(path: &Path, l: Lang) -> Result<()> {
    let raw = store::read(path, 6)?;
    Lookup::parse(&raw, l)?;
    let dst = local(l);
    fs::create_dir_all(dst.parent().context("ZIP")?)?;
    if !dst.try_exists()? {
        store::write(&dst, &raw)?;
    }
    ensure!(
        store::file_hash(&dst)? == super::super::source_pin(l),
        "ZIP"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Planning kit DE + IT · locally licensed VMC reference"]
    fn planning_aid_ventilation_catalogues() -> Result<()> {
        for l in [Lang::De, Lang::It] {
            let table = Lookup::read(l)?;
            assert_eq!(table.rows.len(), 243);
            assert_eq!(
                table.rows.iter().filter(|v| v.status == "aktuell").count(),
                135
            );
            assert_eq!(
                table
                    .rows
                    .iter()
                    .filter(|v| v.status == "verfallen")
                    .count(),
                49
            );
            assert_eq!(
                table.rows.iter().filter(|v| v.status == "delete").count(),
                59
            );
            let mismatch = |s: &Row| s.reference != s.listed;
            let different = |s: &Row| s.title != s.key;
            let ids = |f: fn(&Row) -> bool| {
                table
                    .rows
                    .iter()
                    .filter(|v| f(v))
                    .map(|v| v.number)
                    .collect::<Vec<_>>()
            };
            if l == Lang::De {
                assert_eq!(ids(different), Vec::<u32>::new());
                assert_eq!(ids(mismatch), vec![101, 169]);
            } else {
                assert_eq!(ids(different), vec![58, 59, 78, 95, 232]);
                assert_eq!(ids(mismatch), Vec::<u32>::new());
            }
            let point = |s: &Row| Point {
                title: s.title.clone(),
                sha256: String::new(),
                kind: s.kind,
                row: 5,
                position: 1,
                reference: s.reference.unwrap_or_default() / s.kind.factor(),
                maximum: s.maximum,
                flow: None,
                recovery: None,
                latent: None,
                specific: 0.1,
                recirculation: None,
                pump_flow: None,
                heat: None,
            };
            for row in &table.rows {
                let p = point(row);
                if row.status != "aktuell"
                    || mismatch(row)
                    || different(row)
                    || row.maximum.is_none()
                {
                    assert!(
                        row.compatible(&p, l).is_err(),
                        "{} · {}",
                        row.number,
                        l.t("DE", "IT")
                    );
                }
            }
            let valid = &table.rows[4];
            let mut p = point(valid);
            valid.compatible(&p, l)?;
            assert_eq!(table.find(&p, l)?.number, 6);
            p.reference += 0.1;
            assert!(valid.compatible(&p, l).is_err());
            let alt = &table.rows[103];
            assert_eq!(alt.kind, Kind::Alternating);
            let mut p = point(alt);
            assert_eq!((p.reference, alt.listed), (31., Some(15.5)));
            alt.compatible(&p, l)?;
            p.reference *= 0.5;
            assert!(alt.compatible(&p, l).is_err());
            assert!(Lookup::parse(&[], l).is_err());
            eprintln!("BP-AID-VMC-REGISTER {l:?} 243 135 49 59 OK");
        }
        Ok(())
    }
}
