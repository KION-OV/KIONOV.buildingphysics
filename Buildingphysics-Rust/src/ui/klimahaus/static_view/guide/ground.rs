use super::*;

/// A compact cross-check of the run that produced the current fields.
/// A changed draft is not represented as a result until it is applied.
pub(super) fn overview(ui: &mut Ui, l: Lang, run: &Run, row: u32, pending: bool) {
    let data = &run.result.review.ground;
    if data.is_empty() {
        if row == 0 {
            text(ui,l.t("Für die detaillierte Berechnung unter Eingaben die Bodenart 11 und die Gründung wählen. Bei vereinfachter Berechnung bleiben diese Felder leer.","Per il calcolo analitico scegliere negli input il tipo 11 e la fondazione. Nel calcolo semplificato i campi restano vuoti."));
        }
        return;
    }
    let val = |v: Option<f64>, n| v.map(|x| l.num(x, n)).unwrap_or_else(|| "–".into());
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 5.;
        if pending {
            text(
                ui,
                l.t(
                    "Angezeigt wird die letzte Berechnung.",
                    "È visualizzato l’ultimo calcolo.",
                ),
            );
        }
        if run.result.issues.iter().any(|q| q == "ground-water") {
            note(ui, &kh::issue(l, "ground-water"), true);
        }
        for r in data
            .iter()
            .filter(|v| row == 0 || v.link.detail == Some(row as usize))
        {
            let q = &r.link;
            let name = format!(
                "{} · {} · {}",
                q.assembly,
                q.name(l),
                q.detail
                    .map(|x| x.to_string())
                    .unwrap_or_else(|| "–".into())
            );
            heading(ui, &name);
            pair(
                ui,
                l.t("Aufbau · U und Leitwert", "Elemento · U e conduttanza"),
                format!("{} W/(m²K) · {} W/K", val(r.u, 3), val(r.conductance, 3)),
            );
            if q.wall {
                text(
                    ui,
                    &format!("{} · {} m²", q.keys.join(", "), l.num(q.area, 4)),
                );
                if !r.matched {
                    note(ui, &kh::issue(l, "ground-match"), true)
                }
                continue;
            }
            let count = format!("{} {}", q.keys.len(), l.t("Teilflächen", "superfici"));
            pair(
                ui,
                &count,
                format!("{} / {} m²", l.num(q.area, 4), val(r.effective_area, 4)),
            );
            pair(
                ui,
                l.t("Außenumfang", "Perimetro esterno"),
                format!("{} m", val(r.perimeter, 3)),
            );
            if let Some(v) = q.basement_air {
                pair(
                    ui,
                    l.t("Kellerluft im Modell", "Aria interrato nel modello"),
                    format!("{} m³", l.num(v, 3)),
                );
            }
            pair(
                ui,
                l.t("Erdreich · Hg und Hg × Gw", "Terreno · Hg e Hg × Gw"),
                format!("{} · {} W/K", val(r.hg, 4), val(r.hg_water, 4)),
            );
            if r.coefficient.is_some() || q.length.is_some() {
                pair(
                    ui,
                    l.t("Anschlüsse · ψ × L", "Nodi · ψ × L"),
                    format!("{} W/(mK) × {} m", val(r.coefficient, 4), val(r.length, 3)),
                );
                pair(
                    ui,
                    l.t("Anschlüsse korrigiert", "Nodi corretti"),
                    format!("{} W/K", val(r.bridge_conductance, 4)),
                );
            }
            if !r.matched {
                note(ui, &kh::issue(l, "ground-match"), true);
            }
        }
    });
    ui.add_space(6.);
}
