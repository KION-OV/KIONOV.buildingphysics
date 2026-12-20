//! Paste addresses of the optional 2026 Nature helper. Blank declarations
//! are deliberately blank, never the default answers from the example.
use super::*;
use static137::review::{self, radon::kit::Sheet};
use std::fmt::Write as _;

pub(super) fn take(p: &Project, c: &Case, cfg: &Settings, l: Lang) -> Option<Sheet> {
    if !nature_input(cfg) && cfg.audit.radon.empty() {
        return None;
    }
    let c = static137::adjacent::thermal(c, cfg);
    Sheet::new(
        &p.site.city,
        review::radon::at_ground(&c.model),
        &cfg.audit.radon,
        l,
    )
}

impl Sheet {
    pub(super) fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        if self.blocked.is_none() {
            files::range(dir, "Radon-D3.tsv", 1, 1, vec![vec![self.key.clone()]])?;
            files::range(
                dir,
                "Radon-D5.tsv",
                1,
                5,
                self.inputs(l).into_iter().map(|q| vec![q]).collect(),
            )?;
        }
        Ok(())
    }
    pub(super) fn describe(&self, out: &mut String, l: Lang) {
        writeln!(
            out,
            "\n## Nature · Radon\n\n{} · {} · {}\n",
            self.code, self.district, self.zone
        )
        .unwrap();
        writeln!(out,"{}\n",l.t(
            "D4 enthält einen Listenwert für die Zeichenhilfe. Für die Vorprüfung gilt die Landesliste. Ein Messwert am Gebäude ist gesondert nachzuweisen.",
            "D4 contiene un valore dell’elenco della guida. La verifica preliminare usa la classificazione provinciale. Una misura nell’edificio richiede documentazione separata."
        )).unwrap();
        writeln!(out, "- D4 · DE {} Bq/m³ · IT {} Bq/m³", self.de, self.it).unwrap();
        if let Some(q) = self.notice {
            writeln!(out, "- **{q}**").unwrap();
        }
        if let Some(q) = self.provincial {
            writeln!(
                out,
                "- {} · {}",
                l.t(
                    "Tabelle 8 vor Prüfung möglicher Ausnahmen",
                    "Tabella 8 prima della verifica di possibili deroghe"
                ),
                q.label(l)
            )
            .unwrap();
        }
        if let Some(q) = self.worksheet {
            writeln!(
                out,
                "- {} D{} · {}",
                l.t("Ergebnis der Zeichenhilfe", "Risultato della guida"),
                self.official_row,
                q.label(l)
            )
            .unwrap();
        }
        if self.contact.is_some_and(|contact| contact != self.inferred) {
            writeln!(out,"- {}",l.t("Die Angabe zum Erdkontakt weicht vom Modell ab. Zuordnung prüfen.","Il contatto col terreno dichiarato diverge dal modello. Verificare l’attribuzione.")).unwrap();
        }
        if let Some(q) = self.blocked {
            writeln!(
                out,
                "\n**{}** {q}",
                l.t(
                    "Keine Werte zum Einfügen für Radon.",
                    "Nessun dato da incollare per il radon."
                )
            )
            .unwrap();
        } else {
            writeln!(out,"\n{}\n",l.t(
                "Im Blatt Nature-Radon zuerst die Beispieleingaben D3 und D5 bis D9 leeren. Radon-D3.tsv als Wert in D3 und Radon-D5.tsv in D5 bis D9 einfügen. D4 und die Ergebnisformel in D13 erhalten. Leere Angaben zur Lüftung bei sichtbaren Fragen prüfen.",
                "Nel foglio Nature-Radon svuotare prima i dati di esempio in D3 e da D5 a D9. Incollare Radon-D3.tsv come valore in D3 e Radon-D5.tsv da D5 a D9. Conservare le formule in D4 e D12. Verificare i dati di ventilazione mancanti per le domande visibili."
            )).unwrap();
            writeln!(out, "- D3 · `{}`", self.key).unwrap();
            for (i, v) in self.inputs(l).iter().enumerate() {
                writeln!(out, "- D{} · {}", i + 5, if v.is_empty() { "–" } else { v }).unwrap();
            }
        }
        for (k, label) in [
            (
                l.t("620261", "620262"),
                l.t("Radonkarte Südtirol", "Mappa radon Alto Adige"),
            ),
            (
                l.t("1367", "1369"),
                l.t(
                    "Richtlinie Nature 2026 · Abschnitt 5",
                    "Direttiva Nature 2026 · punto 5",
                ),
            ),
            ("1223", l.t("Zeichenhilfe DE", "Guida DE")),
            ("1225", l.t("Zeichenhilfe IT", "Guida IT")),
        ] {
            if let Some(url) = review::source_url(k) {
                writeln!(out, "- [{label}]({url})").unwrap();
            }
        }
    }
}
