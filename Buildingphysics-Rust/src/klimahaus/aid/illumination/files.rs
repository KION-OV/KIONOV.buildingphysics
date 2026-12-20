//! Transfer just the input cells. A/B/C are merged vertically in groups of six.
//! P:R are a saved pivot. They may describe the sample until refreshed.
use super::super::files::{number, number_if, range};
use super::*;
use std::fmt::Write as _;

fn opt<T: ToString>(q: Option<T>) -> String {
    q.map(|x| x.to_string()).unwrap_or_default()
}

impl Daylight {
    pub(in crate::klimahaus::aid) fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        if self.rooms.is_empty() {
            return Ok(());
        }
        let mut list = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        list.write_record([
            l.t("Wohnung A", "Unità A"),
            l.t("Raum", "Locale"),
            "ID",
            l.t("Raumzeile", "Riga locale"),
            "B · m²",
            l.t("Auswahl C", "Scelta C"),
            l.t("Fensterzeile", "Riga finestra"),
            "D",
            l.t("Plan", "Disegno"),
            "E · m",
            "F · m",
            "G",
            "H · cm",
            "J · m²",
            l.t("DoP / Beleg", "DoP / Fonte"),
            "M · m²",
            "N · m²",
            l.t("Summe Glas m²", "Somma vetro m²"),
            l.t("Differenz m²", "Scarto m²"),
        ])?;
        let mut geometry = vec![];
        let mut glass = vec![];
        for room in &self.rooms {
            for offset in 0..room.panes.len().max(1) {
                let mut r = vec![
                    opt(room.unit),
                    csv_text(&room.name),
                    format!("R{}", room.index),
                    room.row.to_string(),
                    number(room.area_m2),
                    room.key.into(),
                ];
                if let Some(pane) = room.panes.get(offset) {
                    let row = vec![
                        opt(pane.number),
                        number_if(pane.width_m),
                        number_if(pane.height_m),
                        opt(pane.leaves),
                        number_if(pane.frame_cm),
                    ];
                    r.extend([
                        pane.row.to_string(),
                        row[0].clone(),
                        csv_text(&pane.aperture),
                    ]);
                    r.extend_from_slice(&row[1..]);
                    r.extend([number_if(pane.declared_m2), csv_text(&pane.source)]);
                    if self.ready() {
                        geometry.resize(pane.row - 2, vec![String::new(); 5]);
                        glass.resize(pane.row - 2, vec![String::new()]);
                        geometry.push(row);
                        glass.push(vec![number_if(pane.declared_m2)]);
                    }
                } else {
                    r.resize(15, String::new());
                }
                r.extend([
                    number(room.required_m2),
                    number_if(room.panes.get(offset).and_then(|v| v.applied_m2)),
                    number_if(room.glass_m2),
                    number_if(room.glass_m2.map(|x| x - room.required_m2)),
                ]);
                list.write_record(&r)?;
            }
        }
        let mut buf = b"\xef\xbb\xbf".to_vec();
        buf.extend(list.into_inner()?);
        fs::write(dir.join("Tageslicht.csv"), buf)?;
        if self.ready() {
            range(dir, "Tageslicht-D2.tsv", 5, 360, geometry)?;
            range(dir, "Tageslicht-J2.tsv", 1, 360, glass)?;
        }
        Ok(())
    }

    pub(in crate::klimahaus::aid) fn describe(&self, out: &mut String, l: Lang) {
        writeln!(
            out,
            "\n## Nature · {}\n",
            l.t("Tageslicht", "Luce naturale")
        )
        .unwrap();
        if self.skipped > 0 {
            writeln!(out,"{} · {}\n",self.skipped,l.t(
            "Arbeitsplätze oder Gästezimmer separat nach Abschnitt 6.1 prüfen.",
            "Verificare separatamente le postazioni di lavoro o le camere per ospiti secondo il punto 6.1.")).unwrap();
        }
        if self.rooms.is_empty() {
            return;
        }
        if self.manual_from_row.is_some() {
            writeln!(out,"Die Auswahlliste zur Raumnutzung endet bei C307. Ab Zeile 308 den genauen Wert aus Spalte C der folgenden Tabelle einsetzen.\n").unwrap();
        }
        if !self.alternate_numbers.is_empty() {
            writeln!(out,"{}\n",l.t(
           "Abweichende Fensternummern für die Auswahlliste. Die Kennung im Plan bleibt erhalten.",
           "Numeri alternativi per l’elenco, che non contiene il numero 250. Gli identificativi in pianta rimangono invariati.")).unwrap();
            for (code, v) in &self.alternate_numbers {
                writeln!(out, "- {code} → D = {v}").unwrap();
            }
            writeln!(out).unwrap();
        }
        if self.single_from_use {
            writeln!(out,"{}\n",l.t(
            "Wohnung 1 folgt aus I6 = 2 für ein Einfamilienhaus oder eine einzelne Wohneinheit. Zuordnung im Plan prüfen.",
            "L’unità 1 deriva da I6 = 2 per casa unifamiliare o singola unità abitativa. Verificare sulla tavola.")).unwrap();
        }
        writeln!(out,"{}\n",l.t(
        "Tageslicht.csv ordnet jedem Fenster und jeder Gaube die Zeile im Blatt Nature-Natürliche Belichtung zu. Die Tabelle vergleicht allein die Glasfläche mit der Nettofläche. Die übrigen Nachweiswege nach Abschnitt 6.1 stehen in der Jahresrechnung.",
        "Tageslicht.csv abbina finestre e abbaini alle righe del foglio Nature-illuminazione naturale. Il confronto riguarda solo il rapporto fra vetro e superficie netta. Le altre verifiche del punto 6.1 si trovano nel calcolo annuale.")).unwrap();
        if !self.ready() {
            writeln!(out,"{}\n",l.t(
            "Die Zuordnung ist vorläufig. Zuerst die offenen Punkte zur Belichtung klären. Es gibt keine Einfügedateien.",
            "Abbinamento provvisorio. Chiarire i punti aperti sulla luce naturale prima di incollare i dati. File da incollare non disponibili.")).unwrap();
            return;
        }
        writeln!(out,"{}\n",l.t(
        "In einer Arbeitskopie die Beispielwerte in A–H und J ab Zeile 2 bis 361 leeren. Die verbundenen Felder A, B und C einzeln gemäß Tabelle befüllen. Die Auswahl in C genau übernehmen.",
        "In una copia di lavoro svuotare i dati di esempio da A a H e in J, righe 2–361. Compilare singolarmente le celle unite A, B e C come da tabella. Usare la voce esatta in C.")).unwrap();
        writeln!(out,"| {} | A | B · m² | C | M · m² | Σ N · m² | Δ m² |\n| --- | ---: | ---: | --- | ---: | ---: | ---: |",l.t("Zeile","Riga")).unwrap();
        for r in &self.rooms {
            writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} |",
                r.row,
                opt(r.unit),
                number(r.area_m2),
                r.key,
                number(r.required_m2),
                number_if(r.glass_m2),
                number_if(r.glass_m2.map(|v| v - r.required_m2))
            )
            .unwrap();
        }
        writeln!(out,"\n{}\n",l.t(
        "Tageslicht-D2.tsv ab D2 und Tageslicht-J2.tsv ab J2 als Werte einfügen. Jede Datei hat 360 Zeilen einschließlich der Leerzeilen. Die Formeln in L–N erhalten. Bei leeren J-Feldern werden die Fenstermaße verwendet. Abschließend die Pivot-Tabelle P–R aktualisieren und die Summen je Wohnung mit dieser Tabelle abgleichen.",
        "Incollare solo i valori di Tageslicht-D2.tsv da D2 e di Tageslicht-J2.tsv da J2. Ogni file ha 360 righe, comprese quelle vuote. Mantenere le formule in L–N. Se J è vuota il foglio usa le misure della finestra. Aggiornare la tabella pivot P–R e confrontare le somme per unità con questa tabella.")).unwrap();
    }
}
