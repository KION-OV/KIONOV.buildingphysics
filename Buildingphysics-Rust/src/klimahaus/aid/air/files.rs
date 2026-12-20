use super::super::files::{number, number_if, range};
use super::*;
use std::fmt::Write as _;

impl Ventilation {
    pub(in crate::klimahaus::aid) fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        if self.units.is_empty() {
            return Ok(());
        }
        let mut list = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        list.write_record([
            l.t("Zeile", "Riga"),
            "A",
            l.t("Einheit", "Unità"),
            l.t("Räume", "Locali"),
            "B · m²",
            "C · m",
            "D · m³",
            l.t("Bedarf · m³/h", "Richiesta · m³/h"),
            l.t("Auslegung · m³/h", "Progetto · m³/h"),
            l.t("Anlagenzeile", "Riga impianto"),
            l.t("Modell", "Modello"),
            "G",
            l.t("Anteil · m³/h", "Quota · m³/h"),
            "qv,max",
            "qv,ref",
            l.t("Faktor", "Fattore"),
            l.t("Wirksam · m³/h", "Effettiva · m³/h"),
            l.t("Zeile Liste", "Riga elenco"),
            l.t("Tabelle H", "Tabella H"),
            l.t("Auswahl K", "Elenco K"),
            l.t("Messpunkt", "Punto di prova"),
            "SHA-256",
            l.t("Prüfen", "Verificare"),
        ])?;
        let mut units = vec![];
        let mut names = vec![];
        let mut qty = vec![];
        for u in &self.units {
            for offset in 0..u.devices.len().max(1) {
                let first = offset == 0;
                let id = u.id.to_string();
                let a = if first {
                    number(u.area_m2)
                } else {
                    String::new()
                };
                let h = if first {
                    number_if(u.height_m)
                } else {
                    String::new()
                };
                let mut row = vec![
                    (u.row + offset).to_string(),
                    id.clone(),
                    csv_text(&u.name),
                    u.zones
                        .iter()
                        .map(|n| format!("R{n}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                    a.clone(),
                    h.clone(),
                    if first {
                        number(u.volume_m3)
                    } else {
                        String::new()
                    },
                    if first {
                        number(u.required_m3h)
                    } else {
                        String::new()
                    },
                    if first {
                        number_if(u.design_m3h)
                    } else {
                        String::new()
                    },
                ];
                if let Some(d) = u.devices.get(offset) {
                    let count = d.quantity.map(|x| x.to_string()).unwrap_or_default();
                    row.extend([
                        d.number.to_string(),
                        csv_text(&d.title),
                        count.clone(),
                        number(d.allocation_m3h),
                        number_if(d.maximum),
                        number_if(d.reference),
                        number(d.factor),
                        number_if(d.effective),
                        d.lookup_row.map(|n| n.to_string()).unwrap_or_default(),
                        number_if(d.table),
                        number_if(d.listed),
                        csv_text(d.point.as_deref().unwrap_or_default()),
                        d.file.clone().unwrap_or_default(),
                        csv_text(&d.warnings.join(" · ")),
                    ]);
                    if self.ready() {
                        units.push(vec![id, a, h]);
                        names.push(vec![d.key.clone().context("E")?]);
                        qty.push(vec![count]);
                    }
                } else {
                    row.resize(23, String::new());
                }
                list.write_record(row)?;
            }
        }
        let mut bytes = b"\xef\xbb\xbf".to_vec();
        bytes.extend(list.into_inner()?);
        fs::write(dir.join("Lueftung.csv"), bytes)?;
        if self.ready() {
            range(dir, "Lueftung-A2.tsv", 3, 88, units)?;
            range(dir, "Lueftung-E2.tsv", 1, 88, names)?;
            range(dir, "Lueftung-G2.tsv", 1, 88, qty)?;
        }
        Ok(())
    }

    pub(in crate::klimahaus::aid) fn describe(&self, out: &mut String, l: Lang) {
        writeln!(out, "\n## Nature · {}\n", l.t("Lüftung", "Ventilazione")).unwrap();
        if let Some(note) = self.notice {
            writeln!(out, "{note}\n").unwrap();
        }
        if self.units.is_empty() {
            return;
        }
        writeln!(out,"{}\n",l.t(
           "Lueftung.csv dokumentiert die Gerätezeilen. Die Raumhöhe entspricht Nettovolumen geteilt durch Nettofläche. Je Einheit wird das Volumen nur einmal angesetzt. Der Auslegungsstrom kann vom Referenzstrom abweichen.",
           "Lueftung.csv documenta le righe impianto. L’altezza media è il volume netto diviso per la superficie netta. Il volume si conta una sola volta per unità. La portata di progetto può differire dalla portata di riferimento.")).unwrap();
        for u in &self.units {
            let value = |x: Option<f64>| x.map(number).unwrap_or_else(|| "–".into());
            writeln!(
                out,
                "- U{} · {} m³ · {} {} m³/h · {} {} m³/h · {} {} m³/h",
                u.id,
                number(u.volume_m3),
                l.t("Bedarf", "Richiesta"),
                number(u.required_m3h),
                l.t("Auslegung", "Progetto"),
                value(u.design_m3h),
                l.t("Referenz", "Riferimento"),
                value(u.reference_m3h)
            )
            .unwrap();
            if u.design_m3h.is_some_and(|q| q + 1e-8 < u.required_m3h) {
                writeln!(
                    out,
                    "  - {}",
                    l.t(
                        "Der Außenluftstrom erreicht 0,4 1/h nicht.",
                        "Il ricambio di aria esterna non raggiunge 0,4 vol/h."
                    )
                )
                .unwrap();
            }
            for d in &u.devices {
                for w in &d.warnings {
                    writeln!(
                        out,
                        "  - {} {} · {w}",
                        l.t("Gerätezeile", "Riga impianto"),
                        d.number
                    )
                    .unwrap();
                }
                if d.effective
                    .zip(d.design_m3h)
                    .is_some_and(|(v, q)| v + 1e-8 < q)
                {
                    writeln!(
                        out,
                        "  - {} {} · {}",
                        l.t("Gerätezeile", "Riga impianto"),
                        d.number,
                        l.t(
                            "Der wirksame Referenzluftstrom ist kleiner als die Auslegung.",
                            "La portata di riferimento effettiva è inferiore al progetto."
                        )
                    )
                    .unwrap();
                }
                if d.ratio.is_some_and(|x| x > 70. + 1e-8) {
                    writeln!(
                        out,
                        "  - {} {} · {} % · {}",
                        l.t("Gerätezeile", "Riga impianto"),
                        d.number,
                        value(d.ratio),
                        l.t(
                            "Grenze von 70 % überschritten.",
                            "Limite del 70 % superato."
                        )
                    )
                    .unwrap();
                }
            }
        }
        writeln!(out).unwrap();
        if !self.ready() {
            writeln!(
                out,
                "{}\n",
                l.t(
                    "Daten zur Lüftung vor der Übernahme abgleichen. Es gibt keine Einfügedateien.",
                    "Verificare i dati sulla ventilazione. File da incollare non disponibili."
                )
            )
            .unwrap();
            return;
        }
        writeln!(out,"{}\n",l.t(
            "Im Blatt Nature-Belüftung einer Arbeitskopie A–C, E und G in den Zeilen 2 bis 89 leeren. Lueftung-A2.tsv, Lueftung-E2.tsv und Lueftung-G2.tsv jeweils ab der gleichnamigen Zelle als Werte einfügen. D, F und I–K enthalten Formeln. Die Pivot-Tabelle M–O aktualisieren und die Summen pro Wohnung mit der Liste abgleichen.",
            "Nel foglio Nature-Ventilazione di una copia di lavoro svuotare A–C, E e G nelle righe 2–89. Incollare solo i valori di Lueftung-A2.tsv, Lueftung-E2.tsv e Lueftung-G2.tsv dalle celle indicate. D, F e I–K contengono formule. Aggiornare la tabella pivot M–O e confrontare le somme per unità con l’elenco.")).unwrap();
        writeln!(out,"{}",l.t(
            "Bei Geräten im Umschaltbetrieb ist die Halbierung im abgeglichenen Listenwert bereits enthalten. Stückzahl vollständig eintragen. Der Nachweis der Auslegung und der Wirksamkeit bleibt gesondert erforderlich.",
            "Per le macchine a flusso alternato il valore verificato dell’elenco comprende il dimezzamento. Indicare il numero totale di apparecchi. Restano da verificare progetto ed efficacia.")).unwrap();
    }
}
