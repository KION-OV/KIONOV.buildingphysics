use super::*;
// Dropdown values are language-dependent and come from the user's file.
fn list(
    t: &Template,
    calc: &mut Calculation<'_>,
    out: &mut Plan,
    addr: &str,
    index: usize,
) -> Result<()> {
    let k = t.book.key(SHADE, addr)?;
    let v = calc
        .options(k)?
        .get(index)
        .filter(|x| !x.is_empty())
        .cloned()
        .with_context(|| format!("Sonnenschutz / Schermatura · {addr}"))?;
    out.add(SHADE, addr, Input::from_value(v.clone())?, "sun");
    calc.set(k, v)?;
    Ok(())
}
pub(in crate::klimahaus::static137) fn feed(
    t: &Template,
    calc: &mut Calculation<'_>,
    out: &mut Plan,
    s: &Survey,
    o: &Opening,
    dir: Option<usize>,
    row: usize,
) -> Result<()> {
    let Some(m) = s.windows.get(&o.id) else {
        return Ok(());
    };
    let n = row - 35;
    list(t, calc, out, &format!("D{n}"), m.kind.position())?;
    if m.kind.mobile() {
        if m.product > 0 {
            list(t, calc, out, &format!("E{n}"), m.product as usize - 1)?;
        }
        for (col, v) in [("F", m.absorption), ("G", m.transmission), ("J", m.gtot)] {
            if let Some(v) = v {
                out.add(SHADE, &format!("{col}{n}"), v, "sun");
            }
        }
        if m.absorption.is_some() != m.transmission.is_some()
            || (m.product == 0 && m.gtot.is_none() && m.absorption.is_none())
        {
            out.issue(format!("sun-data-F-{}", o.id));
        }
    }
    if m.kind == Kind::Unknown
        || m.kind == Kind::Fixed && m.gtot.is_none()
        || m.kind == Kind::Projection && !m.has_projection()
    {
        out.issue(format!("sun-data-F-{}", o.id));
    }
    if s.detailed {
        for (pr, a, b) in [
            (m.top, "L", "M"),
            (m.left, "N", "O"),
            (m.right, "P", "Q"),
            (m.obstruction, "R", "S"),
        ] {
            if pr.depth > 0. {
                out.add(SHADE, &format!("{a}{n}"), pr.depth, "sun");
                out.add(SHADE, &format!("{b}{n}"), pr.gap, "sun");
            }
        }
    } else if let Some(shaded) = m.winter(dir, o.width(), o.height) {
        list(t, calc, out, &format!("K{n}"), usize::from(!shaded))?;
        if m.obstruction.depth > 0. {
            out.issue("sun-detail");
        }
    }
    Ok(())
}
pub(in crate::klimahaus::static137) fn finish(out: &mut Plan, s: &Settings) -> Result<()> {
    let sun = &s.audit.sun;
    if sun.empty() {
        return Ok(());
    }
    ensure!(
        !s.envelope_manual,
        "Sonnenschutz braucht Modellfenster / Schermature richiedono le finestre del modello"
    );
    out.add(SHADE, "AL7", if sun.detailed { 2. } else { 1. }, "sun");
    let mut ids = BTreeSet::new();
    for row in 47..=197 {
        if let Some(Input::Text(label)) = out.fields.get(&format!("{WINDOWS}!B{row}")) {
            let id = label
                .strip_prefix("F-")
                .and_then(|id| id.parse::<u32>().ok())
                .context("Fenster / Finestra")?;
            ensure!(
                ids.insert(id),
                "F-{id} · Fenster doppelt / Finestra duplicata"
            );
            if sun.windows.contains_key(&id) {
                // Unset controlled parameters (e.g. a leftover manual J value)
                // must not silently override an integrated device or a fixed g.
                for col in [
                    "D", "E", "F", "G", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
                ] {
                    let k = format!("{SHADE}!{col}{}", row - 35);
                    ensure!(
                        !s.fields.contains_key(&k) || out.fields.contains_key(&k),
                        "F-{id} · Manuellen Wert entfernen / Rimuovere dato manuale · {k}"
                    );
                }
            }
        }
    }
    if sun.windows.keys().any(|id| !ids.contains(id)) {
        out.issue("sun-orphan");
    }
    if ids.iter().any(|id| !sun.windows.contains_key(id)) {
        out.issue("sun-incomplete");
    }
    Ok(())
}
