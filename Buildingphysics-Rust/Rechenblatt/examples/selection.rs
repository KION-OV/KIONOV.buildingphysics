//! Smoke test for local dropdowns. Does not export the site catalogue.
use anyhow::Result;
use kionov_rechenblatt::{Book, Control, Value};
fn main() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(run)?
        .join()
        .unwrap()
}
fn run() -> Result<()> {
    let b = Book::open(std::env::args().nth(1).unwrap().as_ref())?;
    let sheet = "Objektdaten - dati dell'oggetto";
    let key = |s| b.key(sheet, s).unwrap();
    let mut e = b.calculation();
    if std::env::args().any(|a| a == "--shading") {
        let sh = "Verschattung-ombreggiatura";
        let position = b.key(sh, "D12")?;
        for (i, v) in e.options(position)?.into_iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            e.set(position, v.clone())?;
            let types = e.options(b.key(sh, "E12")?).unwrap_or_default();
            println!("{i} · {v} · {types:?}");
        }
        for (sheet, label) in [
            (sh, "AL7"),
            (sh, "K12"),
            (sh, "F12"),
            (sh, "G12"),
            ("Fenster-finestre", "AY47"),
        ] {
            let key = b.key(sheet, label)?;
            println!(
                "{label} {:?} {:?} {:?}",
                b.control(key),
                b.stored(key),
                e.options(key)
            );
        }
        return Ok(());
    }
    if std::env::args().any(|a| a == "--audit") {
        let mut keys: Vec<_> = b
            .inputs()
            .filter(|k| b.control(*k).is_some() && !b.stored(*k).is_empty())
            .collect();
        keys.sort_unstable();
        let (mut n, mut failures) = (0, 0);
        for k in keys {
            let v = b.stored(k);
            let kind = b.control(k).unwrap();
            let options = e.options(k);
            let ok = match kind {
                Control::Checkbox => matches!(v, Value::Bool(_)),
                Control::Radio => v.number().is_some_and(|x| x.fract() == 0. && x > 0.),
                Control::Dropdown => options.as_ref().is_ok_and(|items| {
                    v.number()
                        .is_some_and(|x| x.fract() == 0. && x > 0. && x <= items.len() as f64)
                }),
                Control::List => options
                    .as_ref()
                    .is_ok_and(|items| items.iter().any(|q| q.same(&v, 1e-8, 1e-8))),
            };
            if !ok {
                if failures < 24 {
                    println!(
                        "{} {kind:?} {:?} {:?}",
                        b.label(k),
                        v.number(),
                        options.as_ref().map(Vec::len)
                    );
                }
                failures += 1;
            }
            n += 1;
        }
        println!("{n} populated controls, {failures} to review");
        return Ok(());
    }
    for s in ["I15", "I16", "I17", "I6", "I7", "I8", "I9", "I10", "I11"] {
        println!(
            "{} {:?} options {:?}",
            s,
            b.control(key(s)),
            e.options(key(s)).map(|l| l.len())
        );
    }
    for i in if std::env::args().any(|a| a == "--quick") {
        2..=3
    } else {
        1..=4
    } {
        e.set(key("I15"), Value::Number(i as f64))?;
        let provinces = e.options(key("I16"));
        println!("Group {i} provinces {:?}", provinces.as_ref().map(Vec::len));
        let p = if i == 1 { provinces?.len() } else { 1 };
        let mut count = 0;
        let mut valid = 0;
        for id in 1..=p {
            if i == 1 {
                e.set(key("I16"), (id as f64).into())?;
            }
            let cities = e.options(key("I17"))?;
            count += cities.len();
            if i == 1 && id % 10 == 0 {
                println!("Province {id}");
            }
            for (j, name) in cities.iter().enumerate() {
                if !matches!(name,Value::Text(t) if !t.trim().is_empty()) {
                    continue;
                }
                if j == 0 || j + 1 == cities.len() {
                    e.set(key("I17"), ((j + 1) as f64).into())?;
                    anyhow::ensure!(
                        &e.value(key("J17")) == name,
                        "Wrong municipality {i}, {id}, {j}"
                    );
                }
                valid += 1;
            }
        }
        println!("{i} list {count} valid {valid}");
    }
    let sh = "Verschattung-ombreggiatura";
    let k = b.key(sh, "D12")?;
    let options = e.options(k)?;
    println!("shading {:?}", options.len());
    for (i, v) in options.iter().enumerate() {
        if v.is_empty() {
            continue;
        }
        e.set(k, v.clone())?;
        println!(
            "{i} -> {} {:?}",
            v.to_string().len(),
            e.options(b.key(sh, "E12")?)
                .map(|l| l.iter().map(|x| x.to_string().len()).collect::<Vec<_>>())
        );
    }
    Ok(())
}
