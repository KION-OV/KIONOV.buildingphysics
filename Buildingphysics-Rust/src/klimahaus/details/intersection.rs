//! A re-entrant corner and an internal partition can share one physical
//! section. Only merge the geometric representation when all three centre
//! lines, normals, storey and the complete vertical extent agree.
use super::*;

#[derive(Clone, Debug)]
pub(crate) struct Intersection {
    /// Wall in line with partition, return wall, partition.
    pub arms: [String; 3],
    pub outside_at_start: bool,
}

fn along(c: &Case, key: &str, p: DVec2) -> Option<(DVec2, DVec2)> {
    let id = key.split_once('-')?.1.parse::<u32>().ok()?;
    let mut matched = c
        .model
        .faces
        .iter()
        .filter(|f| f.wall == id)
        .filter_map(|f| {
            let a = f.a.v() - p;
            let b = f.b.v() - p;
            let dir = if a.length() < 1e-6 {
                b
            } else if b.length() < 1e-6 {
                a
            } else {
                return None;
            };
            let normal = f.outward.v().try_normalize()?;
            let axis = dir.try_normalize()?;
            if normal.dot(axis).abs() > 1e-6 {
                return None;
            }
            Some((axis, normal))
        });
    let head = matched.next()?;
    if matched.any(|(axis, n)| axis.distance(head.0) > 1e-6 || n.distance(head.1) > 1e-6) {
        return None;
    }
    Some(head)
}

fn common(c: &Case, corner: &Line, wall: &Line) -> Option<Intersection> {
    if corner.parts.len() != 2
        || wall.parts.len() != 3
        || !corner.angle.is_some_and(|v| (v - 270.).abs() < 1e-6)
        || corner.parts[0] != wall.parts[0]
        || corner.parts[1] != wall.parts[2]
        || !wall.parts[1].starts_with("I-")
        || corner.a != wall.a
        || corner.b != wall.b
        || corner.a[0] != corner.b[0]
        || corner.a[1] != corner.b[1]
    {
        return None;
    }
    let p = DVec2::new(corner.a[0], corner.a[1]);
    let (u, n) = along(c, &wall.parts[1], p)?;
    for (i, j) in [(0, 1), (1, 0)] {
        let (a, na) = along(c, &corner.parts[i], p)?;
        let (b, nb) = along(c, &corner.parts[j], p)?;
        if (u + a).length() < 1e-6
            && u.dot(b).abs() < 1e-6
            && (u + nb).length() < 1e-6
            && (b - na).length() < 1e-6
        {
            return Some(Intersection {
                arms: [
                    corner.parts[i].clone(),
                    corner.parts[j].clone(),
                    wall.parts[1].clone(),
                ],
                outside_at_start: na.dot(n) > 0.,
            });
        }
    }
    None
}

pub(super) fn linked(c: &Case, lines: &[Line]) -> BTreeMap<usize, Intersection> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (i, q) in lines.iter().enumerate() {
        if matches!(q.kind, Kind::Partition | Kind::Reentrant) {
            groups
                .entry((q.floor, q.a.map(f64::to_bits), q.b.map(f64::to_bits)))
                .or_default()
                .push(i);
        }
    }
    let mut out = BTreeMap::new();
    for group in groups.into_values() {
        let [i, j] = group.as_slice() else {
            continue;
        };
        let (i, j) = if lines[*i].kind == Kind::Reentrant {
            (*i, *j)
        } else {
            (*j, *i)
        };
        if lines[i].kind == Kind::Reentrant
            && lines[j].kind == Kind::Partition
            && let Some(link) = common(c, &lines[i], &lines[j])
        {
            out.insert(i, link.clone());
            out.insert(j, link);
        }
    }
    out
}

/// A shorter partition changes the cross-section for only one end
/// of the re-entrant edge. The original drawing and billing lines stay
/// intact. The section drawings and the thermal preview share two
/// disjoint intervals.
pub(crate) struct Slice {
    pub peer: usize,
    pub range: [f64; 2],
    pub other: [f64; 2],
    pub branch: Option<Intersection>,
}

/// Heights shared by the plan sheet and the thermal section. The
/// worksheet keeps the complete original lines and their own lengths.
#[derive(Clone, Debug, Serialize)]
pub struct HeightSlice {
    pub peer: String,
    pub with_partition: bool,
    pub range_m: [f64; 2],
    pub other_m: [f64; 2],
}

impl Slice {
    pub(crate) fn heights(&self) -> HeightSlice {
        HeightSlice {
            peer: format!("J-{:04}", self.peer + 1),
            with_partition: self.branch.is_some(),
            range_m: self.range,
            other_m: self.other,
        }
    }

    /// Keep a partial-height detail and any evidence local to this pair.
    /// Neither drawing numbers nor labels are stable project identifiers.
    pub(super) fn token(&self, base: &str, position: &Line, lines: &[Line], c: &Case) -> String {
        let peer = &lines[self.peer];
        let parts = peer
            .parts
            .iter()
            .map(|k| c.parts.assignments.get(k).unwrap_or(k))
            .collect::<Vec<_>>();
        store::fingerprint(&(
            "KH-height/1",
            base,
            position,
            peer,
            parts,
            self.branch.as_ref().map(|q| q.outside_at_start),
        ))
    }
}

pub(crate) const HEIGHT_TEXT_M: f64 = 0.026;

impl Section {
    /// Underlined captions are part of the detail in every drawing
    /// format. They never substitute or extend a measured junction.
    pub(super) fn height_labels(&mut self, i: usize, line: &Line, l: Lang) {
        let Some(span) = &self.span else { return };
        let mut points = self.shapes.iter().flat_map(|s| s.points.iter());
        let Some(a) = points.next() else { return };
        let (mut lo, mut hi, mut y) = (a.x, a.x, a.y);
        for p in points {
            lo = lo.min(p.x);
            hi = hi.max(p.x);
            y = y.min(p.y);
        }
        let x = (lo + hi) * 0.5;
        let [z0, z1] = span.range_m;
        let own = format!("J-{:04}", i + 1);
        let labels = [
            format!(
                "{own}   Z {} - {} m   /   L {} m",
                l.num(z0, 3),
                l.num(z1, 3),
                l.num(z1 - z0, 3)
            ),
            format!(
                "{} {} m   /   {} {}",
                l.t("MODELL", "MODELLO"),
                l.num(line.metres, 3),
                l.t("SIEHE", "VEDI"),
                span.peer
            ),
        ];
        let width =
            labels.iter().map(String::len).max().unwrap_or_default() as f64 * HEIGHT_TEXT_M * 0.825
                + 0.08;
        for (row, label) in labels.into_iter().enumerate() {
            let at = y - 0.148 - 0.112 * row as f64;
            self.shapes.push(Shape {
                floor: line.floor,
                layer: "KH-SPAN",
                points: vec![p(x - width * 0.5, at), p(x + width * 0.5, at)],
                closed: false,
                anchor: p(x, at + 0.042),
                label,
                key: own.clone(),
            });
        }
        self.warning(l.t(
            "Teilbereich in der Höhe. Modelllänge und Abschnitt getrennt lesen. Den Übergang am Ende der Innenwand in 3D prüfen.",
            "Sezione limitata in altezza. Distinguere la lunghezza del modello da quella del tratto. Verificare in 3D il raccordo alla fine del tramezzo.",
        ));
    }
}

fn intervals(corner: &Line, wall: &Line) -> Option<([f64; 2], [f64; 2])> {
    if corner.kind != Kind::Reentrant
        || wall.kind != Kind::Partition
        || corner.floor != wall.floor
        || corner.zones != wall.zones
        || corner.a[..2] != wall.a[..2]
        || corner.b[..2] != wall.b[..2]
        || corner.a[..2] != corner.b[..2]
    {
        return None;
    }
    let (a, b) = (corner.a[2], corner.b[2]);
    let (u, v) = (wall.a[2], wall.b[2]);
    if !([a, b, u, v].iter().all(|z| z.is_finite())
        && v - u > 1e-6
        && (b - a - corner.metres).abs() < 1e-6
        && (v - u - wall.metres).abs() < 1e-6)
    {
        return None;
    }
    // A partition ending in the middle on both sides would need a
    // third section. Never extrapolate it to either storey boundary.
    let free = if u == a && v < b - 1e-6 {
        [v, b]
    } else if v == b && u > a + 1e-6 {
        [a, u]
    } else {
        return None;
    };
    Some((free, [u, v]))
}

pub(crate) fn partial(c: &Case, lines: &[Line]) -> BTreeMap<usize, Slice> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (i, q) in lines.iter().enumerate() {
        if matches!(q.kind, Kind::Partition | Kind::Reentrant) && q.a[..2] == q.b[..2] {
            let at = [q.a[0], q.a[1]].map(|x| if x == 0. { 0 } else { x.to_bits() });
            groups.entry((q.floor, at)).or_default().push(i);
        }
    }
    let mut out = BTreeMap::new();
    for group in groups.into_values() {
        let [i, j] = group.as_slice() else { continue };
        let (i, j) = if lines[*i].kind == Kind::Reentrant {
            (*i, *j)
        } else {
            (*j, *i)
        };
        let (corner, wall) = (&lines[i], &lines[j]);
        let Some((free, shared)) = intervals(corner, wall) else {
            continue;
        };
        let mut section = corner.clone();
        section.a = wall.a;
        section.b = wall.b;
        section.metres = wall.metres;
        let Some(join) = common(c, &section, wall) else {
            continue;
        };
        out.insert(
            i,
            Slice {
                peer: j,
                range: free,
                other: shared,
                branch: None,
            },
        );
        out.insert(
            j,
            Slice {
                peer: i,
                range: shared,
                other: free,
                branch: Some(join),
            },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(kind: Kind, a: f64, b: f64) -> Line {
        Line {
            kind,
            floor: 2,
            zones: vec![0, 1],
            parts: vec![],
            a: [8., 2., a],
            b: [8., 2., b],
            metres: b - a,
            angle: None,
        }
    }

    #[test]
    fn shorter_partition_uses_the_corner_in_both_languages() -> Result<()> {
        let study = static137::HouseExample::CasaClimaRA11.detached(None)?;
        for (i, c) in study.project.cases.iter().enumerate() {
            let inv = crate::klimahaus::derive(&study.project, c)?;
            let de = derive(&study, i, &inv, Lang::De);
            let it = derive(&study, i, &inv, Lang::It);
            assert_eq!(de.details.iter().filter(|s| s.span.is_some()).count(), 2);
            let j = c.junctions_for(c.kh_static.as_ref());
            let cuts = partial(c, &j.graph.lines);
            assert_eq!(cuts.len(), 2);
            for (ix, cut) in cuts {
                let pos = &de.lines[ix];
                let line = &j.graph.lines[ix];
                let other = &de.lines[cut.peer];
                assert_eq!(pos.line.metres, line.metres);
                assert_eq!(pos.type_hash, it.lines[ix].type_hash);
                assert_eq!(pos.location_hash, it.lines[ix].location_hash);
                assert_ne!(pos.type_hash, other.type_hash);
                for sheet in [&de, &it] {
                    let d = sheet.details.iter().find(|f| f.code == pos.detail).unwrap();
                    let span = d.span.as_ref().unwrap();
                    assert_eq!(span.peer, other.id);
                    assert_eq!(span.with_partition, line.kind == Kind::Partition);
                    assert_eq!(span.range_m, cut.range);
                    assert_eq!(d.length, line.metres);
                    assert_eq!(d.count, 1);
                    assert_eq!(d.parts.len(), if span.with_partition { 3 } else { 2 });
                    let labels: Vec<_> = d.shapes.iter().filter(|s| s.layer == "KH-SPAN").collect();
                    assert_eq!(labels.len(), 2);
                    assert!(labels[0].label.starts_with(&pos.id));
                    assert!(labels[1].label.ends_with(&other.id));
                    assert!(labels[0].points[0].y > labels[1].anchor.y);
                    let branch = d
                        .shapes
                        .iter()
                        .filter(|s| s.closed && s.label.starts_with('C'))
                        .collect::<Vec<_>>();
                    assert_eq!(!branch.is_empty(), span.with_partition);
                    if span.with_partition {
                        assert_eq!(span.range_m, [3.33, 6.08]);
                        assert!(branch.iter().all(|s| s.points.iter().all(|p| p.x < 0.)));
                        assert!(
                            d.layers
                                .iter()
                                .filter(|b| b.id.starts_with('C'))
                                .all(|b| b.source.starts_with("IW"))
                        );
                    } else {
                        assert_eq!(span.range_m[0], 6.08);
                        assert_eq!(span.range_m[1], line.b[2]);
                        assert!(span.range_m[1] - span.range_m[0] < d.length);
                    }
                }
                // A proof for the former schematic detail must not follow
                // a shortened wall or a change to the other section.
                let mut changed = j.graph.lines.clone();
                changed[cut.peer].b[2] += 0.1;
                let key = cut.token("base", line, &j.graph.lines, c);
                assert_ne!(key, cut.token("base", line, &changed, c));
                assert_ne!(key, cut.token("other", line, &j.graph.lines, c));
                let mut old = j.graph.lines.clone();
                old.remove(cut.peer);
                assert!(partial(c, &old).is_empty());
            }
        }
        Ok(())
    }

    #[test]
    fn only_a_partition_with_one_shared_end_produces_two_intervals() {
        let corner = line(Kind::Reentrant, 3.33, 7.61);
        let wall = line(Kind::Partition, 3.33, 6.08);
        assert_eq!(
            intervals(&corner, &wall),
            Some(([6.08, 7.61], [3.33, 6.08]))
        );
        assert_eq!(
            intervals(&corner, &line(Kind::Partition, 5., 7.61)),
            Some(([3.33, 5.], [5., 7.61]))
        );
        for (u, v) in [
            (3.33, 7.61),
            (2., 6.08),
            (3.33, 8.),
            (4., 6.),
            (3.33, 3.33),
            (6., 3.33),
        ] {
            assert!(intervals(&corner, &line(Kind::Partition, u, v)).is_none());
        }
        let mut other = wall.clone();
        other.metres += 0.1;
        assert!(intervals(&corner, &other).is_none());
        other = wall.clone();
        other.zones[1] = 7;
        assert!(intervals(&corner, &other).is_none());
        other = wall.clone();
        other.a[0] += 0.01;
        assert!(intervals(&corner, &other).is_none());
        other = wall;
        other.floor = 0;
        assert!(intervals(&corner, &other).is_none());
    }
}
