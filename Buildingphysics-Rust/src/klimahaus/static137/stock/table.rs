//! Tables C1 to C8, Anlage 8 / allegato 8, pp. 58–63 DE, 57–62 IT.
//! Resolve measured categories only. No interpolation or nearest product.
use super::*;

macro_rules! options {
    ($name:ident, $($id:ident: $de:literal, $it:literal;)+) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
        #[serde(rename_all="snake_case")]
        pub enum $name { $($id),+ }
        impl $name {
            pub const ALL:&'static[Self]=&[$(Self::$id),+];
            pub fn label(self,l:Lang)->&'static str {
                match self { $(Self::$id=>l.t($de,$it)),+ }
            }
        }
    };
}

options!(Material,
    Fibre:"Pflanzenfaser, Kork, Steinwolle, Kalziumsilikat","Fibre vegetali, sughero, lana di roccia, silicato di calcio";
    Foam:"EPS, XPS, Glaswolle, Zellulose","EPS, XPS, lana di vetro, cellulosa";
    Pur:"PUR","PUR";
    Loose:"Lose Perlite oder Korkgranulat","Perlite o sughero sfuso";
    Bound:"Zementgebundenes EPS-Granulat","Granuli EPS cementati";
    Board:"Gipskarton","Cartongesso";
    LightScreed:"Leichtestrich","Massetto alleggerito";
    Plaster:"Putz","Intonaco";
    Mortar:"Mörtel oder Zementestrich","Malta o massetto cementizio";
    Reinforced:"Stahlbeton","Calcestruzzo armato";
    Stone:"Bruchstein","Pietra";
    Solid:"Vollziegel","Mattone pieno";
    Sandstone:"Sandstein","Arenaria";
    Twin:"Zweischaliger Vollziegel inklusive Luftschicht","Mattone pieno a cassa vuota, aria inclusa";
    HollowConcrete:"Leichtbeton mit Hohlräumen","Blocchi di calcestruzzo alleggerito";
    Perforated:"Hochlochziegel","Mattone forato";
    Clay:"Blähtonblock","Blocco in argilla espansa";
    Aerated:"Porenbeton","Calcestruzzo cellulare";
    Database:"KlimaHaus-Datenbank","Banca dati CasaClima";
    Declaration:"CE oder Leistungserklärung","CE o dichiarazione di prestazione";
    Report:"Nachweis am Bestand","Prova sul componente esistente";
);
impl Material {
    pub fn insulation(self) -> bool {
        matches!(
            self,
            Self::Fibre | Self::Foam | Self::Pur | Self::Loose | Self::Bound
        )
    }
    pub fn tab(self) -> &'static str {
        match self {
            Self::Database | Self::Declaration | Self::Report => "C.1",
            Self::Stone
            | Self::Solid
            | Self::Sandstone
            | Self::Twin
            | Self::HollowConcrete
            | Self::Perforated
            | Self::Clay
            | Self::Aerated => "C3",
            _ => "C1",
        }
    }
    pub fn lambda(self, year: Option<u16>, given: Option<f64>) -> Option<f64> {
        use Material::*;
        Some(match self {
            Fibre => 0.045,
            Foam => 0.040,
            Pur => 0.030,
            Loose => 0.050,
            Bound => 0.120,
            Board => 0.21,
            LightScreed => 0.50,
            Plaster => 1.,
            Mortar => 1.40,
            Reinforced | Stone => 2.30,
            Solid => 0.90,
            Sandstone if year? >= 1958 => 1.30,
            Twin => {
                if year? <= 1918 {
                    0.97
                } else {
                    0.72
                }
            }
            HollowConcrete => match year? {
                ..=1957 => 0.68,
                1958..=1968 => 0.61,
                _ => 0.57,
            },
            // The German edition repeats 1979. IT explicitly ends at 1978.
            Perforated => match year? {
                ..=1968 => 0.60,
                1969..=1978 => 0.44,
                1979..=1999 => 0.37,
                _ => 0.18,
            },
            Clay if year? >= 1969 => 0.38,
            Aerated if year? >= 1979 => 0.23,
            Database | Declaration | Report => given.filter(|v| (0.0001..=500.).contains(v))?,
            _ => return None,
        })
    }
}
options!(Position,
    Outside:"Außenwand außen","Parete esterna, lato esterno";
    Inside:"Außenwand innen","Parete esterna, lato interno";
    Partition:"Trennwand zum unbeheizten Raum","Parete verso vano non riscaldato";
    Top:"Decke oben mit Fußbodenheizung","Sopra il solaio con riscaldamento a pavimento";
    Bottom:"Decke unten","Sotto il solaio";
    Rafters:"Steildach zwischen den Sparren","Tetto a falde tra le travi";
);
impl Position {
    pub fn accepts(self, k: Kind) -> bool {
        match self {
            Self::Outside | Self::Inside => k == Kind::Wall,
            Self::Partition => k == Kind::Partition,
            Self::Top | Self::Bottom => matches!(k, Kind::Floor | Kind::Slab | Kind::Roof),
            Self::Rafters => k == Kind::Roof,
        }
    }
    /// In a shared boundary year return both applicable limits, smaller first.
    /// A larger claim needs explicit evidence of the period or thickness.
    pub fn limits_mm(self, year: Option<u16>) -> Option<[f64; 2]> {
        let year = year.filter(|y| *y >= 1990)?;
        let periods = match self {
            Self::Outside => [40., 60., 80., 80.],
            Self::Inside | Self::Partition | Self::Top => [20.; 4],
            Self::Bottom => [20., 20., 30., 40.],
            Self::Rafters => [80., 100., 120., 120.],
        };
        let years = [1995, 2000, 2005];
        Some([
            periods[years.partition_point(|&y| y < year)],
            periods[years.partition_point(|&y| y <= year)],
        ])
    }
}
options!(Door,
    Softwood:"Weichholz","Legno tenero";
    Hardwood:"Hartholz","Legno duro";
    Hollow:"Holztür mit leerem Zwischenraum","Legno con intercapedine vuota";
    Wood30:"Holz 20 + Dämmung 30 + Holz 20 mm","Legno 20 + isolante 30 + legno 20 mm";
    Wood10:"Holz 20 + Dämmung 10 + Holz 20 mm","Legno 20 + isolante 10 + legno 20 mm";
    Metal:"Metall ungedämmt","Metallo senza isolante";
    Insulated:"Metall oder Holz-Metall mit ca. 20 mm Dämmung","Metallo o legno-metallo con isolante di circa 20 mm";
);
impl Door {
    pub fn ud(self) -> f64 {
        match self {
            Self::Softwood => 2.5,
            Self::Hardwood => 2.8,
            Self::Hollow => 2.,
            Self::Wood30 => 1.1,
            Self::Wood10 => 1.6,
            Self::Metal => 5.5,
            Self::Insulated => 2.2,
        }
    }
}

options!(Glass,
    Coupled:"Kastenfenster mit Einfachglas","Vetri semplici accoppiati";
    DoubleClear:"Zweifach, klar, Luft","Doppio trasparente, aria";
    DoubleAir:"Zweifach, Low-E, Luft","Doppio basso emissivo, aria";
    DoubleArgon:"Zweifach, Low-E, Argon","Doppio basso emissivo, argon";
    TripleClear:"Dreifach, klar, Luft","Triplo trasparente, aria";
    TripleAir:"Dreifach, Low-E, Luft","Triplo basso emissivo, aria";
    TripleArgon:"Dreifach, Low-E, Argon","Triplo basso emissivo, argon";
);
impl Glass {
    pub fn first_year(self) -> Option<u16> {
        match self {
            Self::Coupled | Self::DoubleClear => None,
            Self::DoubleAir => Some(1995),
            Self::DoubleArgon | Self::TripleAir | Self::TripleClear => Some(2000),
            Self::TripleArgon => Some(2005),
        }
    }
    pub fn values(self, year: Option<u16>, gap_mm: f64) -> Option<(f64, f64)> {
        if !gap_mm.is_finite()
            || self
                .first_year()
                .is_some_and(|y| year.is_none_or(|v| v < y))
        {
            return None;
        }
        if self == Self::Coupled {
            return (gap_mm > 20. && gap_mm <= 100.).then_some((2.8, 0.75));
        }
        if gap_mm < 6. {
            return None;
        }
        let index = [6., 10., 14., 20.].iter().position(|v| gap_mm <= *v)?;
        let (values, g): (&[f64], _) = match self {
            Self::DoubleClear => (&[3.3, 3.1, 2.8, 2.7], 0.75),
            Self::DoubleAir => (&[2.7, 2.4, 2., 1.8], 0.60),
            Self::DoubleArgon => (&[2.3, 2.1, 1.8, 1.7], 0.60),
            Self::TripleClear => (&[2.3, 2.1, 1.9], 0.65),
            Self::TripleAir => (&[1.8, 1.5, 1.2], 0.50),
            Self::TripleArgon => (&[1.5, 1.3, 1.], 0.50),
            Self::Coupled => return None,
        };
        Some((*values.get(index)?, g))
    }
}
options!(Frame,
    Aluminium:"Aluminium","Alluminio";
    Pvc:"PVC","PVC";
    Softwood:"Weichholz, auch mit Aluminium","Legno tenero, anche con alluminio";
    Hardwood:"Hartholz, auch mit Aluminium","Legno duro, anche con alluminio";
);
impl Frame {
    pub fn tab(self) -> &'static str {
        match self {
            Self::Aluminium => "C6",
            Self::Pvc => "C7",
            _ => "C8",
        }
    }
    pub fn dimension(self, l: Lang) -> &'static str {
        match self {
            Self::Aluminium => l.t(
                "Thermische Trennung in mm, ohne = 0",
                "Taglio termico in mm, assente = 0",
            ),
            Self::Pvc => l.t("Anzahl der Kammern", "Numero di camere"),
            _ => l.t("Rahmendicke in mm", "Spessore del telaio in mm"),
        }
    }
    /// The frame depth is independent of the visible frame width used for glass area.
    pub fn uf(self, year: Option<u16>, size: f64) -> Option<f64> {
        if !size.is_finite() || size < 0. {
            return None;
        }
        Some(match self {
            Self::Aluminium => {
                let j = [0., 4., 8., 12., 20., 28.]
                    .iter()
                    .position(|v| size <= *v)?;
                [7., 4., 3.6, 3.2, 2.8, 2.6][j]
            }
            Self::Pvc if size.fract() == 0. && size >= 1. => {
                let (since, u) = if size == 1. {
                    (1970, 3.)
                } else if size <= 3. {
                    (1980, 2.5)
                } else {
                    (1990, 2.)
                };
                if year? < since {
                    return None;
                }
                u
            }
            Self::Softwood | Self::Hardwood => {
                let j = [50., 60., 70., 90., 110.].iter().position(|v| size == *v)?;
                if self == Self::Softwood {
                    [1.8, 1.6, 1.4, 1.2, 1.][j]
                } else {
                    [2.2, 2., 1.8, 1.6, 1.3][j]
                }
            }
            _ => return None,
        })
    }
}
