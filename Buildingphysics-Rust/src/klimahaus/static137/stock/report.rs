use super::*;
use environment::Part;
use review::Outcome::{Failed, Missing, Review};

/// Relate each decision to all actual fields, including parallel layers
/// and glass types split for fixed shading. Buffer-room windows are entered
/// by their complete Uw at the actual opening size.
pub(in crate::klimahaus::static137) fn verify(
    c: &Case,
    s: &Settings,
    plan: &Plan,
    kind: usize,
) -> Result<Vec<Record>> {
    let mut list = attach::records(c, &s.stock)?;
    if list.is_empty() {
        return Ok(list);
    }
    ensure!(
        !s.envelope_manual,
        "Anhang C · Modellhülle / Involucro del modello"
    );
    for r in &mut list {
        let mut fixed = false;
        let mut buffer = false;
        let mut unused = false;
        let q = &r.input;
        for change in &mut r.changes {
            for product in plan.products.iter().filter(|v| v.product == r.revision) {
                let col = match (product.part, change.property.as_str()) {
                    (Part::Layer, "λ")
                        if product.key == format!("{}/material/{}", r.revision, change.field) =>
                    {
                        "K"
                    }
                    (Part::Glass, "Ug") | (Part::Frame, "Uf") => "L",
                    (Part::Glass, "g") => "K",
                    (Part::Door, "Ud") => "I",
                    (Part::BufferWindow, "g" | "Ug" | "Uf") => {
                        buffer = true;
                        if change.property == "g" {
                            continue;
                        }
                        "I"
                    }
                    _ => continue,
                };
                let cell = format!("{}!{col}{}", product.sheet, product.row);
                let actual = plan
                    .fields
                    .get(&cell)
                    .and_then(Input::number)
                    .with_context(|| cell.clone())?;
                if product.part == Part::BufferWindow {
                    ensure!(
                        plan.transfers
                            .iter()
                            .any(|link| link.product == product.product
                                && link.buffer
                                && (link.u - actual).abs() < 1e-8),
                        "C · Uw · {cell}"
                    );
                } else if change.property == "g"
                    && plan.origins.get(&cell).is_some_and(|s| s == "sun")
                {
                    fixed = true;
                } else {
                    ensure!((actual - change.after).abs() < 1e-8, "C · {cell}");
                }
                change.cells.push(cell);
            }
            if change.cells.is_empty() && !(change.property == "g" && buffer) {
                unused = true;
            }
        }
        let existing = q.door.is_some()
            || q.glass.is_some()
            || q.frame.is_some()
            || q.materials
                .values()
                .any(|m| !matches!(m.value, Some(Material::Database | Material::Declaration)));
        let wrong = r.insulation.iter().any(|d| {
            !d.measured
                && match d.position {
                    Position::Partition => q
                        .targets
                        .iter()
                        .any(|k| !plan.partitions.iter().any(|l| &l.source == k)),
                    Position::Rafters => q.targets.iter().any(|k| {
                        !plan
                            .opaque
                            .iter()
                            .any(|l| &l.source == k && l.key != l.source)
                    }),
                    _ => false,
                }
        });
        if wrong {
            r.note("location", Missing);
        }
        if existing && !matches!(kind, 2 | 3 | 4 | 5 | 7 | 8) {
            r.note(
                "kind",
                if matches!(kind, 1 | 6) {
                    Failed
                } else {
                    Missing
                },
            );
        }
        if existing && matches!(kind, 2 | 7) {
            r.note("kind", Review);
        }
        if unused {
            r.note("unused", Review);
        }
        if fixed {
            r.note("shade", review::Outcome::Met);
        }
        if buffer {
            r.note("buffer", review::Outcome::Met);
        }
    }
    Ok(list)
}
fn text(v: &str) -> String {
    if v.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{v}")
    } else {
        v.into()
    }
}
pub(in crate::klimahaus::static137) fn write(dir: &Path, data: &[Record], l: Lang) -> Result<()> {
    if data.is_empty() {
        return Ok(());
    }
    let mut a = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Bauteilkennwerte.csv"))?;
    a.write_record([
        "ID",
        l.t("Basis", "Base"),
        l.t("Version", "Versione"),
        l.t("Positionen", "Posizioni"),
        l.t("Tabelle", "Tabella"),
        l.t("Baujahr", "Anno"),
        l.t("Auswahl", "Scelta"),
        l.t("Material", "Materiale"),
        l.t("Größe", "Grandezza"),
        l.t("Einheit", "Unità"),
        l.t("Vorher", "Prima"),
        l.t("Ansatz", "Valore"),
        l.t("Zellen", "Celle"),
        l.t("Prüfung", "Verifica"),
        l.t("Bezug", "Riferimento"),
        l.t("Quelle", "Fonte"),
        l.t("Hinweise", "Note"),
    ])?;
    let mut b = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Bestandsdaemmung.csv"))?;
    b.write_record([
        "ID",
        l.t("Version", "Versione"),
        l.t("Aufbau", "Tipo"),
        l.t("Baujahr", "Anno"),
        l.t("Dicke mm", "Spessore mm"),
        "C2 min mm",
        "C2 max mm",
        l.t("Nachweis", "Prova"),
        "Audit",
        l.t("Fußbodenheizung", "Riscaldamento a pavimento"),
        l.t("Prüfung", "Verifica"),
    ])?;
    let year = |y: Option<u16>| y.map(|v| v.to_string()).unwrap_or_default();
    let number = |x: Option<f64>| x.map(|v| l.num(v, 9)).unwrap_or_default();
    let flag = |x: Option<bool>| x.map(|v| u8::from(v).to_string()).unwrap_or_default();
    for (i, r) in data.iter().enumerate() {
        let id = format!("C-{:02}", i + 1);
        let q = &r.input;
        let notes = r
            .notes
            .iter()
            .map(|n| message(n, l))
            .collect::<Vec<_>>()
            .join(" ");
        for v in &r.changes {
            a.write_record([
                id.clone(),
                text(&q.product),
                r.revision.clone(),
                text(&q.targets.iter().cloned().collect::<Vec<_>>().join(" / ")),
                v.table.clone(),
                year(v.year),
                r.label(v, l),
                text(&v.field),
                v.property.clone(),
                Record::unit(v).into(),
                number(Some(v.before)),
                number(Some(v.after)),
                v.cells.join(" / "),
                r.outcome.label(l).into(),
                text(&q.reference),
                q.materials
                    .get(&v.field)
                    .map(|d| text(&d.source))
                    .unwrap_or_default(),
                notes.clone(),
            ])?;
        }
        for g in &r.insulation {
            b.write_record([
                id.clone(),
                r.revision.clone(),
                g.position.label(l).into(),
                year(g.year),
                number(Some(g.mm)),
                number(g.limits_mm.map(|v| v[0])),
                number(g.limits_mm.map(|v| v[1])),
                flag(Some(g.measured)),
                flag(q.audited),
                flag(q.floor_heat),
                g.status.label(l).into(),
            ])?;
        }
    }
    a.flush()?;
    b.flush()?;
    Ok(())
}
