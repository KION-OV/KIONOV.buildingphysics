//! Human-readable supporting tables plus the exact, reusable revisions behind a report.
use super::*;
use crate::library::components::{Catalogue, Spec};

fn text_field(q: &str) -> String {
    if q.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{q}")
    } else {
        q.into()
    }
}
fn table(file: &Path, rows: Vec<Vec<String>>) -> Result<()> {
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    for row in rows {
        csv.write_record(row)?;
    }
    let bytes = csv.into_inner()?;
    store::write(file, &[&[239u8, 187, 191][..], &bytes].concat())
}

/// A material code is local to a catalogue. Distinct supplier catalogues can
/// legitimately define the same code. Split those exports instead of merging
/// the material or changing a fixed revision.
fn encode(items: &[&Spec], files: &mut Vec<Vec<u8>>) -> Result<()> {
    let encoded = Catalogue::from_specs(items.iter().copied())
        .and_then(|b| serde_json::to_vec_pretty(&b).map_err(|e| e.to_string()))
        .and_then(|bytes| Catalogue::parse(&bytes).map(|_| bytes));
    match encoded {
        Ok(b) => files.push(b),
        Err(_) if items.len() > 1 => {
            let (a, b) = items.split_at(items.len() / 2);
            encode(a, files)?;
            encode(b, files)?;
        }
        Err(msg) => anyhow::bail!("{msg}"),
    }
    Ok(())
}
pub(super) fn write(dir: &Path, c: &Case, l: Lang) -> Result<()> {
    let title = l.t("Aufbau und Version", "Tipo e versione");
    let row = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut spectra = vec![row(&[
        title,
        "Hz",
        "R [dB]",
        "Ln [dB]",
        l.t("α innen, unten oder B", "α interna, sotto o B"),
        l.t("α oben oder A", "α sopra o A"),
        l.t("Prüfquelle", "Rapporto di prova"),
    ])];
    let mut layers = vec![row(&[
        title,
        l.t("Lage", "Strato"),
        l.t("Weg", "Percorso"),
        l.t("Flächenanteil", "Frazione"),
        "d [mm]",
        "ID",
        l.t("Material", "Materiale"),
        "λ [W/(mK)]",
        "ρ [kg/m³]",
        "c [J/(kgK)]",
        "μ",
        "Rsi [m²K/W]",
        "Rse [m²K/W]",
        l.t("Materialquelle", "Fonte materiale"),
    ])];
    let all = c.parts.products.values().collect::<Vec<_>>();
    for &s in &all {
        let p = &s.part;
        let key = text_field(&p.key());
        let [a, b] = s.absorption_sides();
        for (i, hz) in BANDS.iter().enumerate() {
            let val = |v: Option<[f64; 7]>| v.map_or_else(String::new, |v| l.num(v[i], 5));
            spectra.push(vec![
                key.clone(),
                hz.to_string(),
                val(p.r_db),
                val(p.ln_db),
                val(a),
                val(b),
                text_field(p.acoustic_source.as_deref().unwrap_or_default()),
            ]);
        }
        for (i, ply) in p.layers.iter().enumerate() {
            let mut add = |id: &str, which: &str, fraction: f64| {
                let mat = &s.materials[id];
                let (de, it) = mat.name.split_once(" / ").unwrap_or((&mat.name, &mat.name));
                layers.push(vec![
                    key.clone(),
                    (i + 1).to_string(),
                    which.into(),
                    l.num(fraction, 6),
                    l.num(ply.mm, 5),
                    text_field(id),
                    text_field(l.t(de, it)),
                    l.num(mat.lambda, 6),
                    l.num(mat.rho, 3),
                    l.num(mat.cp, 3),
                    l.num(mat.mu, 5),
                    l.num(p.rsi, 5),
                    l.num(p.rse, 5),
                    text_field(&mat.source),
                ]);
            };
            let fraction = ply.parallel.as_ref().map_or(0., |b| b.fraction);
            add(&ply.material, l.t("Grundmaterial", "Base"), 1. - fraction);
            if let Some(b) = &ply.parallel {
                add(&b.material, l.t("Parallel", "Parallelo"), fraction);
            }
        }
    }
    table(
        &dir.join(l.t("Schallwerte-DE.csv", "Dati-acustici-IT.csv")),
        spectra,
    )?;
    if layers.len() > 1 {
        table(&dir.join(l.t("Schichten-DE.csv", "Strati-IT.csv")), layers)?;
    }
    let mut files = Vec::new();
    encode(&all, &mut files)?;
    for (i, b) in files.iter().enumerate() {
        let base = l.t("Bauteilbibliothek", "Libreria-elementi");
        let name = if files.len() == 1 {
            format!("{base}.json")
        } else {
            format!("{base}-{:03}.json", i + 1)
        };
        store::write(&dir.join(name), b)?;
    }
    Ok(())
}
