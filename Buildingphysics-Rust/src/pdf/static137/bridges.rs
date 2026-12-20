//! Reconciliation of model line losses and the two sets of input rows.
use super::*;
use kh::review::joint::Posting;

pub(super) fn append(b: &mut Book, result: &kh::ResultSet, l: Lang) {
    let Some(s) = &result.review.joints else {
        return;
    };
    let Some(q) = &s.balance else {
        return;
    };
    b.page(l.t("Wärmebrückenbilanz", "Bilancio dei ponti termici"));
    let show = |v: Option<f64>| v.map(|n| l.num(n, 3)).unwrap_or_else(|| "–".into());
    b.sub(&format!(
        "{}    {} W/K",
        kh::ResultSet::bridge_label(l),
        show(result.bridge_conductance())
    ));
    for (row, value) in q
        .postings
        .iter()
        .filter_map(|p| p.corrected_ground(&result.review.ground))
    {
        b.para(
            &format!(
                "{}    {} W/K",
                Posting::corrected_label(row, l),
                show(Some(value))
            ),
            SLATE,
        );
    }
    let label = if q.partial() {
        l.t("Teilsumme ψ × L", "Somma parziale ψ × L")
    } else {
        l.t("Summe ψ × L", "Somma ψ × L")
    };
    b.sub(&format!(
        "{label}   {} W/K    /    {}  {} / {}",
        show(q.total()),
        l.t("Positionen", "Nodi"),
        q.assigned,
        s.rows.len()
    ));
    b.para(l.t("Summe der abgeglichenen ψ × L vor Korrekturfaktoren. Die beiden Spalten mit Zelladressen bezeichnen Länge und ψ. Die Eingabezeilen enthalten teilweise mehrere Anschlüsse. Die Einzelpositionen sind in Anschlusspruefung.csv ausgewiesen.","Somma dei contributi ψ × L verificati prima delle correzioni. Gli indirizzi indicano lunghezza e ψ. Più nodi possono condividere una riga di calcolo. Le singole posizioni sono riportate in Anschlusspruefung.csv."),SLATE);
    b.para(
        &format!(
            "{}  {} W/K    /    {}  {} W/K",
            l.t("Außenanschlüsse", "Nodi esterni"),
            show(q.exterior_w_k),
            l.t("Erdreich · ψ × L", "Terreno · ψ × L"),
            show(q.ground_w_k)
        ),
        SLATE,
    );
    if let Some(message) = s.ground_gap(l) {
        b.para(&message, AMBER);
    }
    for (count, label, warn) in [
        (
            q.assumed,
            l.t(
                "Anschlüsse mit fiktivem Beispielwert",
                "Nodi con valore di esempio",
            ),
            true,
        ),
        (
            q.fallback,
            l.t(
                "Ersatzwert A.11 von 1 W/(mK)",
                "Valore convenzionale A.11 di 1 W/(mK)",
            ),
            true,
        ),
        (
            q.modeled,
            l.t("Werte aus dem Modell", "Valori del modello"),
            false,
        ),
        (
            q.omitted,
            l.t("Gelöst und abgezogen", "Risolti ed esclusi"),
            false,
        ),
        (
            q.missing,
            l.t("Ohne Wert oder Zuordnung", "Senza valore o associazione"),
            true,
        ),
        (
            q.mismatches(),
            l.t("Abweichende Zeilen", "Righe discordanti"),
            true,
        ),
        (
            q.unrelated.len(),
            l.t(
                "Zeilen ohne zugeordnete Position",
                "Righe senza nodi associati",
            ),
            true,
        ),
    ] {
        if count > 0 {
            b.para(
                &format!("{label}    {count}"),
                if warn { AMBER } else { SLATE },
            );
        }
    }
    if q.partial() {
        b.para(l.t("Die Teilsumme lässt offene und abweichende Zeilen aus. Fehlende Werte sind keine Nullwerte.","La somma parziale esclude le righe aperte e discordanti. I valori mancanti non equivalgono a zero."),AMBER);
    }
    let head = [
        l.t("Blatt", "Foglio"),
        l.t("L / ψ", "L / ψ"),
        l.t("Anz.", "N."),
        "L [m]",
        "ψ [W/(mK)]",
        l.t("Modell W/K", "Modello W/K"),
        l.t("Eingabe W/K", "Dati W/K"),
        l.t("Prüfung", "Verifica"),
    ];
    let widths = [98., 65., 35., 54., 65., 67., 68., 66.];
    if !q.postings.is_empty() {
        b.space(56.);
        b.row(&head, &widths, true);
    }
    for item in &q.postings {
        let [m, k] = item.addresses();
        b.wrapped_row(
            &head,
            &widths,
            &[
                item.sheet(),
                &format!("{m} / {k}"),
                &item.ids.len().to_string(),
                &show(item.input_m),
                &show(item.input_psi),
                &show(Some(item.linear_w_k)),
                &show(item.input_w_k()),
                if item.agrees {
                    "OK"
                } else {
                    l.t("Prüfen", "Verificare")
                },
            ],
            0.,
        );
    }
    for id in &q.unrelated {
        b.para(id, AMBER);
    }
    b.para(l.t("Das Ergebnis der 2D-Vorprüfung wird nicht als belegter ψ-Wert oder als Freigabe einer Position verwendet.","La verifica 2D preliminare non viene utilizzata come valore ψ attestato o come convalida del nodo."),SLATE);
}
