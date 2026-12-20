//! Independent, read-only comparison. Only this module reads stored results;
//! the local calculation itself never takes formula results from the reference.
use super::*;
pub(super) mod cells;
mod fields;
#[cfg(windows)]
mod launcher;
pub(super) mod precision;
pub use fields::Change;
#[cfg(windows)]
pub use launcher::EmptyProject;
#[derive(Clone, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub cell: String,
    pub local: Input,
    pub reference: Input,
    pub difference: Option<f64>,
    pub equal: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Comparison {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Audit>,
    pub schema: String,
    pub project: String,
    pub variant: String,
    pub model_sha256: String,
    pub input_sha256: String,
    pub source_sha256: String,
    pub template_sha256: String,
    pub fields: usize,
    pub extra: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub input_changes: BTreeMap<String, Change>,
    pub results: Vec<Check>,
    pub missing: Vec<String>,
    pub deviations: usize,
    #[serde(default)]
    pub annual_complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<cells::Audit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<structure::Audit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<precision::Precision>,
}
impl Comparison {
    pub fn identical_inputs(&self) -> bool {
        self.input_changes.is_empty() && self.extra.is_empty()
    }
    pub fn caption_count(&self) -> usize {
        self.input_changes.values().filter(|v| v.caption()).count()
    }
    pub fn matches(&self) -> bool {
        self.named_agree() && self.cells.as_ref().is_some_and(cells::Audit::matches)
    }
    /// A legacy numerical transfer can be archived as a read-only comparison.
    /// This does not turn it into a clean direct comparison or allow export.
    pub fn control_agrees(&self) -> bool {
        self.named_agree()
            && self
                .cells
                .as_ref()
                .zip(self.precision.as_ref())
                .is_some_and(|(raw, p)| p.explains(raw))
    }
    pub fn can_keep(&self) -> bool {
        self.matches() || self.control_agrees()
    }
    fn named_agree(&self) -> bool {
        self.annual_complete
            && self.weather.as_ref().is_none_or(climate::Audit::matches)
            && self
                .structure
                .as_ref()
                .is_some_and(structure::Audit::matches)
            && self.deviations == 0
            && !self.missing.iter().any(|id| {
                id.starts_with("sun-f")
                    || id.starts_with("assembly-")
                    || id.starts_with("ground-")
                    || id.starts_with("opening-")
                    || id.starts_with("partition-")
                    || id.starts_with("climate-month-")
            })
            && !self.results.is_empty()
            && self.identical_inputs()
    }
}
#[cfg(windows)]
pub(super) fn registered_file(source: &Path, template: &Path, title: &str) -> Result<()> {
    ensure!(
        source.extension().is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
        "XLSM"
    );
    launcher::project_file(source, template, title)
}

#[cfg(windows)]
pub fn empty_project(t: &Template, run: &Run, source: &Path) -> Result<String> {
    Ok(checked_empty_project(t, run, source)?.source_sha256)
}

#[cfg(windows)]
pub fn checked_empty_project(t: &Template, run: &Run, source: &Path) -> Result<EmptyProject> {
    ensure!(
        source
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
        "XLSM"
    );
    let named = run
        .plan
        .fields
        .get(&format!("{GENERAL}!E13"))
        .context("Projektname / Nome · E13")?;
    // A completely fresh launcher project is an independent physical
    // copy, initially with the exact same bytes as the template.
    launcher::project_file(source, &t.path, &named.display())?;
    let raw = store::read(source, 64)?;
    let digest = store::hash(&raw);
    let same = digest == t.sha256;
    let mut baseline = EmptyProject::new(t, run, digest);
    let file = Book::read(std::io::Cursor::new(raw))?;
    if !same {
        let f = structure::Audit::compare(t, &file);
        ensure!(
            f.matches(),
            "Formeln und Bezüge prüfen / Controllare formule e riferimenti ({})",
            f.differences()
        );
    }
    ensure!(
        file.stored(file.key(GENERAL, "K4")?) == Value::from(VERSION),
        "ProCasaClima 1.3.7"
    );
    for key in t.book.inputs().filter(|&k| t.allowed_input(k)) {
        let sheet = &t.book.sheets()[key.sheet as usize];
        let k = file.key(sheet, &key.address())?;
        let initial = file.stored(k);
        let blank = t.book.stored(key);
        ensure!(
            file.editable(k)
                && !file.is_formula(k)
                && (initial.same(&blank, 1e-8, 1e-10)
                    || initial.is_empty() && blank.is_empty()
                    || sheet == GENERAL
                        && k.address() == "E13"
                        && initial.same(&named.value(), 0., 0.)),
            "Projekt bereits belegt / Progetto già compilato · {}",
            file.label(k)
        );
        baseline.add(sheet, k, initial)?;
    }
    baseline.ranges()?;
    Ok(baseline)
}
pub fn compare(t: &Template, run: &Run, source: &Path) -> Result<Comparison> {
    ensure!(
        source
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
        "XLSM"
    );
    let raw = store::read(source, 64)?;
    let source_sha256 = store::hash(&raw);
    ensure!(
        source_sha256 != t.sha256,
        "Projektmappe erforderlich / File del progetto richiesto"
    );
    let reference = Book::read(std::io::Cursor::new(raw))?;
    let version = reference.key(GENERAL, "K4")?;
    ensure!(
        !reference.is_formula(version) && reference.stored(version) == Value::from(VERSION),
        "ProCasaClima 1.3.7"
    );
    let r = &run.result;
    let mut report = Comparison {
        weather: climate::check(t, run, &reference)?,
        schema: "kionov.klimahaus.compare/1".into(),
        project: r.project.clone(),
        variant: r.variant.clone(),
        model_sha256: r.model_sha256.clone(),
        input_sha256: r.input_sha256.clone(),
        source_sha256,
        template_sha256: t.sha256.clone(),
        fields: run.plan.fields.len(),
        extra: Vec::new(),
        input_changes: BTreeMap::new(),
        results: Vec::new(),
        missing: Vec::new(),
        deviations: 0,
        annual_complete: r.annual_complete(),
        cells: None,
        structure: Some(structure::Audit::compare(t, &reference)),
        precision: None,
    };
    let mut shifts = vec![];
    for (name, v) in &run.plan.fields {
        let k = t.input(name)?;
        let key = reference.key(&t.book.sheets()[k.sheet as usize], &k.address())?;
        let value = reference.stored(key);
        if !reference.is_formula(key)
            && value.is_empty()
            && let Some(note) =
                fields::missing_label(name, v, &value, &run.plan.fields, t, &reference)?
        {
            report.input_changes.insert(name.clone(), note);
            continue;
        }
        ensure!(
            !reference.is_formula(key) && v.value().same(&value, 1e-8, 1e-10),
            "Eingabe stimmt nicht überein / Input diverso · {name}"
        );
        if let (Input::Number(local), Value::Number(saved)) = (v, value)
            && *local != saved
        {
            shifts.push(precision::Shift {
                address: name.clone(),
                local: *local,
                saved,
            });
        }
    }
    // A changed but undeclared unlocked input must never yield a clean comparison.
    for k in t.book.inputs() {
        let sheet = &t.book.sheets()[k.sheet as usize];
        if !is_input_sheet(sheet) {
            continue;
        }
        let name = t.book.label(k);
        if run.plan.fields.contains_key(&name) {
            continue;
        }
        let key = reference.key(sheet, &k.address())?;
        let a = t.book.stored(k);
        let b = reference.stored(key);
        if reference.is_formula(key)
            || (!a.same(&b, 1e-8, 1e-10) && !(a.is_empty() && b.is_empty()))
        {
            report.input_changes.insert(
                name.clone(),
                Change::extra(!t.allowed_input(k), reference.is_formula(key), &a, &b),
            );
            report.extra.push(name);
        }
    }
    report.extra.sort();
    let mut check = |id: String, sheet: &str, addr: &str, local: Option<Input>| -> Result<()> {
        let key = reference.key(sheet, addr)?;
        let label = reference.label(key);
        ensure!(
            reference.is_formula(key),
            "Ergebnisformel fehlt / Formula mancante · {label}"
        );
        let other = Input::from_value(reference.stored(key)).ok();
        let blank = |a: &Option<Input>| {
            a.as_ref().is_none_or(|v| {
                v.value().is_empty() || matches!(v,Input::Text(s) if s.trim().is_empty())
            })
        };
        if blank(&local) && blank(&other) {
            report.missing.push(id);
            return Ok(());
        }
        let local = local.unwrap_or(Input::Blank);
        let other = other.unwrap_or(Input::Blank);
        let equal = local.value().same(&other.value(), 1e-7, 1e-9);
        if !equal {
            report.deviations += 1;
        }
        let difference = local.number().zip(other.number()).map(|(x, y)| x - y);
        report.results.push(Check {
            id,
            cell: label,
            local,
            reference: other,
            difference,
            equal,
        });
        Ok(())
    };
    for m in metrics() {
        check(m.id.into(), m.sheet, m.cell, r.values.get(m.id).cloned())?;
    }
    if let Some(s) = &r.review.mobility {
        for (addr, v) in &s.indicators {
            check(
                format!("mobility-{addr}"),
                review::mobility::SHEET,
                addr,
                Some(v.clone()),
            )?;
        }
    }
    if let Some(s) = &r.review.district {
        for row in &s.rows {
            for col in "PQRSTUVX".chars() {
                let addr = format!("{col}{}", row.row);
                check(
                    format!("district-{addr}"),
                    district::CARRIER,
                    &addr,
                    row.value(col).map(Input::Number),
                )?;
            }
        }
        for (addr, v) in &s.indicators {
            check(format!("district-co2-{addr}"), "CO2", addr, Some(v.clone()))?;
        }
    }
    if let Some(b) = &r.review.materials
        && b.production.is_some()
    {
        for c in b.checks.iter().filter(|c| c.cell.starts_with('L')) {
            check(
                format!("materials-{}", c.cell),
                "Nature",
                &c.cell,
                c.actual.map(Input::Number),
            )?;
        }
    }
    if let Some(b) = &r.review.products {
        for (addr, v) in &b.values {
            if !metrics()
                .iter()
                .any(|m| m.sheet == "Nature" && m.cell == addr)
            {
                check(
                    format!("nature-{addr}"),
                    "Nature",
                    addr,
                    Some(Input::Number(*v)),
                )?;
            }
        }
    }
    if let Some(b) = &r.review.water {
        let sheet = review::water::SHEET;
        for (addr, v) in &b.values {
            if !metrics().iter().any(|m| m.sheet == sheet && m.cell == addr) {
                check(format!("wkw-{addr}"), sheet, addr, Some(v.clone()))?;
            }
        }
    }
    if let Some(b) = &r.review.economics {
        for (addr, v) in &b.values {
            let (sheet, cell) = addr.split_once('!').context("Kosten / Costi")?;
            if !metrics().iter().any(|m| m.sheet == sheet && m.cell == cell) {
                let tag = match sheet {
                    economics::ECON => "prices",
                    economics::INVEST => "investment",
                    economics::OPERATE => "maintenance",
                    _ => "cost",
                };
                check(format!("{tag}-{cell}"), sheet, cell, Some(v.clone()))?;
            }
        }
    }
    if let Some(p) = &r.review.production {
        for (addr, v) in &p.values {
            let (sheet, cell) = addr.split_once('!').context("KWK / Cogenerazione")?;
            if (sheet, cell) != (LIGHT, "J12") {
                let tag = match sheet {
                    LIGHT => "lighting",
                    HEAT => "chp-heat",
                    COOL => "cooling",
                    production::MONTHLY => "monthly-plant",
                    _ => "chp-curve",
                };
                check(format!("{tag}-{cell}"), sheet, cell, Some(v.clone()))?;
            }
        }
    }
    if let Some(s) = &r.review.solar {
        for (addr, v) in &s.values {
            if !matches!(addr.as_str(), "G45" | "I46" | "I47" | "I48" | "I49") {
                check(format!("solar-{addr}"), SOLAR, addr, Some(v.clone()))?;
            }
        }
    }
    if let Some(s) = &r.review.renewables {
        let district = r.review.district.as_ref();
        for (key, value) in &s.values {
            let (sheet, addr) = key.split_once('!').context("FER")?;
            let previous = match sheet {
                "CO2" => {
                    matches!(addr, "I22" | "I31" | "I34" | "I60")
                        || district.is_some_and(|s| s.indicators.contains_key(addr))
                }
                district::CARRIER => {
                    district.is_some_and(|s| s.rows.iter().any(|row| row.values.contains_key(addr)))
                }
                _ => false,
            };
            if !previous {
                check(
                    format!(
                        "fer-{}-{addr}",
                        if sheet == "CO2" { "co2" } else { "carrier" }
                    ),
                    sheet,
                    addr,
                    Some(value.clone()),
                )?;
            }
        }
    }
    if let Some(s) = &r.review.automation {
        for (addr, v) in &s.values {
            check(
                format!("bacs-{addr}"),
                services::automation::SHEET,
                addr,
                Some(v.clone()),
            )?;
        }
    }
    if let Some(s) = &r.review.mechanical {
        for reading in &s.rows {
            for (addr, v) in &reading.indicators {
                check(
                    format!("ventilation-{}-{addr}", reading.number),
                    AIR,
                    addr,
                    Some(Input::Number(*v)),
                )?;
            }
        }
    }
    if let Some(s) = &r.review.supply {
        for (id, address) in review::supply::indicators() {
            check(
                id,
                services::auxiliary::SHEET,
                &address,
                s.indicators.get(&address).copied().map(Input::Number),
            )?;
        }
    }
    if let Some(weather) = r.review.moisture.as_ref().and_then(|s| s.weather) {
        for (i, [temperature, humidity]) in weather.iter().enumerate() {
            for (method, column, v) in [
                ("temperature", "C", *temperature),
                ("rh", "AH", humidity / 100.),
            ] {
                check(
                    format!("climate-month-{}-{method}", i + 1),
                    MONTHLY,
                    &format!("{column}{}", 158 + i),
                    Some(Input::Number(v)),
                )?;
            }
        }
    }
    let mut hosts = BTreeSet::new();
    for q in &r.review.transfers {
        for (id, sheet, cell, x) in q.cells(hosts.insert(&q.link.wall)) {
            check(id, sheet, &cell, x.map(Input::Number))?;
        }
    }
    for q in &r.review.partitions {
        if hosts.contains(&q.link.code) {
            continue;
        }
        for (id, cell, value) in q.cells() {
            check(id, FLOOR, &cell, value.map(Input::Number))?;
        }
    }
    for group in &r.review.ground {
        for (id, sheet, cell, x) in group.cells() {
            check(id, sheet, &cell, x.map(Input::Number))?;
        }
    }
    if let Some(s) = &r.review.opaque {
        for assembly in &s.assemblies {
            for (method, cell, x) in assembly.cells() {
                check(
                    format!("assembly-{}-{method}", assembly.sheet),
                    &assembly.sheet.to_string(),
                    cell,
                    x.map(Input::Number),
                )?;
            }
        }
    }
    if let Some(s) = &r.review.sun {
        for w in &s.entries {
            let Some(row) = w.row else { continue };
            for (method, sheet, cell, x) in [
                ("glass", WINDOWS, format!("AX{row}"), w.g),
                ("device", SHADE, format!("I{}", row - 35), w.closed),
                ("winter", SHADE, format!("T{}", row - 35), w.winter),
                ("summer", SHADE, format!("U{}", row - 35), w.summer),
            ] {
                check(
                    format!("sun-f{}-{method}", w.id),
                    sheet,
                    &cell,
                    x.map(Input::Number),
                )?;
            }
        }
    }
    for m in &r.months {
        for (series, value) in report::SERIES.into_iter().zip(m.values()) {
            check(
                format!("{}-{:02}", series.reference, m.month),
                MONTHLY,
                &series.address(m.month),
                value.map(Input::Number),
            )?;
        }
    }
    let audit = cells::compare(t, run, &reference)?;
    if let Some(mut precision) = precision::Precision::observe(&run.plan.fields, shifts) {
        if report.named_agree() {
            precision.compare(t, run, &reference, &audit)?;
        }
        report.precision = Some(precision);
    }
    report.cells = Some(audit);
    Ok(report)
}

pub fn write_check(dir: &Path, report: &Comparison) -> Result<()> {
    std::fs::create_dir(dir)?;
    fields::export(dir, report)?;
    if let Some(trace) = &report.precision {
        trace.write(dir)?;
    }
    if let Some(audit) = &report.cells {
        cells::write(dir, audit)?;
    }
    store::write(
        &dir.join("Abgleich.json"),
        &serde_json::to_vec_pretty(report)?,
    )?;
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    out.write_record(["ID", "KIONOV", "ProCasaClima", "Δ", "Zelle / Cella", "OK"])?;
    let fmt = |x: &Input| {
        x.number()
            .map(|n| n.to_string().replace('.', ","))
            .unwrap_or_else(|| x.display())
    };
    for r in &report.results {
        out.write_record([
            r.id.as_str(),
            &fmt(&r.local),
            &fmt(&r.reference),
            &r.difference
                .map(|x| x.to_string().replace('.', ","))
                .unwrap_or_default(),
            &r.cell,
            if r.equal { "1" } else { "0" },
        ])?;
    }
    let mut data = vec![0xef, 0xbb, 0xbf];
    data.extend(out.into_inner()?);
    store::write(&dir.join("Abgleich.csv"), &data)?;
    Ok(())
}
