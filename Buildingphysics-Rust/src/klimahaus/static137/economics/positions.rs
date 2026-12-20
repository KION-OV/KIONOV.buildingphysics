use super::*;

/// Descriptive selector for the numbered technical positions. Shared by both
/// price sheets, so operating costs can be entered independently of capital.
pub fn position(row: u32, l: Lang) -> String {
    if labour_only(row) {
        return l.t("Nur Arbeitslohn", "Solo manodopera").into();
    }
    let envelope = match row {
        7 => Some(("Wandaufbau", "Struttura parete")),
        8 => Some(("Wand außen", "Finitura esterna parete")),
        9 => Some(("Wanddämmung", "Isolamento parete")),
        10 => Some(("Wand innen", "Finitura interna parete")),
        12 => Some(("Türen", "Porte")),
        13 => Some(("Fenster", "Finestre")),
        14 => Some(("Sonnenschutz", "Schermature")),
        16 => Some(("Dachaufbau", "Struttura copertura")),
        17 => Some(("Dach außen", "Finitura esterna tetto")),
        18 => Some(("Dachdämmung", "Isolamento tetto")),
        19 => Some(("Dach innen", "Finitura interna tetto")),
        21 => Some(("Bodenaufbau", "Struttura pavimento")),
        22 => Some(("Bodendämmung", "Isolamento pavimento")),
        24 => Some(("Wärmebrücke passiv", "Ponte termico passivo")),
        25 => Some(("Wärmebrücke aktiv", "Ponte termico attivo")),
        27 => Some(("Kamin", "Camino")),
        28 => Some(("Technikraum", "Locale impianti")),
        29 => Some(("Abflüsse", "Scarichi")),
        30 => Some(("Schächte", "Cavedi")),
        31 => Some(("Brennstofflager", "Deposito combustibili")),
        32 => Some(("Weitere Technikräume", "Altri locali tecnici")),
        _ => None,
    };
    if let Some((a, b)) = envelope {
        return l.t(a, b).into();
    }
    let detail = match row {
        40..=43 | 86..=89 | 109..=112 => l.t("Übergabe", "Emissione"),
        63..=66 => l.t("Entnahme", "Erogazione"),
        44..=47 | 67..=70 | 90..=93 | 113..=116 | 128..=131 | 146..=149 => {
            l.t("Regelung", "Regolazione")
        }
        48..=51 | 71..=74 | 94..=97 | 117..=120 | 132..=135 | 150..=153 => {
            l.t("Verteilung", "Distribuzione")
        }
        52..=55 | 75..=78 | 98..=101 | 136..=139 => l.t("Speicher", "Accumulo"),
        56..=59 | 79..=82 | 102..=105 | 121..=124 | 140..=143 | 154..=157 => {
            l.t("Erzeugung", "Produzione")
        }
        60 | 83 | 106 | 125 | 158 => l.t("Anschluss", "Allacciamento"),
        _ => "–",
    };
    format!("{} · {detail}", label(group(row), l))
}
pub fn issue(code: &str, l: Lang) -> String {
    let (id, source) = code.split_once('-').unwrap_or((code, ""));
    let s = match id {
        "invest" if source.is_empty() => l.t("Investitionen fehlen", "Mancano gli investimenti"),
        "running" if source.is_empty() => {
            l.t("Betriebskosten fehlen", "Mancano i costi d’esercizio")
        }
        "invest" => l.t(
            "Investition prüfen. Beschreibung, Preis, Menge und Lebensdauer ergänzen.",
            "Verificare descrizione, prezzo, quantità e durata dell’investimento.",
        ),
        "excluded" => l.t(
            "Nur der Arbeitslohn zählt. Andere Kosten in eine reguläre Position verschieben.",
            "Conta solo la manodopera. Spostare gli altri costi in una voce ordinaria.",
        ),
        "running" => l.t(
            "Betriebskosten prüfen. Stunden und Stundensatz gemeinsam angeben.",
            "Verificare i costi d’esercizio. Indicare ore e tariffa oraria insieme.",
        ),
        "duration" => l.t(
            "Dauer der Förderung oder Vergütung angeben.",
            "Indicare la durata dell’incentivo o della tariffa.",
        ),
        "period" => l.t(
            "Betrachtungszeitraum prüfen.",
            "Verificare il periodo di calcolo.",
        ),
        "calendar" => l.t(
            "Der Ersatzkalender ist unvollständig.",
            "Il calendario delle sostituzioni è incompleto.",
        ),
        "area" => l.t("Nettogrundfläche fehlt.", "Manca la superficie netta."),
        _ => l.t(
            "Zins oder Preisentwicklung prüfen.",
            "Verificare tassi e variazioni dei prezzi.",
        ),
    };
    if source.is_empty() {
        s.into()
    } else {
        format!("{} {source} · {s}", l.t("Zeile", "Riga"))
    }
}
impl Balance {
    pub fn record_free(&self, row: u32) -> bool {
        (45..=54).contains(&row)
            && RECORD_COLS
                .into_iter()
                .all(|c| self.value(COST, &format!("{c}{row}")).is_none())
    }
    pub fn next_free(&self) -> Option<u32> {
        (45..=54).find(|r| self.record_free(*r))
    }
    /// Fill an unused result line only. Link checks then apply to the updated
    /// inputs exactly like a manually entered line.
    pub fn record(&self, cfg: &Settings, name: &str) -> Result<(u32, Settings)> {
        ensure!(self.complete(), "Kosten unvollständig / Costi incompleti");
        let row = self
            .next_free()
            .context("Keine freie Zeile / Nessuna riga libera")?;
        let mut next = cfg.clone();
        let label = name.trim();
        ensure!(!label.is_empty(), "Bezeichnung / Descrizione");
        let mut set = |col: char, v: Input| -> Result<()> {
            v.check()?;
            let key = format!("{COST}!{col}{row}");
            ensure!(
                next.fields
                    .get(&key)
                    .is_none_or(|v| matches!(v, Input::Blank)),
                "Zeile belegt / Riga occupata"
            );
            next.fields.insert(key, v);
            Ok(())
        };
        set('E', Input::from(label))?;
        for (from, to) in ('N'..='S').zip('G'..='L') {
            let v = self
                .value(COST, &format!("{from}45"))
                .context("Ergebnis fehlt / Risultato assente")?;
            set(to, v.clone())?;
        }
        Ok((row, next))
    }
}
