//! Read-only preview of the 1.3.7 export layouts before a file exists.
use super::*;

#[derive(Default)]
pub struct Coverage {
    pub direct: usize,
    pub by_code: usize,
    unresolved: Vec<String>,
}

impl Coverage {
    pub fn unmapped(&self) -> &[String] {
        &self.unresolved
    }
}

#[derive(Default)]
pub struct Preview {
    pub filled: usize,
    pub costs: usize,
    pub excel: Coverage,
    pub launcher: Coverage,
    rate: bool,
    public: bool,
    solar_area: bool,
    renewable: bool,
    efficient: bool,
}

pub(super) fn filled(input: &Input) -> bool {
    !matches!(input, Input::Blank) && !matches!(input, Input::Text(s) if s.is_empty())
}

enum Slot {
    Direct(&'static str, String),
    Code(String),
    Unmapped,
}

impl Slot {
    fn locate(layout: Layout, key: &str, fields: &Fields) -> Self {
        if let Some((sheet, addr)) = layout.destination(key) {
            return Self::Direct(sheet, addr);
        }
        // Unlike the comparison of a real XLSX, this step cannot prove
        // that the selected type and the free text actually match.
        if let Some(part) = key.strip_suffix("!P6")
            && matches!(fields.get(key), Some(Input::Text(label)) if !label.is_empty())
        {
            let code = format!("{part}!AG6");
            if let Some(Input::Number(n)) = fields.get(&code)
                && n.fract() == 0.
                && (1.0..=50.).contains(n)
                && let Some((BUILD, addr)) = layout.destination(&code)
            {
                return Self::Code(addr);
            }
        }
        Self::Unmapped
    }

    fn columns(self) -> (&'static str, String) {
        match self {
            Self::Direct(sheet, addr) => ("direct", format!("{sheet}!{addr}")),
            Self::Code(addr) => ("code", format!("{BUILD}!{addr}")),
            Self::Unmapped => ("unmapped", String::new()),
        }
    }
}

fn write_table(mut writer: impl std::io::Write, fields: &Fields) -> Result<()> {
    writer.write_all(b"\xef\xbb\xbf")?;
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(writer);
    csv.write_record([
        "XLSM",
        "Belegt / Compilato",
        "Kosten / Costi",
        "Excel 17",
        "XLSX 17",
        "Launcher 16",
        "XLSX 16",
        "Typ / Tipo",
    ])?;
    for (key, value) in fields {
        let (excel, x) = Slot::locate(Layout::Excel, key, fields).columns();
        let (launcher, y) = Slot::locate(Layout::Launcher, key, fields).columns();
        csv.write_record([
            crate::klimahaus::csv_text(key).as_str(),
            if filled(value) { "1" } else { "0" },
            if cost_field(key) { "1" } else { "0" },
            excel,
            &x,
            launcher,
            &y,
            match value {
                Input::Number(_) => "number",
                Input::Flag(_) => "boolean",
                Input::Text(s) if s.is_empty() => "empty_text",
                Input::Text(_) => "text",
                Input::Blank => "blank",
            },
        ])?;
    }
    csv.flush()?;
    Ok(())
}

pub(in crate::klimahaus::static137) fn export(dir: &Path, fields: &Fields) -> Result<()> {
    write_table(
        std::fs::File::create_new(dir.join("XLSX-Zuordnung.csv"))?,
        fields,
    )
}

impl Preview {
    pub fn read(fields: &Fields) -> Self {
        let mut info = Self::default();
        for (key, value) in fields {
            if !filled(value) {
                continue;
            }
            info.filled += 1;
            info.costs += usize::from(cost_field(key));
            info.rate |= key == proof::RATE;
            info.public |= key == layout::PUBLIC;
            info.solar_area |= key == proof::SOLAR_AREA;
            info.renewable |= key == layout::DISTRICT_RENEWABLE;
            info.efficient |= key == layout::DISTRICT_EFFICIENT;
            for (layout, coverage) in [
                (Layout::Excel, &mut info.excel),
                (Layout::Launcher, &mut info.launcher),
            ] {
                match Slot::locate(layout, key, fields) {
                    Slot::Direct(..) => coverage.direct += 1,
                    Slot::Code(..) => coverage.by_code += 1,
                    Slot::Unmapped => coverage.unresolved.push(key.clone()),
                }
            }
        }
        info
    }

    pub fn attention(&self) -> bool {
        self.costs > 0
            || self.solar_area
            || !self.launcher.unmapped().is_empty()
            || !self.excel.unmapped().is_empty()
    }

    pub fn advice(&self, l: Lang) -> String {
        let mut msg = l.t(
            "Für einen neuen Export in Excel ESPORTA wählen. Im Launcher ein leeres Projekt anlegen und in Excel öffnen. Dort die XLSX mit 17 Blättern über IMPORTA einlesen.",
            "Per una nuova esportazione usare ESPORTA in Excel. Creare un progetto vuoto nel launcher, aprirlo in Excel e leggere il file XLSX di 17 fogli con IMPORTA.",
        ).to_owned();
        if self.costs > 0 {
            msg.push_str(l.t(
                " Beim Import über den Launcher können Kosten fehlen.",
                " Con l’importazione dal launcher si possono perdere i costi.",
            ));
        }
        if self.rate {
            msg.push_str(l.t(
                " Im Launcher-Export fehlt der Marktzins D22.",
                " Il formato del launcher non include il tasso di mercato D22.",
            ));
        }
        if self.solar_area {
            msg.push_str(l.t(
                " Nach dem Import die PV-Bezugsfläche J40 prüfen.",
                " Dopo l’importazione verificare la superficie di riferimento FV in J40.",
            ));
        }
        if self.public {
            msg.push_str(l.t(
                " Die Angabe zur öffentlichen Nutzung J6 im Original vergleichen.",
                " Confrontare l’indicazione dell’uso pubblico J6 con l’originale.",
            ));
        }
        if self.renewable {
            msg.push_str(l.t(
                " Für den erneuerbaren Fernwärmefaktor K189 ist in beiden Formaten kein Zielfeld nachgewiesen.",
                " Per il fattore rinnovabile del teleriscaldamento K189 non risulta una corrispondenza verificata in nessuno dei due formati.",
            ));
        }
        if self.efficient {
            msg.push_str(l.t(
                " Die Einstufung der Fernwärme L191 fehlt im Launcher-Format.",
                " Il formato del launcher non include la qualifica del teleriscaldamento L191.",
            ));
        }
        msg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_lists_only_unassigned_addresses_per_layout() -> Result<()> {
        let fields = Fields::from([
            (proof::RATE.into(), Input::Number(0.)),
            ("1!P6".into(), Input::Text("Freier Name".into())),
            ("2!P6".into(), Input::Blank),
            ("3!P6".into(), Input::Text(String::new())),
        ]);
        let info = Preview::read(&fields);
        assert_eq!(info.excel.unmapped(), ["1!P6"]);
        assert_eq!(info.launcher.unmapped(), ["1!P6", proof::RATE]);
        let mut data = Vec::new();
        write_table(&mut data, &fields)?;
        let rows: Vec<_> = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(&data[..])
            .records()
            .collect::<std::result::Result<_, _>>()?;
        assert_eq!((&rows[1][7], &rows[2][7]), ("blank", "empty_text"));
        assert!(!String::from_utf8(data)?.contains("Freier Name"));
        Ok(())
    }

    #[test]
    fn preflight_separates_type_codes_and_unmapped_district_inputs() {
        let mut fields = Fields::from([
            ("1!AG6".into(), Input::Number(12.)),
            ("1!P6".into(), Input::Text("Name".into())),
            (layout::DISTRICT_RENEWABLE.into(), Input::Number(0.)),
            (layout::DISTRICT_EFFICIENT.into(), Input::Flag(false)),
        ]);
        let info = Preview::read(&fields);
        assert_eq!(
            (
                info.excel.direct,
                info.excel.by_code,
                info.excel.unmapped().len()
            ),
            (2, 1, 1)
        );
        assert_eq!(
            (
                info.launcher.direct,
                info.launcher.by_code,
                info.launcher.unmapped().len()
            ),
            (1, 1, 2)
        );
        for l in [Lang::De, Lang::It] {
            let text = info.advice(l);
            assert!(text.contains("K189") && text.contains("L191"));
            for key in ["D22", "J6", "J40"] {
                assert!(!text.contains(key));
            }
        }
        for code in [
            Input::Number(1.5),
            Input::Number(0.),
            Input::Number(51.),
            Input::Blank,
        ] {
            fields.insert("1!AG6".into(), code);
            let coverage = Preview::read(&fields).excel;
            assert_eq!((coverage.by_code, coverage.unmapped().len()), (0, 2));
        }
    }

    #[test]
    fn preflight_csv_uses_layout_addresses_without_disclosing_input_values() -> Result<()> {
        let fields = Fields::from([
            ("1!AG6".into(), Input::Number(4.)),
            ("1!P6".into(), Input::Text("Private Typbezeichnung".into())),
            (proof::RATE.into(), Input::Number(0.)),
            ("Investition-Investimento!E7".into(), Input::Number(23942.)),
            ("Daten-Dati!D14".into(), Input::Blank),
            (proof::SOLAR_AREA.into(), Input::Number(208.)),
            (
                "Heizanlagen - Riscaldamento!L197".into(),
                Input::Flag(false),
            ),
        ]);
        let mut data = Vec::new();
        write_table(&mut data, &fields)?;
        let text = String::from_utf8(data)?;
        assert!(!text.contains("Private Typbezeichnung") && !text.contains("23942"));
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(text.as_bytes());
        let rows: Vec<_> = reader.records().collect::<std::result::Result<_, _>>()?;
        assert_eq!(rows.len(), fields.len());
        let get = |key: &str| rows.iter().find(|r| &r[0] == key).unwrap();
        let kind = get("1!P6");
        assert_eq!((&kind[3], &kind[4]), ("code", "Konstruktionen!C1"));
        assert_eq!((&kind[5], &kind[6]), ("code", "Konstruktionen!C1"));
        let rate = get(proof::RATE);
        assert_eq!((&rate[1], &rate[2]), ("1", "1"));
        assert_eq!(
            (&rate[4], &rate[5], &rate[6]),
            ("Costi-Benefici!B26", "unmapped", "")
        );
        let cost = get("Investition-Investimento!E7");
        assert_eq!(
            (&cost[4], &cost[6]),
            ("Costi-Benefici!B27", "Costi-Benefici!B26")
        );
        let pv = get(proof::SOLAR_AREA);
        assert_eq!(
            (&pv[3], &pv[4]),
            ("direct", "Solaranlage - Impianti solari!C19")
        );
        assert_eq!(&get("Daten-Dati!D14")[1], "0");
        let electric = get("Heizanlagen - Riscaldamento!L197");
        assert_eq!(
            (&electric[4], &electric[6]),
            (
                "Heizanlagen - Riscaldamento!C98",
                "Heizanlagen - Riscaldamento!C97"
            )
        );
        Ok(())
    }

    #[test]
    fn preflight_counts_zero_and_false_but_never_certifies_an_export() {
        let fields = Fields::from([
            (proof::RATE.into(), Input::Number(0.)),
            ("Investition-Investimento!E7".into(), Input::Number(420.)),
            (layout::PUBLIC.into(), Input::Flag(false)),
            (proof::SOLAR_AREA.into(), Input::Number(100.)),
            ("Daten-Dati!D14".into(), Input::Blank),
            ("Daten-Dati!D15".into(), Input::Text(String::new())),
        ]);
        let info = Preview::read(&fields);
        assert_eq!((info.filled, info.costs), (4, 2));
        assert_eq!((info.excel.direct, info.excel.unmapped().len()), (4, 0));
        assert_eq!(
            (info.launcher.direct, info.launcher.unmapped().len()),
            (2, 2)
        );
        for l in [Lang::De, Lang::It] {
            let text = info.advice(l);
            for expected in ["ESPORTA", "IMPORTA", "D22", "J40", "J6", "17"] {
                assert!(text.contains(expected), "{text}");
            }
            assert!(!text.contains("K189"));
        }
    }
}
