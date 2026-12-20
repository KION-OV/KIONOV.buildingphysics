use super::*;

/// A.5 Type 3 requests a fictitious element. Template 1.3.7 has no
/// direct U input in T-diff. The downward type (25) uses 0.34 m²K/W at
/// the surfaces. The massless equivalent contributes 0.16 m²K/W. The
/// effective U and H are independently checked in the result and in Excel.
pub(in crate::klimahaus::static137) fn insert(
    out: &mut Plan,
    t: &Template,
    calc: &mut Calculation<'_>,
    assemblies: &mut BTreeMap<String, String>,
    counts: &mut BTreeMap<&'static str, usize>,
    p: &Projection,
) -> Result<()> {
    ensure!(p.open(), "A.5 · Typ 3 / Tipo 3");
    let row = counts.entry(FLOOR).or_insert(8);
    ensure!(*row <= 38, "Max. 31 Elemente / elementi · T-diff");
    const LABEL: &str = "BP A.5 T3";
    const KEY: &str = "/A.5/open";
    if !assemblies.contains_key(KEY) {
        let number = assemblies.len() + 1;
        ensure!(number <= 30, "Max. 30 Aufbauten / stratigrafie");
        ensure!(
            !assemblies.values().any(|v| v == LABEL),
            "A.5 · Kennung / Codice"
        );
        assemblies.insert(KEY.into(), LABEL.into());
        let target = number.to_string();
        let kind = Input::from_value(calc.value(t.book.key("Faktoren, Tabellen", "B54")?))?;
        ensure!(
            matches!(&kind,Input::Text(s)if !s.trim().is_empty()),
            "A.5 · Typ 25 / Tipo 25"
        );
        out.add(&target, "AG6", 25usize, "type");
        out.add(&target, "P6", kind, "type");
        out.add(&target, "B6", LABEL.to_owned(), "model");
        out.add(
            &target,
            "D15",
            String::from("BP A.5 T3 - fiktiv / fittizio"),
            "model",
        );
        for (addr, v) in [
            ("K15", 0.1),
            ("L15", 0.),
            ("M15", 1.),
            ("N15", 1.),
            ("E35", 1.),
            ("E43", 1.6),
        ] {
            out.add(&target, addr, v, "model");
        }
    }
    out.add(FLOOR, &format!("C{row}"), p.id.clone(), "model");
    out.add(FLOOR, &format!("D{row}"), LABEL.to_owned(), "model");
    out.add(FLOOR, &format!("E{row}"), p.area, "model");
    out.add(FLOOR, &format!("F{row}"), 1., "model");
    out.partitions.push(adjacent::Link {
        code: p.id.clone(),
        source: p.key.clone(),
        row: *row,
        room: Some(p.lower),
        area: p.area,
        requested: Some(1.),
    });
    *row += 1;
    Ok(())
}
