//! Explicit DELPHIN adapters for local comparisons. The original files stay untouched.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::engine::hygro::Solver;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn curve(lines: &[&str], name: &str) -> Result<(usize, Vec<[f64; 2]>)> {
    let mut hits = lines.iter().enumerate().filter(|(_, l)| {
        l.split_once('=')
            .is_some_and(|(k, v)| k.trim() == "FUNCTION" && v.trim() == name)
    });
    let i = hits.next().with_context(|| format!("{name} fehlt"))?.0;
    ensure!(hits.next().is_none(), "Doppelte Tabelle {name}");
    let read = |j: usize| -> Result<Vec<f64>> {
        Ok(lines
            .get(j)
            .context("Kennlinie unvollständig")?
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()?)
    };
    let u = read(i + 1)?;
    let v = read(i + 2)?;
    ensure!(
        u.len() >= 2
            && u.len() == v.len()
            && u.iter().chain(&v).all(|a| a.is_finite())
            && u.windows(2).all(|a| a[0] < a[1]),
        "Ungültige Tabelle {name}"
    );
    Ok((i, u.into_iter().zip(v).map(|(x, y)| [x, y]).collect()))
}

fn retention(rows: &[[f64; 2]]) -> String {
    let col = |j: usize| {
        rows.iter()
            .map(|p| p[j].to_string())
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!("FUNCTION = Theta_l(pC)_de\n{}\n{}", col(0), col(1))
}
fn inverse(lines: &[&str]) -> Result<(String, Value)> {
    let (i, f) = curve(lines, "Theta_l(pC)_de")?;
    let (_, inv) = curve(lines, "pC(Theta_l)_de")?;
    ensure!(
        inv.windows(2).all(|a| a[1][1] < a[0][1])
            && inv[0][0] == 0.
            && inv.last().unwrap()[1] == 0.
            && inv[0][1] >= 8.,
        "Inverse ist nicht eindeutig oder unvollständig"
    );
    let r: Vec<_> = inv.iter().rev().map(|&[w, x]| [x, w]).collect();
    ensure!(
        f.iter().all(|q| (0.0..=1.).contains(&q[1]))
            && f[0][0] == 0.
            && (r[0][1] - f[0][1]).abs() < 1e-6
            && (r.last().unwrap()[0] - f.last().unwrap()[0]).abs() < 1e-6
            && f.last().unwrap()[1] == 0.,
        "Grenzen der M6-Tabellen widersprechen sich"
    );
    let mut delta = 0_f64;
    for &[x, y] in &f {
        let j = r.partition_point(|p| p[0] < x).clamp(1, r.len() - 1);
        let [a, b] = r[j - 1];
        let [c, d] = r[j];
        delta = delta.max((y - b - (x - a) * (d - b) / (c - a)).abs() * 1000.);
    }
    let mut out = lines[..i].join("\n");
    out.push('\n');
    out.push_str(&retention(&r));
    out.push('\n');
    out.push_str(&lines[i + 3..].join("\n"));
    Ok((
        out,
        json!({"inverse_points":r.len(),"forward_points":f.len(),"max_difference_at_forward_knots_kg_m3":delta,
 "forward_rises":f.windows(2).filter(|a|a[1][1]>a[0][1]).count()}),
    ))
}
fn rh(lines: &[&str]) -> Result<(String, Value)> {
    let (i, f) = curve(lines, "Theta_l(RH)")?;
    ensure!(
        f[0] == [0., 0.]
            && f.last().unwrap()[0] == 1.
            && f.windows(2).all(|a| a[0][1] < a[1][1])
            && f.last().unwrap()[1] <= 1.,
        "RH-Tabelle muss von 0 bis 1 streng steigen"
    );
    let mut flag = None;
    let mut zero_liquid = false;
    for (j, l) in lines.iter().enumerate() {
        if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "FLAGS" => {
                    ensure!(
                        v.trim() == "WATER_TIGHT" && flag.is_none(),
                        "Nur WATER_TIGHT"
                    );
                    flag = Some(j);
                }
                "FUNCTION" => ensure!(i == j, "Zusätzliche Funktionen nicht unterstützt"),
                "KLEFF" => {
                    let mut parts = v.split_whitespace();
                    ensure!(
                        !zero_liquid
                            && parts.next().context("KLEFF")?.parse::<f64>()? == 0.
                            && parts.next() == Some("s"),
                        "KLEFF = 0 s erforderlich"
                    );
                    zero_liquid = true;
                }
                _ => {}
            }
        }
    }
    let flag = flag.context("WATER_TIGHT fehlt")?;
    ensure!(
        zero_liquid && !lines.iter().any(|l| l.trim() == "[MOISTURE_TRANSPORT]"),
        "Erwartet wird eine reine RH-Kurve ohne Flüssigtransport"
    );
    // Sample the original linear RH segments on the solver's logarithmic pressure axis.
    let k = 1000. * 461.5 * 293.15;
    let mut rows = vec![[0., f.last().unwrap()[1]]];
    for q in f.windows(2).rev() {
        let [a, b] = q[0];
        let [c, d] = q[1];
        let x0 = if c == 1. { 0. } else { (-k * c.ln()).log10() };
        let x1 = if a == 0. { 12. } else { (-k * a.ln()).log10() };
        ensure!(x1 > x0, "RH außerhalb des Druckrasters");
        let n = ((x1 - x0) * 150.).ceil() as usize;
        for j in 1..n {
            let x = x0 + (x1 - x0) * j as f64 / n as f64;
            let w = b + (d - b) * ((-10_f64.powf(x) / k).exp() - a) / (c - a);
            if w > b && w < rows.last().unwrap()[1] {
                rows.push([x, w]);
            }
        }
        rows.push([x1, b]);
    }
    let mut out = Vec::new();
    for (j, l) in lines.iter().enumerate() {
        if j == flag {
            continue;
        } else if j == i {
            out.push(retention(&rows));
            out.push("FUNCTION = pC(Theta_l)_de".into());
            for col in [1, 0] {
                out.push(
                    rows.iter()
                        .rev()
                        .map(|q| q[col].to_string())
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
        } else if j != i + 1 && j != i + 2 {
            out.push(l.to_string());
        }
    }
    out.push("[MOISTURE_TRANSPORT]\nFUNCTION = lgKl(Theta_l)\n0 1\n-55 -55".into());
    Ok((
        out.join("\n"),
        json!({"rh_points":f.len(),"sampled_points":rows.len(),"liquid_log10":-55,"kelvin_ref_K":293.15,"interpolation":"linear RH"}),
    ))
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        args.len() >= 3,
        "m6vergleich PROJEKT NEUER_ORDNER INDEX:MODUS:DATEI ..."
    );
    let src = std::path::absolute(&args[0])?;
    let dest = std::path::absolute(&args[1])?;
    let mut p: Value = serde_json::from_slice(&fs::read(&src)?)?;
    let solver = Solver::local();
    let exe = solver.checked()?;
    fs::create_dir(&dest)?;
    let mut log = json!({"worker":solver.digest,"materials":{}});
    for spec in &args[2..] {
        let mut fields = spec.to_str().context("Dateiname")?.splitn(3, ':');
        let id: usize = fields.next().context("Index")?.parse()?;
        let mode = fields.next().context("Modus")?;
        let path = Path::new(fields.next().context("Datei")?);
        ensure!(
            p["materials"].get(id).is_some() && log["materials"].get(id.to_string()).is_none(),
            "Materialindex ungültig oder doppelt"
        );
        let raw = fs::read(path)?;
        let digest = format!("{:x}", Sha256::digest(&raw));
        let input = String::from_utf8_lossy(&raw);
        let lines: Vec<_> = input.lines().collect();
        let (text, info) = match mode {
            "strict" => (input.to_string(), json!({})),
            "inverse" => inverse(&lines)?,
            "rh" => rh(&lines)?,
            _ => anyhow::bail!("Modus strict, inverse oder rh erforderlich"),
        };
        let file = dest.join(format!("{id}.m6"));
        let audit = dest.join(format!("{id}.audit.json"));
        if mode == "strict" {
            fs::write(&file, &raw)?;
        } else {
            fs::write(&file, text)?;
        }
        let source = format!("DELPHIN M6 / {mode} / SHA256 {digest}");
        ensure!(
            Command::new(&exe)
                .arg("--m6-check")
                .arg(&file)
                .arg(&source)
                .arg(&audit)
                .status()?
                .success(),
            "M6-Prüfung gescheitert, Index {id}"
        );
        let a: Value = serde_json::from_slice(&fs::read(audit)?)?;
        ensure!(a["material"]["retention"].is_array(), "Kennlinie fehlt");
        p["materials"][id] = a["material"].clone();
        let output_hash = format!("{:x}", Sha256::digest(fs::read(&file)?));
        log["materials"][id.to_string()] = json!({"mode":mode,"source_sha256":digest,"output_sha256":output_hash,"conversion":info,"notes":a["material"]["import_notes"]});
    }
    for ptr in std::iter::once("/climate/csv".to_string())
        .chain((0..6).map(|i| format!("/boundaries/{i}/profile_csv")))
        .chain((0..6).map(|i| format!("/boundaries/{i}/rain_distribution_csv")))
    {
        if let Some(Value::String(v)) = p.pointer_mut(&ptr) {
            if !v.is_empty() {
                let path = src.parent().unwrap().join(&*v);
                ensure!(path.is_file(), "Klimadatei fehlt");
                *v = path.to_str().context("Pfad")?.into();
            }
        }
    }
    fs::write(dest.join("import.json"), serde_json::to_vec_pretty(&log)?)?;
    fs::write(dest.join("model.hygro.json"), serde_json::to_vec(&p)?)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    const INV: &str = "FUNCTION = Theta_l(pC)_de\n0 4 5 12\n0.7 0.02 0.023 0\nFUNCTION = pC(Theta_l)_de\n0 0.03 0.7\n12 4 0";
    const RH: &str = "FLAGS = WATER_TIGHT\nKLEFF = 0 s\n[MOISTURE_STORAGE]\nFUNCTION = Theta_l(RH)\n0 0.8 0.97 1\n0 0.000081 0.000116 0.9";
    #[test]
    fn uses_real_inverse_without_sorting_forward() {
        let (s, m) = inverse(&INV.lines().collect::<Vec<_>>()).unwrap();
        let lines = s.lines().collect::<Vec<_>>();
        assert_eq!(
            curve(&lines, "Theta_l(pC)_de").unwrap().1,
            vec![[0., 0.7], [4., 0.03], [12., 0.]]
        );
        assert_eq!(m["forward_rises"], 1);
        assert!(m["max_difference_at_forward_knots_kg_m3"].as_f64().unwrap() > 9.9);
    }
    #[test]
    fn bad_inverse_and_duplicates_fail() {
        for s in [
            INV.replace("12 4 0", "12 0 0"),
            INV.replace("0.03 0.7", "0.03 0.9"),
            format!("{INV}\n{INV}"),
            INV.replace("0 4 5 12", "0 4 NaN 12"),
        ] {
            assert!(inverse(&s.lines().collect::<Vec<_>>()).is_err());
        }
    }
    #[test]
    fn sampled_rh_has_equal_inverse_and_original_knots() {
        let (s, _) = rh(&RH.lines().collect::<Vec<_>>()).unwrap();
        let l = s.lines().collect::<Vec<_>>();
        let (_, r) = curve(&l, "Theta_l(pC)_de").unwrap();
        let (_, q) = curve(&l, "pC(Theta_l)_de").unwrap();
        assert!(r.windows(2).all(|a| a[0][1] > a[1][1]));
        assert!(r.iter().any(|a| a[1] == 0.000081));
        assert_eq!(r.len(), q.len());
        for (a, b) in r.iter().zip(q.iter().rev()) {
            assert_eq!(*a, [b[1], b[0]]);
        }
    }
    #[test]
    fn no_silent_transport_loss() {
        for s in [
            RH.replace("WATER_TIGHT", "WOOD"),
            RH.replace("0 s", "1 s"),
            RH.replace("0 s", "0 kg"),
            RH.replace("0.97", "97"),
            format!("{RH}\nFUNCTION = lgKv(Theta_l)"),
        ] {
            assert!(rh(&s.lines().collect::<Vec<_>>()).is_err());
        }
    }
}
