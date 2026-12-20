use super::*;

/// Recover only assignments made by this feature. A later edit made in the
/// component picker takes precedence and is not reverted.
pub fn base(c: &Case) -> Result<Bindings> {
    let mut b = c.parts.clone();
    if let Some(s) = c
        .kh_static
        .as_ref()
        .map(|s| &s.stock)
        .filter(|s| !s.empty())
    {
        for q in &s.items {
            let original = s
                .originals
                .get(&q.product)
                .context("C · Original / Originale")?;
            let (changed, _) = create(original, q)?;
            let id = changed.part.key();
            for key in &q.targets {
                if b.assignments.get(key) == Some(&id) {
                    ensure!(
                        b.products.get(&id) == Some(&changed),
                        "C · Geänderte Fassung / Versione modificata · {key}"
                    );
                    b.set(key, original).map_err(anyhow::Error::msg)?;
                }
            }
        }
        b.prune();
        b.check().map_err(anyhow::Error::msg)?;
    }
    Ok(b)
}
fn selected(items: &[Entry]) -> Result<()> {
    ensure!(
        items.len() <= 2048 && items.iter().map(|q| q.targets.len()).sum::<usize>() <= 50000,
        "Anhang C · Umfang / Dimensioni"
    );
    let mut seen = BTreeSet::new();
    for q in items {
        ensure!(
            !generated(&q.product),
            "Anhang C · Quellversion wählen / Selezionare la versione di origine"
        );
        for key in &q.targets {
            ensure!(
                seen.insert(key),
                "C · Doppelte Zuordnung / Doppia assegnazione · {key}"
            );
        }
    }
    Ok(())
}
fn claims(c: &Case, s: &Survey) -> Result<Vec<Record>> {
    selected(&s.items)?;
    let mut records = vec![];
    let mut keys = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for q in &s.items {
        let original = s
            .originals
            .get(&q.product)
            .context("C · Ausgangsbauteil / Elemento originale")?;
        keys.insert(&q.product);
        let (part, record) = create(original, q)?;
        ensure!(
            c.parts.products.get(&record.revision) == Some(&part),
            "C · Version prüfen / Verificare versione · {}",
            record.revision
        );
        for key in &q.targets {
            ensure!(
                c.parts.assignments.get(key) == Some(&record.revision),
                "C · Zuordnung prüfen / Verificare assegnazione · {key}"
            );
            targets.insert(key);
        }
        records.push(record);
    }
    ensure!(
        keys.len() == s.originals.len(),
        "C · Quelldaten prüfen / Verificare le fonti"
    );
    for (key, id) in &c.parts.assignments {
        if generated(id) {
            ensure!(
                targets.contains(key),
                "C · Unbelegte Position / Posizione senza origine · {key}"
            );
        }
    }
    Ok(records)
}
pub(super) fn records(c: &Case, s: &Survey) -> Result<Vec<Record>> {
    if s.empty() && !c.parts.products.keys().any(|id| generated(id)) {
        return Ok(vec![]);
    }
    claims(c, s)
}
fn generated(id: &str) -> bool {
    id.starts_with("KH-C")
        && id.len() == 18
        && id.ends_with("@1")
        && id.as_bytes()[4..16].iter().all(u8::is_ascii_hexdigit)
}
/// Build on a private candidate. Callers replace the case only when the
/// complete candidate has passed all checks, including the geometry binding.
pub fn prepare(c: &Case, settings: &mut Settings) -> Result<Case> {
    let mut next = c.clone();
    let s = &mut settings.stock;
    selected(&s.items)?;
    let mut b = base(c)?;
    s.originals.clear();
    for q in &s.items {
        let original = b
            .products
            .get(&q.product)
            .with_context(|| format!("C · {}", q.product))?;
        let (part, _) = create(original, q)?;
        s.originals
            .entry(q.product.clone())
            .or_insert_with(|| original.clone());
        for key in &q.targets {
            ensure!(
                b.assignments.get(key) == Some(&q.product),
                "C · Ausgangsbauteil / Elemento originale · {key}"
            );
            b.set(key, &part).map_err(anyhow::Error::msg)?;
        }
    }
    b.prune();
    next.set_parts(b)?;
    next.verify_parts()?;
    claims(&next, s)?;
    next.kh_static = Some(settings.clone());
    Ok(next)
}
pub fn source_id<'a>(s: &'a Survey, id: &str) -> Option<&'a str> {
    if !generated(id) {
        return None;
    }
    s.items.iter().find_map(|q| {
        let old = s.originals.get(&q.product)?;
        (create(old, q).ok()?.1.revision == id).then_some(q.product.as_str())
    })
}
