//! The site form accepts the absolute elevation. Only the signed
//! difference relative to F18 is written to the workbook field G18.
use super::*;

pub(super) fn edit(
    ui: &mut Ui,
    l: Lang,
    reference: Option<f64>,
    offset: Option<f64>,
) -> Option<Input> {
    let Some(base) = reference else {
        note(ui, &kh::issue(l, "height-reference"), true);
        return None;
    };
    let mut next = offset;
    let mut building = kh::Elevation::new(reference, offset)
        .building_m
        .unwrap_or(base);
    let h = n(l, base, 2, "m");
    text(
        ui,
        &format!(
            "{} · {h}",
            l.t("Bezugshöhe F18", "Quota di riferimento F18")
        ),
    );
    if val(
        ui,
        l.t("Seehöhe am Gebäude", "Quota edificio s.l.m."),
        &mut building,
        -500.,
        9000.,
        1.,
        "m",
    ) {
        next = Some(kh::Elevation::offset(base, building));
    }
    let display = next
        .map(|value| n(l, value, 2, "m"))
        .unwrap_or_else(|| "–".into());
    text(
        ui,
        &format!(
            "{} · {display}",
            l.t("Höhendifferenz G18", "Differenza di quota G18")
        ),
    );
    if next != Some(0.)
        && row(
            ui,
            "kh-137-height",
            "globe",
            l.t("Bezugshöhe verwenden", "Usa quota di riferimento"),
        )
    {
        next = Some(0.);
    }
    if let Some(issue) = kh::Elevation::new(reference, next).issue() {
        note(ui, &kh::issue(l, issue), true);
    }
    next.filter(|&value| Some(value) != offset)
        .map(Input::Number)
}
