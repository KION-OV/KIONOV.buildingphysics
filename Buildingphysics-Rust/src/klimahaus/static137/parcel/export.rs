//! Second reconciliation, independent of the workbook's own row subtotals.
//! Each quantity points to the exact surface IDs visible on the plan.
use super::*;

pub(in crate::klimahaus::static137) fn write(
    dir: &std::path::Path,
    data: Option<&water::Balance>,
    l: Lang,
) -> Result<()> {
    let Some(b) = data else { return Ok(()) };
    let Some(q) = b.parcel.as_ref() else {
        return Ok(());
    };
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Grundstueck.csv"))?;
    csv.write_record([
        "Wkw",
        "KH-30",
        l.t("Messgröße", "Grandezza"),
        l.t("Plan m²", "Disegno m²"),
        "ProCasaClima m²",
        l.t("Differenz m²", "Scarto m²"),
        l.t("Prüfung", "Verifica"),
    ])?;
    let number = |x: Option<f64>| {
        x.map(|x| x.to_string().replace('.', ","))
            .unwrap_or_default()
    };
    for check in b.checks.iter().filter(|s| s.from_parcel) {
        let row = check
            .cell
            .strip_prefix('I')
            .context("Wkw")?
            .parse::<u32>()?;
        let ids = q
            .parts
            .iter()
            .filter(|p| p.row > 0 && (row < 14 || p.row == row))
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let title = match row {
            6 => l.t("Bezugsfläche", "Superficie di riferimento"),
            7 => l.t("Gewichtete Fläche", "Superficie ponderata"),
            _ => water::site_label(
                q.parts
                    .iter()
                    .find(|p| p.row == row)
                    .and_then(|p| p.spec)
                    .context("Wkw")?
                    .kind,
                l,
            ),
        };
        csv.write_record([
            check.cell.as_str(),
            &ids,
            title,
            &number(Some(check.expected)),
            &number(check.actual),
            &number(check.actual.map(|a| a - check.expected)),
            if check.equal { "=" } else { "≠" },
        ])?;
    }
    csv.flush()?;
    Ok(())
}
