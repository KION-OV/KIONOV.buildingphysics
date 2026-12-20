use super::*;

fn label<'a>(plan: &'a Plan, sheet: &str, cell: &str) -> Result<&'a str> {
    match plan.fields.get(&format!("{sheet}!{cell}")) {
        Some(Input::Text(v)) if !v.is_empty() => Ok(v),
        _ => bail!("{sheet}!{cell}"),
    }
}

fn layers(
    b: &mut Balance,
    c: &Case,
    s: &Settings,
    plan: &Plan,
    assembly: &str,
    area: f64,
) -> Result<()> {
    let sheet = (1..=30)
        .map(|i| i.to_string())
        .find(|sheet| label(plan, sheet, "B6").ok() == Some(assembly))
        .with_context(|| assembly.to_owned())?;
    let slots = plan
        .products
        .iter()
        .filter(|v| v.sheet == sheet)
        .collect::<Vec<_>>();
    let product = &slots.first().with_context(|| assembly.to_owned())?.product;
    let spec = c
        .parts
        .products
        .get(product)
        .with_context(|| product.clone())?;
    let spec = cladding::for_sheet(spec, plan, s, &sheet)?;
    ensure!(!spec.part.layers.is_empty(), "{assembly}");
    // Quantities come from the component library, independently of the
    // discretisation into parallel heat-flow paths in the energy calculation.
    for (j, layer) in spec.part.layers.iter().rev().enumerate() {
        let mut add = |material: &str, share: f64, parallel: bool| -> Result<()> {
            let key = format!("{product}/material/{material}");
            let slot = slots
                .iter()
                .find(|v| {
                    v.key == key
                        && if parallel {
                            v.row >= 15 + spec.part.layers.len()
                        } else {
                            v.row == 15 + j
                        }
                })
                .with_context(|| key.clone())?;
            let density = spec
                .materials
                .get(material)
                .with_context(|| key.clone())?
                .rho;
            let mass = area * layer.mm / 1000. * share * density;
            ensure!(
                share > 0. && share <= 1. && density > 0. && mass >= 0. && mass.is_finite(),
                "{key}"
            );
            let mut item = Entry::new(
                slot,
                plan,
                s,
                format!("{assembly} · {}!{}43", sheet, (b'E' + j as u8) as char),
                mass,
                None,
            );
            item.area = Some(area);
            item.thickness_mm = Some(layer.mm);
            item.density = Some(density);
            item.share = Some(share);
            item.parallel = parallel;
            b.entries.push(item);
            Ok(())
        };
        add(
            &layer.material,
            1. - layer.parallel.as_ref().map_or(0., |p| p.fraction),
            false,
        )?;
        if let Some(part) = &layer.parallel {
            add(&part.material, part.fraction, true)?;
        }
    }
    Ok(())
}

fn openings(
    b: &mut Balance,
    c: &Case,
    s: &Settings,
    plan: &Plan,
) -> Result<BTreeMap<(&'static str, String), f64>> {
    let mut deductions = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for q in &plan.transfers {
        let product = &q.product;
        let area = q.width * q.height;
        ensure!(
            seen.insert(&q.key) && area > 0. && area.is_finite(),
            "{}",
            q.key
        );
        let host = if q.buffer { FLOOR } else { OUTSIDE };
        *deductions.entry((host, q.wall.clone())).or_default() += area;
        let slot = |part: Part, col: &str, start: usize, code: char| -> Result<&Slot> {
            let v = label(plan, q.sheet(), &format!("{col}{}", q.row))?;
            let idx = v
                .strip_prefix(code)
                .and_then(|i| i.parse::<usize>().ok())
                .filter(|i| (1..=6).contains(i))
                .with_context(|| q.key.clone())?;
            plan.products
                .iter()
                .find(|p| {
                    p.sheet == q.sheet()
                        && p.product == *product
                        && p.part == part
                        && p.row == idx + start
                })
                .with_context(|| format!("{} · {product} · {v}", q.key))
        };
        if q.buffer || !q.window {
            let part = if q.window {
                Part::BufferWindow
            } else {
                Part::Door
            };
            let v = slot(part, "D", if q.buffer { 53 } else { 6 }, 'T')?;
            b.entries
                .push(Entry::new(v, plan, s, q.key.clone(), area, None));
            continue;
        }
        let g = c
            .parts
            .products
            .get(product)
            .and_then(|v| v.part.window.as_ref())
            .with_context(|| q.key.clone())?;
        let w = q.width - 2. * g.frame_mm / 1000.;
        let h = q.height - 2. * g.frame_mm / 1000.;
        ensure!(w > 0. && h > 0. && w * h <= area, "{}", q.key);
        let glass = slot(Part::Glass, "D", 7, 'G')?;
        // 1.3.7 counts a replacement of the complete window on the glazing
        // cycle. Keep the separately declared cycles for the alternative.
        for (v, amount) in [
            (glass, w * h),
            (slot(Part::Frame, "E", 22, 'F')?, area - w * h),
            (slot(Part::Spacer, "F", 37, 'S')?, 2. * (w + h)),
        ] {
            let mut entry = Entry::new(v, plan, s, q.key.clone(), amount, Some(glass));
            entry.area = Some(area);
            b.entries.push(entry);
        }
    }
    Ok(deductions)
}

pub(super) fn quantities(b: &mut Balance, plan: &Plan, c: &Case, s: &Settings) -> Result<()> {
    b.heated = plan
        .fields
        .get(&format!("{OBJECT}!F10"))
        .and_then(Input::number)
        .filter(|a| *a > 0.);
    let mut deductions = openings(b, c, s, plan)?;
    let mut areas = BTreeMap::<&str, f64>::new();
    let mut seen = BTreeSet::new();
    // Innen-int is energy storage entirely inside the boundary. It is not
    // part of the assessed envelope (Nature 2026, Table 1).
    for (table, last) in [(OUTSIDE, 107), (FLOOR, 38), (ground::TABLE, 38)] {
        for r in 8..=last {
            let field = format!("{table}!E{r}");
            let Some(v) = plan.fields.get(&field) else {
                continue;
            };
            if matches!(v, Input::Blank) {
                continue;
            }
            let gross = v
                .number()
                .filter(|x| *x > 0.)
                .with_context(|| field.clone())?;
            let id = label(plan, table, &format!("C{r}"))?;
            let assembly = label(plan, table, &format!("D{r}"))?;
            ensure!(seen.insert((table, id)), "{id}");
            let cut = deductions.remove(&(table, id.into())).unwrap_or_default();
            ensure!(cut <= gross + 1e-8, "{id}");
            let net = (gross - cut).max(0.);
            b.surfaces.push(Surface {
                field,
                id: id.into(),
                assembly: assembly.into(),
                gross,
                openings: cut,
                net,
            });
            *areas.entry(assembly).or_default() += net;
        }
    }
    ensure!(
        !areas.is_empty() && deductions.is_empty(),
        "Hülle / Involucro"
    );
    ensure!(
        !plan
            .issues
            .iter()
            .any(|e| e.starts_with("material-") || e.starts_with("boundary-opening-")),
        "Bauteilzuordnung / Assegnazione elementi"
    );
    b.envelope = Some(b.surfaces.iter().map(|a| a.gross).sum());
    b.opaque = Some(b.surfaces.iter().map(|a| a.net).sum());
    b.openings = Some(b.surfaces.iter().map(|a| a.openings).sum());
    for (assembly, area) in areas {
        layers(b, c, s, plan, assembly, area)?;
    }
    Ok(())
}
