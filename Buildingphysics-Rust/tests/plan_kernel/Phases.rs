// Appended to the temporary copy of phasen.rs. Exercise the same floor
// identities, split walls and deductions as the receiving project.
pub(crate) fn check_quantities(
    doc: &Doc,
    book: &Book,
    path: &std::path::Path,
) -> Result<(), String> {
    let old = &book.phases;
    old.validate()?;
    let new = Baseline::read(doc, book);
    new.validate()?;
    let report = Report::compare(old, &new);
    let sum = |stage| {
        report
            .rows
            .iter()
            .filter(|q| q.stage == stage)
            .map(|q| q.wall)
            .sum::<f64>()
    };
    let hg = |stage| {
        report
            .rows
            .iter()
            .filter(|q| q.stage == stage && !q.cut && q.item.kind.is_opening())
            .map(|r| width(&r.item) * r.item.height)
            .sum::<f64>()
    };
    println!(
        "Plan phases {} {:.8} {:.8} {:.8}",
        path.display(),
        sum(Stock),
        sum(Removed),
        sum(Added)
    );
    if let Some(file) = std::env::var_os("KH_PHASE_CHECK") {
        let totals: serde_json::Value =
            serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        for (stage, key) in [(Stock, "before"), (Removed, "removed"), (Added, "added")] {
            for (unit, n) in [("wall_m3", sum(stage)), ("opening_m2", hg(stage))] {
                let target = totals[key][unit].as_f64().unwrap();
                assert!(
                    (n - target).abs() < 1e-6,
                    "{key} {unit}: {n} instead of {target}"
                );
            }
        }
    }
    Ok(())
}
