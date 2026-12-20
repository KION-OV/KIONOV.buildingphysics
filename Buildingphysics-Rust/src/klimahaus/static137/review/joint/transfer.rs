use super::*;

/// In the baseline study keep the explicitly documented model assumption.
/// For an unassigned real detail A.11 prescribes a linear coefficient of 1.
/// The baseline always includes the losses. Documented exemptions are
/// evaluated separately, including the class of the proposed result.
pub(crate) fn conductance(
    c: &Case,
    key: &str,
    line: &Line,
    example: bool,
) -> (Option<f64>, Origin, String) {
    if let Some(v) = c.bridges.values.get(key).filter(|_| c.bridges.active) {
        return (Some(v.psi), Origin::Model, v.source.clone());
    }
    if example && !c.bridges.active {
        if line.kind == Kind::Ground {
            return (None, Origin::None, String::new());
        }
        return (Some(0.035), Origin::Demo, String::new());
    }
    (Some(1.), Origin::Fallback, String::new())
}

pub(in crate::klimahaus::static137) fn feed(
    out: &mut Plan,
    c: &Case,
    s: &Settings,
    choices: &resolve::Decisions,
) -> Result<()> {
    let inv = c.junctions_for(Some(s));
    let mut groups = BTreeMap::<(String, u64), Vec<usize>>::new();
    if !inv.graph.issues.is_empty() {
        out.issue("junction-geometry");
    }
    if inv.graph.lines.is_empty() {
        out.issue("bridges");
    }
    let mut seen = BTreeSet::new();
    let demo = s.example && !s.audit.joints.conservative;
    let ids = details::identities(c, &inv, Some(s));
    let slab_keys = plinth::slab_keys(&inv.graph.lines);
    for (i, ((line, key), id)) in inv
        .graph
        .lines
        .iter()
        .zip(inv.keys.iter())
        .zip(ids)
        .enumerate()
    {
        // Preserve the occurrence number from the drawing even if the
        // line lies entirely outside the thermal envelope.
        if !line.zones.is_empty() && !line.zones.iter().any(|&i| daylight::heated(c, i)) {
            continue;
        }
        let (psi, origin, source) = conductance(c, key, line, demo);
        let ground = c.buried(line)
            || line.kind == Kind::Slab
                && out
                    .ground
                    .iter()
                    .any(|q| q.over_basement && line.parts.iter().any(|k| q.keys.contains(k)));
        let unheated = line.zones.iter().any(|&n| !daylight::heated(c, n));
        if !seen.insert(id.place.clone()) {
            out.issue("junction-geometry");
        }
        let resolution = choices.get(&id.place).cloned();
        let mut link = Link {
            id: format!("J-{:04}", i + 1),
            detail: id.code,
            plan_label: line.label(),
            slab_key: slab_keys.get(&i).copied().cloned(),
            token: id.token,
            place: id.place,
            kind: line.kind,
            zones: line.zones.iter().map(|n| n + 1).collect(),
            parts: line.parts.clone(),
            metres: line.metres,
            ground,
            unheated,
            psi,
            origin,
            source,
            row: None,
            resolution,
        };
        if link.resolution.as_ref().is_some_and(|d| d.applied()) {
            link.origin = Origin::Resolved;
            link.psi = None;
        }
        if link.origin == Origin::Fallback {
            out.issue("bridge-fallback");
        }
        let psi = link.psi;
        let idx = out.joints.len();
        out.joints.push(link);
        let Some(psi) = psi else { continue };
        if ground {
            // The WB-PT ground table is display only. It receives data
            // from calc boden-terr(det), never from the outdoor table.
            continue;
        }
        let prefix = match origin {
            Origin::Demo => "Demo",
            Origin::Fallback => "A.11",
            _ => "BP",
        };
        let label = format!("{prefix} {}", line.kind.name(false));
        groups.entry((label, psi.to_bits())).or_default().push(idx);
    }
    if groups.len() > 31 {
        // Consolidate only identical coefficients, preserving total H and
        // all the occurrence-to-row links in the sidecar.
        let mut compact = BTreeMap::<(String, u64), Vec<usize>>::new();
        for ((_, psi), positions) in groups {
            compact
                .entry(("BP".into(), psi))
                .or_default()
                .extend(positions);
        }
        groups = compact;
    }
    ensure!(groups.len() <= 31, "Max. 31 ψ-Werte / valori ψ");
    for (i, ((name, psi), positions)) in groups.into_iter().enumerate() {
        let row = 12 + i;
        let mut length = 0.;
        let mut fallback = false;
        for index in positions {
            let part = &mut out.joints[index];
            part.row = Some(row);
            length += part.metres;
            fallback |= part.origin == Origin::Fallback;
        }
        let source = if fallback {
            "a11"
        } else if c.bridges.active {
            "model"
        } else {
            "example"
        };
        out.add(BRIDGE, &format!("C{row}"), name, source);
        out.add(BRIDGE, &format!("D{row}"), length, source);
        out.add(BRIDGE, &format!("E{row}"), f64::from_bits(psi), source);
    }
    Ok(())
}
