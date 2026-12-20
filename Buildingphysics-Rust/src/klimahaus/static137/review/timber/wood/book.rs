//! Read the original local edition only. No Excel session, code, macro,
//! connection or external link is opened. Do not copy any workbook into a dossier.
use super::*;
use std::io::{Cursor, Read, Write};

pub const PRODUCT: &str = "CO₂-Tool Wood 2.0";
pub const URL: &str =
    "https://www.klimahaus.it/de/berechnungstool-strumento-di-calcolo-co2-tool-wood--10-1357.html";
pub(super) const HASH: &str = "c251e181ca5ea8ce8c0c4a58daf74d19377560a6a9c6a3c2e1016dfa45a7280f";
const ARCHIVE: &str = "96b81d57e17a798ef7e0c2a0bacab44ca85c98b3894e70f389e0337d4590a7b2";
const BODY: &str = "CO2-Tool Wood";
const INPUT: &str = "Input";

pub fn local_path() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("KIONOV_KH_WOOD") {
        return Ok(p.into());
    }
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).context(PRODUCT)?;
    Ok(PathBuf::from(home).join(".local/share/kionov/klimahaus/20230911_co2-tool.zip"))
}

fn original(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let hash = store::hash(&bytes);
    let msg = "CO₂-Tool Wood 2.0 · Unveränderte Originaldatei wählen / Scegliere il file originale";
    if hash == HASH {
        return Ok(bytes);
    }
    ensure!(hash == ARCHIVE, msg);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let index = zip
        .file_names()
        .position(|v| v.ends_with(".xlsm"))
        .context(PRODUCT)?;
    let mut payload = Vec::new();
    zip.by_index(index)?
        .take(1024 * 1024)
        .read_to_end(&mut payload)?;
    ensure!(store::hash(&payload) == HASH, msg);
    Ok(payload)
}

pub fn install(file: &Path) -> Result<()> {
    let data = store::read(file, 1)?;
    let _ = original(data.clone())?;
    ensure!(
        store::hash(&data) == ARCHIVE,
        "ZIP der Agentur auswählen / Selezionare lo ZIP dell’Agenzia"
    );
    let dest = local_path()?;
    if dest.exists() {
        let _ = open()?;
        return Ok(());
    }
    ensure!(
        std::env::var_os("KIONOV_KH_WOOD").is_none(),
        "KIONOV_KH_WOOD"
    );
    std::fs::create_dir_all(dest.parent().context(PRODUCT)?)?;
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&dest)?;
    f.write_all(&data)?;
    f.sync_all()?;
    drop(f);
    let _ = open()?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub components: Vec<Term>,
    pub layers: Vec<Term>,
    pub materials: Vec<Term>,
}
impl Catalog {
    pub fn fields(&self, m: &Treatment) -> Result<[Term; 3]> {
        let get = |v: &[Term], i: u8| {
            v.get(usize::from(i).wrapping_sub(1))
                .cloned()
                .context(PRODUCT)
        };
        Ok([
            get(&self.components, m.component)?,
            get(&self.layers, m.layer)?,
            get(&self.materials, m.material)?,
        ])
    }
}
pub struct Tool {
    book: Book,
    pub catalog: Catalog,
}
pub fn open() -> Result<Tool> {
    Tool::load(&local_path()?)
}

fn names(calc: &mut Calculation<'_>, k: Key, count: usize) -> Result<Vec<String>> {
    let series = calc.options(k)?;
    ensure!(series.len() == count, PRODUCT);
    series
        .into_iter()
        .map(|x| {
            if let Value::Text(s) = x
                && !s.trim().is_empty()
            {
                return Ok(s.to_string());
            }
            bail!(PRODUCT)
        })
        .collect()
}

fn language(book: &Book, l: Lang) -> Result<Calculation<'_>> {
    let mut c = book.calculation();
    c.set(
        book.key("HOME", "M15")?,
        Value::from(if l == Lang::It { 2. } else { 1. }),
    )?;
    Ok(c)
}
fn number(book: &Book, c: &mut Calculation<'_>, sheet: &str, id: &str) -> Result<f64> {
    let x = c.value(book.key(sheet, id)?);
    if let Value::Number(v) = x
        && v.is_finite()
        && v >= 0.
    {
        return Ok(v);
    }
    bail!("{PRODUCT} · {sheet}!{id}")
}
fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1.)
}

impl Tool {
    pub(super) fn load(path: &Path) -> Result<Self> {
        let data = original(store::read(path, 1)?)?;
        let book = Book::read(Cursor::new(data))?;
        let catalog = {
            let mut de = language(&book, Lang::De)?;
            let mut it = language(&book, Lang::It)?;
            let mut pair = |field: &str, count: usize| -> Result<Vec<Term>> {
                let k = book.key(INPUT, field)?;
                let a = names(&mut de, k, count)?;
                let b = names(&mut it, k, count)?;
                Ok(a.into_iter()
                    .zip(b)
                    .map(|(de, it)| Term { de, it })
                    .collect())
            };
            Catalog {
                components: pair("B4", 7)?,
                layers: pair("E4", 6)?,
                materials: pair("F4", 22)?,
            }
        };
        Ok(Self { book, catalog })
    }

    pub(super) fn evaluate(
        &self,
        items: &[(&Line, &Treatment)],
        area: f64,
        l: Lang,
    ) -> Result<Totals> {
        ensure!(
            (1..=CAPACITY).contains(&items.len()) && area.is_finite() && area > 0.,
            PRODUCT
        );
        let b = &self.book;
        let mut calc = language(b, l)?;
        let reference = b.key(BODY, "E11")?;
        calc.set(reference, area.into())?;
        let mut by_material: BTreeMap<u8, (f64, f64)> = BTreeMap::new();
        for (i, (line, m)) in items.iter().enumerate() {
            ensure!(
                m.checked && line.compatible(m) && !line.product.is_empty(),
                PRODUCT
            );
            let [component, layer, material] = self.catalog.fields(m)?;
            let row = i + 4;
            for (column, value) in [
                ("B", Value::from(component.label(l))),
                ("C", Value::from(line.product.as_str())),
                ("D", Value::from(line.floor as f64)),
                ("E", Value::from(layer.label(l))),
                ("F", Value::from(material.label(l))),
                ("G", Value::from(line.treated_m2())),
                ("H", Value::from(line.thickness_m)),
            ] {
                let key = b.key(INPUT, &format!("{column}{row}"))?;
                ensure!(
                    calc.allowed(key, &value)?,
                    "{PRODUCT} · Input!{column}{row}"
                );
                calc.set(key, value)?;
            }
            let t = by_material.entry(m.material).or_default();
            t.0 += line.volume_m3();
            t.1 += line.model_kg;
        }
        for (i, (line, _)) in items.iter().enumerate() {
            let volume = number(b, &mut calc, INPUT, &format!("I{}", i + 4))?;
            ensure!(
                close(volume, line.volume_m3()),
                "{PRODUCT} · Input!I{}",
                i + 4
            );
        }
        let mut materials = Vec::with_capacity(by_material.len());
        for (option, (expected, model_kg)) in by_material {
            let label = self.catalog.materials[usize::from(option) - 1].clone();
            let unique = Value::from(label.label(l));
            let mut found = None;
            for row in (16..=22).chain(24..=31).chain(33..=39) {
                if calc.value(b.key(BODY, &format!("C{row}"))?) == unique {
                    ensure!(found.replace(row).is_none(), PRODUCT);
                }
            }
            let row = found.context(PRODUCT)?;
            let mut get = |col: &str| number(b, &mut calc, BODY, &format!("{col}{row}"));
            let volume_m3 = get("E")?;
            let kg = get("G")?;
            let dry_kg = get("H")?;
            let co2_kg = get("I")?;
            ensure!(
                close(volume_m3, expected) && kg > 0. && dry_kg <= kg + 1e-7,
                "{PRODUCT} · E{row}"
            );
            materials.push(Material {
                option,
                label,
                row,
                volume_m3,
                model_kg,
                kg,
                dry_kg,
                co2_kg,
            });
        }
        let kg = materials.iter().map(|m| m.kg).sum::<f64>();
        let model_kg = materials.iter().map(|m| m.model_kg).sum::<f64>();
        let dry_kg = materials.iter().map(|m| m.dry_kg).sum::<f64>();
        let co2_t = number(b, &mut calc, BODY, "I41")?;
        let co2_t_m2 = number(b, &mut calc, BODY, "I45")?;
        let kg_m2 = number(b, &mut calc, BODY, "I48")?;
        ensure!(
            calc.first_failure().is_none()
                && close(kg_m2, kg / area)
                && close(
                    co2_t,
                    materials.iter().map(|m| m.co2_kg).sum::<f64>() / 1000.
                )
                && close(co2_t_m2, co2_t / area),
            PRODUCT
        );
        Ok(Totals {
            source: HASH.into(),
            materials,
            model_kg,
            kg,
            dry_kg,
            co2_t,
            co2_t_m2,
            kg_m2,
        })
    }
}

#[test]
fn agency_wood_archive_is_in_the_shared_source_index() {
    let list: Vec<serde_json::Value> = serde_json::from_slice(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/KlimaHaus-Quellen.json"
    )))
    .unwrap();
    let item = list.iter().find(|r| r["id"] == "1357").unwrap();
    assert_eq!(item["link"], URL);
    assert_eq!(item["files"][0]["sha256"], ARCHIVE);
}
