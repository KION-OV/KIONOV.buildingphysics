use super::*;

/// Enumerate the actual separating slabs. The upper room must be heated,
/// the lower one unheated. The plan already contains the horizontal cap.
fn links(m: &Model) -> Vec<Candidate> {
    let labels = m.deck_labels();
    m.deck_rows()
        .into_iter()
        .filter_map(|d| {
            let i = d.from;
            let j = d.to?;
            let (a, b) = if d.top { (i, j) } else { (j, i) };
            let key = m.slab_key(d);
            (m.zones[a].floor + 1 == m.zones[b].floor
                && !adjacent::heated(m, a)
                && adjacent::heated(m, b))
            .then(|| Candidate {
                lower: a,
                upper: b,
                deck: labels[&key].clone(),
                key,
            })
        })
        .collect()
}
pub fn candidates(c: &Case, cfg: &Settings) -> Vec<Candidate> {
    if cfg.envelope_manual {
        return vec![];
    }
    let thermal = adjacent::thermal(c, cfg);
    links(&thermal.model)
        .into_iter()
        .filter(|v| !adjacent::enclosed(cfg, &c.model.zones[v.upper]))
        .collect()
}
fn measured(p: &Project, c: &Case, cfg: &Settings, tag: &str, floor: usize) -> Result<Vec<Pt>> {
    if tag.is_empty() {
        return Ok(vec![]);
    }
    let i = tag
        .strip_prefix("ST-")
        .and_then(|v| v.parse::<usize>().ok())
        .and_then(|i| i.checked_sub(1))
        .context("A.5 · ST")?;
    Ok(cad::source(p, c, cfg)?
        .and_then(|s| s.stair_plan(i, floor))
        .unwrap_or_default())
}
/// Show the complete stair flight when CAD metadata is present, including
/// the first steps below the closed slab. It remains an unconfirmed draft.
pub fn propose(p: &Project, c: &Case, cfg: &Settings, candidate: &Candidate) -> Result<Entry> {
    let mut view = cfg.clone();
    view.shafts.clear();
    let inv = crate::klimahaus::derive_with(p, c, &view)?;
    let m = &c.model;
    let (a, b) = (candidate.lower, candidate.upper);
    let lower = m.zones.get(a).context("A.5")?;
    let upper = m.zones.get(b).context("A.5")?;
    let mut e = Entry {
        lower: lower.id.clone(),
        upper: upper.id.clone(),
        ..Default::default()
    };
    if let Some(o) = inv
        .openings
        .rows
        .iter()
        .find(|v| v.stair && v.lower == Some(a + 1) && v.upper == Some(b + 1))
    {
        e.stair = o.id.clone();
        e.points = measured(p, c, cfg, &o.id, o.floor)?;
        if e.points.is_empty() {
            e.points = o.points.clone();
        }
    } else if same(lower.outline(), upper.outline()) {
        e.whole = true;
    } else if let Some(q) =
        crate::klimahaus::geometry::atria::rectangle(m, a, b, &inv.openings, &[])
    {
        e.points = q.points;
    }
    Ok(e)
}
fn same(a: &[Pt], b: &[Pt]) -> bool {
    a.len() <= 128
        && b.len() <= 128
        && polygon::simple(a)
        && polygon::simple(b)
        && polygon::contained(a, b)
        && polygon::contained(b, a)
}
fn project(
    inv: &Envelope,
    p: &Project,
    c: &Case,
    m: &Model,
    s: &Settings,
    poss: &[Candidate],
    q: &Entry,
    n: usize,
) -> Result<Projection> {
    q.check()?;
    let mutual = poss
        .iter()
        .filter(|e| m.zones[e.lower].id == q.lower && m.zones[e.upper].id == q.upper)
        .collect::<Vec<_>>();
    ensure!(
        mutual.len() == 1,
        "A.5 · Ein beheizter Raum über einem unbeheizten Raum erforderlich / Richiesto un locale riscaldato sopra un vano non riscaldato"
    );
    let pair = mutual[0];
    let (a, b) = (pair.lower, pair.upper);
    ensure!(!adjacent::enclosed(s, &m.zones[b]), "A.5 · A.7");
    let floor = m.zones[b].floor;
    let lo = m.zones[a].outline();
    let hi = m.zones[b].outline();
    let available = inv
        .exterior
        .as_ref()
        .and_then(|e| e.deck_m2.get(&pair.key))
        .copied()
        .context("A.5 · Außenmaß der Decke / Superficie lorda del solaio")?;
    let points = if q.whole {
        ensure!(
            same(lo, hi) && poss.iter().filter(|e| e.upper == b || e.lower == a).count() == 1,
            "A.5 · Teilfläche zeichnen / Disegnare una superficie parziale"
        );
        hi.to_vec()
    } else {
        q.points.clone()
    };
    ensure!(
        polygon::contained(&points, lo) && polygon::contained(&points, hi),
        "A.5 · Kontur außerhalb der gemeinsamen Decke / Perimetro fuori dal solaio comune"
    );
    let footprint = area(&points);
    let area = if q.whole { available } else { footprint };
    ensure!(
        area > 0. && area <= available + 1e-8,
        "A.5 · Fläche der Decke / Superficie del solaio"
    );
    let flight = measured(p, c, s, &q.stair, floor)?;
    if !flight.is_empty() {
        ensure!(
            polygon::contained(&flight, &points),
            "A.5 · Den ganzen Treppenlauf einschließen / Includere tutta la rampa"
        );
    }
    let mut cut = None;
    for o in inv.openings.rows.iter().filter(|o| o.floor == floor) {
        if o.stair && !q.stair.is_empty() && o.id == q.stair {
            ensure!(
                o.lower == Some(a + 1)
                    && o.upper == Some(b + 1)
                    && polygon::contained(&o.points, &points)
                    && cut.is_none(),
                "A.5 · Treppenöffnung vollständig zuordnen / Includere il foro scala completo"
            );
            cut = Some(o.projection_m2);
        } else {
            ensure!(
                !polygon::overlap(&o.points, &points),
                "A.5 · Andere Öffnung oder Treppe / Altro foro o scala · {}",
                o.id
            );
        }
    }
    ensure!(
        cut.is_some() || q.stair.is_empty(),
        "A.5 · Treppe fehlt / Scala mancante"
    );
    ensure!(
        !inv.shafts.iter().any(|v| v.floor == floor
            && (polygon::overlap(&points, &v.points)
                || !q.stair.is_empty() && v.entry.stair == q.stair)),
        "A.5 · Mehrfachbelegung / Sovrapposizione"
    );
    let source = c
        .parts
        .assignments
        .get(&pair.key)
        .context("A.5 · Aufbau / Stratigrafia")?;
    let kind = boundary::Boundary::Below.code(source, s)?;
    ensure!(
        kind == 25,
        "A.5 · Für {} den Typ 25 wählen / Selezionare il tipo 25 per {}",
        pair.deck,
        pair.deck
    );
    if !matches!(q.method, Method::Open) {
        ensure!(
            s.adjacent
                .get(&q.lower)
                .map(adjacent::Choice::factor)
                .transpose()?
                .flatten()
                .is_none_or(|v| (v - 0.5).abs() < 1e-8),
            "A.5 · A.8 · Decke gegen unbeheizten Raum / Solaio verso vano non riscaldato · fi"
        );
    }
    Ok(Projection {
        id: format!("TR-{n:02}"),
        lower: a + 1,
        upper: b + 1,
        floor,
        key: pair.key.clone(),
        deck: pair.deck.clone(),
        available,
        points,
        footprint,
        area,
        cut,
        flight,
        entry: q.clone(),
    })
}
pub(in crate::klimahaus) fn apply(
    inv: &mut Envelope,
    p: &Project,
    c: &Case,
    m: &Model,
    s: &Settings,
) -> Result<()> {
    if s.shafts.is_empty() {
        return Ok(());
    }
    ensure!(
        !s.envelope_manual && s.shafts.len() <= 31,
        "A.5 · Modellhülle und höchstens 31 Positionen / Involucro del modello e massimo 31 elementi"
    );
    let poss = links(m);
    for (n, q) in s.shafts.iter().enumerate() {
        let r = project(inv, p, c, m, s, &poss, q, n + 1)
            .with_context(|| format!("TR-{:02}", n + 1))?;
        let reserved = inv
            .shafts
            .iter()
            .filter(|v| v.key == r.key)
            .map(|v| v.area)
            .sum::<f64>();
        ensure!(
            reserved + r.area <= r.available + 1e-8,
            "A.5 · {} · Flächenbilanz / Bilancio superfici",
            r.deck
        );
        if r.open() {
            let host = inv
                .surfaces
                .iter_mut()
                .find(|v| v.source == r.key && v.boundary == "unheated")
                .context("A.5 · Trennfläche / Elemento di separazione")?;
            ensure!(host.area_m2 + 1e-8 >= r.area, "A.5 · {}", r.deck);
            host.area_m2 = (host.area_m2 - r.area).max(0.);
            let delta = r.area * (2. - host.u);
            inv.totals.ua_w_k += delta;
            inv.floors
                .get_mut(&r.floor)
                .context("A.5 · Geschoss / Piano")?
                .ua_w_k += delta;
            let surface = Surface {
                id: r.id.clone(),
                zone: q.upper.clone(),
                floor: r.floor,
                boundary: "unheated",
                area_m2: r.area,
                u: 2.,
                azimuth: None,
                tilt_deg: 180.,
                source: format!("A5/{}/{}", r.id, r.key),
            };
            inv.surfaces.push(surface);
        }
        inv.shafts.push(r);
    }
    inv.surfaces
        .retain(|v| v.area_m2 > 1e-8 || !inv.shafts.iter().any(|r| r.open() && v.source == r.key));
    Ok(())
}
