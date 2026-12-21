//! Whole calendar years from a validated UTC series with hourly end stamps.
use super::*;
use chrono::TimeZone;
use std::{ops::Range, path::Path};

impl Weather {
    /// Keep only the file name in the project. A CSV has no site identifier.
    pub fn read_csv(path: &Path) -> Result<Self> {
        let name = path.file_name().context("CSV")?.to_string_lossy();
        ensure!(!name.chars().any(char::is_control), "CSV");
        Self::from_csv(&name, &crate::store::read(path, 128)?)
    }

    // Only called on a continuous series after validation. The first
    // midnight belongs to the preceding year, the last to this one.
    fn year_range(&self, year: i32) -> Option<Range<usize>> {
        let start = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).single()?;
        let end = Utc
            .with_ymd_and_hms(year.checked_add(1)?, 1, 1, 0, 0, 0)
            .single()?;
        let i = self.hours.partition_point(|h| h.time <= start);
        let j = self.hours.partition_point(|h| h.time <= end);
        (j - i == (end - start).num_hours() as usize).then_some(i..j)
    }

    pub fn complete_years(&self) -> Result<Vec<i32>> {
        self.validate()?;
        let (Some(first), Some(last)) = (self.hours.first(), self.hours.last()) else {
            return Ok(Vec::new());
        };
        Ok((first.time.year()..=last.middle().year())
            .filter(|&y| self.year_range(y).is_some())
            .collect())
    }

    pub(crate) fn single_year(&self) -> Option<i32> {
        if !matches!(self.hours.len(), 8760 | 8784) {
            return None;
        }
        self.complete_years().ok()?.first().copied()
    }

    /// The stored digest identifies exactly the selected hours, in the
    /// same canonical CSV format as a weather export of this period.
    pub fn select_year(&self, year: i32) -> Result<Self> {
        self.validate()?;
        let r = self.year_range(year).with_context(|| {
            format!("{year} · Kein vollständiges UTC-Wetterjahr / Anno meteo UTC incompleto")
        })?;
        Ok(Self {
            source: self.source.clone(),
            digest: hash(&self.csv(r.start, r.len())?),
            hours: self.hours[r].to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hourly_selection_uses_the_end_of_each_hour_and_preserves_input() -> Result<()> {
        let mut w = Weather::example();
        let base = w.hours[0];
        let first = Utc
            .with_ymd_and_hms(2023, 12, 31, 23, 0, 0)
            .single()
            .unwrap();
        w.hours = (0..2 + 8784 + 8760 + 1)
            .map(|i| Hour {
                time: first + Duration::hours(i),
                ..base
            })
            .collect();
        let raw = w.csv(0, w.hours.len())?;
        let source = Weather::from_csv("Bozen.csv", &raw)?;
        assert_eq!(source.complete_years()?, [2024, 2025]);
        for (year, n, start) in [(2024, 8784, 2), (2025, 8760, 8786)] {
            let chosen = source.select_year(year)?;
            assert_eq!(chosen.hours.len(), n);
            assert_eq!(chosen.hours[0].middle().year(), year);
            assert_eq!(chosen.hours[n - 1].time.year(), year + 1);
            assert_eq!(chosen.hours[n - 1].middle().year(), year);
            assert_eq!(chosen.source, "Bozen.csv");
            assert_eq!(chosen.digest, hash(&source.csv(start, n)?));
            assert_eq!(chosen.select_year(year)?.digest, chosen.digest);
        }
        assert_eq!(source.digest, hash(&raw));
        assert_eq!(source.hours.len(), 2 + 8784 + 8760 + 1);
        for year in [i32::MIN, 0, 2023, 2026, i32::MAX] {
            assert!(source.select_year(year).is_err());
        }
        w.hours[49].time += Duration::hours(1);
        assert!(w.complete_years().is_err());
        assert!(w.select_year(2025).is_err());
        assert!(Weather::example().complete_years()?.is_empty());
        assert!(Weather::default().select_year(2024).is_err());
        Ok(())
    }
}
