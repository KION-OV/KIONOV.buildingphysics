//! Personal detail pictures, per the optional WB.xlsm companion guide, page 4.
//! A slot selects a filename, never a catalogue assessment or a thermal credit.
use super::*;

pub(crate) const GUIDE: &str = "https://www.klimahaus.it/de/vorlage-excel-zu-den-details-des-klimahaus-katalogs-beispiele-gaengiger-bauteilanschluesse--10-1193.html";

/// Order in the selector; the file number for 1B starts at 014.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot(pub(crate) &'static str, u8);
pub(crate) const SLOTS: [Slot; 16] = [
    Slot("1A", 1),
    Slot("1B", 14),
    Slot("1C", 15),
    Slot("1D", 16),
    Slot("2", 2),
    Slot("3", 3),
    Slot("4", 4),
    Slot("5", 5),
    Slot("6", 6),
    Slot("7", 7),
    Slot("8", 8),
    Slot("9", 9),
    Slot("10A", 10),
    Slot("10B", 11),
    Slot("10C", 12),
    Slot("10D", 13),
];

impl Slot {
    pub(crate) fn file(self) -> String {
        format!("Det._H_{:03}.jpg", self.1)
    }
}

pub(crate) fn suggest(d: &Section) -> Option<Slot> {
    let has = |name: &str| d.shapes.iter().any(|s| s.layer == name);
    if has("KH-OPEN") {
        return None;
    }
    let slot = match d.kind {
        Kind::Sill | Kind::Jamb if has("KH-FRAME") && has("KH-WINDOW") => "2",
        Kind::Roof
            if d.shapes.iter().any(|s| {
                s.closed
                    && s.label.starts_with('B')
                    && s.points
                        .windows(2)
                        .any(|p| (p[1].y - p[0].y).abs() > 1e-6 && (p[1].x - p[0].x).abs() > 1e-6)
            }) =>
        {
            "5"
        }
        Kind::Ground if has("KH-SOIL") => "9",
        // Basement level, roller shutter, slab projection and threshold
        // conditions cannot be inferred just from the junction type.
        _ => return None,
    };
    SLOTS.iter().copied().find(|q| q.0 == slot)
}

#[derive(Clone, Copy, Default)]
pub(crate) enum Choice {
    #[default]
    Suggest,
    Named(Option<Slot>),
}
impl Choice {
    pub(crate) fn slot(self, d: &Section) -> Option<Slot> {
        match self {
            Self::Suggest => suggest(d),
            Self::Named(q) => q,
        }
    }
    pub(crate) fn filename(self, d: &Section) -> String {
        self.slot(d)
            .map(Slot::file)
            .unwrap_or_else(|| format!("{}.jpg", d.code))
    }
    pub(crate) fn status(self, d: &Section, l: Lang) -> &'static str {
        match self.slot(d) {
            None => l.t("Ohne Zuordnung", "Senza associazione"),
            Some(_) if matches!(self, Self::Suggest) => {
                l.t("Vorschlag prüfen", "Verificare proposta")
            }
            Some(_) => l.t("Manuell gewählt", "Scelta manuale"),
        }
    }
}

fn table(
    root: &Path,
    s: &Schedule,
    sample: bool,
    one: Option<(usize, Choice)>,
    l: Lang,
) -> Result<()> {
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    list.write_record([
        l.t("Detail", "Dettaglio"),
        l.t("Typ", "Tipo"),
        "WB.xlsm",
        l.t("Zuordnung", "Associazione"),
        l.t("Datei", "File"),
        "SHA256",
        l.t("Positionen", "Posizioni"),
        "m",
        l.t("Bauteile", "Elementi"),
        "Variante",
        l.t("Revision", "Revisione"),
        l.t("Modell", "Modello"),
        l.t("Stand", "Stato"),
        l.t("Quelle", "Fonte"),
    ])?;
    for (i, d) in s.details.iter().enumerate() {
        if one.is_some_and(|(idx, _)| idx != i) {
            continue;
        }
        let pick = one.map(|(_, v)| v).unwrap_or_default();
        let slot = pick.slot(d);
        let mut path = String::new();
        let mut sha = String::new();
        let status = if d.shapes.is_empty() {
            l.t("Keine Geometrie", "Geometria mancante")
        } else {
            let picture = crate::pdf::plans::detail_jpeg(s, d, sample, l)?;
            let filename = pick.filename(d);
            // Section codes are generated internally. Never use titles, layer
            // names or project labels as filesystem paths.
            ensure!(
                d.code.starts_with("KH-")
                    && d.code[3..].bytes().all(|c| c.is_ascii_digit() || c == b'-'),
                "ID"
            );
            path = if one.is_some() {
                filename
            } else {
                fs::create_dir(root.join(&d.code))?;
                format!("{}/{filename}", d.code)
            };
            sha = store::hash(&picture);
            fs::write(root.join(&path), picture)?;
            pick.status(d, l)
        };
        let ids = s
            .lines
            .iter()
            .filter(|v| v.detail == d.code)
            .map(|v| v.id.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        let record: [&str; 14] = [
            &d.code,
            &d.name,
            slot.map_or("", |x| x.0),
            status,
            &path,
            &sha,
            &ids,
            &l.num(d.length, 6),
            &d.parts.join(" | "),
            &s.variant,
            &s.revision,
            &s.model,
            if sample || d.example {
                l.t("Beispiel", "Esempio")
            } else {
                l.t("Entwurf", "Bozza")
            },
            GUIDE,
        ];
        list.write_record(record.map(super::super::csv_text))?;
    }
    let mut raw = vec![0xef, 0xbb, 0xbf];
    raw.extend(list.into_inner()?);
    fs::write(root.join("WB-Liste.csv"), raw)?;
    Ok(())
}

pub(crate) fn export(s: &Study, dir: &Path, l: Lang) -> Result<()> {
    s.linked_ok()?;
    super::super::new_directory(dir, |tmp| {
        for (index, c) in s.project.cases.iter().enumerate() {
            let inv = super::super::derive(&s.project, c)?;
            let schedule = derive(s, index, &inv, l);
            let root = tmp.join(format!("V{:02}", index + 1));
            fs::create_dir(&root)?;
            table(&root, &schedule, s.project.sample, None, l)?;
        }
        Ok(())
    })
}

pub(crate) fn variant(dir: &Path, s: &Schedule, sample: bool, l: Lang) -> Result<()> {
    super::super::new_directory(dir, |tmp| table(tmp, s, sample, None, l))
}

pub(crate) fn selected(
    dir: &Path,
    s: &Schedule,
    sample: bool,
    i: usize,
    pick: Choice,
    l: Lang,
) -> Result<()> {
    ensure!(
        s.details.get(i).is_some_and(|q| !q.shapes.is_empty()),
        "Schnitt / Sezione"
    );
    super::super::new_directory(dir, |tmp| table(tmp, s, sample, Some((i, pick)), l))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn personal_names_follow_page_four_of_the_agency_guide() {
        let list: Vec<serde_json::Value> = serde_json::from_slice(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/KlimaHaus-Quellen.json"
        )))
        .unwrap();
        let item = list.iter().find(|r| r["id"] == "1193").unwrap();
        assert_eq!(item["link"], GUIDE);
        assert_eq!(
            item["files"][0]["sha256"],
            "350d31faea430671b4edad222f88b25e1f1aae0bcd8edda1534548ca7fda70e8"
        );
        let positions = [
            "1A", "2", "3", "4", "5", "6", "7", "8", "9", "10A", "10B", "10C", "10D", "1B", "1C",
            "1D",
        ];
        for (i, p) in positions.into_iter().enumerate() {
            let slot = SLOTS.iter().find(|x| x.0 == p).unwrap();
            assert_eq!(slot.file(), format!("Det._H_{:03}.jpg", i + 1));
        }
    }

    #[test]
    fn manual_slots_never_edit_the_junction_or_overwrite_a_working_directory() -> Result<()> {
        let study = Study::sample();
        let i = study.selected;
        let inv = crate::klimahaus::derive(&study.project, &study.project.cases[i])?;
        let mut schedule = derive(&study, i, &inv, Lang::De);
        let ix = schedule
            .details
            .iter()
            .position(|q| !q.shapes.is_empty())
            .context("Detail")?;
        schedule.variant = " =1+2".into();
        schedule.revision = "@A".into();
        let before = store::fingerprint(&schedule);
        let tmp = std::env::temp_dir().join(format!("wb-{}", store::unique()));
        let search = Choice::Named(Some(SLOTS[1]));
        selected(&tmp, &schedule, true, ix, search, Lang::De)?;
        let bytes = fs::read(tmp.join("Det._H_014.jpg"))?;
        let img =
            image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)?.into_rgb8();
        assert_eq!(img.dimensions(), (2200, 1600));
        assert!(img.rows().flatten().any(|c| c[0] < 70 && c[1] < 70));
        let table = fs::read_to_string(tmp.join("WB-Liste.csv"))?;
        assert!(table.contains(";1B;Manuell gewählt;Det._H_014.jpg;"));
        assert!(table.contains(&store::hash(&bytes)));
        assert!(table.contains(";' =1+2;'@A;"));
        assert!(selected(&tmp, &schedule, true, ix, Choice::Suggest, Lang::It).is_err());
        assert_eq!(fs::read(tmp.join("Det._H_014.jpg"))?, bytes);
        assert_eq!(before, store::fingerprint(&schedule));
        fs::remove_file(tmp.join("Det._H_014.jpg"))?;
        fs::remove_file(tmp.join("WB-Liste.csv"))?;
        fs::remove_dir(tmp)?;
        Ok(())
    }
}
