//! Include a trace for every line, including positions without a section.
//! Combine equal geometries only when both sets of boundary data agree.
use super::map::Map;
use super::*;
use crate::klimahaus::static137::{ResultSet, adjacent};
use crate::pdf::junction::Pages;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Serialize, Debug, Default)]
pub struct Coverage {
    pub positions: usize,
    pub calculated: usize,
    pub converged: usize,
    pub sections: usize,
    pub below_minimum: usize,
    pub compared: usize,
    pub a11_compared: usize,
    pub below_a11: usize,
    pub skipped: usize,
    pub benchmark_passed: bool,
    pub used_for_deduction: bool,
}

#[derive(Serialize)]
pub struct Position<'a> {
    pub id: &'a str,
    pub detail: &'a str,
    pub place: &'a str,
    pub token: &'a str,
    pub minimum: Option<f64>,
    pub declared: Option<f64>,
    pub psi_in_balance: Option<f64>,
    pub section: Option<String>,
    pub reason: Option<String>,
    pub below_minimum: Option<bool>,
    pub a11_minimum: Option<f64>,
    pub below_a11: Option<bool>,
}
#[derive(Serialize)]
pub struct Entry {
    pub id: String,
    pub positions: Vec<usize>,
    pub model: Model,
    pub results: Result2d,
    #[serde(skip)]
    pub map: Map,
}
#[derive(Serialize)]
pub struct Report<'a> {
    pub schema: &'static str,
    pub scope: &'a str,
    pub preview_only: bool,
    pub positions: Vec<Position<'a>>,
    pub sections: Vec<Entry>,
    pub coverage: Coverage,
}

pub fn export(
    sub: &Path,
    c: &Case,
    cfg: &Settings,
    r: &ResultSet,
    caption: &str,
    l: Lang,
    benchmark: bool,
) -> Result<Option<Coverage>> {
    let Some(s) = &r.review.joints else {
        return Ok(None);
    };
    let view = adjacent::thermal(c, cfg);
    let pass = series::evaluate(
        &view,
        cfg,
        s,
        &r.review.ground,
        l,
        benchmark,
        &Cancel::default(),
        |i, model, solution| Entry {
            id: format!("FEM-{:03}", i + 1),
            positions: Vec::new(),
            map: Map::render(&model, &solution.field),
            model,
            results: solution.result,
        },
        |_| {},
    )?;
    let a11_minimum = a11_limit(s, r);
    let mut report = Report {
        schema: "kionov.klimahaus.fem/1",
        scope: &r.review.scope,
        preview_only: true,
        positions: vec![],
        sections: pass.sections,
        coverage: Coverage {
            positions: s.rows.len(),
            benchmark_passed: benchmark,
            ..Default::default()
        },
    };
    for (row, checked) in s.rows.iter().zip(pass.rows) {
        let q = &row.link;
        let mut p = Position {
            id: &q.id,
            detail: &q.detail,
            place: &q.place,
            token: &q.token,
            minimum: row.minimum,
            declared: row.surface,
            psi_in_balance: q.psi,
            section: None,
            reason: None,
            below_minimum: None,
            a11_minimum,
            below_a11: None,
        };
        match &checked.section {
            Ok(ix) => {
                let entry = &mut report.sections[*ix];
                entry.positions.push(report.positions.len());
                report.coverage.calculated += 1;
                p.section = Some(entry.id.clone());
                if let Some(samples) = checked.samples {
                    report.coverage.converged += 1;
                    p.reason = samples
                        .warning(l, p.minimum, p.a11_minimum)
                        .map(str::to_owned);
                    p.below_minimum = checked.below(p.minimum);
                    if p.below_minimum.is_some() {
                        report.coverage.compared += 1;
                    }
                    p.below_a11 = checked.below(p.a11_minimum);
                    if let Some(below) = p.below_a11 {
                        report.coverage.a11_compared += 1;
                        report.coverage.below_a11 += usize::from(below);
                    }
                    if p.below_minimum == Some(true) {
                        report.coverage.below_minimum += 1;
                    }
                } else {
                    p.reason = Some(l.t("Netz verfeinern.", "Raffinare la griglia.").into());
                }
            }
            Err(e) => {
                p.reason = Some(e.to_string());
                report.coverage.skipped += 1;
            }
        }
        report.positions.push(p);
    }
    report.coverage.sections = report.sections.len();
    let dir = sub.join("FEM");
    fs::create_dir(&dir)?;
    fs::write(dir.join("FEM.json"), serde_json::to_vec_pretty(&report)?)?;
    report.table(&dir.join("FEM.csv"), l)?;
    report.soil_table(&dir, l)?;
    report.cuts_table(&dir, l)?;
    fs::write(dir.join("FEM.pdf"), Pages::render(caption, l, &report)?)?;
    Ok(Some(report.coverage))
}

impl Report<'_> {
    /// Separate coordinates for sloping sections and vertical segments
    /// so the original position lengths can still be reconciled in full.
    fn cuts_table(&self, dir: &Path, l: Lang) -> Result<()> {
        let mut slices = BTreeMap::new();
        for entry in &self.sections {
            if entry.model.roof.is_none() && entry.model.span.is_none() {
                continue;
            }
            for &i in &entry.positions {
                ensure!(slices.insert(i, entry).is_none(), "FEM · ID");
            }
        }
        if slices.is_empty() {
            return Ok(());
        }
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("FEM-Schnitte.csv"))?;
        w.write_record([
            "ID",
            "Detail",
            "FEM",
            l.t("Schnitt", "Sezione"),
            l.t("Dach °", "Tetto °"),
            l.t("Linie °", "Linea °"),
            l.t("Querneigung °", "Pendenza trasversale °"),
            "z0 m",
            "z1 m",
            l.t("Andere Teilhöhe", "Altra quota"),
            "z2 m",
            "z3 m",
            "θsi °C",
            "L2D W/(mK)",
            "ψe W/(mK)",
            "ψ ProCasaClima W/(mK)",
            l.t("Netzvergleich erfüllt", "Confronto griglie soddisfatto"),
            "SHA256",
        ])?;
        let f = |v: Option<f64>| v.map(|u| l.num(u, 9)).unwrap_or_default();
        for (i, e) in slices {
            let p = &self.positions[i];
            let m = &e.model;
            let x = &e.results;
            let roof = m.roof.as_ref();
            let span = m.span.as_ref();
            let what = if let Some(part) = span {
                if part.with_partition {
                    l.t("Ecke mit Innenwand", "Angolo con tramezzo")
                } else {
                    l.t("Ecke ohne Innenwand", "Angolo senza tramezzo")
                }
            } else {
                l.t("Geneigtes Dach", "Tetto inclinato")
            };
            w.write_record([
                p.id.to_string(),
                p.detail.into(),
                e.id.clone(),
                what.into(),
                f(roof.map(|v| v.pitch_deg)),
                f(roof.map(|v| v.line_deg)),
                f(roof.map(|v| v.section_deg)),
                f(span.map(|v| v.range_m[0])),
                f(span.map(|v| v.range_m[1])),
                span.map(|v| v.peer.clone()).unwrap_or_default(),
                f(span.map(|v| v.other_m[0])),
                f(span.map(|v| v.other_m[1])),
                f(Some(x.temperature.fine.surface.c)),
                f(x.heat.fine.flux.map(|v| v.l2d_w_mk)),
                f(Some(x.psi_external_w_mk)),
                f(p.psi_in_balance),
                u8::from(x.converged).to_string(),
                x.model_sha256.clone(),
            ])?;
        }
        w.flush()?;
        Ok(())
    }

    fn soil_table(&self, dir: &Path, l: Lang) -> Result<()> {
        if !self.sections.iter().any(|e| e.model.soil.is_some()) {
            return Ok(());
        }
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("FEM-Erdreich.csv"))?;
        let support = self.sections.iter().any(|e| {
            e.model
                .soil
                .as_ref()
                .is_some_and(|s| s.joint.spec.selected().is_some())
        });
        let mut header = vec![
            "ID",
            "Detail",
            "FEM",
            l.t("Bodenzeile", "Riga terreno"),
            "A m²",
            "P m",
            "B′ m",
            "Hg W/K",
            "Hg / A W/(m²K)",
            l.t("Monat", "Mese"),
            "Te °C",
            l.t("Vormonat °C", "Precedente °C"),
            l.t("Jahr °C", "Anno °C"),
            l.t("Erdreich °C", "Terreno °C"),
            "fi",
            l.t("Gelände m", "Terreno m"),
            "λ W/(mK)",
            "Rn m²K/W",
            "dn m",
            "D m",
            "x1 m",
            "x2 m",
            "y1 m",
            l.t("Φ Erdreich W/m", "Φ terreno W/m"),
            "θsi °C",
            "L2D W/(mK)",
            "ψe W/(mK)",
            l.t("Annahme", "Ipotesi"),
            l.t("Netzvergleich erfüllt", "Confronto griglie soddisfatto"),
            "SHA256",
            "P x0 m",
            "P y0 m",
            "P x1 m",
            "P y1 m",
        ];
        if support {
            header.extend(["T B", "T x0 m", "T y0 m", "T x1 m", "T y1 m", "T λ W/(mK)"]);
        }
        w.write_record(header)?;
        for e in &self.sections {
            let Some(b) = &e.model.soil else {
                continue;
            };
            let t = &b.climate;
            let q = &e.results;
            let s = &q.temperature.fine;
            let f = |v: f64| l.num(v, 9);
            let opt = |v: Option<f64>| v.map(f).unwrap_or_default();
            let rim = b.joint.rim;
            let edge = b
                .joint
                .cut(b.slab_m, b.wall_m, e.model.mount.as_ref().map(|m| m.x_m), l)?;
            for &i in &e.positions {
                let p = &self.positions[i];
                let mut row = vec![
                    p.id.to_string(),
                    p.detail.into(),
                    e.id.clone(),
                    b.joint.spec.row.to_string(),
                    f(b.area_m2),
                    f(b.perimeter_m),
                    f(b.characteristic_m),
                    f(b.hg_w_k),
                    f(b.hg_w_k / b.area_m2),
                    t.month.to_string(),
                    f(t.outside_c),
                    f(t.previous_c),
                    f(t.annual_c),
                    f(t.ground_c),
                    f(t.fi),
                    f(-b.joint.drop_m()),
                    opt(b.joint.lambda),
                    opt(rim.map(|a| a.resistance)),
                    opt(rim.map(|a| a.width_m)),
                    opt(rim.map(|a| a.depth_m)),
                    f(b.left_m),
                    f(b.right_m),
                    f(b.bottom_m),
                    opt(s.flux.and_then(|v| v.soil_w_m)),
                    f(s.surface.c),
                    opt(q.heat.fine.flux.map(|v| v.l2d_w_mk)),
                    f(q.psi_external_w_mk),
                    u8::from(b.joint.assumed()).to_string(),
                    u8::from(q.converged).to_string(),
                    q.model_sha256.clone(),
                    opt(rim.map(|_| edge.x0)),
                    opt(rim.map(|_| edge.y0)),
                    opt(rim.map(|_| edge.x1)),
                    opt(rim.map(|_| edge.y1)),
                ];
                if support {
                    if let Some(q) = b.joint.spec.selected() {
                        let seat = e
                            .model
                            .loss
                            .regions
                            .iter()
                            .find(|r| r.id == "T")
                            .ok_or_else(|| anyhow::anyhow!("FEM · T"))?;
                        row.extend([
                            q.layer.to_string(),
                            f(seat.a[0]),
                            f(seat.a[1]),
                            f(seat.b[0]),
                            f(seat.b[1]),
                            f(seat.lambda),
                        ]);
                    } else {
                        row.resize(40, String::new());
                    }
                }
                w.write_record(row)?;
            }
        }
        w.flush()?;
        Ok(())
    }

    fn table(&self, path: &Path, l: Lang) -> Result<()> {
        let mut w = csv::WriterBuilder::new().delimiter(b';').from_path(path)?;
        w.write_record([
            "ID",
            "Detail",
            "FEM",
            l.t("Status", "Stato"),
            "Te °C",
            "Ti °C",
            l.t("Rsi opak", "Rsi opaco"),
            "θsi °C",
            "fRsi",
            "Min °C",
            "Δ K",
            "L2D W/(mK)",
            "Σ U·l W/(mK)",
            "ψ ext W/(mK)",
            "ψ ProCasaClima W/(mK)",
            "θ doc °C",
            "ΔQ / Q",
            "ΔfRsi",
            "Δθ K",
            "λ eq",
            "SHA256",
            "Position",
            "A.11 °C",
            "Δ A.11 K",
            l.t("Unter A.11", "Sotto A.11"),
            l.t("Rsi Rahmen", "Rsi telaio"),
            "Uf W/(m²K)",
            "θT 1D °C",
            l.t("θ Wand an Fuge °C", "θ parete al giunto °C"),
            l.t("θ Rahmen an Fuge °C", "θ telaio al giunto °C"),
            l.t("Laibung außen mm", "Spalletta esterna mm"),
            l.t("Rahmentiefe mm", "Profondità telaio mm"),
            l.t("Sichtbare Rahmenbreite mm", "Telaio visibile mm"),
            l.t("Montagefuge mm", "Giunto mm"),
            l.t("Überdeckung mm", "Sormonto mm"),
            l.t("λ Fuge W/(mK)", "λ giunto W/(mK)"),
            l.t("λ Laibung W/(mK)", "λ spalletta W/(mK)"),
            l.t("Beispielannahme", "Ipotesi di esempio"),
            l.t("Maße aus Plan", "Misure da disegno"),
        ])?;
        let models: BTreeMap<&str, _> = self.sections.iter().map(|m| (m.id.as_str(), m)).collect();
        let fmt = |x: Option<f64>| x.map(|n| l.num(n, 8)).unwrap_or_default();
        for p in &self.positions {
            let item = p.section.as_deref().and_then(|id| models.get(id));
            let x = item.map(|m| &m.results);
            let mount = item.and_then(|m| m.model.mount.as_ref());
            let points = x.and_then(|v| v.installation);
            let cp = x.map(|v| v.temperature.fine.surface);
            let status = p
                .reason
                .as_deref()
                .unwrap_or_else(|| match p.below_minimum {
                    Some(true) => l.t(
                        "Vorprüfung unter Grenzwert",
                        "Verifica preliminare sotto il limite",
                    ),
                    Some(false) => l.t(
                        "Vorprüfung ab Grenzwert",
                        "Verifica preliminare pari o sopra il limite",
                    ),
                    None => l.t("Grenzwert prüfen", "Verificare il limite"),
                });
            w.write_record([
                p.id.to_string(),
                p.detail.into(),
                p.section.clone().unwrap_or_default(),
                status.into(),
                fmt(item.map(|v| v.model.surface.outside_c)),
                fmt(item.map(|v| v.model.surface.inside_c)),
                fmt(item.and_then(|m| {
                    m.model
                        .surface
                        .edges
                        .iter()
                        .filter(|e| e.side == Side::Inside)
                        .max_by(|a, b| a.r.total_cmp(&b.r))
                        .map(|e| e.r)
                })),
                fmt(cp.map(|v| v.c)),
                fmt(cp.map(|v| v.factor)),
                fmt(p.minimum),
                fmt(cp.zip(p.minimum).map(|(v, t)| v.c - t)),
                fmt(x.and_then(|v| v.heat.fine.flux.map(|q| q.l2d_w_mk))),
                fmt(x.map(|v| v.reference_w_mk)),
                fmt(x.map(|v| v.psi_external_w_mk)),
                fmt(p.psi_in_balance),
                fmt(p.declared),
                fmt(x.and_then(|v| v.heat.flow_delta)),
                fmt(x.map(|v| v.temperature.factor_delta)),
                fmt(x.map(|v| v.temperature.surface_delta_k)),
                x.map(|v| if v.homogenised { "1" } else { "0" })
                    .unwrap_or_default()
                    .into(),
                x.map(|v| v.model_sha256.clone()).unwrap_or_default(),
                p.place.into(),
                fmt(p.a11_minimum),
                fmt(cp.zip(p.a11_minimum).map(|(v, t)| v.c - t)),
                p.below_a11
                    .map(|low| {
                        if low {
                            l.t("Ja", "Sì")
                        } else {
                            l.t("Nein", "No")
                        }
                    })
                    .unwrap_or_default()
                    .into(),
                fmt(mount.map(|_| 0.13)),
                fmt(mount.map(|m| m.uf)),
                fmt(points.map(|v| v.frame_1d_c)),
                fmt(points.map(|v| v.wall.c)),
                fmt(points.map(|v| v.frame.c)),
                fmt(mount.map(|m| m.x_m * 1000.)),
                fmt(mount.map(|m| m.depth_m * 1000.)),
                fmt(mount.map(|m| m.visible_m * 1000.)),
                fmt(mount.map(|m| m.gap_m * 1000.)),
                fmt(mount.map(|m| m.cover_m * 1000.)),
                fmt(mount.map(|m| m.gap_lambda)),
                fmt(mount.map(|m| m.lining_lambda)),
                mount
                    .map(|m| u8::from(m.assumed).to_string())
                    .unwrap_or_default(),
                mount
                    .map(|m| u8::from(m.from_plan).to_string())
                    .unwrap_or_default(),
            ])?;
        }
        w.flush()?;
        Ok(())
    }
}
