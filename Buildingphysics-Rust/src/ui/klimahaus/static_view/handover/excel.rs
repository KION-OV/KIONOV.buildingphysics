//! Excel runs in its own process. Show only completed work reported by
//! the bridge. A lengthy calculation is never estimated from elapsed time.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Empty,
    Fill,
    Compare,
    Export,
}
impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Self::Empty => "LeerPruefen",
            Self::Fill => "Eintragen",
            Self::Compare => "Pruefen",
            Self::Export => "Export",
        }
    }
    pub fn initial(self) -> bool {
        matches!(self, Self::Empty | Self::Fill)
    }
    pub fn success(self, l: Lang, n: usize) -> String {
        match self {
            Self::Empty=>l.t("Mappe ist leer und bereit für die Übernahme.","Progetto vuoto e pronto per il trasferimento.").to_owned(),
            Self::Fill=>format!("{} · {n}   /   {}",l.t("Geprüfte Eingaben","Dati verificati"),l.t("In Excel kontrollieren und speichern.","Controllare e salvare in Excel.")),
            Self::Compare=>l.t("Gespeicherte Eingaben und Ergebnisse stimmen mit der geöffneten Mappe überein.","Dati e risultati salvati corrispondono alla cartella aperta.").to_owned(),
            Self::Export=>l.t("Export in Excel angefordert. Dort den Ordner benennen und die Bestätigung abwarten. Die Datei mit der Endung _EXPORT.xlsx hier prüfen.","Esportazione richiesta in Excel. Assegnare un nome alla cartella e attendere la conferma. Verificare qui il file che termina in _EXPORT.xlsx.").to_owned()
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Step {
    #[default]
    Prepare,
    Open,
    Sheets,
    Check,
    Fill,
    Calculate,
    Verify,
    Results,
    Dialog,
    Notice,
    Import,
    Rollback,
}
#[derive(Clone, Copy, Default, Debug)]
struct State {
    step: Step,
    done: usize,
    total: usize,
}
impl State {
    fn parse(line: &[u8]) -> Option<Self> {
        let mut words = std::str::from_utf8(line).ok()?.split_ascii_whitespace();
        if words.next()? != "KH-STATUS" {
            return None;
        }
        let step = match words.next()? {
            "open" => Step::Open,
            "sheets" => Step::Sheets,
            "check" => Step::Check,
            "fill" => Step::Fill,
            "calculate" => Step::Calculate,
            "verify" => Step::Verify,
            "results" => Step::Results,
            "dialog" => Step::Dialog,
            "notice" => Step::Notice,
            "import" => Step::Import,
            "rollback" => Step::Rollback,
            _ => return None,
        };
        let done = words.next()?.parse::<usize>().ok()?;
        let total = words.next()?.parse::<usize>().ok()?;
        if total > 1_000_000 || done > total || words.next().is_some() {
            return None;
        }
        Some(Self { step, done, total })
    }
    fn label(self, l: Lang) -> &'static str {
        match self.step {
            Step::Prepare => l.t(
                "Projekt und Variante werden geprüft",
                "Verifica del progetto e della variante",
            ),
            Step::Open => l.t(
                "Geöffnete Excel-Mappe wird geprüft",
                "Verifica della cartella aperta in Excel",
            ),
            Step::Sheets => l.t(
                "Arbeitsblätter werden geprüft",
                "Verifica dei fogli di lavoro",
            ),
            Step::Check => l.t(
                "Eingabefelder werden geprüft",
                "Verifica dei campi di input",
            ),
            Step::Fill => l.t("Eingaben werden übertragen", "Trasferimento dei dati"),
            Step::Calculate => l.t(
                "Excel berechnet das Projekt",
                "Calcolo del progetto in Excel",
            ),
            Step::Verify => l.t("Eingaben werden zurückgelesen", "Rilettura dei dati"),
            Step::Results => l.t("Ergebnisse werden verglichen", "Confronto dei risultati"),
            Step::Notice => l.t("Meldung in Excel prüfen", "Verificare il messaggio in Excel"),
            Step::Dialog => l.t(
                "Export in Excel abschließen",
                "Completare l’esportazione in Excel",
            ),
            Step::Import => l.t(
                "In Excel die geprüfte XLSX wählen",
                "Selezionare in Excel il file XLSX verificato",
            ),
            Step::Rollback => l.t(
                "Eingaben werden zurückgesetzt",
                "Ripristino dei dati iniziali",
            ),
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Progress(Arc<Mutex<State>>);
impl Progress {
    pub fn show(&self, ui: &mut Ui, l: Lang, variant: &str) {
        let q = self.0.lock().map(|g| *g).unwrap_or_default();
        let pane = ScrollArea::vertical().id_salt("kh-excel-transfer");
        pane.show(ui,|ui|{
            ui.add_space(12.);
            tag(ui,&format!("ProCasaClima 1.3.7    /    {variant}"));
            heading(ui,q.label(l));
            if q.total>0{
                let n=if q.step==Step::Sheets {l.t("Blätter","Fogli")}else{l.t("Felder","Campi")};
                pair(ui,n,format!("{} / {}",q.done,q.total));
                ui.add_space(8.);
                ui.add(egui::ProgressBar::new(q.done as f32/q.total as f32).fill(PET).desired_height(8.));
            }
            ui.add_space(12.);
            let tip=match q.step{
                Step::Notice=>l.t("Bitte die Meldung in Excel lesen. Die Übertragung wartet, bis das Dialogfenster geschlossen ist.","Leggere il messaggio in Excel. Il trasferimento attende la chiusura della finestra di dialogo."),
                Step::Import=>l.t("Im Fenster von ProCasaClima die angezeigte Datei wählen. Die Hinweise in Excel prüfen und die Mappe geöffnet lassen.","Nella finestra di ProCasaClima scegliere il file indicato. Controllare i messaggi in Excel e lasciare aperto il progetto."),
                Step::Dialog=>l.t("In Excel einen neuen Ordner ohne Dateiendung benennen. Die XLSX liegt anschließend darin.","In Excel indicare il nome di una nuova cartella senza estensione. Il file XLSX verrà salvato al suo interno."),
                Step::Fill|Step::Calculate=>l.t("Excel und die Bearbeitungsleiste sichtbar lassen. Während der Übertragung keine Zellen bearbeiten. Erst nach der Prüfung speichern.",
                    "Lasciare visibili Excel e la barra della formula. Durante il trasferimento non modificare celle. Salvare solo dopo la verifica."),
                _=>l.t("Die Mappe in Excel geöffnet lassen und während der Prüfung nicht bearbeiten.",
                        "Lasciare aperta la cartella in Excel senza modificarla durante la verifica.")
            };
            note(ui,tip,matches!(q.step, Step::Rollback | Step::Notice));
        });
    }
    pub fn run(&self, cmd: &mut Command, dir: &std::path::Path) -> anyhow::Result<()> {
        let log = dir.join("Excel.log");
        let mut file = std::fs::File::create_new(&log)?;
        let mut child = cmd
            .arg("-Fortschritt")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(file.try_clone()?))
            .spawn()?;
        let mut reader = BufReader::new(child.stdout.take().context("ProCasaClima")?);
        let mut raw = Vec::new();
        let mut out = Vec::new();
        while reader.read_until(b'\n', &mut raw)? > 0 {
            if let Some(q) = State::parse(&raw) {
                if let Ok(mut state) = self.0.lock() {
                    *state = q;
                }
            } else if out.len() < 1024 * 1024 {
                out.extend_from_slice(&raw);
            }
            raw.clear();
        }
        let status = child.wait()?;
        file.write_all(&out)?;
        drop(file);
        if !status.success() {
            let bytes = store::read(&log, 4)?;
            let info = String::from_utf8_lossy(&bytes);
            anyhow::bail!(
                "{}   /   {}",
                info.lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("ProCasaClima"),
                log.display()
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_counts_only() {
        let q = State::parse(b"KH-STATUS fill 375 906\r\n").unwrap();
        assert_eq!((q.step, q.done, q.total), (Step::Fill, 375, 906));
        assert_eq!(State::parse(b"KH-STATUS notice 0 0").unwrap().step, Step::Notice);
        for line in [
            "",
            "KH-STATUS unknown 1 4",
            "KH-STATUS verify 3 2",
            "KH-STATUS fill 0 2 x",
            "KH-STATUS verify -1 2",
            "KH-STATUS results 0 9999999",
        ] {
            assert!(State::parse(line.as_bytes()).is_none());
        }
    }
}
