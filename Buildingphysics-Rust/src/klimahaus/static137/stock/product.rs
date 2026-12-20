use super::*;
use review::Outcome::{self, Failed, Met, Missing, Review};

fn valid(s: &str) -> bool {
    s.chars().count() <= 180 && !s.chars().any(|c| c.is_control())
}
fn year_ok(v: Option<u16>) -> bool {
    v.is_none_or(|v| (1..=9999).contains(&v))
}
impl Record {
    pub(super) fn note(&mut self, code: &str, status: Outcome) {
        if !self.notes.iter().any(|s| s == code) {
            self.notes.push(code.into());
        }
        self.outcome = match (self.outcome, status) {
            (Failed, _) | (_, Failed) => Failed,
            (Missing, _) | (_, Missing) => Missing,
            (Review, _) | (_, Review) => Review,
            _ => Met,
        };
    }
}
/// Groups C2 thickness by physical layer, not by material. Main and parallel
/// products in a single layer must not be added as two thicknesses.
fn insulation(q: &Entry, spec: &Spec, record: &mut Record) -> Result<()> {
    let mut groups = BTreeMap::<Position, Limit>::new();
    for ply in &spec.part.layers {
        let mut portion = None;
        for key in std::iter::once(&ply.material).chain(ply.parallel.iter().map(|s| &s.material)) {
            let Some(v) = q.materials.get(key) else {
                continue;
            };
            let Some(pos) = v.position else { continue };
            let year = v.year.or(q.year);
            ensure!(
                pos.accepts(spec.part.kind),
                "C2 · {} · Bauteil und Lage prüfen / Verificare elemento e posizione",
                key
            );
            ensure!(
                portion.is_none_or(|p| p == pos),
                "C2 · Parallele Schichten / Strati paralleli"
            );
            let g = groups.entry(pos).or_insert_with(|| Limit {
                position: pos,
                year,
                mm: 0.,
                limits_mm: pos.limits_mm(year),
                measured: true,
                status: Met,
            });
            if g.year != year {
                // Different installation dates do not create multiple allowances.
                g.year = None;
                g.limits_mm = None;
            }
            if portion.is_none() {
                g.mm += ply.mm;
            }
            g.measured &= v.measured;
            portion = Some(pos);
        }
    }
    ensure!(
        q.floor_heat.is_none() || groups.contains_key(&Position::Top),
        "C2 · Lage der Fußbodenheizung prüfen / Verificare posizione riscaldamento"
    );
    ensure!(
        q.audited.is_none() || !groups.is_empty(),
        "C2 · Dämmung fehlt / Manca isolamento"
    );
    for (_, mut g) in groups {
        if g.measured {
            record.note("proof", Met);
        } else {
            if g.limits_mm.is_some_and(|[lo, hi]| lo != hi) {
                record.note("year", Met);
            }
            if g.limits_mm.is_none_or(|[lo, _]| g.mm > lo + 1e-8) {
                g.status = if g.limits_mm.is_none() {
                    Missing
                } else {
                    Failed
                };
                record.note("size", g.status);
            }
            if g.position == Position::Top && q.floor_heat != Some(true) {
                let status = if q.floor_heat == Some(false) {
                    Failed
                } else {
                    Missing
                };
                if g.status != Failed {
                    g.status = status;
                }
                record.note("floor", status);
            }
            if q.audited != Some(true) {
                if q.audited == Some(false) {
                    g.status = Failed;
                }
                record.note(
                    "audit",
                    if q.audited == Some(false) {
                        Failed
                    } else {
                        Review
                    },
                );
            }
        }
        record.insulation.push(g);
    }
    Ok(())
}
fn layers(q: &Entry, spec: &mut Spec, record: &mut Record) -> Result<()> {
    ensure!(
        !q.materials.is_empty(),
        "C1 · Material wählen / Scegliere un materiale"
    );
    for (id, m) in &q.materials {
        let material = m.value.context("C1 · Material / Materiale")?;
        let active = spec
            .materials
            .get_mut(id)
            .with_context(|| format!("C1 · {id}"))?;
        let table = material.tab();
        let year = m.year.or(q.year);
        ensure!(
            valid(&m.source) && year_ok(m.year),
            "C1 · Baujahr oder Beleg / Anno o documento"
        );
        ensure!(
            if table == "C.1" {
                m.lambda.is_some() && !m.source.trim().is_empty()
            } else {
                m.lambda.is_none()
            },
            "C1 · {id} · Wärmeleitfähigkeit und Quelle / Conduttività e fonte"
        );
        ensure!(
            if material == Material::Report {
                true
            } else {
                m.position.is_some() == material.insulation()
            },
            "C2 · {id} · Lage der Dämmung / Posizione isolante"
        );
        ensure!(
            !m.measured || m.position.is_some() && !m.source.trim().is_empty(),
            "C2 · {id} · Dickennachweis fehlt / Prova dello spessore mancante"
        );
        ensure!(
            table != "C3" || spec.part.kind.wall(),
            "C3 · {id} · Mauerwerk / Muratura"
        );
        let value = material.lambda(year, m.lambda).with_context(|| {
            format!("{table} · {id} · Kein Wert für das Baujahr / Anno non previsto")
        })?;
        if year == Some(1979) && material == Material::Perforated {
            record.note("1979", Review);
        }
        if material == Material::Twin {
            record.note("combined", Review);
        }
        record.add(table, "λ", id, year, active.lambda, value);
        active.lambda = value;
        // The source is specific to conductivity. Density, heat capacity and
        // diffusion resistance still come from the original part.
        active.source = format!(
            "λ · KH {table} · {}",
            if table == "C.1" {
                m.source.as_str()
            } else {
                material.label(Lang::De)
            }
        );
        if active.source.len() > 480 {
            active.source = active.source.chars().take(119).collect();
        }
    }
    insulation(q, spec, record)
}
fn pane(q: &Entry, spec: &mut Spec, record: &mut Record) -> Result<()> {
    let g = spec
        .part
        .window
        .as_mut()
        .context("C5 · Fenster / Finestra")?;
    ensure!(
        q.frame.is_some() || q.glass.is_some(),
        "C5–C8 · Glas oder Rahmen / Vetro o telaio"
    );
    ensure!(
        g.declared_uw.is_none() || q.replace_uw,
        "C5–C8 · Erklärtes Uw zuerst zurücknehmen / Ritirare prima il valore Uw dichiarato"
    );
    if g.declared_uw.take().is_some() {
        record.note("uw", Review);
    }
    if let Some(glass) = q.glass {
        let year = q.glass_year.or(q.year);
        let (ug, solar) = q
            .gap_mm
            .and_then(|gap| glass.values(year, gap))
            .context("C5 · Baujahr und Scheibenzwischenraum / Anno e spessore vetrocamera")?;
        record.add("C5", "Ug", "glass", year, g.ug, ug);
        record.add("C5", "g", "glass", year, g.g, solar);
        g.ug = ug;
        g.g = solar;
    }
    if let Some(frame) = q.frame {
        let uf = q
            .frame_size
            .and_then(|size| frame.uf(q.year, size))
            .context("C6–C8 · Profil und Baujahr prüfen / Verificare profilo e anno")?;
        record.add(frame.tab(), "Uf", "frame", q.year, g.uf, uf);
        g.uf = uf;
    }
    Ok(())
}
pub fn create(original: &Spec, q: &Entry) -> Result<(Spec, Record)> {
    original.check().map_err(anyhow::Error::msg)?;
    ensure!(
        original.part.key() == q.product && !q.targets.is_empty() && q.targets.len() <= 50000,
        "Anhang C · Bauteil oder Zuordnung fehlt / Manca elemento o assegnazione"
    );
    ensure!(
        valid(&q.reference) && year_ok(q.year) && year_ok(q.glass_year),
        "Anhang C · Bezug oder Baujahr prüfen / Verificare riferimento e anno"
    );
    let mut spec = original.clone();
    let mut record = Record {
        input: q.clone(),
        revision: String::new(),
        changes: vec![],
        insulation: vec![],
        notes: vec![],
        outcome: Met,
    };
    if !q.confirmed || q.reference.trim().is_empty() {
        record.note("reference", Missing);
    }
    let k = spec.part.kind;
    ensure!(
        q.door.is_some() == (k == Kind::Door)
            && (k == Kind::Window || q.glass.is_none() && q.frame.is_none() && !q.replace_uw)
            && (q.glass.is_some() || q.glass_year.is_none() && q.gap_mm.is_none())
            && (q.frame.is_some() || q.frame_size.is_none())
            && (!matches!(k, Kind::Door | Kind::Window)
                || q.materials.is_empty() && q.audited.is_none() && q.floor_heat.is_none()),
        "Anhang C · Unpassende Angaben / Dati non pertinenti"
    );
    match k {
        Kind::Door => {
            let value = q.door.context("C4")?.ud();
            record.add(
                "C4",
                "Ud",
                "door",
                q.year,
                spec.part.ud.context("Ud")?,
                value,
            );
            spec.part.ud = Some(value);
            record.note("door", Met);
        }
        Kind::Window => pane(q, &mut spec, &mut record)?,
        _ => layers(q, &mut spec, &mut record)?,
    }
    // A changed physical product gets its own project-local key. Keeping the
    // identity independent of locations lets several doors use one type.
    let digest = store::fingerprint(&("KH-C/1", original, &spec));
    spec.part.id = format!("KH-C{}", &digest[..12]);
    spec.part.revision = 1;
    spec.part.source = format!(
        "KH · C · {} · {}",
        q.product.chars().take(40).collect::<String>(),
        &digest[..16]
    );
    spec.check().map_err(anyhow::Error::msg)?;
    record.revision = spec.part.key();
    Ok((spec, record))
}
