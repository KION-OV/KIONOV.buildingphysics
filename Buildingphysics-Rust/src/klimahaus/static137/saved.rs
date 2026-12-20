//! An explicit, content-addressed, read-only snapshot for an Excel comparison.
//! Project files may only refer to a digest, never to an arbitrary input path.
//! The snapshot is private to the workstation and excluded from all dossiers.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub sha256: String,
    pub template: String,
    pub inputs: String,
    pub scope: String,
}
impl Saved {
    pub fn path(&self) -> Result<PathBuf> {
        ensure!(
            [&self.sha256, &self.template, &self.inputs, &self.scope]
                .iter()
                .all(|h| h.len() == 64 && h.bytes().all(|v| v.is_ascii_hexdigit())),
            "XLSM · SHA256"
        );
        Ok(store::local()
            .join("KlimaHaus")
            .join("Vergleich")
            .join(format!("{}.xlsm", self.sha256)))
    }
    pub fn applicable(&self, t: &Template, scope: &str) -> bool {
        self.template == t.sha256 && self.scope == scope
    }
    pub fn verify(&self, t: &Template, run: &Run) -> Result<Comparison> {
        ensure!(
            self.applicable(t, &run.result.review.scope) && self.inputs == run.result.input_sha256,
            "Vergleichsstand veraltet / Confronto da aggiornare"
        );
        let path = self.path()?;
        ensure!(
            path.is_file(),
            "Lokale Vergleichsmappe fehlt / Copia locale del confronto mancante"
        );
        let result = compare(t, run, &path)?;
        ensure!(
            self.sha256 == result.source_sha256,
            "Vergleichsmappe geändert / File di confronto modificato"
        );
        Ok(result)
    }
    pub fn keep(source: &Path, report: &Comparison, scope: &str) -> Result<Self> {
        ensure!(
            report.can_keep(),
            "Eingaben, Jahreswerte und Zellen prüfen / Controllare dati, bilancio annuale e celle"
        );
        let saved = Self {
            sha256: report.source_sha256.clone(),
            template: report.template_sha256.clone(),
            inputs: report.input_sha256.clone(),
            scope: scope.to_owned(),
        };
        let path = saved.path()?;
        if !path.exists() {
            let bytes = store::read(source, 64)?;
            ensure!(
                store::hash(&bytes) == saved.sha256,
                "Vergleichsmappe geändert / File di confronto modificato"
            );
            std::fs::create_dir_all(path.parent().unwrap())?;
            store::write(&path, &bytes)?;
        }
        ensure!(store::file_hash(&path)? == saved.sha256, "XLSM · SHA256");
        Ok(saved)
    }
}
pub fn attach(s: &mut Study, t: &Template, files: &BTreeMap<String, PathBuf>) -> Result<()> {
    s.linked_ok()?;
    let p = &s.project;
    let mut changes = Vec::new();
    for (name, file) in files {
        let mut candidates = p.cases.iter().enumerate().filter(|(_, c)| &c.name == name);
        let (i, c) = candidates
            .next()
            .with_context(|| format!("Variante · {name}"))?;
        ensure!(candidates.next().is_none(), "Variante · {name}");
        let mut cfg = Settings::for_case(p, c);
        let run = calculate(t, p, c, &cfg, true)?;
        let report = compare(t, &run, file)?;
        cfg.reference = Some(Saved::keep(file, &report, &run.result.review.scope)?);
        changes.push((i, cfg));
    }
    for (i, cfg) in changes {
        s.project.cases[i].kh_static = Some(cfg);
    }
    Ok(())
}
pub fn references(s: &Study, t: &Template, files: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    let p = &s.project;
    for c in &p.cases {
        if files.contains_key(&c.name) {
            continue;
        }
        let cfg = Settings::for_case(p, c);
        let Some(link) = &cfg.reference else { continue };
        ensure!(
            link.applicable(t, &review::scope(p, c, &cfg))
                && link.inputs == store::fingerprint(&plan(t, p, c, &cfg)?.fields),
            "Vergleichsstand veraltet / Confronto da aggiornare · {}",
            c.name
        );
        let path = link.path()?;
        ensure!(
            path.is_file() && store::file_hash(&path)? == link.sha256,
            "Vergleichsmappe fehlt oder geändert / Copia mancante o modificata · {}",
            c.name
        );
        files.insert(c.name.clone(), path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hourly_schedule_keeps_static_scope_but_invalidates_combined_reports() {
        use crate::study::Method;
        for custom in [false, true] {
            let mut p = Project::sample();
            let id = p.cases[1].model.zones[0].id.clone();
            if custom {
                let profile = p.cases[1].usage.clone();
                p.cases[1].per_zone.insert(id.clone(), profile);
            }
            let cfg = Settings::for_case(&p, &p.cases[1]);
            let current = |p: &Project| {
                (
                    review::scope(p, &p.cases[1], &cfg),
                    stamp(p, &p.cases[1], &cfg),
                    Method::Energy.stamp(p, 1, 0),
                    Method::Light.stamp(p, 1, 0),
                )
            };
            let old = current(&p);
            let change = |p: &mut Project, shade: bool, night: bool, window: f64| {
                let c = &mut p.cases[1];
                let profile = c.per_zone.get_mut(&id).unwrap_or(&mut c.usage);
                profile.summer_shade = shade;
                profile.summer_night_air = night;
                profile.shade = window;
            };
            for (shade, night) in [(true, false), (false, true), (true, true)] {
                change(&mut p, shade, night, 0.38);
                let changed = current(&p);
                assert_eq!(changed.0, old.0, "same Excel input scope");
                assert_ne!(changed.1, old.1, "combined report must be refreshed");
                assert_ne!(changed.2, old.2);
                assert_eq!(changed.3, old.3);
            }
            change(&mut p, true, true, 0.39);
            assert_ne!(current(&p).0, old.0, "different static fallback");
            change(&mut p, false, false, 0.38);
            assert_eq!(current(&p), old);
            p.cases[1].usage.occupancy += 0.5;
            assert_ne!(
                current(&p).0,
                old.0,
                "other usage inputs must still be checked"
            );
        }
    }

    #[test]
    fn only_digests_may_locate_files() {
        let mut saved = Saved {
            sha256: "0".repeat(64),
            template: "1".repeat(64),
            inputs: "2".repeat(64),
            scope: "3".repeat(64),
        };
        assert_eq!(
            saved.path().unwrap().file_name().unwrap().to_str().unwrap(),
            format!("{}.xlsm", "0".repeat(64))
        );
        saved.sha256 = format!("../{}", "0".repeat(61));
        assert!(saved.path().is_err());
    }
}
