use super::boundary::Boundary;
use super::*;
use crate::{library::components::Spec, model::Opening};

pub(super) fn default_title(p: &Project, c: &Case, example: bool) -> String {
    let name = if example {
        p.name.split(" · ").next().unwrap_or(&p.name)
    } else {
        &p.name
    };
    format!("KIONOV {name} {}", c.name)
}

pub(super) fn example(out: &mut Plan, p: &Project) {
    for addr in ["E14", "E15"] {
        out.add(GENERAL, addr, p.site.city.clone(), "example");
    }
    if matches!(p.site.city.as_str(), "Bolzano" | "Bozen") {
        for (addr, v) in [("I15", 2.), ("I17", 9.), ("G18", 0.)] {
            out.add(OBJECT, addr, v, "example");
        }
    }
    for (sheet, items) in [
        (OBJECT, &[("F13", 4.), ("I6", 2.), ("I7", 3.)][..]),
        (
            HEAT,
            &[
                ("J118", 1.),
                ("J119", 1.),
                ("J120", 2.4),
                ("J126", 35.),
                ("J127", 55.),
                ("H121", -7.),
                ("H123", 7.),
                ("I121", 35.),
                ("I122", 55.),
                ("J121", 2.7),
                ("J122", 1.9),
                ("J123", 4.5),
                ("J124", 3.),
            ],
        ),
        (COOL, &[("J42", 1.6), ("L38", 1.), ("L7", 1.)]),
        (DHW, &[("F7", 1.)]),
        (
            AIR,
            &[
                ("J7", 3.),
                ("D12", 1.),
                ("G13", 140.),
                ("G14", 80.),
                ("G17", 0.36),
                ("G18", 400.),
                ("G19", 24.),
            ],
        ),
        (
            SOLAR,
            &[
                ("G40", 20.),
                ("G41", 20.),
                ("G42", 4.),
                ("G43", 0.),
                ("G44", 25.),
            ],
        ),
        (LIGHT, &[("M7", 1.)]),
    ] {
        for &(cell, v) in items {
            out.add(sheet, cell, v, "example")
        }
    }
    out.add(HEAT, "L114", true, "example");
    out.add(SOLAR, "L35", true, "example");
}
fn material(out: &mut Plan, sheet: &str, line: usize, m: &crate::library::Material) {
    out.add(
        sheet,
        &format!("D{line}"),
        format!("BP {}", m.name),
        "material",
    );
    for (col, v) in [
        ("K", m.lambda),
        ("L", m.rho),
        ("M", m.cp / 1000.),
        ("N", m.mu),
    ] {
        out.add(sheet, &format!("{col}{line}"), v, "material");
    }
}
pub(super) fn layers(out: &mut Plan, sheet: &str, id: &str, spec: &Spec) -> Result<()> {
    spec.check().map_err(anyhow::Error::msg)?;
    let layers = &spec.part.layers;
    ensure!(
        (1..=12).contains(&layers.len()),
        "1–12 Schichten / strati · {id}"
    );
    out.add(sheet, "B6", format!("BP {id}"), "material");
    let mut cuts = vec![0., 1.];
    let mut alts = BTreeMap::new();
    for (j, layer) in layers.iter().rev().enumerate() {
        let column = (b'E' + j as u8) as char;
        material(out, sheet, 15 + j, &spec.materials[&layer.material]);
        out.products.push(environment::Slot::layer(
            id,
            &layer.material,
            &spec.materials[&layer.material].name,
            sheet,
            15 + j,
        ));
        out.add(sheet, &format!("{column}35"), j + 1, "material");
        out.add(sheet, &format!("{column}43"), layer.mm / 10., "material");
    }
    for layer in layers {
        if let Some(a) = &layer.parallel {
            cuts.push(a.fraction);
            let n = layers.len() + alts.len() + 1;
            if !alts.contains_key(&a.material) {
                ensure!(n <= 13, "Max. 13 Materialien / materiali · {id}");
                alts.insert(&a.material, n);
                material(out, sheet, 14 + n, &spec.materials[&a.material]);
                out.products.push(environment::Slot::layer(
                    id,
                    &a.material,
                    &spec.materials[&a.material].name,
                    sheet,
                    14 + n,
                ));
            }
        }
    }
    cuts.sort_by(|x, y| y.total_cmp(x));
    cuts.dedup();
    ensure!(cuts.len() <= 5, "Max. 4 Wärmepfade / percorsi · {id}");
    if cuts.len() > 2 {
        for (k, pair) in cuts.windows(2).enumerate() {
            let row = 35 + 2 * k;
            let share = ((pair[0] - pair[1]) * 1e12).round() / 1e10;
            ensure!(share > 0., "Flächenanteil / Quota · {id}");
            out.add(sheet, &format!("S{row}"), share, "material");
            if k == 0 {
                continue;
            }
            let x = (pair[0] + pair[1]) * 0.5;
            for (j, layer) in layers.iter().rev().enumerate() {
                let column = (b'E' + j as u8) as char;
                let code = layer
                    .parallel
                    .as_ref()
                    .filter(|a| x < a.fraction)
                    .map_or(j + 1, |a| alts[&a.material]);
                out.add(sheet, &format!("{column}{row}"), code, "material");
            }
        }
    }
    Ok(())
}
struct Builder<'a> {
    t: &'a Template,
    case: &'a Case,
    settings: &'a Settings,
    out: &'a mut Plan,
    constructions: BTreeMap<String, String>,
    windows: BTreeMap<String, usize>,
    glass: BTreeMap<(String, u64), usize>,
    doors: BTreeMap<String, usize>,
    buffer: BTreeMap<(String, u64), usize>,
}
impl Builder<'_> {
    fn construction(
        &mut self,
        calc: &mut Calculation<'_>,
        sheet: &str,
        row: usize,
        key: &str,
        kind: Boundary,
    ) -> Result<()> {
        let Some(id) = self.case.parts.assignments.get(key) else {
            self.out.issue(format!("material-{key}"));
            return Ok(());
        };
        let spec = &self.case.parts.products[id];
        ensure!(kind.accepts(spec.part.kind), "Bauteil / Elemento · {id}");
        let slot = kind.key(id);
        let code = kind.code(id, self.settings)?;
        if !self.constructions.contains_key(&slot) {
            let no = self.constructions.len() + 1;
            ensure!(no <= 30, "Max. 30 Aufbauten / stratigrafie");
            let label = if self
                .constructions
                .values()
                .any(|v| *v == format!("BP {id}"))
            {
                format!("BP {id} · {code}")
            } else {
                format!("BP {id}")
            };
            self.constructions.insert(slot.clone(), label.clone());
            let target = no.to_string();
            cladding::project(
                self.out,
                self.t,
                self.settings,
                kind,
                id,
                code,
                &target,
                spec,
            )?;
            self.out.add(&target, "B6", label, "material");
            if kind.choices().len() > 1
                && !self.settings.example
                && kind.setting(id, self.settings).is_none()
            {
                self.out.issue(format!("type-{slot}"));
            }
            let label = Input::from_value(
                calc.value(
                    self.t
                        .book
                        .key("Faktoren, Tabellen", &format!("B{}", 29 + code))?,
                ),
            )?;
            ensure!(
                matches!(&label,Input::Text(s) if !s.is_empty()),
                "Typ / Tipo · {code}"
            );
            self.out.add(&target, "P6", label, "type");
            self.out.add(&target, "AG6", code as usize, "type");
        }
        self.out.add(
            sheet,
            &format!("D{row}"),
            self.constructions[&slot].clone(),
            "material",
        );
        Ok(())
    }
    fn special(
        &mut self,
        calc: &mut Calculation<'_>,
        counts: &mut BTreeMap<&'static str, usize>,
        key: &str,
        boundary: Boundary,
        area: f64,
        other: Option<usize>,
    ) -> Result<()> {
        ensure!(area > 0. && area.is_finite(), "Fläche / Superficie · {key}");
        let Some(id) = self.case.parts.assignments.get(key) else {
            self.out.issue(format!("material-{key}"));
            return Ok(());
        };
        let code = boundary.code(id, self.settings)?;
        let sheet = boundary.table(code);
        ensure!(sheet != OUTSIDE, "{key}");
        let row = counts.entry(sheet).or_insert(8);
        if sheet == ground::TABLE
            && let Some(label) = self.constructions.get(&boundary.key(id))
            && self.out.ground.iter().any(|q| &q.assembly == label)
        {
            ground::group(self.out, boundary, key, label, *row, area)?;
            return Ok(());
        }
        ensure!(*row <= 38, "Max. 31 Elemente / elementi · {sheet}");
        let label = match boundary {
            Boundary::Soil => format!("floor-{row}"),
            Boundary::InnerWall | Boundary::Partition | Boundary::Buried => {
                adjacent::label(key, other)
            }
            _ => format!(
                "{}-{row}",
                self.case
                    .model
                    .deck_labels()
                    .get(key)
                    .map_or("D", String::as_str)
            ),
        };
        if sheet == FLOOR {
            adjacent::feed(
                self.out,
                self.case,
                self.settings,
                key,
                &label,
                *row,
                area,
                other,
            )?;
        }
        self.out.add(sheet, &format!("C{row}"), label, "model");
        self.out.add(sheet, &format!("E{row}"), area, "model");
        self.construction(calc, sheet, *row, key, boundary)?;
        if sheet == ground::TABLE {
            ground::group(
                self.out,
                boundary,
                key,
                &self.constructions[&boundary.key(id)],
                *row,
                area,
            )?;
        }
        *row += 1;
        Ok(())
    }
    fn opening(
        &mut self,
        calc: &mut Calculation<'_>,
        o: &Opening,
        wall: &str,
        room: usize,
        buffer: bool,
        row: usize,
        shade: f64,
        dir: Option<usize>,
    ) -> Result<()> {
        let w = o.window() && !buffer;
        ensure!(
            (w && row <= 197)
                || (!buffer && o.kind == "door" && row <= 45)
                || (buffer && (o.window() || o.kind == "door") && (62..=92).contains(&row)),
            "Öffnungen / Aperture"
        );
        let target = if w { WINDOWS } else { DOORS };
        let key = format!("{}-{}", if o.window() { "F" } else { "T" }, o.id);
        self.out
            .positions
            .push(positions::Position::new(target, row, &key, &key));
        self.out
            .add(target, &format!("B{row}"), key.clone(), "model");
        self.out.add(target, &format!("C{row}"), 1., "model");
        let (a, b, c) = if w { ("G", "H", "I") } else { ("E", "F", "G") };
        self.out.add(target, &format!("{a}{row}"), wall, "model");
        self.out
            .add(target, &format!("{b}{row}"), o.width(), "model");
        self.out
            .add(target, &format!("{c}{row}"), o.height, "model");
        ensure!(
            o.width() > 0. && o.height > 0. && (o.area - o.width() * o.height).abs() < 0.0001,
            "Öffnung / Apertura {key}"
        );
        let Some(id) = self.case.parts.assignments.get(&key) else {
            self.out.issue(format!("material-{key}"));
            return Ok(());
        };
        let spec = &self.case.parts.products[id];
        let link = transfer::Link::new(o, wall, room, row, buffer, spec)?;
        let u = link.u;
        if w && link.declared {
            self.out.add(WINDOWS, &format!("A{row}"), u, "material");
        }
        self.out.transfers.push(link);
        if w {
            use environment::Part;
            let g = spec
                .part
                .window
                .as_ref()
                .with_context(|| format!("Glas / Vetro {id}"))?;
            let device = self.settings.audit.sun.windows.get(&o.id);
            let fixed = device.and_then(review::sun::Device::fixed_g);
            let solar = fixed.unwrap_or(g.g);
            let group = (id.clone(), solar.to_bits());
            let next = self.glass.len() + 1;
            let glass = *self.glass.entry(group).or_insert(next);
            ensure!(
                glass <= 6,
                "Max. 6 Glastypen einschließlich gtot / Massimo 6 tipi di vetro incluso gtot · {key}"
            );
            if glass == next {
                self.out
                    .products
                    .push(environment::Slot::opening(id, Part::Glass, 7 + glass));
                let label = if fixed.is_some() && solar != g.g {
                    format!("BP {id} g{solar}")
                } else {
                    format!("BP {id}")
                };
                self.out
                    .add(target, &format!("D{}", 7 + glass), label, "material");
                self.out.add(
                    target,
                    &format!("K{}", 7 + glass),
                    solar,
                    if fixed.is_some() { "sun" } else { "material" },
                );
                self.out
                    .add(target, &format!("L{}", 7 + glass), g.ug, "material");
            }
            let next = self.windows.len() + 1;
            let i = *self.windows.entry(id.clone()).or_insert(next);
            ensure!(i <= 6, "Max. 6 Typen / tipi · {target}");
            if i == next {
                for (part, r) in [(Part::Frame, 22 + i), (Part::Spacer, 37 + i)] {
                    self.out
                        .products
                        .push(environment::Slot::opening(id, part, r));
                    self.out
                        .add(target, &format!("D{r}"), format!("BP {id}"), "material");
                }
                for (col, r, v) in [
                    ("J", 22 + i, g.frame_mm / 10.),
                    ("L", 22 + i, g.uf),
                    ("L", 37 + i, g.edge_psi),
                ] {
                    self.out.add(target, &format!("{col}{r}"), v, "material");
                }
            }
            for (col, code, index) in [("D", "G", glass), ("E", "F", i), ("F", "S", i)] {
                self.out.add(
                    target,
                    &format!("{col}{row}"),
                    format!("{code}{index}"),
                    "material",
                );
            }
            if device.is_some() {
                review::sun::feed(
                    self.t,
                    calc,
                    self.out,
                    &self.settings.audit.sun,
                    o,
                    dir,
                    row,
                )?;
            } else if self.settings.example {
                let shrow = row - 47 + 12;
                let key = self.t.book.key(SHADE, &format!("D{shrow}"))?;
                let list = calc.options(key)?;
                let v = list
                    .get(if shade > 0. { 2 } else { 0 })
                    .context("Sonnenschutz / Schermatura")?
                    .clone();
                self.out.add(
                    SHADE,
                    &key.address(),
                    Input::from_value(v.clone())?,
                    "example",
                );
                if shade > 0. {
                    calc.set(key, v)?;
                    let key = self.t.book.key(SHADE, &format!("E{shrow}"))?;
                    let first = calc
                        .options(key)?
                        .into_iter()
                        .next()
                        .context("Sonnenschutz / Schermatura")?;
                    self.out
                        .add(SHADE, &key.address(), Input::from_value(first)?, "example");
                    let g = spec.part.window.as_ref().context("g")?.g;
                    self.out
                        .add(SHADE, &format!("J{shrow}"), g * (1. - shade), "example");
                }
            }
        } else {
            // Uw of the same glazing system varies with the size of the
            // actual opening. A declared value can serve several sizes.
            let (next, i, first) = if buffer {
                let next = self.buffer.len() + 1;
                let index = *self
                    .buffer
                    .entry((id.clone(), (u * 1e10).round() as u64))
                    .or_insert(next);
                (next, index, 53)
            } else {
                let next = self.doors.len() + 1;
                let index = *self.doors.entry(id.clone()).or_insert(next);
                (next, index, 6)
            };
            ensure!(i <= 6, "Max. 6 Typen / tipi · {target} · {key}");
            if i == next {
                self.out.products.push(environment::Slot::opening(
                    id,
                    if o.window() {
                        environment::Part::BufferWindow
                    } else {
                        environment::Part::Door
                    },
                    first + i,
                ));
                self.out.add(
                    target,
                    &format!("E{}", first + i),
                    if o.window() {
                        format!("BP {id} · {key}")
                    } else {
                        format!("BP {id}")
                    },
                    "material",
                );
                self.out
                    .add(target, &format!("I{}", first + i), u, "material");
            }
            self.out
                .add(target, &format!("D{row}"), format!("T{i}"), "material");
        }
        Ok(())
    }
    fn outside(
        &mut self,
        calc: &mut Calculation<'_>,
        row: usize,
        key: &str,
        area: f64,
        dir: Option<usize>,
        boundary: Boundary,
        tilt: f64,
        bearing: Option<f64>,
        surface: &str,
    ) -> Result<()> {
        ensure!(row <= 107 && area > 0., "Außenflächen / Superfici esterne");
        self.construction(calc, OUTSIDE, row, key, boundary)?;
        let label = if boundary == Boundary::Overhang {
            format!("overhang-{row}")
        } else if matches!(boundary, Boundary::Roof | Boundary::Slope) {
            format!("roof-{row}")
        } else {
            key.to_string()
        };
        self.out
            .positions
            .push(positions::Position::new(OUTSIDE, row, &label, surface));
        self.out.quantities.surface(boundary, surface, area);
        self.out.add(OUTSIDE, &format!("C{row}"), label, "model");
        self.out.add(OUTSIDE, &format!("E{row}"), area, "model");
        self.out.add(OUTSIDE, &format!("G{row}"), tilt, "model");
        if let Some(idx) = dir {
            let value = Input::from_value(
                calc.value(self.t.book.key(OUTSIDE, &format!("BH{}", 8 + idx))?),
            )?;
            ensure!(
                matches!(&value,Input::Text(t) if !t.is_empty()),
                "Azimut / Azimut"
            );
            self.out.add(OUTSIDE, &format!("F{row}"), value, "model");
        }
        if self.settings.example {
            for (col, v) in [("H", 0.6), ("I", 0.9), ("J", 1.), ("K", 1.), ("L", 1.)] {
                self.out.add(OUTSIDE, &format!("{col}{row}"), v, "example");
            }
        }
        review::opaque::feed(self.out, self.settings, boundary, key, row, dir, bearing)?;
        Ok(())
    }
}
pub(super) fn derive(
    t: &Template,
    p: &Project,
    c: &Case,
    settings: &Settings,
    out: &mut Plan,
    choices: &review::joint::resolve::Decisions,
) -> Result<()> {
    let inv = crate::klimahaus::derive_with(p, c, settings)?;
    out.wood_levels = review::timber::levels(&inv);
    out.voids = inv.openings.clone();
    out.adjacent = inv.adjacent.clone();
    out.shafts = inv.shafts.clone();
    out.dormers = inv.dormers.clone();
    out.solar = inv.solar.clone();
    out.parcel = inv.parcel.clone();
    let thermal = adjacent::thermal(c, settings);
    let c = thermal.as_ref();
    let q = &inv.totals;
    let m = &c.model;
    ensure!(m.gaps.is_empty(), "Konturen / Contorni");
    out.add(OBJECT, "F10", q.net_m2, "model");
    out.add(OBJECT, "F12", q.net_m3, "model");
    let source = if let Some(ext) = &inv.exterior {
        for issue in &ext.issues {
            out.issue(format!("geometry-{issue}"));
        }
        "model"
    } else {
        "contour"
    };
    out.add(OBJECT, "F9", q.contour_m2, source);
    out.add(OBJECT, "F11", q.contour_m3, source);
    if !settings.surfaces_confirmed {
        out.issue("contour");
    }
    if settings.internal_mass {
        out.issue("internal-mass");
    }
    let north = settings.north(p, c).is_some();
    if !north {
        out.issue("north");
    }
    let mut wall_rows: Vec<(String, f64, Option<usize>)> = Vec::new();
    let mut special = Vec::<(String, Boundary, f64, Option<usize>)>::new();
    let mut openings = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, f) in m.faces.iter().enumerate() {
        let Some((boundary, heated)) = Boundary::face(c, f, settings.internal_mass) else {
            continue;
        };
        let z = &m.zones[heated];
        let a = (f.a.x.to_bits(), f.a.y.to_bits());
        let b = (f.b.x.to_bits(), f.b.y.to_bits());
        let space = if boundary == Boundary::InnerWall {
            f.from.min(f.to.unwrap())
        } else {
            heated
        };
        if !seen.insert((f.wall, space, a.min(b), a.max(b))) {
            continue;
        }
        let key = crate::library::components::wall(f.wall, f.outside());
        let gross = inv
            .exterior
            .as_ref()
            .and_then(|e| e.wall_m2[index])
            .unwrap_or(f.gross);
        if boundary != Boundary::Wall {
            let other = if boundary == Boundary::Partition {
                let target = if f.from == heated { f.to } else { Some(f.from) };
                target.filter(|&i| settings.adjacent.contains_key(&m.zones[i].id))
            } else {
                None
            };
            let area = if boundary == Boundary::InnerWall {
                f.opaque
            } else {
                if boundary.buffer(c, &key, settings) {
                    for o in &f.openings {
                        openings.push((o, adjacent::label(&key, other), heated, true, 0., None));
                    }
                } else if !f.openings.is_empty() {
                    out.issue(format!("boundary-opening-{key}"));
                }
                gross
            };
            if area <= 0. {
                continue;
            }
            if let Some((_, _, v, _)) = special
                .iter_mut()
                .find(|(k, kind, _, n)| *k == key && *kind == boundary && *n == other)
            {
                *v += area;
            } else {
                special.push((key, boundary, area, other));
            }
            continue;
        }
        let dir = north.then(|| review::sun::direction(f.bearing(p.site.north)));
        if let Some((_, area, other)) = wall_rows.iter_mut().find(|(k, _, _)| *k == key) {
            ensure!(*other == dir, "Azimut {key}");
            *area += gross;
        } else {
            wall_rows.push((key.clone(), gross, dir));
        }
        for o in &f.openings {
            openings.push((o, key.clone(), heated, false, c.usage_for(z).shade, dir));
        }
    }
    let mut builder = Builder {
        t,
        case: c,
        settings,
        out,
        constructions: BTreeMap::new(),
        windows: BTreeMap::new(),
        glass: BTreeMap::new(),
        doors: BTreeMap::new(),
        buffer: BTreeMap::new(),
    };
    let mut calc = t.book.calculation();
    let decks = m.deck_labels();
    let mut external = 8 + wall_rows.len();
    let mut counts = BTreeMap::new();
    for d in m.deck_rows() {
        let Some(boundary) = Boundary::deck(c, d, settings.internal_mass) else {
            continue;
        };
        let key = m.slab_key(d);
        let area = inv
            .exterior
            .as_ref()
            .and_then(|e| e.deck_m2.get(&key))
            .copied()
            .unwrap_or(d.area);
        let area = area
            - inv
                .openings
                .deductions
                .get(&key)
                .copied()
                .unwrap_or_default();
        let replaced = inv
            .shafts
            .iter()
            .filter(|v| v.key == key && v.open())
            .map(|v| v.area)
            .sum::<f64>();
        let area = area - replaced;
        if replaced > 0. {
            ensure!(area >= -1e-8, "A.5 · {key}");
            if area <= 1e-8 {
                continue;
            }
        }
        if boundary == Boundary::Slope {
            let roof = inv
                .exterior
                .as_ref()
                .and_then(|e| e.roofs.get(&key))
                .context("Dach / Tetto")?;
            for (index, panel) in roof.slope.sides.iter().enumerate() {
                let dir = inv.north_deg.map(|n| {
                    (((panel.plan_deg - n).rem_euclid(360.) + 22.5) / 45.).floor() as usize % 8
                });
                builder.outside(
                    &mut calc,
                    external,
                    &key,
                    panel.area_m2,
                    dir,
                    boundary,
                    panel.tilt_deg,
                    Some(panel.plan_deg),
                    &format!("{}-{}", decks[&key], index + 1),
                )?;
                external += 1;
            }
        } else if matches!(boundary, Boundary::Roof | Boundary::Overhang) {
            builder.outside(
                &mut calc,
                external,
                &key,
                area,
                Some(8),
                boundary,
                if boundary == Boundary::Roof { 0. } else { 180. },
                None,
                &decks[&key],
            )?;
            external += 1;
        } else {
            let other =
                d.to.and_then(|to| {
                    if adjacent::heated(m, d.from) != adjacent::heated(m, to) {
                        Some(if adjacent::heated(m, d.from) {
                            to
                        } else {
                            d.from
                        })
                    } else {
                        None
                    }
                })
                .filter(|&i| settings.adjacent.contains_key(&m.zones[i].id));
            if other.is_some() {
                ensure!(
                    boundary.table(
                        boundary
                            .code(c.parts.assignments.get(&key).context("T-diff")?, settings)?
                    ) == FLOOR,
                    "A.8 · T-diff statt Erdreich / Usare T-diff · {key}"
                );
            }
            if boundary == Boundary::Soil {
                builder.out.quantities.surface(boundary, &decks[&key], area);
            }
            builder.special(&mut calc, &mut counts, &key, boundary, area, other)?;
        }
    }
    for pos in inv.shafts.iter().filter(|v| v.open()) {
        shaft::insert(
            builder.out,
            t,
            &mut calc,
            &mut builder.constructions,
            &mut counts,
            pos,
        )?;
    }
    for (key, boundary, area, other) in special {
        builder.special(&mut calc, &mut counts, &key, boundary, area, other)?;
    }
    for (i, (key, area, dir)) in wall_rows.iter().enumerate() {
        builder.outside(
            &mut calc,
            8 + i,
            key,
            *area,
            *dir,
            Boundary::Wall,
            90.,
            None,
            key,
        )?;
    }
    let (mut win, mut door, mut inner) = (47, 15, 62);
    for (o, wall, room, buffer, shade, dir) in openings {
        let row = if buffer {
            inner += 1;
            inner - 1
        } else if o.window() {
            win += 1;
            win - 1
        } else {
            door += 1;
            door - 1
        };
        builder.opening(&mut calc, o, &wall, room, buffer, row, shade, dir)?;
    }
    positions::finish(out, &decks)?;
    review::joint::feed(out, c, settings, choices)?;
    ground::derive(t, out, c, settings, &inv)?;
    Ok(())
}
