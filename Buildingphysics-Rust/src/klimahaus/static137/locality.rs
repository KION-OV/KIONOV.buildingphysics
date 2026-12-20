//! Directory of static climate choices, bound to the local 1.3.7 template.
//! The province and town indices belong to the workbook controls. They are
//! not ISTAT codes. No list, climate series or formula cache is distributed.
use super::*;

const IT: &str = "Klimadaten-dati clima Italiani";
const BZ: &str = "Klimadaten-dati clima Südtirol";
const FVG: &str = "Klimadaten-dati clima Friaul";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Place {
    pub group: u16,
    /// Only the national list is addressed by an I16 index.
    pub province_index: Option<u16>,
    pub town_index: u16,
    pub province: String,
    pub code: String,
    pub ambiguous: bool,
}

impl Place {
    fn key(&self) -> (u16, u16, u16) {
        (
            self.group,
            self.province_index.unwrap_or_default(),
            self.town_index,
        )
    }
    pub fn select(&self, settings: &mut Settings) -> Result<()> {
        let (group, province, town) = self.key();
        // A signed height difference belongs to the old municipality.
        settings.station(group, province, town, None)
    }
}

pub struct Entry {
    pub place: Place,
    pub name: String,
    pub german: Option<String>,
    pub reference_m: i32,
    terms: Vec<String>,
    province: String,
}

impl Entry {
    pub fn title(&self, l: Lang) -> String {
        let name = match &self.german {
            Some(de) if l == Lang::De && *de != self.name => format!("{de} / {}", self.name),
            _ => self.name.clone(),
        };
        format!("{name}  ·  {}  ·  {} m", self.place.code, self.reference_m)
    }
    fn matches(&self, name: &str, reference: Option<f64>) -> bool {
        (self.name.trim() == name.trim()
            || self
                .german
                .as_ref()
                .is_some_and(|x| x.trim() == name.trim()))
            && reference == Some(self.reference_m as f64)
    }
    fn rank(&self, query: &str) -> Option<usize> {
        self.terms
            .iter()
            .filter_map(|term| {
                if term == query {
                    Some(0)
                } else if term.starts_with(query) {
                    Some(2)
                } else if term.contains(query) {
                    Some(3)
                } else {
                    None
                }
            })
            .min()
    }
}

/// Fold only for finding labels. Selection and numerical checks always use
/// original IDs, exact spellings and the calculated F18.
fn fold(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ß' => out.push_str("ss"),
            'à' | 'á' | 'ä' | 'â' => out.push('a'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ò' | 'ó' | 'ö' | 'ô' => out.push('o'),
            'ù' | 'ú' | 'ü' | 'û' => out.push('u'),
            _ if c.is_alphanumeric() => out.push(c),
            _ => (),
        }
    }
    out
}

pub struct Directory {
    records: BTreeMap<(u16, u16, u16), Entry>,
}

fn constant(b: &Book, sheet: &str, col: &str, row: usize) -> Option<Value> {
    let id = b.key(sheet, &format!("{col}{row}")).ok()?;
    (!b.is_formula(id)).then(|| b.stored(id))
}
fn text_at(b: &Book, sheet: &str, col: &str, row: usize) -> Option<String> {
    match constant(b, sheet, col, row)? {
        Value::Text(t) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        _ => None,
    }
}

struct Row<'a> {
    sheet: &'a str,
    row: usize,
    key: (u16, u16, u16),
    code: String,
    province: String,
}

impl Row<'_> {
    fn entry(self, b: &Book) -> Option<Entry> {
        let (group, province, town) = self.key;
        let name = text_at(b, self.sheet, if group == 3 { "C" } else { "D" }, self.row)?;
        let h = constant(b, self.sheet, "E", self.row)?.number()?;
        if !(-500.0..=9000.0).contains(&h) || h.fract() != 0.0 {
            return None;
        }
        let mut terms = vec![fold(&name)];
        let german = if group == 2 {
            let de = text_at(b, self.sheet, "C", self.row)?;
            terms.push(fold(&de));
            terms.push(fold(
                &de.to_lowercase()
                    .replace('ä', "ae")
                    .replace('ö', "oe")
                    .replace('ü', "ue"),
            ));
            if let Some(d) = review::radon::climate_station(&name) {
                terms.push(fold(d.1));
                terms.push(fold(d.2));
            }
            Some(de)
        } else {
            None
        };
        terms.sort();
        terms.dedup();
        Some(Entry {
            province: fold(&self.code),
            place: Place {
                group,
                province_index: (group == 1).then_some(province),
                town_index: town,
                province: self.province,
                code: self.code,
                ambiguous: false,
            },
            name,
            german,
            reference_m: h as i32,
            terms,
        })
    }
}

impl Directory {
    fn new(t: &Template) -> Option<Self> {
        let b = &t.book;
        let mut provinces = BTreeMap::new();
        for row in 7..=116 {
            let code = text_at(b, IT, "B", row)?;
            let province = text_at(b, IT, "D", row)?;
            if constant(b, IT, "A", row)?.number() != Some((row - 6) as f64)
                || provinces
                    .insert(code, ((row - 6) as u16, province, 0u16))
                    .is_some()
            {
                return None;
            }
        }
        let mut records = BTreeMap::new();
        let mut occurrences = BTreeMap::<String, usize>::new();
        for (sheet, start, count) in [(IT, 163, 7769), (BZ, 7, 116), (FVG, 7, 219)] {
            for row in start..start + count {
                // For Friuli use the alphabetically sorted station lines,
                // never the lower table sorted by province.
                let code = match sheet {
                    IT => text_at(b, sheet, "H", row)?,
                    BZ => "BZ".to_owned(),
                    _ => text_at(b, sheet, "A", row)?,
                };
                let (index, province, local) = provinces.get_mut(&code)?;
                *local += 1;
                let key = match sheet {
                    IT => (1, *index, *local),
                    BZ => (2, 0, (row - start + 1) as u16),
                    _ => (3, 0, (row - start + 1) as u16),
                };
                let record = Row {
                    sheet,
                    row,
                    key,
                    code,
                    province: province.clone(),
                }
                .entry(b)?;
                *occurrences.entry(record.name.to_lowercase()).or_default() += 1;
                if records.insert(key, record).is_some() {
                    return None;
                }
            }
        }
        if provinces.values().any(|(_, _, count)| *count == 0) {
            return None;
        }
        for r in records.values_mut() {
            r.place.ambiguous = occurrences[&r.name.to_lowercase()] > 1;
        }
        Some(Self { records })
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn search(&self, query: &str) -> Vec<&Entry> {
        // Recognise a province only as a separate final token. "Meran"
        // must never become the prefix "Mer" in the province of Ancona.
        let raw = query.trim().trim_end_matches(')').trim_end();
        let qualified = raw
            .rsplit_once([' ', '(', '·', ',', '-'])
            .filter(|(_, tag)| tag.len() == 2 && tag.bytes().all(|c| c.is_ascii_alphabetic()))
            .map(|(name, tag)| (fold(name), fold(tag)))
            .filter(|(name, tag)| {
                !name.is_empty() && self.records.values().any(|r| &r.province == tag)
            });
        let (q, code) = match qualified {
            Some((q, code)) => (q, Some(code)),
            None => (fold(raw), None),
        };
        if q.is_empty() {
            return vec![];
        }
        let mut matches = self
            .records
            .values()
            .filter(|row| code.as_ref().is_none_or(|tag| tag == &row.province))
            .filter_map(|row| {
                let mut rank = row.rank(&q);
                if code.is_none() && q == row.province {
                    rank = Some(rank.unwrap_or(1).min(1));
                }
                rank.map(|k| (k, row))
            })
            .collect::<Vec<_>>();
        matches.sort_unstable_by(|(ix, a), (iy, b)| {
            ix.cmp(iy)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.place.code.cmp(&b.place.code))
        });
        matches.into_iter().map(|(_, r)| r).collect()
    }
    pub fn get(&self, group: u16, province: u16, town: u16) -> Option<&Entry> {
        self.records
            .get(&(group, if group == 1 { province } else { 0 }, town))
    }
}

impl Template {
    /// Five provinces have a dedicated catalogue and no municipality rows
    /// in the national selector. Direct the form to the appropriate list,
    /// leaving the town empty until the user picks it.
    pub fn regional_directory(&self, index: usize) -> Option<usize> {
        if !(1..=110).contains(&index) {
            return None;
        }
        match text_at(&self.book, IT, "B", index + 6)?.as_str() {
            "BZ" => Some(2),
            "UD" | "GO" | "PN" | "TS" => Some(3),
            _ => None,
        }
    }

    pub fn directory(&self) -> Option<&Directory> {
        self.localities
            .get_or_init(|| Directory::new(self))
            .as_ref()
    }
}

/// Keep the raw workbook metric unchanged. A municipality is labelled
/// only after its control values, displayed name and height all agree.
pub(super) fn selected(t: &Template, calc: &mut Calculation<'_>, r: &mut ResultSet) {
    match resolve(t, calc, &r.string("climate"), r.num("height")) {
        Ok(place) => r.locality = place,
        Err(()) => r.issues.push("climate-selection".to_owned()),
    }
}

pub(super) fn resolve(
    t: &Template,
    calc: &mut Calculation<'_>,
    name: &str,
    height: Option<f64>,
) -> std::result::Result<Option<Place>, ()> {
    let mut index = |addr: &str| {
        let n = calc.value(t.book.key(OBJECT, addr).ok()?).number()?;
        (n.fract() == 0. && (1.0..=u16::MAX as f64).contains(&n)).then_some(n as u16)
    };
    let Some(group @ 1..=3) = index("I15") else {
        return Ok(None);
    };
    let Some(town) = index("I17") else {
        return Ok(None);
    };
    let province = if group == 1 {
        index("I16").unwrap_or(0)
    } else {
        0
    };
    let record = t.directory().and_then(|d| d.get(group, province, town));
    match record {
        Some(entry) if entry.matches(name, height) => Ok(Some(entry.place.clone())),
        _ => Err(()),
    }
}

impl ResultSet {
    pub fn climate_label(&self) -> String {
        let name = self.string("climate");
        match &self.locality {
            Some(q) => format!("{name} · {}", q.code),
            None => name,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_keeps_raw_values_and_clears_previous_offset() {
        assert_eq!(fold("  Agliè "), fold("AGLIE"));
        assert_eq!(fold("Val d’Ultimo"), fold("Val d'Ultimo"));
        let q = Place {
            group: 2,
            province_index: None,
            town_index: 9,
            province: "Bolzano".into(),
            code: "BZ".into(),
            ambiguous: false,
        };
        let mut s = Settings::default();
        s.station(1, 97, 235, Some(-52.5)).unwrap();
        q.select(&mut s).unwrap();
        let field = |key: &str| s.fields[&format!("{OBJECT}!{key}")].clone();
        assert_eq!(field("I15").number(), Some(2.));
        assert_eq!(field("I17").number(), Some(9.));
        assert!(matches!(field("G18"), Input::Blank));
        assert!(matches!(field("I16"), Input::Blank));
    }

    #[test]
    #[ignore = "Uses a local licensed unmodified 1.3.7 file"]
    fn all_italian_choices() -> Result<()> {
        let t = Template::load(None)?;
        let d = t.directory().context("Klimaorte")?;
        assert_eq!(d.len(), 8104);
        assert!(d.search(" - ").is_empty() && d.search("yxxyyxxxx").is_empty());
        for (q, name) in [
            ("Bozen", "Bolzano"),
            ("aglie", "Agliè"),
            ("Meran", "Merano"),
            ("Samone TN", "Samone"),
            ("Curon Venosta", "Curon"),
        ] {
            let hits = d.search(q);
            ensure!(hits.first().is_some_and(|r| r.name == name), "{q} · {name}");
        }
        assert!(d.search("Meran").iter().all(|r| r.name != "Mergo"));
        for q in ["Samone TN", "Samone (TN)", "Samone · tn"] {
            let hits = d.search(q);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].place.code, "TN");
        }
        assert_eq!(d.search("TN")[0].place.code, "TN");
        assert_eq!(
            d.search("Cagno")
                .iter()
                .filter(|r| ["Cagno", "Cagnò"].contains(&r.name.as_str()))
                .count(),
            2
        );
        let pairs = d.search("Samone");
        assert_eq!(pairs.len(), 2);
        for (province, town, code, h) in [(97, 235, "TO", 247), (99, 162, "TN", 673)] {
            let row = d.get(1, province, town).unwrap();
            assert!(row.place.ambiguous && row.name == "Samone");
            assert_eq!(row.place.code, code);
            assert_eq!(row.reference_m, h);
        }
        assert!(d.get(1, 16, 1).is_none());
        assert_eq!(d.get(2, 0, 9).unwrap().reference_m, 262);
        assert_eq!(d.get(3, 0, 4).unwrap().place.code, "PN");
        assert_eq!(d.records.values().filter(|v| v.place.ambiguous).count(), 20);
        let mut calc = t.evaluate(&Fields::new())?;
        let key = |a: &str| t.book.key(OBJECT, a);
        let group_cell = key("I15")?;
        let province_cell = key("I16")?;
        let town_cell = key("I17")?;
        let site_cell = key("J17")?;
        let height_cell = key("F18")?;
        calc.set(key("G18")?, Value::Number(0.))?;
        let mut seen = BTreeSet::new();
        let mut provinces = BTreeSet::new();
        let mut totals = [0usize; 3];
        let mut checked = 0;
        for group in 1..=3u16 {
            calc.set(group_cell, Value::Number(group.into()))?;
            let dirs = if group == 1 { 1..=110 } else { 0..=0 };
            for province in dirs {
                calc.set(
                    province_cell,
                    if province > 0 {
                        Value::Number(province.into())
                    } else {
                        Value::Empty
                    },
                )?;
                if group == 1 && d.get(1, province, 1).is_none() {
                    ensure!([16, 40, 76, 101, 102].contains(&province));
                    continue;
                }
                let choices = calc
                    .options(town_cell)?
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, v)| match v {
                        Value::Text(t) if !t.trim().is_empty() => Some((i + 1, t)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let count = choices.len();
                ensure!(count > 0, "{group}/{province} leer");
                for (i, name) in choices {
                    let town = u16::try_from(i)?;
                    let row = d
                        .get(group, province, town)
                        .with_context(|| format!("{group}/{province}/{i}"))?;
                    ensure!(
                        row.matches(&name, Some(row.reference_m.into())),
                        "{group}/{province}/{i} · {name} / {}",
                        row.name
                    );
                    assert!(seen.insert(row.place.key()));
                    provinces.insert(&row.place.code);
                    totals[group as usize - 1] += 1;
                    if i == 1
                        || i == count
                        || row.place.ambiguous
                        || row.reference_m < 0
                        || std::env::var_os("KIONOV_KH_ALL_HEIGHTS").is_some()
                    {
                        calc.set(town_cell, Value::Number(town.into()))?;
                        let city = calc.value(site_cell).to_string();
                        let elevation = calc.value(height_cell).number();
                        ensure!(
                            row.matches(&city, elevation),
                            "{group}/{province}/{i} · {city} {elevation:?} / {} {}",
                            row.name,
                            row.reference_m
                        );
                        checked += 1;
                    }
                }
            }
            eprintln!("BP-LOCALITIES {group} {} OK", totals[group as usize - 1]);
        }
        assert_eq!(totals, [7769, 116, 219]);
        assert_eq!(seen.len(), d.len());
        assert_eq!(provinces.len(), 110);
        eprintln!("BP-PLACES {} {} {checked} OK", seen.len(), provinces.len());
        Ok(())
    }
}
