use super::*;
use std::fmt::Write as _;

pub(super) fn number(x: f64) -> String {
    let s = format!("{x:.10}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
pub(super) fn number_if(value: Option<f64>) -> String {
    value.map(number).unwrap_or_default()
}
/// Include empty input rows up to the end of the published paste range.
/// They clear the sample data when pasted into a fresh *working copy*.
pub(super) fn range(
    dir: &Path,
    file: &str,
    width: usize,
    height: usize,
    rows: Vec<Vec<String>>,
) -> Result<()> {
    ensure!(rows.len() <= height && !rows.is_empty(), "{file}");
    let mut buffer = String::new();
    for i in 0..height {
        if let Some(fields) = rows.get(i) {
            ensure!(fields.len() == width, "{file}");
            for v in fields {
                ensure!(
                    !v.contains(['\n', '\r', '\t', '\0']) && v == &csv_text(v),
                    "{file}"
                );
            }
            buffer.push_str(&fields.join("\t"));
        } else {
            buffer.push_str(&"\t".repeat(width - 1))
        }
        buffer.push_str("\r\n");
    }
    fs::write(dir.join(file), buffer)?;
    Ok(())
}

impl Aid {
    fn paste(&self, dir: &Path) -> Result<()> {
        if self.ready_levels() {
            let fixed = self.levels.len() > 5;
            let file = if fixed {
                "BGF-Festwerte-A2.tsv"
            } else {
                "BGF-A2.tsv"
            };
            let rows = self
                .levels
                .iter()
                .map(|f| {
                    let mut row = vec![
                        f.name.clone().unwrap_or_default(),
                        number(f.gross_m2),
                        String::new(),
                        number_if(f.equivalent_height_m),
                        String::new(),
                    ];
                    if fixed {
                        row.push(number(f.volume_m3))
                    }
                    row
                })
                .collect();
            range(dir, file, if fixed { 6 } else { 5 }, 17, rows)?;
        }
        if self.ready_vertical() {
            let rows = self
                .vertical
                .iter()
                .map(|r| {
                    vec![
                        self.level(r.floor)
                            .and_then(|v| v.name.clone())
                            .unwrap_or_default(),
                        self.layer(r.layer.unwrap()).menu.clone(),
                        r.category.unwrap().into(),
                        number(r.gross_m2),
                    ]
                })
                .collect();
            range(dir, "Vertikal-A2.tsv", 4, 299, rows)?;
        }
        if self.ready_horizontal() {
            let rows = self
                .horizontal
                .iter()
                .map(|r| {
                    vec![
                        self.layer(r.layer.unwrap()).menu.clone(),
                        r.category.unwrap().into(),
                        number_if(r.projected_m2),
                        number(r.slope_deg),
                    ]
                })
                .collect();
            range(dir, "Horizontal-A2.tsv", 4, 299, rows)?;
        }
        Ok(())
    }
    fn lists(&self, dir: &Path) -> Result<()> {
        let l = self.language;
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            l.t("Nr.", "N."),
            "DXF",
            "XLSM",
            l.t("Aufbau", "Stratigrafia"),
            l.t("ProCasaClima-Typ", "Tipo ProCasaClima"),
            l.t("Randbedingung", "Condizione"),
        ])?;
        for layer in &self.layers {
            csv.write_record([
                format!("{:02}", layer.number),
                layer.dxf.clone(),
                layer.menu.clone(),
                csv_text(layer.material.as_deref().unwrap_or("")),
                layer.code.map(|n| n.to_string()).unwrap_or_default(),
                layer.description.unwrap_or_default().into(),
            ])?;
        }
        let write = |name: &str, csv: csv::Writer<Vec<u8>>| -> Result<()> {
            let mut data = b"\xef\xbb\xbf".to_vec();
            data.extend(csv.into_inner()?);
            fs::write(dir.join(name), data)?;
            Ok(())
        };
        write("Layer.csv", csv)?;
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            "ID",
            l.t("Geschoss", "Piano"),
            l.t("Bauteil", "Elemento"),
            l.t("Quelle", "Origine"),
            l.t("Zuordnung", "Riferimento"),
            "DXF",
            "XLSM",
            l.t("Zeile", "Riga"),
            l.t("Typ", "Tipo"),
            l.t("Projektion m²", "Proiezione m²"),
            l.t("Neigung °", "Inclinazione °"),
            l.t("Brutto m²", "Lorda m²"),
            l.t("Öffnungen m²", "Aperture m²"),
            l.t("Opak m²", "Opaca m²"),
            l.t("Rechenfläche gezeichnet", "Superficie calcolata disegnata"),
            l.t("Prüfkontur m²", "Contorno di verifica m²"),
            l.t("Treppenöffnung", "Foro scala"),
            l.t("Bereits abgezogen m²", "Già detratto m²"),
        ])?;
        for e in self.vertical.iter().chain(&self.horizontal) {
            let slot = e.layer.map(|n| self.layer(n));
            let transferred = if e.vertical {
                self.ready_vertical()
            } else {
                self.ready_horizontal()
            };
            csv.write_record([
                e.id.clone(),
                self.level(e.floor)
                    .and_then(|v| v.name.clone())
                    .unwrap_or_default(),
                csv_text(&e.surface),
                csv_text(&e.source),
                csv_text(&e.key),
                slot.map_or_else(|| "KH-CHECK".into(), |s| s.dxf.clone()),
                slot.map(|s| s.menu.clone()).unwrap_or_default(),
                if transferred {
                    e.row.to_string()
                } else {
                    String::new()
                },
                e.category.unwrap_or_default().into(),
                number_if(e.projected_m2),
                number(e.slope_deg),
                number(e.gross_m2),
                number(e.openings_m2),
                number((e.gross_m2 - e.openings_m2).max(0.)),
                if e.drawn {
                    l.t("Ja", "Sì")
                } else {
                    l.t("Nein", "No")
                }
                .into(),
                number_if(e.stair_check.as_ref().map(|s| s.reference_m2)),
                e.stair_check
                    .as_ref()
                    .map(|s| csv_text(&s.cut))
                    .unwrap_or_default(),
                number_if(e.stair_check.as_ref().map(|s| s.cut_m2)),
            ])?;
        }
        write("Zuordnung.csv", csv)?;
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record([
            "ID",
            l.t("Wandabschnitt", "Parete"),
            l.t("Quelle", "Origine"),
            l.t("Fläche m²", "Superficie m²"),
        ])?;
        for w in &self.apertures {
            csv.write_record([
                csv_text(&w.id),
                w.wall.clone(),
                csv_text(&w.source),
                number(w.area_m2),
            ])?;
        }
        write("Oeffnungen.csv", csv)
    }
    fn guide(&self) -> String {
        let l = self.language;
        let mut out = String::new();
        writeln!(
            out,
            "# {}\n",
            l.t("KlimaHaus-Zeichenhilfe", "Guida al disegno CasaClima")
        )
        .unwrap();
        let link=l.t("https://www.klimahaus.it/de/klimahaus-planungs-und-berechnungstools-dwg-xls--10-1223.html","https://www.agenziacasaclima.it/it/disegno-casaclima-con-i-nuovi-tool-di-calcolo-dwg-xls--10-1225.html");
        writeln!(
            out,
            "[{}]({link})  \nSHA-256 · ZIP · `{}`\n",
            l.t(
                "Zeichnungsbeispiel der Agentur 2026",
                "Esempio dell'Agenzia 2026"
            ),
            self.source_sha256
        )
        .unwrap();
        writeln!(out,"{}\n",l.t(
            "Arbeitsunterlage für die freiwillige Zeichenhilfe. Die DXF zeigt die einzelnen Flächen in Metern. Die Arbeitsblätter für den Antrag liegen im Einreichplan. Die TSV-Dateien gehören zur Zeichenhilfe und können nicht im ProCasaClima-Launcher importiert werden.",
            "Documento di lavoro per la guida al disegno facoltativa. Il DXF rappresenta le singole superfici in metri. Le tavole per la domanda si trovano nel piano di presentazione. I file TSV servono alla guida al disegno e non si importano nel launcher ProCasaClima."
        )).unwrap();
        writeln!(
            out,
            "## {}\n",
            l.t(
                "In einer neuen Arbeitskopie prüfen",
                "Verifica in una nuova copia di lavoro"
            )
        )
        .unwrap();
        writeln!(out,"{}\n",l.t(
            "Die zur Sprache passende XLSM aus dem verlinkten Paket kopieren. Für die drei Geometrieblätter jeweils die vollständige Tabelle einschließlich der Leerzeilen ab A2 als Werte einfügen. Tabulatoren trennen die Spalten. Das Komma ist das Dezimalzeichen. Die Leerzeilen entfernen die Beispielwerte. Vor der Weiterverwendung alle Summen und die Zuordnung prüfen und die Pivot-Tabellen aktualisieren.",
            "Copiare il file XLSM della lingua corretta dal pacchetto indicato. Per ciascuno dei tre fogli di geometria incollare come valori da A2 l’intera tabella, comprese le righe vuote. I campi sono separati da tabulazioni, il separatore decimale è la virgola. Le righe vuote eliminano i dati di esempio. Prima dell’uso verificare totali e corrispondenze e aggiornare le tabelle pivot."
        )).unwrap();
        for (name, file, available) in [
            (
                l.t("beheizte BGF", "superficie lorda riscaldata"),
                if self.levels.len() <= 5 {
                    "BGF-A2.tsv · A2–E18"
                } else {
                    "BGF-Festwerte-A2.tsv · A2–F18"
                },
                self.ready_levels(),
            ),
            (
                l.t("horizontale Flächen", "superfici orizzontali"),
                "Horizontal-A2.tsv · A2–D300",
                self.ready_horizontal(),
            ),
            (
                l.t("vertikale Flächen", "superfici verticali"),
                "Vertikal-A2.tsv · A2–D300",
                self.ready_vertical(),
            ),
        ] {
            writeln!(
                out,
                "- **{name}** · {}",
                if available {
                    file
                } else {
                    l.t(
                        "Eingaben prüfen. Keine Teildatei erzeugt.",
                        "Verificare i dati. Nessun file parziale generato.",
                    )
                }
            )
            .unwrap();
        }
        if self.levels.len() > 5 && self.ready_levels() {
            writeln!(out,"\n**{}**",l.t("Die Festwertdatei ersetzt in der Arbeitskopie die Formeln der Spalte F bis Zeile 18. Bei späteren Änderungen das Volumen neu ermitteln.","Il file dei valori fissi sostituisce le formule nella colonna F della copia fino alla riga 18. In caso di modifiche ricalcolare il volume.")).unwrap();
        }
        writeln!(out,"\n{}",l.t(
            "Die Höhe ist das Bruttovolumen geteilt durch die beheizte Bruttogeschossfläche. Bei unterschiedlicher Höhe gilt das Volumenblatt KH-03-V. Schrägdächer werden über Projektion und Winkel erfasst. Wandflächen sind brutto. Fenster und Türen sind separat zugeordnet. Layernummer und ProCasaClima-Typ sind verschiedene Angaben. Die DXF-Datei ersetzt keine Prüfung des Einreichplans.",
            "L’altezza è il rapporto tra volume lordo e superficie lorda riscaldata. In caso di altezza variabile consultare KH-03-V. I tetti a falda sono indicati con proiezione e inclinazione. Le superfici delle pareti sono lorde. Finestre e porte sono associate separatamente. Il numero del layer e il tipo ProCasaClima sono distinti. Il DXF non sostituisce la verifica delle tavole da presentare."
        )).unwrap();
        writeln!(
            out,
            "\n## {}\n",
            l.t("Kontrollwerte", "Valori di controllo")
        )
        .unwrap();
        for f in &self.levels {
            writeln!(
                out,
                "- {} · {} {} m² · {} {} m² · {} {} m³",
                f.name.as_deref().unwrap_or("?"),
                l.t("BGF", "SLR"),
                number(f.gross_m2),
                l.t("NGF", "SNR"),
                number(f.net_m2),
                l.t("BV", "VL"),
                number(f.volume_m3)
            )
            .unwrap();
        }
        for (name, v) in [
            (l.t("Wände brutto", "Pareti lorde"), &self.vertical),
            (l.t("Decken und Dächer", "Solai e tetti"), &self.horizontal),
        ] {
            writeln!(
                out,
                "- {name} · {} m²",
                number(v.iter().map(|r| r.gross_m2).sum())
            )
            .unwrap();
        }
        if let Some(r) = &self.radon {
            r.describe(&mut out, l);
        }
        if let Some(d) = &self.daylight {
            d.describe(&mut out, l);
        }
        if let Some(v) = &self.ventilation {
            v.describe(&mut out, l);
        }
        if !self.warnings.is_empty() {
            writeln!(
                out,
                "\n## {}\n",
                l.t("Offene Punkte", "Punti da verificare")
            )
            .unwrap();
            for w in &self.warnings {
                writeln!(out, "- {w}").unwrap();
            }
        }
        out
    }
    pub(crate) fn write(&self, dir: &Path) -> Result<()> {
        fs::create_dir(dir)?;
        self.paste(dir)?;
        self.lists(dir)?;
        if let Some(r) = &self.radon {
            r.write(dir, self.language)?;
        }
        if let Some(d) = &self.daylight {
            d.write(dir, self.language)?;
        }
        if let Some(v) = &self.ventilation {
            v.write(dir, self.language)?;
        }
        dxf::combined(&self.pages, dir, self.language)?;
        let mut pages = Vec::new();
        for p in &self.pages {
            p.drawing(dir, self.language)?;
            pages.push(serde_json::json!({"code":p.code,"title":p.title,"floor":p.floor,"vertical":p.vertical,"paths":p.traces}));
        }
        let mut data = serde_json::to_value(self)?;
        data["pages"] = pages.into();
        fs::write(
            dir.join("Zeichenhilfe.json"),
            serde_json::to_vec_pretty(&data)?,
        )?;
        fs::write(dir.join("Hinweise.md"), self.guide())?;
        Ok(())
    }
}
