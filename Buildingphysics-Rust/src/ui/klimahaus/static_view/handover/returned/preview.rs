use super::*;
use imported::roundtrip::preview::{Preview, Source};

fn label(source: Source, l: Lang) -> &'static str {
    match source {
        Source::PublicUse => l.t("Öffentliche Nutzung J6", "Uso pubblico J6"),
        Source::RenewableFactor => l.t(
            "Fernwärme · Faktor erneuerbar K189",
            "Teleriscaldamento · Fattore rinnovabile K189",
        ),
        Source::EfficientDistrict => l.t(
            "Effiziente Fernwärme L191",
            "Teleriscaldamento efficiente L191",
        ),
        _ => source.label(l),
    }
}

pub(super) fn lost_inputs(ui: &mut Ui, rep: &Report, l: Lang) {
    let Some(full) = &rep.roundtrip else {
        return;
    };
    let items = full
        .fields
        .iter()
        .filter_map(|f| {
            let source = f.missing_declaration(rep.layout)?;
            Some(format!("{}   {}", label(source, l), cell(&f.original, l)))
        })
        .collect::<Vec<_>>();
    if !items.is_empty() {
        let intro = l.t(
            "Im Import fehlen diese Originalangaben",
            "Dati originali assenti dopo l’importazione",
        );
        note(ui, &format!("{intro}\n{}", items.join("\n")), true);
    }
}

pub(super) fn summary(ui: &mut Ui, l: Lang, p: &Preview) {
    text(
        ui,
        l.t(
            "Probe mit ergänzten Eingaben. Alle Dateien bleiben unverändert.",
            "Prova con i dati integrati. Tutti i file restano invariati.",
        ),
    );
    if !p.blocked.is_empty() {
        let n = p.blocked.len();
        let fields = p
            .blocked
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        note(
            ui,
            &format!(
                "{}   {n}   ·   {fields}",
                l.t("Separat prüfen", "Verificare separatamente")
            ),
            true,
        );
    }
    let Some(last) = p.stages.last() else {
        return;
    };
    let check = format!(
        "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
        last.equal,
        l.t("wie im Original", "come in origine"),
        last.different,
        l.t("abweichend", "diversi"),
        last.errors,
        l.t("gleiche Fehler", "errori uguali"),
        last.empty,
        l.t("beide leer", "entrambi vuoti")
    );
    note(ui, &check, last.different + last.errors + last.empty > 0);
}

pub(super) fn steps(ui: &mut Ui, l: Lang, full: &imported::roundtrip::Audit, p: &Preview) {
    if p.stages.is_empty() {
        return;
    }
    if let Some(cost) = &full.costs
        && let (Some(a), Some(b)) = (cost.original_total, cost.imported_total)
    {
        text(
            ui,
            &format!(
                "{}   {} €   ·   {}   {} €",
                l.t("Original", "Originale"),
                l.num(a, 2),
                l.t("Import", "Importazione"),
                l.num(b, 2)
            ),
        );
    }
    for stage in &p.stages {
        let change = p.changes.iter().find(|c| c.source == stage.source);
        let label = match stage.source {
            Source::Transfer => format!(
                "+ {} {}",
                stage.added,
                l.t("Kostenfelder aus XLSX", "dati di costo da XLSX")
            ),
            Source::MarketRate => format!(
                "+ {}   {} %",
                l.t("Marktzins D22", "Tasso D22"),
                l.num(
                    100. * change.and_then(|c| c.value.number()).unwrap_or_default(),
                    3
                )
            ),
            Source::PublicUse | Source::RenewableFactor | Source::EfficientDistrict => format!(
                "+ {}   {}",
                label(stage.source, l),
                value(&change.map(|c| c.value.clone()), l)
            ),
            Source::Area => format!(
                "+ {}   {} m²",
                l.t("PV-Fläche J40", "Superficie FV J40"),
                l.num(change.and_then(|c| c.value.number()).unwrap_or_default(), 4)
            ),
        };
        let result = if stage.source == Source::Area {
            stage
                .item("pv_verification")
                .map(|r| match cell(&r.value, l).to_lowercase().as_str() {
                    "soddisfatto" => l.t("G45 · PV erfüllt", "G45 · FV soddisfatto").to_owned(),
                    "non soddisfatto" => l
                        .t("G45 · PV nicht erfüllt", "G45 · FV non soddisfatto")
                        .to_owned(),
                    _ => cell(&r.value, l),
                })
        } else if matches!(
            stage.source,
            Source::RenewableFactor | Source::EfficientDistrict
        ) {
            stage
                .item("renewable")
                .and_then(|r| r.value.value.as_ref()?.number())
                .map(|x| format!("{} {} kWh/a", l.t("erneuerbar", "rinnovabile"), l.num(x, 2)))
        } else if stage.source == Source::PublicUse {
            Some(format!(
                "{} {}",
                stage.different,
                l.t("Abweichungen zum Original", "differenze dall’originale")
            ))
        } else {
            stage
                .item("global_cost")
                .and_then(|r| r.value.value.as_ref()?.number())
                .map(|x| format!("{} €", l.num(x, 2)))
        };
        text(
            ui,
            &format!("{label}   →   {}", result.as_deref().unwrap_or("–")),
        );
    }
    text(ui,l.t("Werte aus dem Import → nach Ergänzung. Der Vergleich bezieht sich auf das Original. Offene Eingaben und Nachweise separat prüfen.","Dati importati → dati integrati. Il confronto si riferisce all’originale. Verificare a parte le altre voci e la documentazione."));
}
