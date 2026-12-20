//! Physical position controls the target table. A construction assigned to
//! two different boundary conditions needs separate thermal properties, even
//! when the two layer stacks and their environmental declarations coincide.
use super::*;
use crate::{
    library::components::{self, Kind},
    model::{Deck, Face},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Boundary {
    Wall,
    Roof,
    Slope,
    Soil,
    Buried,
    Overhang,
    Partition,
    Above,
    Below,
    InnerWall,
    InnerSlab,
}
impl Boundary {
    pub fn buffer(self, c: &Case, key: &str, s: &Settings) -> bool {
        self == Self::Partition
            && c.parts
                .assignments
                .get(key)
                .is_some_and(|id| self.code(id, s).is_ok_and(|code| code != 26))
    }
    pub fn choices(self) -> &'static [u8] {
        match self {
            Self::Wall => &[1, 2, 31],
            Self::Roof => &[3, 4, 7, 8, 32],
            Self::Slope => &[7, 8],
            Self::Overhang => &[5, 6, 33],
            Self::Soil => &[12, 13, 11],
            Self::Buried => &[10, 9],
            Self::Partition => &[23, 14, 16, 18, 19, 21, 22, 26],
            Self::Above => &[24, 15, 27],
            Self::Below => &[25, 17, 20, 28, 11],
            Self::InnerWall => &[29],
            Self::InnerSlab => &[30],
        }
    }
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Wall => l.t("Außenwand", "Parete esterna"),
            Self::Roof => l.t("Dach", "Copertura"),
            Self::Slope => l.t("Geneigtes Dach", "Copertura inclinata"),
            Self::Soil => l.t("Bodenplatte", "Pavimento a terra"),
            Self::Buried => l.t("Erdberührte Wand", "Parete interrata"),
            Self::Overhang => l.t("Boden über Außenluft", "Pavimento esterno"),
            Self::Partition => l.t("Trennwand", "Parete divisoria"),
            Self::Above => l.t("Decke nach oben", "Solaio superiore"),
            Self::Below => l.t("Decke nach unten", "Solaio inferiore"),
            Self::InnerWall => l.t("Innenwand", "Parete interna"),
            Self::InnerSlab => l.t("Geschossdecke", "Solaio interno"),
        }
    }
    pub fn key(self, id: &str) -> String {
        match self {
            Self::Wall | Self::Roof | Self::Soil => id.into(),
            _ => format!("{id}/{self:?}"),
        }
    }
    pub(in crate::klimahaus) fn setting(self, id: &str, s: &Settings) -> Option<u8> {
        s.types.get(&self.key(id)).copied().or_else(|| {
            s.types
                .get(&self.key(stock::source_id(&s.stock, id)?))
                .copied()
        })
    }
    pub fn code(self, id: &str, s: &Settings) -> Result<u8> {
        let choices = self.choices();
        let k = self.key(id);
        let value = self.setting(id, s).unwrap_or(choices[0]);
        ensure!(
            choices.contains(&value),
            "Bauteiltyp / Tipo di elemento · {k}"
        );
        Ok(value)
    }
    pub fn accepts(self, k: Kind) -> bool {
        match self {
            Self::Wall | Self::Buried => k == Kind::Wall,
            Self::Roof | Self::Slope => k == Kind::Roof,
            Self::Soil | Self::Overhang => k == Kind::Floor,
            Self::Partition | Self::InnerWall => k == Kind::Partition,
            Self::Above | Self::Below | Self::InnerSlab => k == Kind::Slab,
        }
    }
    pub fn table(self, code: u8) -> &'static str {
        match self {
            Self::Wall | Self::Roof | Self::Slope | Self::Overhang => OUTSIDE,
            Self::InnerWall | Self::InnerSlab => "innen-int",
            _ if matches!(code, 9 | 11) => "boden-terr",
            _ => FLOOR,
        }
    }
    pub fn face(c: &Case, f: &Face, include_inner: bool) -> Option<(Self, usize)> {
        let heat = |i: usize| {
            c.model.zones[i].inside
                && !c
                    .model
                    .shell
                    .boundary
                    .unheated
                    .contains(&c.model.zones[i].id)
        };
        let (a, b) = (heat(f.from), f.to.is_some_and(heat));
        if a == b {
            return (include_inner && a).then_some((Self::InnerWall, f.from));
        }
        let heated = if b { f.to.unwrap() } else { f.from };
        let which = if f.to.is_some() {
            Self::Partition
        } else if c.model.shell.boundary.buried.contains(&f.wall) {
            Self::Buried
        } else {
            Self::Wall
        };
        Some((which, heated))
    }
    pub fn deck(c: &Case, d: &Deck, include_inner: bool) -> Option<Self> {
        let heat = |i: usize| {
            c.model.zones[i].inside
                && !c
                    .model
                    .shell
                    .boundary
                    .unheated
                    .contains(&c.model.zones[i].id)
        };
        let (a, b) = (heat(d.from), d.to.is_some_and(heat));
        if a == b {
            return (include_inner && a).then_some(Self::InnerSlab);
        }
        if d.to.is_some() {
            return Some(if a == d.top { Self::Above } else { Self::Below });
        }
        let z = &c.model.zones[d.from];
        Some(
            if d.top
                && c.model
                    .shell
                    .roof(z.floor)
                    .is_some_and(|roof| roof.pitch.abs() > 1e-8)
            {
                Self::Slope
            } else if d.top {
                Self::Roof
            } else if z.floor > c.model.shell.ground {
                Self::Overhang
            } else {
                Self::Soil
            },
        )
    }
}
pub fn uses(c: &Case, s: &Settings) -> Vec<(String, Boundary)> {
    let thermal = adjacent::thermal(c, s);
    let c = thermal.as_ref();
    let mut list = BTreeSet::new();
    for f in &c.model.faces {
        if let Some((b, _)) = Boundary::face(c, f, s.internal_mass) {
            if let Some(id) = c
                .parts
                .assignments
                .get(&components::wall(f.wall, f.outside()))
            {
                list.insert((id.clone(), b));
            }
        }
    }
    for d in c.model.deck_rows() {
        if let Some(b) = Boundary::deck(c, d, s.internal_mass) {
            if let Some(id) = c.parts.assignments.get(&c.model.slab_key(d)) {
                list.insert((id.clone(), b));
            }
        }
    }
    list.into_iter().collect()
}
pub fn title(code: u8, l: Lang) -> &'static str {
    match code {
        1 => l.t("Außenwand", "Parete esterna"),
        2 => l.t("Hinterlüftete Fassade", "Facciata ventilata"),
        3 => l.t("Decke nach außen", "Solaio esterno"),
        4 => l.t("Hinterlüftete Decke", "Solaio ventilato"),
        5 => l.t("Boden über Außenluft", "Pavimento esterno"),
        6 => l.t("Boden über Außenluft, belüftet", "Pavimento ventilato"),
        7 => l.t("Geneigtes Dach", "Copertura inclinata"),
        8 => l.t("Geneigtes Dach, belüftet", "Copertura inclinata ventilata"),
        9 => l.t(
            "Erdberührte Wand, detailliert",
            "Parete interrata, dettaglio",
        ),
        10 => l.t(
            "Erdberührte Wand, vereinfacht",
            "Parete interrata, semplificato",
        ),
        11 => l.t(
            "Erdreich oder Keller, detailliert",
            "Terreno o cantina, dettaglio",
        ),
        12 => l.t("Boden gegen Erdreich", "Pavimento a terra"),
        13 => l.t("Belüfteter Hohlraum", "Vespaio aerato"),
        14 | 15 => l.t("Unbeheizter Dachraum", "Sottotetto non riscaldato"),
        16 | 17 => l.t("Tiefgarage", "Autorimessa interrata"),
        18 => l.t("Unbeheizter Wintergarten", "Giardino d’inverno"),
        19 | 20 => l.t("Unbeheizter Keller", "Cantina non riscaldata"),
        21 => l.t("Unbeheizter Treppenraum", "Vano scala non riscaldato"),
        22 => l.t("Verglaster Hof", "Cortile vetrato"),
        23..=25 => l.t("Unbeheizter Raum", "Vano non riscaldato"),
        26..=28 => l.t("Andere beheizte Einheit", "Altra unità riscaldata"),
        29 => l.t("Innenwand", "Parete interna"),
        30 => l.t("Innendecke", "Solaio interno"),
        31..=33 => l.t("Wellnessbereich", "Area benessere"),
        _ => "–",
    }
}
