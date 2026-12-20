//! ProCasaClima 1.3.7 reports the local reference in F18. The signed input
//! G18 is the difference relative to it, including for custom climate data.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Elevation {
    pub reference_m: Option<f64>,
    pub offset_m: Option<f64>,
    pub building_m: Option<f64>,
}

impl Elevation {
    pub fn new(reference_m: Option<f64>, offset_m: Option<f64>) -> Self {
        Self {
            reference_m,
            offset_m,
            building_m: reference_m.zip(offset_m).map(|(r, d)| r + d),
        }
    }

    /// Convert a user-facing absolute elevation to the raw workbook field.
    /// Keep a signed value and do not round the workbook's own reference.
    pub fn offset(reference_m: f64, building_m: f64) -> f64 {
        building_m - reference_m
    }

    pub fn issue(self) -> Option<&'static str> {
        if self.offset_m.is_none() {
            return Some("missing-G18");
        }
        let Some(h) = self.building_m else {
            return Some("height-reference");
        };
        if !(-500. ..=9000.).contains(&h) {
            return Some("height-range");
        }
        // A legitimate site can be twice as high. Ask the user to check,
        // never adjust such a value or suppress the underlying calculation.
        if self
            .reference_m
            .zip(self.offset_m)
            .is_some_and(|(r, d)| r != 0. && (r - d).abs() < 1e-8)
        {
            return Some("height-repeat");
        }
        None
    }

    pub fn summary(self, l: Lang) -> String {
        let quantity = |v: Option<f64>| {
            v.map(|h| format!("{} m", l.num(h, 2)))
                .unwrap_or_else(|| "–".into())
        };
        format!(
            "{} {}   /   {} {}   /   {} {}",
            l.t("Bezug F18", "Riferimento F18"),
            quantity(self.reference_m),
            l.t("Differenz G18", "Differenza G18"),
            quantity(self.offset_m),
            l.t("Seehöhe am Gebäude", "Quota edificio s.l.m."),
            quantity(self.building_m)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn height_is_relative_and_never_implicitly_zero() {
        for (reference, height, offset) in [
            (262., 262., 0.),
            (1520., 1420., -100.),
            (18., 118., 100.),
            (230., 328.5, 98.5),
            (605., -5., -610.),
        ] {
            let value = Elevation::offset(reference, height);
            assert_eq!(value, offset);
            let e = Elevation::new(Some(reference), Some(value));
            assert_eq!(e.building_m, Some(height));
            assert_eq!(e.issue(), None);
        }
        assert_eq!(
            Elevation::new(None, Some(0.)).issue(),
            Some("height-reference")
        );
        assert_eq!(Elevation::new(Some(0.), Some(0.)).issue(), None);
        assert_eq!(
            Elevation::new(Some(262.), None).issue(),
            Some("missing-G18")
        );
        assert_eq!(
            Elevation::new(Some(262.), Some(262.)).issue(),
            Some("height-repeat")
        );
        assert_eq!(
            Elevation::new(Some(1520.), Some(1520.)).building_m,
            Some(3040.)
        );
        assert_eq!(
            Elevation::new(Some(1520.), Some(8500.)).issue(),
            Some("height-range")
        );
    }
}

#[cfg(test)]
mod installed {
    use super::*;
    use std::{env, fs};
    #[derive(Deserialize)]
    struct Observation {
        variant: String,
        version: String,
        source_sha256: String,
        rows: Vec<Altitude>,
    }
    #[derive(Deserialize)]
    struct Altitude {
        group: u16,
        town: u16,
        delta: i32,
        values: BTreeMap<String, f64>,
    }

    fn matrix() -> Result<()> {
        let t = Template::load(None)?;
        let s = Study::open(Path::new(&env::var("KIONOV_KH_HEAT_HEIGHT_STUDY")?))?;
        let p = &s.project;
        ensure!(
            p.sample && p.uid == "DEMO-HUELLE-6" && p.cases.len() == 2,
            "Haus am Hof"
        );
        let dir = PathBuf::from(env::var("KIONOV_KH_HEIGHT_CONTROL")?);
        for (c, v) in p.cases.iter().zip(["A", "B"]) {
            let path = dir.join(format!("{v}-Elevation.json"));
            let data: Observation = serde_json::from_slice(&fs::read(path)?)?;
            let source = fs::read(env::var(format!("KIONOV_KH_HEAT_HEIGHT_SOURCE_{v}"))?)?;
            ensure!(
                data.variant == v
                    && data.version == VERSION
                    && c.name == v
                    && store::hash(&source).eq_ignore_ascii_case(&data.source_sha256),
                "Source {v}"
            );
            let cfg = Settings::for_case(p, c);
            ensure!(
                cfg.fields[&format!("{GENERAL}!E13")].display()
                    == format!("KIONOV Hof Hoehe Solar {v}"),
                "Project {v}"
            );
            let points: &[(u16, u16)] = if v == "A" {
                &[(1, 1), (2, 9), (3, 1), (4, 1)]
            } else {
                &[(2, 25)]
            };
            let mut locations: BTreeSet<_> = points
                .iter()
                .flat_map(|&(group, town)| [-100, 0, 100].map(|d| (group, town, d)))
                .collect();
            for row in data.rows {
                ensure!(
                    locations.remove(&(row.group, row.town, row.delta)) && row.values.len() == 6,
                    "Unexpected location"
                );
                let mut x = cfg.clone();
                x.station(row.group, 1, row.town, Some(f64::from(row.delta)))?;
                let run = calculate(&t, p, c, &x, false)?;
                let r = &run.result;
                ensure!(
                    r.elevation.offset_m == Some(f64::from(row.delta))
                        && r.elevation.issue().is_none(),
                    "Offset {v}"
                );
                let mut calc = t.evaluate(&run.plan.fields)?;
                for (id, actual) in [
                    ("reference", r.elevation.reference_m),
                    ("january", calc.value(t.book.key(MONTHLY, "C158")?).number()),
                    ("july", calc.value(t.book.key(MONTHLY, "C164")?).number()),
                    ("design", r.num("design")),
                    ("heat", r.num("heat")),
                    ("cool", r.num("cool")),
                ] {
                    let expected = row.values[id];
                    ensure!(
                        actual.is_some_and(|n| (n - expected).abs() < 1e-6),
                        "{v} {} {} {id} {actual:?} vs {expected}",
                        row.group,
                        row.delta
                    );
                }
            }
            ensure!(locations.is_empty(), "Missing location {v}");
            let mut missing = cfg.clone();
            missing.station(2, 1, if v == "A" { 9 } else { 25 }, None)?;
            let r = calculate(&t, p, c, &missing, false)?.result;
            ensure!(
                r.elevation.offset_m.is_none()
                    && !r.annual_complete()
                    && r.issues.iter().filter(|x| *x == "missing-G18").count() == 1,
                "Missing elevation"
            );
            let h = r.elevation.reference_m.context("Height")?;
            missing.fields.insert(format!("{OBJECT}!G18"), h.into());
            let r = calculate(&t, p, c, &missing, false)?.result;
            ensure!(
                r.elevation.building_m == Some(2. * h)
                    && r.issues.iter().any(|q| q == "height-repeat"),
                "Repeated reference"
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "Licensed template, synthetic sources and Excel -CheckElevations required"]
    fn signed_offsets_match_read_only_excel() {
        std::thread::Builder::new()
            .stack_size(96 * 1024 * 1024)
            .spawn(matrix)
            .unwrap()
            .join()
            .unwrap()
            .unwrap()
    }
}
