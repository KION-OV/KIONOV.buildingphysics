//! Detailed ground transfer. In 1.3.7 the reference of each analytical
//! calculation is an assembly name. Multiple rows of the same assembly
//! would select only the first area. Keep the contributing model IDs.
use super::boundary::Boundary;
use super::*;
use crate::{
    klimahaus::{
        Inventory,
        geometry::{Exterior, Foundation},
    },
    library::joints::Kind,
};
mod footprint;
pub(in crate::klimahaus) use footprint::floor_line;
pub const SHEET: &str = "calc boden-terr(det)";
pub const TABLE: &str = "boden-terr";
pub const STARTS: [usize; 4] = [14, 19, 24, 29];
pub fn lines() -> impl Iterator<Item = usize> {
    STARTS.into_iter().flat_map(|r| [r, r + 1])
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub keys: Vec<String>,
    pub assembly: String,
    pub row: usize,
    pub wall: bool,
    pub over_basement: bool,
    pub area: f64,
    pub detail: Option<usize>,
    pub perimeter: Option<f64>,
    pub width: Option<f64>,
    pub basement_air: Option<f64>,
    pub buried_walls: BTreeSet<String>,
    pub length: Option<f64>,
    pub psi: Option<f64>,
}
impl Link {
    pub fn first(&self) -> Option<usize> {
        let row = self.detail?;
        STARTS.into_iter().find(|r| row == *r || row == *r + 1)
    }
    pub fn group(&self) -> Option<usize> {
        let r = self.first()?;
        STARTS.iter().position(|&n| n == r)
    }
    pub fn bridge_index(&self) -> Option<usize> {
        Some(47 + self.group()? * 2 + self.detail? - self.first()?)
    }
    pub fn name(&self, l: Lang) -> &'static str {
        match self.first() {
            Some(14) => l.t("Bodenplatte", "Pavimento a terra"),
            Some(19) => l.t("Belüfteter Hohlraum", "Vespaio aerato"),
            Some(24) => l.t("Beheizter Keller", "Interrato riscaldato"),
            Some(29) => l.t("Unbeheizter Keller", "Interrato non riscaldato"),
            _ if self.wall => l.t("Wand gegen Erdreich", "Parete controterra"),
            _ => l.t("Zuordnung offen", "Associazione mancante"),
        }
    }
}

/// Return true for a further contribution to an existing assembly.
pub(super) fn group(
    plan: &mut Plan,
    boundary: Boundary,
    key: &str,
    label: &str,
    row: usize,
    area: f64,
) -> Result<bool> {
    let wall = boundary == Boundary::Buried;
    let over_basement = boundary == Boundary::Below;
    if let Some(q) = plan.ground.iter_mut().find(|q| q.assembly == label) {
        ensure!(
            q.wall == wall && q.over_basement == over_basement && !q.keys.iter().any(|k| k == key),
            "Erdreich · Aufbau und Lage prüfen / Terreno · verificare elemento e posizione · {label}"
        );
        q.keys.push(key.to_owned());
        q.area += area;
        let (r, area) = (q.row, q.area);
        plan.add(TABLE, &format!("E{r}"), area, "model");
        return Ok(true);
    }
    plan.ground.push(Link {
        keys: vec![key.to_owned()],
        assembly: label.to_owned(),
        row,
        wall,
        over_basement,
        area,
        detail: None,
        perimeter: None,
        width: None,
        basement_air: None,
        buried_walls: BTreeSet::new(),
        length: None,
        psi: None,
    });
    Ok(false)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-7_f64.max(a.abs() * 1e-9)
}
fn component<'a>(map: &'a Fields, row: usize) -> Option<&'a str> {
    match map.get(&format!("{SHEET}!B{row}")) {
        Some(Input::Text(v)) if !v.trim().is_empty() => Some(v.as_str()),
        _ => None,
    }
}
fn preferred(q: &Link, foundation: Foundation, buried: bool) -> Option<usize> {
    if q.wall {
        return None;
    }
    if q.over_basement {
        return Some(29);
    }
    if buried {
        return Some(24);
    }
    match foundation {
        Foundation::Unspecified => None,
        Foundation::Ventilated | Foundation::Insulated => Some(19),
        Foundation::Raft | Foundation::Strip | Foundation::FoamGlass => Some(14),
    }
}
fn grouped_loss(items: &[(f64, f64)]) -> Option<(f64, f64)> {
    let l = items.iter().map(|q| q.0).sum::<f64>();
    if l <= 0. {
        return None;
    }
    let h = items.iter().map(|(x, y)| x * y).sum::<f64>();
    Some((l, h / l))
}
fn automated(out: &mut Plan, s: &Settings, row: usize, col: char, value: impl Into<Input>) {
    let address = format!("{col}{row}");
    if !s.fields.contains_key(&format!("{SHEET}!{address}")) {
        out.add(SHEET, &address, value, "soil");
    }
}
/// Take the transmittance from the very same buried wall build-up
/// evaluated for this plan. A manual Rse is required to split Rsi + Rse.
fn wall_inputs(t: &Template, out: &mut Plan, s: &Settings, row: usize, wall: &Link) -> Result<()> {
    let Some(sheet)=(1..=30).map(|i|i.to_string()).find(|i|matches!(out.fields.get(&format!("{i}!B6")),Some(Input::Text(name)) if name==&wall.assembly)) else {
        out.issue("ground-basement");
        return Ok(());
    };
    let mut calc = t.evaluate(&out.fields)?;
    let value = |col| {
        s.fields
            .get(&format!("{SHEET}!{col}{row}"))
            .and_then(Input::number)
    };
    let mut set = |col, v| {
        if value(col).is_some_and(|x| !close(x, v)) {
            out.issue("ground-wall-u")
        }
        automated(out, s, row, col, v)
    };
    if let Some(u) = calc
        .value(t.book.key(&sheet, "Z19")?)
        .number()
        .filter(|v| *v > 0.)
    {
        set('F', u);
    }
    if let Some(r) = calc.value(t.book.key(&sheet, "V46")?).number() {
        match (value('G'), value('H')) {
            (_, Some(e)) if e >= 0. && e < r => set('G', r - e),
            (Some(i), _) if i > 0. && i <= r => set('H', (r - i).max(0.)),
            (Some(_), _) | (_, Some(_)) => out.issue("ground-wall-u"),
            _ => {}
        }
    }
    Ok(())
}
pub(super) fn derive(
    t: &Template,
    out: &mut Plan,
    c: &Case,
    s: &Settings,
    inv: &Inventory,
) -> Result<()> {
    let mut labels = BTreeMap::new();
    let mut used = BTreeSet::new();
    for row in lines() {
        if let Some(label) = component(&s.fields, row) {
            ensure!(
                labels.insert(label.to_owned(), row).is_none(),
                "Erdreich doppelt / Terreno duplicato · {label}"
            );
            used.insert(row);
        }
    }
    let mut list = std::mem::take(&mut out.ground);
    let walls = list.iter().filter(|q| q.wall).cloned().collect::<Vec<_>>();
    let footprints = list
        .iter()
        .map(|q| footprint::measure(c, q, inv.exterior.as_ref()))
        .collect::<Vec<_>>();
    for (q, footprint) in list.iter_mut().zip(&footprints) {
        if q.wall {
            continue;
        }
        let (perimeter, width) = (footprint.perimeter, footprint.thickness);
        q.basement_air = footprint.volume;
        q.buried_walls = footprint.buried.clone();
        let buried = !q.buried_walls.is_empty();
        q.perimeter = perimeter;
        q.width = width;
        let guess = preferred(
            q,
            inv.exterior
                .as_ref()
                .map(|e| e.gauge.foundation)
                .unwrap_or_default(),
            buried,
        );
        let explicit = labels.get(&q.assembly).copied();
        let row = explicit.or_else(|| {
            let first = guess?;
            [first, first + 1].into_iter().find(|n| !used.contains(n))
        });
        let Some(row) = row else {
            out.issue("ground-parameters");
            continue;
        };
        used.insert(row);
        q.detail = Some(row);
        if guess.is_some() && q.first() != guess {
            out.issue("ground-type")
        }
        automated(out, s, row, 'B', q.assembly.clone());
        if let Some(p) = q.perimeter {
            automated(out, s, row, 'C', p)
        }
        if row < 29 {
            if let Some(d) = width {
                automated(out, s, row, 'D', d)
            }
        }
        if q.first() == Some(29)
            && let Some(v) = q.basement_air
        {
            automated(out, s, row, 'E', v)
        }
        if q.first() == Some(24) {
            let matching = walls
                .iter()
                .filter(|g| g.keys.iter().any(|k| q.buried_walls.contains(k)))
                .collect::<Vec<_>>();
            if let [group] = matching.as_slice()
                && q.buried_walls.iter().all(|w| group.keys.contains(w))
            {
                wall_inputs(t, out, s, row, group)?;
            } else if matching.is_empty()
                || q.buried_walls
                    .iter()
                    .any(|w| !matching.iter().any(|g| g.keys.contains(w)))
            {
                out.issue("ground-basement")
            } else {
                out.issue("ground-walls");
            }
        }
    }
    // A lateral bridge shared by two analytical basements is not
    // assignable without further information. Do not count it twice.
    let mut allocation = vec![Vec::<usize>::new(); list.len()];
    for (i, l) in out
        .joints
        .iter()
        .enumerate()
        .filter(|(_, l)| l.ground && l.origin != review::joint::Origin::Resolved)
    {
        let candidates = list
            .iter()
            .zip(&footprints)
            .enumerate()
            .filter(|(_, (q, fp))| {
                if q.wall || q.detail.is_none() {
                    return false;
                }
                if l.kind
                    == if q.over_basement {
                        Kind::Slab
                    } else {
                        Kind::Ground
                    }
                    && l.parts.iter().any(|k| q.keys.contains(k))
                {
                    return true;
                }
                q.first() == Some(24)
                    && l.kind != Kind::Ground
                    && l.zones.iter().any(|i| fp.rooms.contains(&(i - 1)))
                    && l.parts.iter().any(|k| q.buried_walls.contains(k))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if let [idx] = candidates.as_slice() {
            allocation[*idx].push(i)
        }
    }
    for (q, positions) in list.iter_mut().zip(allocation) {
        let Some(row) = q.detail else { continue };
        let terms = positions
            .iter()
            .filter_map(|&i| {
                let l = &out.joints[i];
                Some((l.metres, l.psi?))
            })
            .collect::<Vec<_>>();
        if let Some((length, psi)) = grouped_loss(&terms) {
            q.psi = Some(psi);
            q.length = Some(length);
            let custom = |col| s.fields.get(&format!("{SHEET}!{col}{row}"));
            let linked = custom('K').is_none_or(|v| v.number().is_some_and(|x| close(x, psi)))
                && custom('L').is_none_or(|v| v.number().is_some_and(|x| close(x, length)));
            if linked {
                automated(out, s, row, 'K', psi);
                automated(out, s, row, 'L', length);
                automated(out, s, row, 'M', format!("BP {}", row));
                for index in positions {
                    out.joints[index].row = Some(row);
                }
            } else {
                out.issue("ground-manual")
            }
        }
    }
    if walls.iter().flat_map(|w| &w.keys).any(|k| {
        !list
            .iter()
            .any(|q| q.first() == Some(24) && q.buried_walls.contains(k))
    }) {
        out.issue("ground-basement")
    }
    if !s.envelope_manual
        && labels
            .keys()
            .any(|name| !list.iter().any(|q| q.assembly == *name))
    {
        out.issue("ground-orphan")
    }
    out.ground = list;
    if out.joints.iter().any(|q| {
        q.ground
            && !matches!(
                q.origin,
                review::joint::Origin::None | review::joint::Origin::Resolved
            )
            && q.row.is_none()
    }) {
        out.issue("bridge-ground")
    }
    Ok(())
}

fn required(row: usize) -> &'static [char] {
    match row {
        14 | 15 => &['C', 'D'],
        19 | 20 => &['C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'],
        24 | 25 => &['C', 'D', 'E', 'F', 'G', 'H'],
        29 | 30 => &['C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'],
        _ => &[],
    }
}
/// An incomplete form must remain editable. Don't supply a groundwater
/// depth, a conductivity or a basement volume merely to clear an error.
pub(super) fn check(t: &Template, out: &mut Plan) -> Result<()> {
    let fields = &out.fields;
    let active = lines()
        .filter(|&n| component(fields, n).is_some())
        .collect::<Vec<_>>();
    if active.is_empty() && out.ground.is_empty() {
        return Ok(());
    }
    let mut notes = BTreeSet::new();
    let get = |cell: &str| -> Option<f64> {
        if let Some(v) = fields.get(&format!("{SHEET}!{cell}")) {
            return v.number();
        }
        let k = t.book.key(SHEET, cell).ok()?;
        (!t.book.is_formula(k))
            .then(|| t.book.stored(k).number())
            .flatten()
    };
    if ["G6", "G7"].iter().any(|a| !get(a).is_some_and(|x| x > 0.)) {
        notes.insert("ground-material");
    }
    if !get("G9").is_some_and(|n| n > 0.) || !get("G10").is_some_and(|n| n >= 0.) {
        notes.insert("ground-water");
    }
    if active.is_empty() {
        notes.insert("ground-parameters");
    }
    for &row in &active {
        let n = |col: char| get(&format!("{col}{row}"));
        for &letter in required(row) {
            let positive = letter == 'C'
                || letter == 'D' && row < 29
                || letter == 'E' && row >= 24
                || (19..=20).contains(&row) && matches!(letter, 'F' | 'G' | 'J')
                || (24..=25).contains(&row) && letter == 'F'
                || row >= 29 && matches!(letter, 'G' | 'I' | 'J');
            if !n(letter).is_some_and(|v| if positive { v > 0. } else { v >= 0. }) {
                notes.insert("ground-parameters");
            }
        }
        if row <= 15 {
            let edge = ['E', 'F', 'G'].map(n);
            if edge.iter().any(|v| v.is_some_and(|x| x != 0.))
                && !edge.iter().all(|v| v.is_some_and(|x| x > 0.))
            {
                notes.insert("ground-edge");
            }
        }
        if let Some((q, expected)) = out
            .ground
            .iter()
            .find(|q| q.detail == Some(row))
            .map(|q| (q, q.length))
        {
            if row >= 29
                && q.basement_air
                    .zip(n('E'))
                    .is_some_and(|(x, y)| !close(x, y))
                || q.perimeter.zip(n('C')).is_some_and(|(x, y)| !close(x, y))
                || row < 29 && q.width.zip(n('D')).is_some_and(|(x, y)| !close(x, y))
                || expected.zip(n('L')).is_some_and(|(x, y)| !close(x, y))
            {
                notes.insert("ground-manual");
            }
        }
        if n('K').is_some() != n('L').is_some() || n('L').is_some_and(|x| x < 0.) {
            notes.insert("ground-parameters");
        }
    }
    for key in notes {
        out.issue(key)
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reading {
    pub link: Link,
    pub area: Option<f64>,
    pub u: Option<f64>,
    pub factor: Option<f64>,
    pub conductance: Option<f64>,
    pub u_with_bridges: Option<f64>,
    pub conductance_with_bridges: Option<f64>,
    pub characteristic: Option<f64>,
    pub hg: Option<f64>,
    pub hg_water: Option<f64>,
    pub effective_area: Option<f64>,
    pub bridge_conductance: Option<f64>,
    pub uncorrected: Option<f64>,
    pub matched: bool,
    pub perimeter: Option<f64>,
    pub width: Option<f64>,
    pub depth: Option<f64>,
    pub speed: Option<f64>,
    pub coefficient: Option<f64>,
    pub length: Option<f64>,
}
impl Reading {
    pub fn cells(&self) -> Vec<(String, &'static str, String, Option<f64>)> {
        let mut v = vec![];
        let table_row = self.link.row;
        for (id, addr, value) in [
            ("area", "L", self.area),
            ("u", "M", self.u),
            ("factor", "N", self.factor),
            ("transmission", "O", self.conductance),
        ] {
            v.push((
                format!("ground-assembly-{table_row}-{id}"),
                TABLE,
                format!("{addr}{table_row}"),
                value,
            ));
        }
        if let Some(row) = self.link.detail {
            for (id, addr, value) in [
                ("incl_u", "P", self.u_with_bridges),
                ("incl_h", "U", self.conductance_with_bridges),
                ("dimension", "W", self.characteristic),
                ("hg", "AF", self.hg),
                ("hg_gw", "AG", self.hg_water),
            ] {
                v.push((
                    format!("ground-{row}-{id}"),
                    SHEET,
                    format!("{addr}{row}"),
                    value,
                ));
            }
            v.push((
                format!("ground-{row}-area"),
                SHEET,
                format!("O{row}"),
                self.effective_area,
            ));
            if let Some(n) = self
                .link
                .bridge_index()
                .filter(|_| self.coefficient.is_some() && self.length.is_some())
            {
                v.push((
                    format!("ground-{row}-heat"),
                    BRIDGE,
                    format!("G{n}"),
                    self.bridge_conductance,
                ));
                v.push((
                    format!("ground-{row}-raw"),
                    BRIDGE,
                    format!("H{n}"),
                    self.uncorrected,
                ));
            }
        }
        v
    }
}
pub(super) fn read(t: &Template, plan: &Plan, calc: &mut Calculation<'_>) -> Vec<Reading> {
    let mut value = |sheet: &str, cell: &str| {
        t.book
            .key(sheet, cell)
            .ok()
            .and_then(|k| calc.value(k).number())
    };
    let mut list = Vec::new();
    for q in &plan.ground {
        let effective_area = q.detail.and_then(|row| value(SHEET, &format!("O{row}")));
        let bridge_conductance = q
            .bridge_index()
            .and_then(|n| value(BRIDGE, &format!("G{n}")));
        let uncorrected = q
            .bridge_index()
            .and_then(|n| value(BRIDGE, &format!("H{n}")));
        let depth = value(SHEET, "G9");
        let speed = value(SHEET, "G10");
        let mut get = |col: char| {
            q.detail
                .and_then(|row| value(SHEET, &format!("{col}{row}")))
        };
        let perimeter = get('C');
        let width = if q.first() != Some(29) {
            get('D')
        } else {
            None
        };
        let coefficient = get('K');
        let length = get('L');
        let area = value(TABLE, &format!("L{}", q.row));
        let u = value(TABLE, &format!("M{}", q.row));
        let factor = value(TABLE, &format!("N{}", q.row));
        let conductance = value(TABLE, &format!("O{}", q.row));
        let u_with_bridges = q.detail.and_then(|row| value(SHEET, &format!("P{row}")));
        let conductance_with_bridges = q.detail.and_then(|row| value(SHEET, &format!("U{row}")));
        let characteristic = q.detail.and_then(|row| value(SHEET, &format!("W{row}")));
        let hg = q.detail.and_then(|row| value(SHEET, &format!("AF{row}")));
        let hg_water = q.detail.and_then(|row| value(SHEET, &format!("AG{row}")));
        let linked = area.is_some_and(|a| close(a, q.area))
            && match (u, factor, conductance) {
                (Some(u), Some(f), Some(h)) => u > 0. && close(q.area * u * f, h),
                _ => false,
            };
        let matched = linked
            && if q.wall {
                q.keys.iter().all(|k| {
                    plan.ground
                        .iter()
                        .any(|v| v.first() == Some(24) && v.buried_walls.contains(k))
                })
            } else {
                effective_area.is_some_and(|x| close(x, q.area))
                    && hg.is_some_and(|v| v >= 0.)
                    && hg_water.is_some_and(|v| v >= 0.)
                    && characteristic
                        .zip(perimeter)
                        .is_some_and(|(b, p)| close(b * p, 2. * q.area))
                    && conductance_with_bridges
                        .zip(conductance)
                        .is_some_and(|(total, h)| close(total, h + uncorrected.unwrap_or(0.)))
                    && match (coefficient, length) {
                        (Some(psi), Some(l)) => {
                            uncorrected.is_some_and(|h| close(h, psi * l))
                                && bridge_conductance.is_some()
                        }
                        (None, None) => q.length.is_none(),
                        _ => false,
                    }
            };
        list.push(Reading {
            link: q.clone(),
            area,
            u,
            factor,
            conductance,
            u_with_bridges,
            conductance_with_bridges,
            characteristic,
            hg,
            hg_water,
            effective_area,
            bridge_conductance,
            uncorrected,
            matched,
            perimeter,
            width,
            depth,
            speed,
            coefficient,
            length,
        });
    }
    list
}
pub(super) fn write(dir: &Path, data: &[Reading], l: Lang) -> Result<()> {
    if data.is_empty() {
        return Ok(());
    }
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Erdreich.csv"))?;
    csv.write_record([
        l.t("Aufbau", "Stratigrafia"),
        l.t("Lage", "Posizione"),
        TABLE,
        SHEET,
        l.t("Teilflächen", "Superfici"),
        l.t("Modell m²", "Modello m²"),
        l.t("Rechnung m²", "Calcolo m²"),
        l.t("Umfang Modell m", "Perimetro modello m"),
        l.t("Umfang Eingabe m", "Perimetro inserito m"),
        l.t("Wand m", "Parete m"),
        l.t("Grundwasser m", "Falda m"),
        "m/s",
        "ψ W/(mK)",
        "L m",
        "ψ × L W/K",
        l.t("Korrigiert W/K", "Corretto W/K"),
        "U W/(m²K)",
        "f",
        "A × U × f W/K",
        "U + ψ × L / A W/(m²K)",
        "H + ψ × L W/K",
        "B′ m",
        "Hg W/K",
        "Hg × Gw W/K",
        l.t("Luftvolumen Keller m³", "Aria interrato m³"),
        l.t("Bezugsprüfung", "Verifica riferimento"),
    ])?;
    for r in data {
        let q = &r.link;
        let f = |v: Option<f64>| v.map(|n| l.num(n, 9)).unwrap_or_default();
        csv.write_record([
            q.assembly.clone(),
            q.name(l).into(),
            q.row.to_string(),
            q.detail.map(|n| n.to_string()).unwrap_or_default(),
            q.keys.join(", "),
            f(Some(q.area)),
            f(r.effective_area.or(r.area)),
            f(q.perimeter),
            f(r.perimeter),
            f(r.width),
            f(r.depth),
            f(r.speed),
            f(r.coefficient),
            f(r.length),
            f(r.uncorrected),
            f(r.bridge_conductance),
            f(r.u),
            f(r.factor),
            f(r.conductance),
            f(r.u_with_bridges),
            f(r.conductance_with_bridges),
            f(r.characteristic),
            f(r.hg),
            f(r.hg_water),
            f(q.basement_air),
            if r.matched {
                "OK"
            } else {
                l.t("Offen", "Aperta")
            }
            .into(),
        ])?;
    }
    csv.flush()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_rows() {
        for (i, row) in lines().enumerate() {
            let q = Link {
                keys: vec![],
                assembly: String::new(),
                row: 8,
                wall: false,
                over_basement: false,
                area: 15.,
                detail: Some(row),
                perimeter: None,
                width: None,
                basement_air: None,
                buried_walls: BTreeSet::new(),
                length: None,
                psi: None,
            };
            assert_eq!(q.group(), Some(i / 2));
            assert_eq!(q.bridge_index(), Some(47 + i));
        }
    }
    #[test]
    fn aggregation_preserves_heat() {
        let (l, psi) = grouped_loss(&[(8., 0.07), (12., 0.03)]).unwrap();
        assert_eq!(l, 20.);
        assert!(close(l * psi, 0.92));
        assert!(grouped_loss(&[]).is_none());
    }
}
