//! Local QA only. Lists mismatching addresses and numbers, never formulas.
use anyhow::{Context, Result};
use kionov_rechenblatt::{Book, Value};
use std::time::Instant;

fn main() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(run)?
        .join()
        .unwrap()
}
fn run() -> Result<()> {
    let t = Instant::now();
    let mut args = std::env::args().skip(1);
    let path = args.next().context("missing local workbook")?;
    let b = Book::open(path.as_ref())?;
    println!(
        "{} sheets, {} values, {} inputs in {:?}",
        b.sheets().len(),
        b.cells().count(),
        b.inputs().count(),
        t.elapsed()
    );
    let mut eval = b.calculation();
    let clean = |v: &Value| {
        if let Value::Text(s) = v {
            format!("string({})", s.len())
        } else {
            v.to_string()
        }
    };
    let mut outputs = Vec::new();
    let mut baseline = None;
    let mut require_match = false;
    let mut blocked_total = 0usize;
    for arg in args {
        if arg == "--require-match" {
            require_match = true;
            continue;
        }
        if let Some(path) = arg.strip_prefix("--compare=") {
            baseline = Some(Book::open(path.as_ref())?);
            continue;
        }
        if let Some(path) = arg.strip_prefix("--inputs=") {
            let mut used = 0;
            let mut blocked = 0;
            for line in std::fs::read_to_string(path)?.lines() {
                let mut fields = line.splitn(3, '\t');
                let (name, addr) = fields
                    .next()
                    .unwrap()
                    .rsplit_once('!')
                    .context("Input address")?;
                let k = b.key(name, addr)?;
                let typ = fields.next().context("Input type")?;
                let text = fields.next().context("Input")?;
                let v = match typ {
                    "NoneType" if text == "None" => Value::Empty,
                    "bool" if text == "True" || text == "False" => Value::Bool(text == "True"),
                    "str" => Value::from(text),
                    _ => Value::Number(text.parse()?),
                };
                if b.stored(k) == v {
                    continue;
                }
                if let Err(e) = eval.set(k, v) {
                    blocked += 1;
                    if blocked <= 12 {
                        println!("{e}")
                    }
                } else {
                    used += 1
                }
            }
            blocked_total += blocked;
            println!("{used} changed, {blocked} blocked");
            continue;
        }
        let (sheet, cell) = arg.rsplit_once('!').context("Expected Sheet!A1")?;
        if cell == "*" {
            let id = b.sheet_id(sheet).context("Unknown sheet")?;
            let mut keys: Vec<_> = b
                .cells()
                .filter(|k| k.sheet == id && b.is_formula(*k))
                .collect();
            keys.sort_unstable();
            for k in keys {
                eval.value(k);
            }
        } else if let Some((addr, text)) = cell.split_once('=') {
            let k = b.key(sheet, addr)?;
            let v = text
                .parse::<f64>()
                .map(Value::from)
                .unwrap_or_else(|_| Value::from(text));
            eval.set(k, v)?;
        } else {
            outputs.push(b.key(sheet, cell)?);
        }
    }
    let comparison = baseline.as_ref().unwrap_or(&b);
    let mapping = b
        .sheets()
        .iter()
        .map(|name| {
            comparison
                .sheet_id(name)
                .with_context(|| format!("Missing worksheet {name}"))
        })
        .collect::<Result<Vec<_>>>()?;
    let mapped = |k: kionov_rechenblatt::Key| kionov_rechenblatt::Key {
        sheet: mapping[k.sheet as usize],
        ..k
    };
    for k in outputs {
        let value = eval.value(k);
        let target = comparison.stored(mapped(k));
        println!(
            "{} {} expected {} {} [{}]",
            b.label(k),
            clean(&value),
            clean(&target),
            if value.same(&target, 1e-7, 1e-10) {
                "ok"
            } else {
                "!!"
            },
            eval.calculated()
        );
    }
    if let Some((key, e)) = eval.first_failure() {
        println!("Failure {} {e}", b.label(*key));
    }
    // The disabled in-workbook diagnostic cannot report external mismatches.
    // Keep an ordered, bounded sample for each sheet, including --compare.
    let mut samples = std::collections::BTreeMap::<_, std::collections::BTreeMap<_, _>>::new();
    let mut counts = std::collections::BTreeMap::new();
    for (k, v) in eval.compared() {
        let cell = mapped(k);
        let stored = comparison.stored(cell);
        if !comparison.is_formula(cell) || !v.same(&stored, 1e-7, 1e-10) {
            let group = samples.entry(k.sheet).or_default();
            group.insert(k, (v.clone(), stored));
            if group.len() > 5 {
                group.pop_last();
            }
            *counts
                .entry(b.sheets()[k.sheet as usize].to_owned())
                .or_insert(0usize) += 1;
        }
    }
    // With --compare, the in-workbook diagnostic is disabled. Count the
    // external workbook checks instead of reporting a spurious zero.
    let mismatched = counts.values().sum::<usize>();
    println!(
        "{} computed, {} differences, {:?}",
        eval.calculated(),
        mismatched,
        t.elapsed()
    );
    println!("{counts:?}");
    for group in samples.values() {
        for (key, (actual, expected)) in group {
            println!(
                "{} {} expected {}",
                b.label(*key),
                clean(actual),
                clean(expected)
            );
            if let (Value::Text(a), Value::Text(b)) = (actual, expected) {
                println!(
                    "separator={} lengths of numeric fields {:?} {:?}",
                    a.replace('.', ",") == **b,
                    a.split(|c: char| !c.is_ascii_digit())
                        .filter(|s| !s.is_empty())
                        .map(str::len)
                        .collect::<Vec<_>>(),
                    b.split(|c: char| !c.is_ascii_digit())
                        .filter(|s| !s.is_empty())
                        .map(str::len)
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    if require_match {
        anyhow::ensure!(
            eval.calculated() > 0
                && blocked_total == 0
                && mismatched == 0
                && eval.first_failure().is_none(),
            "Expected stored results for every evaluated cell"
        );
    }
    Ok(())
}
