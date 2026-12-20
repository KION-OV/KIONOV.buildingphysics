//! Jump from a heat-loss input to the exact group of model junctions.
use super::*;
use review::joint::{Balance, Posting};

fn watts(l: Lang, v: Option<f64>) -> String {
    v.map(|v| format!("{} W/K", l.num(v, 3)))
        .unwrap_or_else(|| "–".into())
}

pub(in super::super) fn annual(
    ui: &mut Ui,
    r: &mut Rect,
    l: Lang,
    b: &Balance,
    result: &kh::ResultSet,
) -> bool {
    if r.height() < 94. {
        return false;
    }
    let rect = boxat(r.left(), r.top(), r.width(), 32.);
    r.min.y += 38.;
    let title = l.t("Wärmebrücken", "Ponti termici");
    let sum = watts(l, result.bridge_conductance());
    let info = if b.mismatches() > 0 || !b.unrelated.is_empty() {
        l.t("Zeilen prüfen", "Verificare righe")
    } else if b.assumed > 0 {
        l.t("Beispiel", "Esempio")
    } else if b.fallback > 0 {
        "A.11"
    } else if b.partial() {
        l.t("Unvollständig", "Incompleto")
    } else {
        l.t("Wirksam", "Effettivo")
    };
    let compact = if b.missing > 0 {
        format!("{} {}", b.missing, l.t("offen", "da verificare"))
    } else {
        format!("{info} · {sum}")
    };
    let text = if b.missing > 0 {
        format!("{info} · {compact} · {sum}")
    } else {
        compact.clone()
    };
    let response = hit(
        ui,
        rect,
        "kh-137-bridge-start",
        &format!("{title} · {text}"),
    );
    let p = ui.painter();
    if response.hovered() {
        p.rect_filled(rect, 7, MINT);
    }
    let mid = rect.center().y;
    icon(p, egui::pos2(rect.left() + 12., mid), "Layers", 17., PET);
    icon(
        p,
        egui::pos2(rect.right() - 10., mid),
        "ArrowRight",
        15.,
        DIM,
    );
    let left = rect.left() + 29.;
    let x = rect.right() - 30.;
    let need = p.layout_no_wrap(text.clone(), bold(13.), INK).size().x;
    let second = (x - need).max(left + rect.width().min(480.) * 0.32);
    fit(
        p,
        boxat(left, rect.top(), (second - left - 6.).max(0.), 32.),
        title,
        bold(14.),
        INK,
    );
    let colour = if b.assumed + b.fallback > 0 || b.partial() {
        WARN
    } else {
        INK
    };
    if x >= second + need - 0.1 {
        right(p, x, mid, &text, bold(13.), colour);
    } else {
        right(p, x, mid, &compact, bold(13.), colour);
    }
    response
        .on_hover_text(format!(
            "{}   {sum}\n{}   {}",
            kh::ResultSet::bridge_label(l),
            l.t("Σ ψ × L vor Korrektur", "Σ ψ × L prima della correzione"),
            watts(l, b.total())
        ))
        .clicked()
}

fn amounts(ui: &mut Ui, l: Lang, b: &Balance, total: usize, result: &kh::ResultSet) {
    let label = if b.partial() {
        l.t("Teilsumme ψ × L", "Somma parziale ψ × L")
    } else {
        l.t("Summe ψ × L", "Somma ψ × L")
    };
    heading(ui, l.t("Wärmebrückenbilanz", "Bilancio dei ponti termici"));
    pair(
        ui,
        &kh::ResultSet::bridge_label(l),
        watts(l, result.bridge_conductance()),
    );
    pair(ui, label, watts(l, b.total()));
    pair(
        ui,
        l.t("Außenanschlüsse", "Nodi esterni"),
        watts(l, b.exterior_w_k),
    );
    pair(
        ui,
        l.t("Erdreich · ψ × L", "Terreno · ψ × L"),
        watts(l, b.ground_w_k),
    );
    for (row, value) in b
        .postings
        .iter()
        .filter_map(|p| p.corrected_ground(&result.review.ground))
    {
        pair(ui, &Posting::corrected_label(row, l), watts(l, Some(value)));
    }
    pair(
        ui,
        l.t("Abgeglichene Positionen", "Nodi verificati nel calcolo"),
        format!("{} / {total}", b.assigned),
    );
    for (n, title) in [
        (
            b.fallback,
            l.t("Ersatzwert A.11", "Valore convenzionale A.11"),
        ),
        (b.assumed, l.t("Beispielwerte", "Valori di esempio")),
        (b.modeled, l.t("Werte aus dem Modell", "Valori del modello")),
        (b.omitted, l.t("Gelöst und abgezogen", "Risolti ed esclusi")),
        (
            b.missing,
            l.t("Ohne Wert oder Zuordnung", "Senza valore o associazione"),
        ),
    ] {
        if n != 0 {
            pair(ui, title, n.to_string());
        }
    }
    ui.add_space(6.);
    if b.assumed > 0 {
        note(ui,l.t(
            "Die Beispielwerte sind unbelegt. Für die konservative Rechnung A.11 auswählen und übernehmen.",
            "I valori di esempio non sono documentati. Per il calcolo cautelativo selezionare e applicare A.11."
        ),true);
    }
    if b.fallback > 0 {
        text(ui,l.t(
            "A.11 setzt ohne genauen Nachweis 1 W/(mK) an. Eine 2D-Vorprüfung ändert den Ansatz nicht.",
            "In assenza di calcolo preciso, A.11 prevede 1 W/(mK). La verifica 2D preliminare non modifica il valore."
        ));
    }
    if b.mismatches() > 0 || !b.unrelated.is_empty() {
        note(
            ui,
            &format!(
                "{} {}   ·   {} {}",
                l.t("Abweichende Zeilen", "Righe discordanti"),
                b.mismatches(),
                l.t("Zusätzliche Zeilen", "Altre righe"),
                b.unrelated.len()
            ),
            true,
        );
        for id in &b.unrelated {
            text(ui, id);
        }
    }
}

fn line_item(ui: &mut Ui, l: Lang, p: &Posting) -> bool {
    let [length, psi] = p.addresses();
    let addresses = format!("{length} / {psi}");
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 36.), egui::Sense::hover());
    let count = p.ids.len();
    let label = format!("{} · {addresses} · {count}", p.sheet());
    let response = hit(ui, r, ("kh-bridge-positions", p.ground, p.row), &label);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(r, 6, MINT);
    }
    let amount = if p.agrees {
        watts(l, p.input_w_k())
    } else {
        l.t("Prüfen", "Verificare").into()
    };
    let c = if p.agrees { INK } else { WARN };
    let x = r.left();
    let y = r.center().y;
    let group_width = if w >= 410. { w * 0.35 } else { w * 0.46 };
    fit(
        painter,
        boxat(x, r.top(), group_width - 3., 36.),
        &format!("{addresses} · {count}"),
        bold(13.),
        PET,
    );
    if w >= 410. {
        fit(
            painter,
            boxat(x + group_width, r.top(), w * 0.3, 36.),
            &format!("{} m", l.num(p.length_m, 3)),
            font(13.),
            DIM,
        );
    }
    right(painter, r.right() - 26., y, &amount, bold(13.), c);
    icon(
        painter,
        egui::pos2(r.right() - 10., y),
        "ArrowRight",
        14.,
        DIM,
    );
    line(painter, r, r.bottom());
    response
        .on_hover_text(format!(
            "{label}\n{} · {} m · {}\n{}",
            l.t("Modell", "Modello"),
            l.num(p.length_m, 3),
            watts(l, Some(p.linear_w_k)),
            p.ids.join(", ")
        ))
        .clicked()
}

pub(super) fn show(
    ui: &mut Ui,
    l: Lang,
    run: &Run,
    survey: &mut review::joint::Survey,
) -> Option<(bool, usize)> {
    let Some((s, b)) = run
        .result
        .review
        .joints
        .as_ref()
        .and_then(|s| Some((s, s.balance.as_ref()?)))
    else {
        text(
            ui,
            l.t(
                "Keine zugeordneten Modellanschlüsse.",
                "Nessun nodo di progetto associato.",
            ),
        );
        return None;
    };
    amounts(ui, l, b, s.rows.len(), &run.result);
    if let Some(message) = s.ground_gap(l) {
        note(ui, &message, true);
    }
    if run.plan.example {
        ui.checkbox(
            &mut survey.conservative,
            l.t(
                "A.11 statt der Beispielwerte anwenden",
                "Applica A.11 al posto dei valori di esempio",
            ),
        );
    }
    ui.add_space(4.);
    text(ui,l.t(
        "Die Jahresbilanz enthält die wirksamen Wärmebrücken nach Korrektur. Die Summe ψ × L zeigt die abgeglichenen Eingaben davor. Eine Zeile öffnet die zugehörigen Anschlüsse.",
        "Il bilancio annuale include i ponti termici dopo le correzioni. La somma ψ × L mostra i dati di input verificati prima delle correzioni. Selezionare una riga per visualizzare i nodi."
    ));
    for ground in [false, true] {
        let mut group = b.postings.iter().filter(|v| v.ground == ground).peekable();
        if let Some(q) = group.peek() {
            heading(ui, q.sheet());
        }
        for item in group {
            if line_item(ui, l, item) {
                return Some((ground, item.row));
            }
        }
    }
    None
}
