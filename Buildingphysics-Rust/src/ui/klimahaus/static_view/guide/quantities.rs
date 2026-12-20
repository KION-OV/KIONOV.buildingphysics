//! A link changes only column G, never the entered price or service life.
use super::*;
use kh::economics::{Basis, INVEST};

pub(super) fn cost_row(item: &Item) -> Option<u32> {
    if item.sheet != INVEST {
        return None;
    }
    let row = item.cell.strip_prefix('G')?.parse().ok()?;
    Basis::at(row)?;
    Some(row)
}

pub(super) fn linked(item: &Item, draft: Option<&Field>, settings: &Settings) -> bool {
    cost_row(item).is_some_and(|row| match draft {
        Some(f) => matches!(f.edit, Edit::Link(_)),
        None => settings.model_amounts.contains(&row),
    })
}

pub(super) fn show(
    ui: &mut Ui,
    l: Lang,
    selected: u32,
    items: &[Item],
    from: Option<&Run>,
    settings: &Settings,
    pending: &BTreeMap<String, Field>,
) -> Option<(String, Option<Field>)> {
    let basis = Basis::at(selected)?;
    let item = items.iter().find(|q| cost_row(q) == Some(selected))?;
    let id = item.id();
    let active = linked(item, pending.get(&id), settings);
    let qty = from.and_then(|r| r.plan.quantities.get(selected));
    if qty.is_none() && !active {
        return None;
    }
    let mut result = None;
    ui.add_space(5.);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12., 4.);
        let name = basis.label(l);
        let unit = basis.unit();
        let caption = if active {
            l.t("Verknüpft", "Collegata")
        } else {
            l.t("Modell", "Modello")
        };
        let hint = qty
            .as_ref()
            .map(|q| format!("{caption} · {name} · {} {unit}", l.num(q.total(), 3)))
            .unwrap_or_else(|| {
                l.t("Modellmenge prüfen", "Verificare quantità di progetto")
                    .into()
            });
        ui.label(
            egui::RichText::new(hint)
                .font(bold(13.))
                .color(if qty.is_some() { PET } else { WARN }),
        );
        let label = if active {
            l.t("Verknüpfung lösen", "Scollega")
        } else {
            l.t("Menge verknüpfen", "Collega quantità")
        };
        let response = ui.button(label);
        if response.clicked() {
            let change = if pending.contains_key(&id)
                && settings.model_amounts.contains(&selected) != active
            {
                None
            } else {
                let edit = match (active, qty.as_ref()) {
                    (false, Some(q)) => Edit::Link(Input::Number(q.total())),
                    (true, Some(q)) => Edit::Set(Input::Number(q.total())),
                    (true, None) => Edit::Revert,
                    _ => return,
                };
                Some(Field {
                    item: item.clone(),
                    edit,
                })
            };
            result = Some((id.clone(), change));
        }
    });
    text(
        ui,
        &format!(
            "{} €/{}. {}",
            l.t("Einheitspreis prüfen", "Verificare il prezzo in"),
            basis.unit(),
            if active {
                l.t(
                    "Die Menge folgt der Berechnung. Änderungen erst nach dem Übernehmen wirksam.",
                    "La quantità segue il calcolo. Applicare le modifiche per renderle effettive.",
                )
            } else {
                l.t(
                    "Beim Verknüpfen ersetzt das Modell die bisherige Menge.",
                    "Il collegamento sostituisce la quantità inserita con quella di progetto.",
                )
            }
        ),
    );
    ui.add_space(6.);
    result
}
