use super::*;
pub(super) fn show(ui: &mut Ui, l: Lang, r: &Record, applied: bool) {
    tag(
        ui,
        if applied {
            l.t("In der Berechnung", "Nel calcolo")
        } else {
            l.t("Vorschau", "Anteprima")
        },
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(&r.revision);
        let col = match r.outcome {
            Outcome::Met => PET,
            Outcome::Failed => RED,
            _ => WARN,
        };
        ui.colored_label(col, r.outcome.label(l));
    });
    let count = r.input.targets.len();
    let mut list = r
        .input
        .targets
        .iter()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ");
    if count > 6 {
        list.push_str(&format!("  + {}", count - 6));
    }
    text(ui, &list);
    for v in &r.changes {
        ui.separator();
        let year = v.year.map(|v| format!(" · {v}")).unwrap_or_default();
        text(ui, &format!("{} · {}{year}", v.table, r.label(v, l)));
        ui.label(
            egui::RichText::new(format!(
                "{}    {} → {}   {}",
                v.property,
                l.num(v.before, 4),
                l.num(v.after, 4),
                Record::unit(v)
            ))
            .font(bold(13.))
            .color(PET),
        );
        if !v.cells.is_empty() {
            ui.weak(v.cells.join(" · "));
        }
    }
    for g in &r.insulation {
        ui.separator();
        text(ui, &format!("C2 · {}", g.position.label(l)));
        let cap = g
            .limits_mm
            .map(|v| l.num(v[0], 1))
            .unwrap_or_else(|| "–".into());
        ui.label(format!("{} mm   /   {} mm", l.num(g.mm, 1), cap));
        if g.measured {
            ui.weak(l.t("Mit eigenem Nachweis", "Con prova separata"));
        }
    }
    for note_id in &r.notes {
        let msg = stock::message(note_id, l);
        if matches!(
            note_id.as_str(),
            "reference" | "size" | "floor" | "year" | "location" | "kind"
        ) {
            note(ui, msg, true);
        } else {
            text(ui, msg);
        }
    }
}
