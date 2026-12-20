use super::*;
use schedule::schedule;

fn item(row: u32, price: f64, years: u32) -> Item {
    Item {
        row,
        name: "Test".into(),
        unit: Some(price),
        amount: Some(1.),
        years: Some(years),
        total: Some(price),
    }
}
#[test]
fn purchase_on_boundary_cancels_but_stays_visible() {
    let a = [item(56, 100., 10)];
    let c = schedule(&a, 30, 0.01, 0.02).unwrap();
    assert_eq!(c.len(), 31);
    assert_eq!(c[30].positions, [56]);
    assert!(c[30].residual < -100.);
    assert!(c[30].present.abs() < 1e-8);
    assert!(
        (c.iter().map(|x| x.present).sum::<f64>()
            - 100. * (1. + (1.01_f64 / 1.02).powi(10) + (1.01_f64 / 1.02).powi(20)))
        .abs()
            < 1e-8
    );
}
#[test]
fn residual_tracks_last_payment_in_each_lifetime() {
    let a = [item(9, 1500., 50), item(56, 200., 20), item(154, 100., 25)];
    let c = schedule(&a, 30, 0.02, 0.).unwrap();
    assert_eq!(c[0].base, 1800.);
    assert_eq!(c[20].positions, [56]);
    assert_eq!(c[25].positions, [154]);
    assert!(
        (c[30].residual + 600. + 100. * 1.02_f64.powi(20) + 80. * 1.02_f64.powi(25)).abs() < 1e-8
    );
    assert_eq!(c[20].discount, 1.);
    assert_eq!(checks::factor(0., 30), Some(30.));
    assert_eq!(checks::factor(0.5, 0), Some(0.));
    assert!(checks::factor(-0.02, 30).unwrap() > 30.);
}
#[test]
fn invalid_lifetime_does_not_create_free_replacements() {
    let mut a = [item(13, 0., 15)];
    for n in PERIODS {
        assert!(schedule(&a, n, 0., 0.).is_some());
    }
    assert!(schedule(&a, 33, 0., 0.).is_none());
    assert!(schedule(&a, 30, -1., 0.).is_none());
    assert!(schedule(&a, 30, 0., -1.).is_none());
    a[0].years = None;
    assert!(schedule(&a, 30, 0., 0.).is_none());
    a[0].years = Some(0);
    assert!(schedule(&a, 30, 0., 0.).is_none());
    a[0].years = Some(11);
    assert!(schedule(&a, 30, 0., 0.).is_none());
    a[0].years = Some(10);
    a[0].amount = None;
    assert!(schedule(&a, 30, 0., 0.).is_none());
}

#[test]
fn operating_subtotals_keep_labour_separate_from_hours() {
    let mut entry = Running {
        row: 10,
        name: String::new(),
        inputs: [Some(3.); 9],
        labour: Some(9.),
        annual: None,
    };
    for row in [10, 11, 12, 14, 15, 16, 19, 20, 21, 22, 23, 24, 25, 26, 27] {
        entry.row = row;
        let ignored = matches!(row, 11 | 15 | 20 | 23 | 26);
        assert_eq!(entry.excluded(), ignored.then_some(21.));
        assert_eq!(entry.annual_cost(), Some(if ignored { 9. } else { 30. }));
        for idx in 0..9 {
            assert_eq!(
                entry.contribution(idx),
                Some(if idx == 6 {
                    9.
                } else if ignored {
                    0.
                } else {
                    3.
                })
            );
        }
    }
    entry.row = 20;
    entry.inputs[..5].fill(None);
    entry.inputs[7..].fill(Some(0.));
    assert_eq!(entry.excluded(), None);
    assert_eq!(entry.annual_cost(), Some(9.));
    entry.labour = None;
    assert!(entry.annual_cost().is_none());
}

#[test]
#[ignore = "uses the local 1.3.7 template to isolate each of the 135 operating positions"]
fn operating_subtotals_by_source_row() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(|| -> Result<()> {
            let t = Template::load(None)?;
            let rows = services::rows(&t, services::BUDGET, 2);
            assert_eq!(rows.len(), 135);
            let mut labour_rows = vec![];
            for row in rows {
                let mut calc = t.book.calculation();
                let key = |col: char, n: u32| t.book.key(OPERATE, &format!("{col}{n}"));
                for col in 'F'..='N' {
                    calc.set(key(col, row)?, Value::Number(3.))?;
                }
                for col in 'F'..='N' {
                    let got = calc.value(key(col, 166)?);
                    let want = if col == 'L' {
                        9.
                    } else if labour_only(row) {
                        0.
                    } else {
                        3.
                    };
                    assert!(
                        got.same(&Value::Number(want), 1e-8, 1e-10),
                        "{col}{row}: {got} vs {want}"
                    );
                    if col == 'F' && got.same(&Value::Number(0.), 0., 0.) {
                        labour_rows.push(row);
                    }
                }
            }
            assert_eq!(labour_rows, [11, 15, 20, 23, 26]);
            Ok(())
        })?
        .join()
        .expect("Operating costs")
}
