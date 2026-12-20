use super::*;

/// Returns false for the existing named-results view.
pub(super) fn page(
    ui: &mut Ui,
    mut r: Rect,
    l: Lang,
    check: &kh::Comparison,
    view: &mut usize,
) -> bool {
    let Some(audit) = &check.cells else {
        return false;
    };
    let mut labels = vec![
        l.t("Kennwerte", "Indicatori"),
        l.t("Statische Blätter", "Fogli statici"),
        l.t("Hilfszellen", "Celle ausiliarie"),
    ];
    if audit.total.differences() > 0 {
        labels.push(l.t("Zellabweichungen", "Celle discordanti"));
    }
    let numbers = labels.len();
    if check.precision.is_some() {
        labels.push(l.t("Zahlen", "Numeri"));
    }
    let structure = labels.len();
    if check.structure.is_some() {
        labels.push(l.t("Formeln", "Formule"));
    }
    if r.width() < 704. && labels.len() > 4 {
        labels[1] = l.t("Statik", "Statica");
        labels[2] = l.t("Hilfszellen", "Ausiliari");
        if audit.total.differences() > 0 {
            labels[3] = l.t("Differenzen", "Differenze");
        }
    }
    if *view >= labels.len() {
        *view = 0;
    }
    if let Some(i) = tabs(
        ui,
        boxat(r.left(), r.top(), r.width(), 34.),
        "kh-137-cell-view",
        &labels,
        *view,
    ) {
        *view = i;
    }
    r.min.y += 41.;
    if *view == 0 {
        return false;
    }
    if let Some(f) = &check.structure
        && *view == structure
    {
        formulas::page(ui, r, l, f);
        return true;
    }
    if let Some(trace) = &check.precision
        && *view == numbers
    {
        let mut rows = vec![vec![
            l.t("Übergabe", "Trasferimento").to_string(),
            if trace.windows_decimal {
                "PowerShell 5.1".into()
            } else {
                l.t("Prüfen", "Verificare").into()
            },
            format!("{} {}", trace.inputs.len(), l.t("Zahlen", "numeri")),
        ]];
        rows.push(vec![
            l.t("Zellabweichungen", "Celle discordanti").into(),
            l.t("Direkt", "Diretto").into(),
            audit.total.differences().to_string(),
        ]);
        if let Some(a) = &trace.control {
            rows.push(vec![
                l.t("Rundungsprobe", "Prova arrotondamento").into(),
                format!("{} {}", a.total.evaluated, l.t("Zellen", "celle")),
                format!(
                    "{} {}",
                    a.total.differences(),
                    l.t("Abweichungen", "differenze")
                ),
            ]);
        }
        let number = |x: f64| x.to_string().replace('.', ",");
        for input in &trace.inputs {
            rows.push(vec![
                input.address.clone(),
                number(input.local),
                number(input.saved),
            ]);
        }
        table(
            ui,
            r,
            "kh-137-cell-numbers",
            &[
                (l.t("Eingabezelle", "Cella di input"), 0.40),
                ("KIONOV", 0.30),
                ("XLSM", 0.30),
            ],
            &rows,
            None,
        );
        return true;
    }
    if *view == 3 {
        let mut rows = vec![];
        let rounding = check.control_agrees();
        for sheet in &audit.sheets {
            for x in &sheet.examples {
                rows.push(vec![
                    sheet.sheet.clone(),
                    x.address.clone(),
                    if rounding {
                        l.t("Rundung im Exporttext", "Testo XML arrotondato").into()
                    } else {
                        x.reason.label(l).into()
                    },
                    x.difference
                        .map(|v| format!("{v:.5e}").replace('.', ","))
                        .unwrap_or_else(|| "–".into()),
                ]);
            }
            let remaining = sheet
                .counts
                .differences()
                .saturating_sub(sheet.examples.len());
            if remaining > 0 {
                rows.push(vec![
                    sheet.sheet.clone(),
                    "…".into(),
                    format!("+ {remaining} {}", l.t("weitere", "altre")),
                    "".into(),
                ]);
            }
        }
        table(
            ui,
            r,
            "kh-137-cell-issues",
            &[
                (l.t("Blatt", "Foglio"), 0.34),
                (l.t("Zelle", "Cella"), 0.13),
                (l.t("Hinweis", "Nota"), 0.35),
                ("Δ", 0.18),
            ],
            &rows,
            None,
        );
        return true;
    }
    let full = *view == 1;
    let mut sheets = audit
        .sheets
        .iter()
        .filter(|s| s.expected.is_some() == full)
        .collect::<Vec<_>>();
    sheets.sort_by_key(|s| s.counts.differences() == 0);
    let mut total = [0; 5];
    let row = |name: String, values: [usize; 5]| {
        let mut v = vec![name];
        v.extend(values.map(|x| x.to_string()));
        v
    };
    let mut rows = vec![];
    for s in &sheets {
        let c = &s.counts;
        let values = [
            c.evaluated,
            c.values(),
            c.blank,
            c.same_errors,
            c.differences(),
        ];
        for (sum, n) in total.iter_mut().zip(values) {
            *sum += n;
        }
        rows.push(row(s.sheet.clone(), values));
    }
    rows.insert(
        0,
        row(
            format!(
                "{} {}",
                sheets.len(),
                if full {
                    l.t("Blätter", "fogli")
                } else if sheets.iter().all(|s| s.complete_helper) {
                    l.t("ganze Hilfsblätter", "fogli ausiliari interi")
                } else {
                    l.t("Hilfsblätter", "fogli ausiliari")
                }
            ),
            total,
        ),
    );
    let key = if full {
        "kh-137-cell-full"
    } else {
        "kh-137-cell-helpers"
    };
    let cols = if r.width() < 720. {
        [
            (l.t("Blatt", "Foglio"), 0.31),
            ("Σ", 0.16),
            (l.t("Gleich", "Uguali"), 0.16),
            (l.t("Leer", "Vuote"), 0.14),
            (l.t("Fehler =", "Errori ="), 0.14),
            ("Δ", 0.09),
        ]
    } else {
        [
            (l.t("Blatt", "Foglio"), 0.32),
            (l.t("Berechnet", "Calcolate"), 0.14),
            (l.t("Gleiche Werte", "Valori uguali"), 0.15),
            (l.t("Leer", "Vuote"), 0.10),
            (l.t("Gleiche Fehler", "Errori uguali"), 0.16),
            (l.t("Abweichend", "Discordanti"), 0.13),
        ]
    };
    table(ui, r, key, &cols, &rows, None);
    true
}
