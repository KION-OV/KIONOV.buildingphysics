use super::*;
use crate::klimahaus::{csv_text, new_directory};
use imported::{checklist, csv_value};

impl Reading {
    pub fn label(&self, l: Lang) -> &str {
        l.t(&self.de, &self.it)
    }
    pub fn display(&self, l: Lang) -> String {
        let c = &self.calculated;
        if let Some((formatted, _)) = checklist::numbers(c, c, self.unit, l) {
            return formatted;
        }
        if let Some(Input::Text(v)) = &c.value
            && let Some(code) = checklist::result_code(&self.id, v, l)
        {
            return code.to_owned();
        }
        checklist::show(Some(c), l)
    }
    pub fn usable(&self) -> bool {
        self.calculated.error.is_none()
            && match &self.calculated.value {
                None | Some(Input::Blank) => false,
                Some(Input::Text(t)) => !t.is_empty(),
                _ => true,
            }
    }
}
impl Position {
    pub fn label(&self, l: Lang) -> &'static str {
        match self.xlsm.as_str() {
            proof::SOLAR_AREA => l.t(
                "Bebaute Fläche für die PV-Prüfung",
                "Superficie edificata per la verifica FV",
            ),
            proof::RATE => l.t("Marktzins", "Tasso di mercato"),
            layout::PUBLIC => l.t("Öffentliche Nutzung", "Uso pubblico"),
            layout::DISTRICT_RENEWABLE => l.t(
                "Erneuerbarer Primärenergiefaktor der Fernwärme",
                "Fattore di energia primaria rinnovabile del teleriscaldamento",
            ),
            layout::DISTRICT_EFFICIENT => {
                l.t("Effiziente Fernwärme", "Teleriscaldamento efficiente")
            }
            _ => "",
        }
    }
    pub fn display(&self, l: Lang) -> String {
        match (&self.value, self.xlsm.as_str()) {
            (Input::Number(n), proof::RATE) => {
                let pct = n * 100.;
                let rounded = (pct * 1e8).round() / 1e8;
                let display = if (rounded - pct).abs() <= pct.abs() * f64::EPSILON {
                    rounded
                } else {
                    pct
                }
                .to_string();
                format!("{} %", display.replace('.', ","))
            }
            (Input::Number(n), proof::SOLAR_AREA) => {
                format!("{} m²", n.to_string().replace('.', ","))
            }
            (Input::Flag(v), layout::PUBLIC | layout::DISTRICT_EFFICIENT) => if *v {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            }
            .to_owned(),
            _ => checklist::show(Some(&Cell::new(self.value.value())), l),
        }
    }
}

pub(crate) fn count(n: usize) -> String {
    let s = n.to_string();
    let mut formatted = String::new();
    for (i, c) in s.char_indices() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            formatted.push('.')
        }
        formatted.push(c);
    }
    formatted
}

pub(super) fn height_notice(l: Lang, data: Elevation) -> Option<String> {
    if data.issue() != Some("height-repeat") {
        return None;
    }
    Some(format!("{}\n{}",data.summary(l),l.t("G18 entspricht der Bezugshöhe. Prüfen, ob die Höhe doppelt angesetzt wurde. Bei einem Gebäude auf Bezugshöhe ist G18 null.",
    "G18 coincide con la quota di riferimento. Verificare che la quota non sia stata conteggiata due volte. Se l’edificio è alla quota di riferimento, G18 vale zero.")))
}

impl Report {
    pub fn height_notice(&self, l: Lang) -> Option<String> {
        let ref_m = self
            .readings
            .iter()
            .find(|m| m.id == "height")?
            .calculated
            .value
            .as_ref()?
            .number();
        let k = format!("{OBJECT}!G18");
        let delta = self.positions.iter().find(|p| p.xlsm == k)?.value.number();
        height_notice(l, Elevation::new(ref_m, delta))
    }
    pub fn counts(&self) -> (usize, usize, usize) {
        let equal = self.readings.iter().filter(|v| v.usable()).count();
        let errors = self
            .readings
            .iter()
            .filter(|v| v.calculated.error.is_some())
            .count();
        (equal, errors, self.readings.len() - equal - errors)
    }
    pub fn summary(&self, l: Lang) -> String {
        let (valid, err, empty) = self.counts();
        let fields = count(self.supplied);
        let types = self.decoded;
        let added = self.added;
        let evaluated = count(self.formulas);
        match l {
            Lang::De => format!(
                "{fields} Eingaben aus der XLSX · {types} Typtexte · {added} Ergänzungen\n{evaluated} Formelwerte · {valid} auswertbare Kennwerte · {err} Kennwerte mit Fehler · {empty} leer"
            ),
            Lang::It => format!(
                "{fields} dati da XLSX · {types} descrizioni dei tipi · {added} integrazioni\n{evaluated} formule · {valid} risultati disponibili · {err} risultati con errori · {empty} vuoti"
            ),
        }
    }
    pub fn scope(&self, l: Lang) -> &'static str {
        if self.original_checked {
            l.t("Die lokale Rechnung stimmt mit dem gespeicherten Original überein. Für die spätere Nachrechnung die unveränderte XLSX und Begleitdatei.json zusammen aufbewahren. Original separat sichern.",
            "Il calcolo locale coincide con l’originale salvato. Conservare il file XLSX invariato con Begleitdatei.json per il ricalcolo e tenere separatamente l’originale.")
        } else {
            l.t("Lokal aus XLSX und Begleitdatei gerechnet. Die Originalmappe wurde nicht eingelesen. Die Prüfsummen allein belegen die Herkunft der Eingaben nicht.",
            "Calcolo locale da XLSX e file integrativo. Il file originale non è stato letto. Le somme di controllo da sole non dimostrano l’origine dei dati.")
        }
    }
    pub fn warnings(&self, l: Lang) -> String {
        self.errors
            .iter()
            .map(|(k, v)| {
                let notice = if self.layout == Layout::Excel && k == "Daten!B402" && v == "#VALUE!"
                {
                    l.t(
                        " · Der Export enthält hier einen Fehler außerhalb der Kostenfelder.",
                        " · Errore nel file esportato al di fuori dei dati sui costi.",
                    )
                } else {
                    ""
                };
                format!("XLSX · {k} {v}{notice}")
            })
            .collect::<Vec<_>>()
            .join("   ·   ")
    }

    fn csv(&self, l: Lang, fields: bool) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        if fields {
            w.write_record([
                "XLSM",
                "XLSX",
                l.t("Quelle", "Origine"),
                l.t("Eingabe", "Dato"),
                l.t("Typ", "Tipo"),
            ])?;
            for p in &self.positions {
                let kind = match &p.value {
                    Input::Number(_) => "number",
                    Input::Flag(_) => "boolean",
                    Input::Text(_) => "text",
                    Input::Blank => "blank",
                };
                w.write_record([
                    csv_text(&p.xlsm),
                    csv_text(p.xlsx.as_deref().unwrap_or_default()),
                    p.origin.label(l).to_string(),
                    csv_value(&Some(p.value.clone())),
                    kind.to_string(),
                ])?;
            }
        } else {
            w.write_record([
                "ID",
                "XLSM",
                l.t("Kennwert", "Risultato"),
                "KIONOV",
                l.t("Einheit", "Unità"),
                l.t("Fehler", "Errore"),
            ])?;
            for v in &self.readings {
                w.write_record([
                    csv_text(&v.id),
                    csv_text(&v.xlsm),
                    csv_text(v.label(l)),
                    csv_value(&v.calculated.value),
                    csv_text(v.unit),
                    csv_text(v.calculated.error.as_deref().unwrap_or_default()),
                ])?;
            }
        }
        let mut raw = vec![0xef, 0xbb, 0xbf];
        raw.extend(w.into_inner()?);
        Ok(raw)
    }
    pub(super) fn write(&self, out: &Path, l: Lang, companion: Option<&[u8]>) -> Result<()> {
        let files = [
            ("Eingaben.csv", self.csv(l, true)?),
            ("XLSX-Zellen.csv", self.inventory.csv(l)?),
            ("Kennwerte.csv", self.csv(l, false)?),
            (
                "Nachrechnung.pdf",
                crate::pdf::import::companion::render(self, l)?,
            ),
            ("Nachrechnung.json", serde_json::to_vec_pretty(self)?),
        ];
        new_directory(out, |dir| {
            for (name, content) in files {
                store::write(&dir.join(name), &content)?;
            }
            if let Some(raw) = companion {
                store::write(&dir.join(FILENAME), raw)?;
                ensure!(
                    store::file_hash(&dir.join(FILENAME))? == self.companion_sha256,
                    "SHA-256 · {FILENAME}"
                );
            }
            Ok(())
        })
    }
}
