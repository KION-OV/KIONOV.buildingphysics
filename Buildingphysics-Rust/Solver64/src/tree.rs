use crate::project::{MAX_CELLS, Project, coordinates};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub depth: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leaf {
    pub root: usize,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub level: u8,
}
impl Leaf {
    pub fn width(&self, a: usize) -> f64 {
        self.hi[a] - self.lo[a]
    }
    pub fn volume(&self) -> f64 {
        self.width(0) * self.width(1) * self.width(2)
    }
}
// Keep headroom for a 120,000-cell root grid on one axis. Permanent
// zones remain limited to eight levels, front tracking can request more.
pub(crate) const MAX_DEPTH: u8 = 12;
const SCALE: i32 = 1 << MAX_DEPTH;
const _: () = assert!(MAX_CELLS <= i32::MAX as usize / SCALE as usize);
#[derive(Clone, Copy)]
struct Node {
    leaf: Leaf,
    pos: [i32; 3],
}
impl Node {
    fn size(&self) -> i32 {
        SCALE >> self.leaf.level
    }
    fn split(&self, dim: usize, cuts: [bool; 3], out: &mut Vec<Node>) -> Result<()> {
        ensure!(
            self.leaf.level < MAX_DEPTH,
            "Das lokale Netz benötigt mehr als {MAX_DEPTH} Teilungen. Grundzelle verkleinern oder Zielweite erhöhen."
        );
        ensure!(
            (0..dim).all(|a| !cuts[a] || self.leaf.width(a) >= 0.000019999),
            "Lokale Zellweite unter 0,01 mm. Weniger Stufen wählen."
        );
        for mask in 0..(1 << dim) {
            if (0..dim).any(|a| !cuts[a] && mask & (1 << a) != 0) {
                continue;
            }
            let mut c = *self;
            c.leaf.level += 1;
            for a in 0..dim {
                if !cuts[a] {
                    continue;
                }
                let mid = (self.leaf.lo[a] + self.leaf.hi[a]) * 0.5;
                if mask & (1 << a) != 0 {
                    c.pos[a] += c.size();
                    c.leaf.lo[a] = mid;
                } else {
                    c.leaf.hi[a] = mid;
                }
            }
            out.push(c);
        }
        ensure!(
            out.len() <= MAX_CELLS,
            "Lokales Netz über 120.000 aktiven Zellen. Bereich oder Stufenzahl verkleinern."
        );
        Ok(())
    }
}
pub struct Mesh {
    pub leaves: Vec<Leaf>,
    pub neighbors: Vec<[Option<usize>; 6]>,
}
impl Mesh {
    pub fn build(p: &Project) -> Result<Self> {
        Self::marked(p, |_| false)
    }
    pub(crate) fn marked(p: &Project, extra: impl Fn(&Leaf) -> bool) -> Result<Self> {
        let dim = if p.is_3d { 3 } else { 2 };
        let shape = p.shape();
        let cuts = p.refinement_axes;
        ensure!(
            cuts[..dim].contains(&true),
            "Keine aktive Richtung für die lokale Verfeinerung."
        );
        ensure!(p.zones.len() <= 256, "Maximal 256 lokale Bereiche");
        for z in &p.zones {
            ensure!(
                (1..=8).contains(&z.depth)
                    && (0..dim)
                        .all(|a| z.lo[a].is_finite() && z.hi[a].is_finite() && z.lo[a] < z.hi[a]),
                "Ungültiger lokaler Bereich"
            );
        }
        let mut nodes = Vec::new();
        for (root, key) in p.cells.iter().enumerate() {
            if key.is_none() {
                continue;
            }
            let idx = coordinates(shape, root);
            let lo = std::array::from_fn(|a| p.axes[a][idx[a]]);
            let hi = std::array::from_fn(|a| p.axes[a][idx[a] + 1]);
            nodes.push(Node {
                leaf: Leaf {
                    root,
                    lo,
                    hi,
                    level: 0,
                },
                pos: idx.map(|v| v as i32 * SCALE),
            });
        }
        // Key by integer lower corner on a dyadic reference grid per root.
        // Neighbour lookup is independent of floating-point world coordinates.
        loop {
            let mut split = vec![false; nodes.len()];
            for (i, n) in nodes.iter().enumerate() {
                split[i] = extra(&n.leaf)
                    || p.zones.iter().any(|z| {
                        n.leaf.level < z.depth
                            && (0..dim).all(|a| {
                                n.leaf.hi[a] > z.lo[a] + 1e-12 && n.leaf.lo[a] < z.hi[a] - 1e-12
                            })
                    });
            }
            let mut neighbors = Vec::new();
            if !split.contains(&true) {
                let lookup = nodes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (n.pos, i))
                    .collect::<HashMap<_, _>>();
                for n in &nodes {
                    let mut row = [None; 6];
                    for f in 0..2 * dim {
                        let a = f / 2;
                        let mut probe = n.pos;
                        probe[a] += if f % 2 == 0 {
                            -1
                        } else if cuts[a] {
                            n.size()
                        } else {
                            SCALE
                        };
                        if probe[a] < 0 || probe[a] >= shape[a] as i32 * SCALE {
                            continue;
                        }
                        // Sample the lower touching corner. Each fine cell builds its
                        // own interface, so a coarse cell need only detect a neighbour.
                        for level in 0..=MAX_DEPTH {
                            let size = SCALE >> level;
                            let origin = std::array::from_fn(|axis| {
                                let step = if cuts[axis] { size } else { SCALE };
                                probe[axis] / step * step
                            });
                            if let Some(&j) = lookup.get(&origin) {
                                if nodes[j].leaf.level == level {
                                    row[f] = Some(j);
                                    if n.leaf.level > level + 1 {
                                        split[j] = true;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    neighbors.push(row);
                }
                if !split.contains(&true) {
                    return Ok(Self {
                        leaves: nodes.into_iter().map(|v| v.leaf).collect(),
                        neighbors,
                    });
                }
            }
            let mut next = Vec::new();
            for (n, flag) in nodes.into_iter().zip(split) {
                if flag {
                    n.split(dim, cuts, &mut next)?;
                } else {
                    next.push(n);
                }
            }
            ensure!(
                next.len() <= MAX_CELLS,
                "Lokales Netz überschreitet 120.000 aktive Zellen."
            );
            nodes = next;
        }
    }
}

// A posteriori marking of actual leaves, including hanging faces.
pub fn mark(o: &crate::solver::Outcome) -> Result<Vec<Zone>> {
    ensure!(
        o.movement.is_none(),
        "Nachträgliches Markieren benötigt ein festes Netz je Durchlauf."
    );
    let m = Mesh::build(&o.project)?;
    ensure!(
        o.frames.iter().all(|f| if o.project.zones.is_empty() {
            f.local.is_empty()
                && f.fields.len() == o.project.cells.len()
                && m.leaves.iter().all(|v| f.fields[v.root].is_some())
        } else {
            f.local.len() == m.leaves.len() && o.leaves.len() == m.leaves.len()
        }),
        "Ungültige Ergebnisgröße"
    );
    let mut scores = vec![0_f64; m.leaves.len()];
    for f in &o.frames {
        let value = |i: usize| {
            if f.local.is_empty() {
                f.fields[m.leaves[i].root].unwrap()
            } else {
                f.local[i]
            }
        };
        for (i, row) in m.neighbors.iter().enumerate() {
            let a = value(i);
            for (face, j) in row.iter().enumerate() {
                if !o.project.refinement_axes[face / 2] {
                    continue;
                }
                let Some(j) = *j else {
                    continue;
                };
                if m.leaves[i].level < m.leaves[j].level {
                    continue;
                }
                let b = value(j);
                let jump = ((a.rh - b.rh).abs() / 2.).max((a.t - b.t).abs());
                scores[i] = scores[i].max(jump);
                scores[j] = scores[j].max(jump);
            }
        }
    }
    let mut ids = (0..scores.len())
        .filter(|&i| scores[i] >= 1. && m.leaves[i].level < 8)
        .collect::<Vec<_>>();
    ids.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    ensure!(
        !ids.is_empty(),
        "Keine Sprünge über 2 %-Punkte oder 1 K mit weiterer Verfeinerung."
    );
    Ok(ids
        .into_iter()
        .take(12)
        .map(|i| {
            let v = m.leaves[i];
            Zone {
                lo: v.lo,
                hi: v.hi,
                depth: v.level + 1,
            }
        })
        .collect())
}
