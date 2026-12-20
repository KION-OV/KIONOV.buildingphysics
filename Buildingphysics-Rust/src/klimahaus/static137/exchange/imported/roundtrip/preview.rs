//! Counterfactual calculation only. Start from the actual returned project,
//! preserve its nonempty values, and enter a short list of traceable omissions.
//! No changes are made to the Excel files, attachments or current study.
use super::*;

const RATE: &str = "Daten-Dati!D22";
const AREA: &str = "Solaranlage - Impianti solari!J40";
use layout::{DISTRICT_EFFICIENT, DISTRICT_RENEWABLE, PUBLIC};
const SENT_AREA: &str = "Solaranlage - Impianti solari!C19";

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Transfer,
    MarketRate,
    Area,
    XlsxArea,
    RenewableFactor,
    EfficientDistrict,
    PublicUse,
    XlsxPublicUse,
}
impl Source {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Transfer => l.t("Kosten aus der XLSX", "Costi dal file XLSX"),
            Self::MarketRate => l.t(
                "Marktzins aus der ursprünglichen XLSM",
                "Tasso dal file XLSM originale",
            ),
            Self::RenewableFactor => l.t(
                "Erneuerbarer Primärenergiefaktor aus der ursprünglichen XLSM",
                "Fattore di energia primaria rinnovabile dal file XLSM originale",
            ),
            Self::EfficientDistrict => l.t(
                "Effiziente Fernwärme laut ursprünglicher XLSM",
                "Teleriscaldamento efficiente secondo il file XLSM originale",
            ),
            Self::PublicUse => l.t(
                "Öffentliche Nutzung laut ursprünglicher XLSM",
                "Uso pubblico secondo il file XLSM originale",
            ),
            Self::Area => l.t(
                "PV-Bezugsfläche aus der ursprünglichen XLSM",
                "Superficie FV dal file XLSM originale",
            ),
            Self::XlsxArea => l.t(
                "PV-Bezugsfläche aus der XLSX",
                "Superficie FV dal file XLSX",
            ),
            Self::XlsxPublicUse => l.t(
                "Öffentliche Nutzung aus der XLSX",
                "Uso pubblico dal file XLSX",
            ),
        }
    }
    pub(crate) fn from_export(self) -> bool {
        matches!(self, Self::Transfer | Self::XlsxArea | Self::XlsxPublicUse)
    }
    fn origin(self) -> &'static str {
        if self.from_export() { "XLSX" } else { "XLSM" }
    }
}
#[derive(Serialize, Debug)]
pub struct Change {
    pub xlsm: String,
    pub source: Source,
    pub value: Input,
    pub xlsx: Option<String>,
}
#[derive(Serialize)]
pub struct Reading {
    pub id: String,
    pub value: Cell,
    pub state: State,
}
#[derive(Serialize)]
pub struct Stage {
    pub source: Source,
    /// Number of inputs added in this step. Formula values are cumulative.
    pub added: usize,
    pub equal: usize,
    pub different: usize,
    pub errors: usize,
    pub empty: usize,
    pub readings: Vec<Reading>,
}
impl Stage {
    pub fn item(&self, id: &str) -> Option<&Reading> {
        self.readings.iter().find(|r| r.id == id)
    }
}
#[derive(Serialize)]
pub struct Preview {
    pub schema: &'static str,
    pub changes: Vec<Change>,
    pub blocked: Vec<String>,
    pub stages: Vec<Stage>,
    pub written: bool,
    pub approved: bool,
}

impl Field {
    // These two inputs can disappear after a 17-sheet export. There is
    // no fallback to the original if the export itself is inconclusive.
    pub(crate) fn exported_declaration(&self, layout: Layout) -> Option<Source> {
        if layout != Layout::Excel
            || self.state != State::Different
            || self.export_status != Some(Status::Equal)
            || self.type_label.is_some()
            || !matches!(self.received.value, Some(Input::Blank))
            || self.received.error.is_some()
        {
            return None;
        }
        let value = self.sent.as_ref()?.value.as_ref()?;
        value.check().ok()?;
        if self.original.value.as_ref() != Some(value) {
            return None;
        }
        let at = self.xlsx.as_deref()?;
        match (self.xlsm.as_str(), value) {
            (AREA, Input::Number(n)) if *n > 0. && at == SENT_AREA => Some(Source::XlsxArea),
            (PUBLIC, Input::Flag(_))
                if at.split_once('!') == Some((DATA, layout::PUBLIC_RECORD)) =>
            {
                Some(Source::XlsxPublicUse)
            }
            _ => None,
        }
    }

    pub fn missing_declaration(&self, layout: Layout) -> Option<Source> {
        if layout != Layout::Launcher
            || self.state != State::Different
            || self.xlsx.is_some()
            || self.sent.is_some()
            || self.export_status.is_some()
            || !self.received.blank()
        {
            return None;
        }
        match (self.xlsm.as_str(), self.original.value.as_ref()?) {
            (DISTRICT_RENEWABLE, Input::Number(x)) if x.is_finite() && *x >= 0. => {
                Some(Source::RenewableFactor)
            }
            (DISTRICT_EFFICIENT, Input::Flag(_)) => Some(Source::EfficientDistrict),
            (PUBLIC, Input::Flag(_)) => Some(Source::PublicUse),
            _ => None,
        }
    }
}

// A blank in XLSX is not evidence that a different value in the XLSM
// should be replaced. Only specifically identified gaps are eligible.
fn candidate(f: &Field, layout: Layout) -> Option<(Source, Input)> {
    if f.state != State::Different || !f.received.blank() || f.original.blank() {
        return None;
    }
    let v = f.original.value.as_ref()?;
    v.check().ok()?;
    if let Some(source) = f.exported_declaration(layout) {
        return Some((source, f.sent.as_ref()?.value.clone()?));
    }
    let source = if layout == Layout::Launcher
        && f.xlsm == AREA
        && f.xlsx.as_deref() == Some(SENT_AREA)
        && f.sent.as_ref().is_some_and(Cell::blank)
        && v.number().is_some_and(|x| x > 0.)
    {
        Source::Area
    } else if layout == Layout::Launcher
        && f.xlsm == RATE
        && f.xlsx.is_none()
        && f.sent.is_none()
        && v.number().is_some()
    {
        Source::MarketRate
    } else if let Some(source) = f.missing_declaration(layout) {
        source
    } else if layout::economic(&f.xlsm)
        && f.export_status == Some(Status::Equal)
        && f.xlsx.is_some()
    {
        let sent = f.sent.as_ref()?.value.as_ref()?;
        sent.check().ok()?;
        if State::compare(&v.value(), &sent.value()) == State::Equal {
            return Some((Source::Transfer, sent.clone()));
        }
        return None;
    } else {
        return None;
    };
    Some((source, v.clone()))
}

// A network-specific value must never be copied into an unrelated system.
// Verify the selected fuel, capacity and the two transmitted factors in
// all three files. The carrier at L187 is an index, not a temperature.
fn same_district(fields: &[Field]) -> bool {
    ["L186", "L187", "J188", "J189", "J190"]
        .iter()
        .all(|&address| {
            let id = format!("{HEAT}!{address}");
            let Some(f) = fields.iter().find(|f| f.xlsm == id) else {
                return false;
            };
            if f.state != State::Equal || f.export_status != Some(Status::Equal) {
                return false;
            }
            let Some(sent) = &f.sent else {
                return false;
            };
            [&f.original, sent, &f.received]
                .iter()
                .all(|c| match (address, &c.value) {
                    ("L186", Some(Input::Flag(true))) => true,
                    ("L187", Some(Input::Number(n))) => n.is_finite() && *n > 0. && n.fract() == 0.,
                    ("J188", Some(Input::Number(n))) => n.is_finite() && *n > 0.,
                    ("J189" | "J190", Some(Input::Number(n))) => n.is_finite() && *n >= 0.,
                    _ => false,
                })
        })
}

fn same_use(fields: &[Field]) -> bool {
    ["I6", "I7", "I8", "F10"].iter().all(|&address| {
        let id = format!("{OBJECT}!{address}");
        fields.iter().find(|f| f.xlsm == id).is_some_and(|f| {
            f.state==State::Equal && f.export_status==Some(Status::Equal)
              && matches!(f.original.value, Some(Input::Number(n)) if n.is_finite() && n>0. && (address=="F10" || n.fract()==0.))
        })
    })
}

pub(super) fn readings(
    book: &Book,
    calc: &mut Calculation<'_>,
    original: &[Measure],
) -> std::result::Result<Vec<Reading>, String> {
    let mut readings = Vec::with_capacity(original.len());
    for m in original {
        let (sheet, addr) = m.xlsm.rsplit_once('!').ok_or_else(|| m.xlsm.clone())?;
        let k = book.key(sheet, addr).map_err(|_| m.xlsm.clone())?;
        let v = calc.value(k);
        if let Some((at, _)) = calc.first_failure() {
            return Err(book.label(*at));
        }
        readings.push(Reading {
            id: m.id.clone(),
            state: State::compare(&m.calculated, &v),
            value: Cell::new(v),
        });
    }
    Ok(readings)
}

pub(super) fn derive(
    t: &Template,
    book: &Book,
    layout: Layout,
    fields: &[Field],
    original: &[Measure],
) -> Option<Preview> {
    let mut p = Preview {
        schema: "kionov.klimahaus.import-preview/1",
        changes: vec![],
        blocked: vec![],
        stages: vec![],
        written: false,
        approved: false,
    };
    for f in fields {
        let extra = f.xlsm == PUBLIC
            || (layout == Layout::Launcher
                && matches!(f.xlsm.as_str(), DISTRICT_RENEWABLE | DISTRICT_EFFICIENT));
        if !layout::economic(&f.xlsm) && f.xlsm != AREA && !extra {
            continue;
        }
        if f.state == State::Equal {
            continue;
        }
        let Some((source, value)) = candidate(f, layout) else {
            p.blocked.push(f.xlsm.clone());
            continue;
        };
        let key = t
            .input(&f.xlsm)
            .ok()
            .and_then(|_| f.xlsm.rsplit_once('!'))
            .and_then(|(sheet, cell)| book.key(sheet, cell).ok());
        if !key.is_some_and(|k| {
            book.editable(k) && !book.is_formula(k) && matches!(book.stored(k), Value::Empty)
        }) {
            p.blocked.push(f.xlsm.clone());
            continue;
        }
        p.changes.push(Change {
            xlsm: f.xlsm.clone(),
            source,
            value,
            xlsx: f.xlsx.clone(),
        });
    }
    if p.changes.is_empty() && p.blocked.is_empty() {
        return None;
    }
    // Suppress a partial calculation of a conflicting cost set. A changed
    // cost assumption must not be mixed with numbers from a different case.
    let costs_ok = !p.blocked.iter().any(|id| layout::economic(id));
    let network_ok = !p
        .blocked
        .iter()
        .any(|id| matches!(id.as_str(), DISTRICT_RENEWABLE | DISTRICT_EFFICIENT))
        && same_district(fields);
    let use_ok = same_use(fields);
    if !costs_ok || !network_ok || !use_ok {
        p.changes.retain(|c| {
            let eligible = match c.source {
                Source::Transfer | Source::MarketRate => costs_ok,
                Source::RenewableFactor | Source::EfficientDistrict => network_ok,
                Source::PublicUse | Source::XlsxPublicUse => use_ok,
                Source::Area | Source::XlsxArea => true,
            };
            if eligible {
                return true;
            }
            p.blocked.push(c.xlsm.clone());
            false
        });
    }
    p.changes.sort_by_key(|c| c.source as u8);
    let mut calc = book.calculation();
    for source in [
        Source::Transfer,
        Source::MarketRate,
        Source::Area,
        Source::XlsxArea,
        Source::RenewableFactor,
        Source::EfficientDistrict,
        Source::PublicUse,
        Source::XlsxPublicUse,
    ] {
        let mut count = 0;
        for c in p.changes.iter().filter(|c| c.source == source) {
            let (sheet, addr) = c.xlsm.rsplit_once('!')?;
            let k = book.key(sheet, addr).ok()?;
            if calc.set(k, c.value.value()).is_err() {
                p.blocked.push(c.xlsm.clone());
                return Some(p);
            }
            count += 1;
        }
        if count == 0 {
            continue;
        }
        let readings = match readings(book, &mut calc, original) {
            Ok(v) => v,
            Err(cell) => {
                p.blocked.push(cell);
                return Some(p);
            }
        };
        let number = |s| readings.iter().filter(|v| v.state == s).count();
        p.stages.push(Stage {
            source,
            added: count,
            equal: number(State::Equal),
            different: number(State::Different),
            errors: number(State::Error),
            empty: number(State::Empty),
            readings,
        });
    }
    Some(p)
}

impl Preview {
    pub(super) fn write(&self, dir: &Path, rows: &[ResultRow]) -> Result<()> {
        let csv = || {
            csv::WriterBuilder::new()
                .delimiter(b';')
                .from_writer(vec![0xef, 0xbb, 0xbf])
        };
        let mut changes = csv();
        changes.write_record([
            "XLSM",
            "XLSX",
            "Quelle / Fonte",
            "Schritt",
            "Passaggio",
            "Vorschlag / Proposta",
        ])?;
        for c in &self.changes {
            changes.write_record([
                &c.xlsm[..],
                c.xlsx.as_deref().unwrap_or_default(),
                c.source.origin(),
                c.source.label(Lang::De),
                c.source.label(Lang::It),
                &csv_value(&Some(c.value.clone())),
            ])?;
        }
        let mut results = csv();
        results.write_record([
            "Schritt",
            "Passaggio",
            "Neue Felder / Nuovi dati",
            "ID",
            "XLSM",
            "Kennwert",
            "Indicatore",
            "Einheit / Unità",
            "Original / Originale",
            "Import",
            "Probe / Prova",
            "Vergleich mit Original",
            "Confronto con originale",
        ])?;
        for stage in &self.stages {
            ensure!(stage.readings.len() == rows.len(), "Import");
            for (r, value) in rows.iter().zip(&stage.readings) {
                ensure!(r.id == value.id, "Import");
                results.write_record([
                    stage.source.label(Lang::De),
                    stage.source.label(Lang::It),
                    &stage.added.to_string(),
                    &r.id,
                    &r.xlsm,
                    &r.label(Lang::De),
                    &r.label(Lang::It),
                    r.unit,
                    &r.original.calculated.csv(),
                    &r.received.calculated.csv(),
                    &value.value.csv(),
                    value.state.label(Lang::De),
                    value.state.label(Lang::It),
                ])?;
            }
        }
        store::write(&dir.join("Ergaenzungen.csv"), &changes.into_inner()?)?;
        store::write(&dir.join("Proberechnung.csv"), &results.into_inner()?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kionov_rechenblatt::Fault;
    fn test_field(key: &str) -> Field {
        Field {
            xlsm: key.to_owned(),
            xlsx: Some("Costi-Benefici!B24".into()),
            original: Cell::new(0.0.into()),
            sent: Some(Cell::new(0.0.into())),
            received: Cell::new(Value::Empty),
            type_label: None,
            state: State::Different,
            export_status: Some(Status::Equal),
        }
    }
    #[test]
    fn preview_lost_excel_declarations_from_their_actual_export_cells() {
        for (input, sheet_cell, literal) in [
            (AREA, SENT_AREA, Input::Number(95.3296)),
            (PUBLIC, "Daten!E42", Input::Flag(true)),
            (PUBLIC, "Daten!E42", Input::Flag(false)),
        ] {
            let mut field = test_field(input);
            field.xlsx = Some(sheet_cell.into());
            field.original = Cell::new(literal.value());
            field.sent = Some(Cell::new(literal.value()));
            let (origin, restored) = candidate(&field, Layout::Excel)
                .expect("matching XLSX value and an empty destination");
            assert_eq!(origin.origin(), "XLSX");
            assert_eq!(restored, literal);
            assert_eq!(candidate(&field, Layout::Launcher), None);
        }
    }

    #[test]
    fn preview_rejects_ambiguous_xlsx_cells_and_preserves_destinations() {
        for (input, sheet_cell, literal) in [
            (AREA, SENT_AREA, Input::Number(95.3296)),
            (PUBLIC, "Daten!E42", Input::Flag(false)),
        ] {
            let mut field = test_field(input);
            field.original = Cell::new(literal.value());
            field.sent = Some(Cell::new(literal.value()));
            assert!(candidate(&field, Layout::Excel).is_none());
            field.xlsx = Some(sheet_cell.into());
            for existing in [
                Value::Number(0.),
                Value::Bool(false),
                Value::Bool(true),
                Value::from(""),
                Value::Error(Fault::Na),
            ] {
                field.received = Cell::new(existing);
                assert!(candidate(&field, Layout::Excel).is_none());
            }
            field.received = Cell::new(Value::Empty);
            field.export_status = None;
            assert!(candidate(&field, Layout::Excel).is_none());
            field.export_status = Some(Status::Equal);
            field.sent = None;
            assert!(candidate(&field, Layout::Excel).is_none());
            for ambiguous in [
                Value::Empty,
                Value::Bool(true),
                Value::Number(95.329600001),
                Value::Number(0.),
                Value::Error(Fault::Na),
            ] {
                field.sent = Some(Cell::new(ambiguous));
                assert!(candidate(&field, Layout::Excel).is_none());
            }
            for invalid in [Value::Number(0.), Value::Number(-1.), Value::from("1")] {
                field.original = Cell::new(invalid.clone());
                field.sent = Some(Cell::new(invalid));
                assert!(candidate(&field, Layout::Excel).is_none());
            }
        }
    }

    #[test]
    fn only_observed_cost_values_in_genuinely_empty_fields() {
        let mut f = test_field("Daten-Dati!D20");
        assert_eq!(
            candidate(&f, Layout::Launcher),
            Some((Source::Transfer, Input::Number(0.)))
        );
        for x in [
            Value::Bool(false),
            Value::Number(0.),
            Value::Error(Fault::Na),
            Value::Number(10.),
        ] {
            f.received = Cell::new(x);
            assert!(candidate(&f, Layout::Launcher).is_none());
        }
        f.received = Cell::new(Value::Empty);
        f.sent = Some(Cell::new(34.0.into()));
        assert!(candidate(&f, Layout::Launcher).is_none());
        f.sent = Some(Cell::new("=A1".into()));
        f.original = Cell::new("=A1".into());
        assert!(candidate(&f, Layout::Launcher).is_none());
        assert!(candidate(&test_field("1!P6"), Layout::Launcher).is_none());
    }
    #[test]
    fn zero_and_false_are_explicit_declarations() {
        for (addr, source, value, wrong) in [
            (
                DISTRICT_RENEWABLE,
                Source::RenewableFactor,
                Value::Number(0.),
                Value::Bool(false),
            ),
            (
                DISTRICT_EFFICIENT,
                Source::EfficientDistrict,
                Value::Bool(false),
                Value::Number(0.),
            ),
            (
                PUBLIC,
                Source::PublicUse,
                Value::Bool(true),
                Value::Number(1.),
            ),
        ] {
            let mut f = test_field(addr);
            f.original = Cell::new(value.clone());
            assert!(candidate(&f, Layout::Launcher).is_none());
            f.xlsx = None;
            f.sent = None;
            f.export_status = None;
            assert!(candidate(&f, Layout::Excel).is_none());
            assert_eq!(
                candidate(&f, Layout::Launcher),
                Some((source, Input::from_value(value.clone()).unwrap()))
            );
            for received in [
                value,
                Value::Bool(false),
                Value::Number(0.),
                Value::Error(Fault::Na),
            ] {
                f.received = Cell::new(received);
                assert!(candidate(&f, Layout::Launcher).is_none());
            }
            f.received = Cell::new(Value::Empty);
            for invalid in [
                wrong,
                Value::Number(-1.),
                Value::Empty,
                Value::Text("0".into()),
            ] {
                f.original = Cell::new(invalid);
                assert!(candidate(&f, Layout::Launcher).is_none());
            }
        }
    }

    #[test]
    fn require_same_active_network_and_same_use() {
        let context = |page: &str, addr: &str, value: Value| {
            let mut f = test_field(&format!("{page}!{addr}"));
            f.xlsx = Layout::Launcher
                .destination(&f.xlsm)
                .map(|(sheet, a)| format!("{sheet}!{a}"));
            f.original = Cell::new(value.clone());
            f.sent = Some(Cell::new(value.clone()));
            f.received = Cell::new(value);
            f.state = State::Equal;
            f
        };
        let mut network = vec![
            context(HEAT, "L186", Value::Bool(true)),
            context(HEAT, "L187", 10.0.into()),
            context(HEAT, "J188", 12.0.into()),
            context(HEAT, "J189", 0.212.into()),
            context(HEAT, "J190", 0.0675.into()),
        ];
        assert!(same_district(&network));
        assert!(!same_district(&network[1..]));
        for i in 0..network.len() {
            network[i].state = State::Different;
            assert!(!same_district(&network));
            network[i].state = State::Equal;
            network[i].export_status = Some(Status::Missing);
            assert!(!same_district(&network));
            network[i].export_status = Some(Status::Equal);
        }
        network[0] = context(HEAT, "L186", Value::Bool(false));
        assert!(!same_district(&network));
        network[0] = context(HEAT, "L186", Value::Bool(true));
        network[2] = context(HEAT, "J188", 0.0.into());
        assert!(!same_district(&network));
        let mut usage = vec![
            context(OBJECT, "I6", 1.0.into()),
            context(OBJECT, "I7", 3.0.into()),
            context(OBJECT, "I8", 1.0.into()),
            context(OBJECT, "F10", 130.5.into()),
        ];
        assert!(same_use(&usage));
        usage[0].state = State::Different;
        assert!(!same_use(&usage));
        usage[0].state = State::Equal;
        usage[1].export_status = None;
        assert!(!same_use(&usage));
    }
    #[test]
    fn areas_and_unmapped_rate_need_specific_sources() {
        let mut f = test_field(RATE);
        f.original = Cell::new(0.04.into());
        f.xlsx = None;
        f.sent = None;
        f.export_status = None;
        assert!(candidate(&f, Layout::Excel).is_none());
        assert_eq!(
            candidate(&f, Layout::Launcher),
            Some((Source::MarketRate, Input::Number(0.04)))
        );
        f.xlsm = "Daten-Dati!D21".into();
        assert!(candidate(&f, Layout::Launcher).is_none());
        f.xlsm = AREA.into();
        f.xlsx = Some(SENT_AREA.into());
        f.original = Cell::new(100.0.into());
        assert!(candidate(&f, Layout::Launcher).is_none());
        f.sent = Some(Cell::new(0.0.into()));
        assert!(candidate(&f, Layout::Launcher).is_none());
        f.sent = Some(Cell::new(Value::Empty));
        assert_eq!(
            candidate(&f, Layout::Launcher),
            Some((Source::Area, Input::Number(100.)))
        );
        f.original = Cell::new(0.0.into());
        assert!(candidate(&f, Layout::Launcher).is_none());
    }
}
