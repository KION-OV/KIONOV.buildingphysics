use super::*;
// Code assignments from tables 1 and 2, request form v2026.11.2. The
// order of options in the PDF is intentionally not used for selection.
macro_rules! procedures {
 ($($code:ident, $tariff:literal, $list:literal,$de:literal,$it:literal;)*)=>{
  #[derive(Clone,Copy,Debug,Eq,PartialEq,Serialize,Deserialize)]
  pub enum Code{$($code,)*}
  impl Code{
   pub const ALL:&'static[Code]=&[$(Self::$code,)*];
   pub fn id(self)->&'static str{match self{$(Self::$code=>stringify!($code),)*}}
   pub fn title(self,l:Lang)->&'static str{match self{$(Self::$code=>l.t($de,$it),)*}}
   pub fn tariff(self)->u8{match self{$(Self::$code=>$tariff,)*}}
   pub fn letters(self)->&'static str{match self{$(Self::$code=>$list,)*}}
  }
 }
}
procedures! {
 N1,1,"a","Neubau","Nuova costruzione";
 N2,2,"ab","Neubau mit Nature","Nuovo con Nature";
 N2E,2,"ab","Nature und Energiebonus","Nature e bonus energia";
 N3H,1,"ai","Holzbau und Energiebonus","Legno e bonus energia";
 S1,3,"c","Sanierung mit Erweiterung","Risanamento con ampliamento";
 S1E,3,"c","Erweiterung mit Energiebonus","Ampliamento con bonus energia";
 S1R,3,"c","KlimaHaus R mit Erweiterung","CasaClima R con ampliamento";
 S1RE,3,"c","KlimaHaus R mit Erweiterung und Bonus","CasaClima R con ampliamento e bonus";
 S2,3,"c","Sanierung ohne Erweiterung bis Klasse B","Risanamento senza ampliamento fino alla classe B";
 S2R,3,"c","KlimaHaus R ohne Erweiterung","CasaClima R senza ampliamento";
 S3,4,"dh","Größere Sanierung in Klasse C bis G","Risanamento importante in classe C–G";
 S4,5,"dh","Kleinerer Eingriff","Intervento minore";
 B1,3,"c","Erstausweis im Bestand bis Klasse B","Primo certificato fino alla classe B";
 B2,5,"eh","Bestand C bis G oder Anlagen aktualisieren","Esistente C–G o aggiornamento impianti";
 B3,5,"fh","Klasse G mit eigenem Ansuchen","Classe G con domanda specifica";
 B4,6,"gh","Älteren Ausweis vervollständigen","Completare un vecchio certificato";
}
impl Code {
    pub fn standard(self) -> bool {
        self != Self::B3
    }
    pub fn nature(self) -> bool {
        matches!(self, Self::N2 | Self::N2E)
    }
    pub fn renovation_r(self) -> bool {
        matches!(self, Self::S1R | Self::S1RE | Self::S2R)
    }
    pub fn extension(self) -> bool {
        matches!(self, Self::S1 | Self::S1E | Self::S1R | Self::S1RE)
    }
    pub fn new_building(self) -> bool {
        matches!(self, Self::N1 | Self::N2 | Self::N2E | Self::N3H)
    }
    pub fn bonus(self) -> review::Bonus {
        match self {
            Self::N2E => review::Bonus::Nature,
            Self::N3H => review::Bonus::Timber,
            Self::S1E | Self::S1RE => review::Bonus::Existing,
            _ => review::Bonus::None,
        }
    }
    pub fn source(self) -> &'static str {
        if self.standard() { "1299" } else { "1039" }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Certificate {
    None,
    High,
    Low,
    Legacy,
}
impl Certificate {
    pub const ALL: &'static [Self] = &[Self::None, Self::High, Self::Low, Self::Legacy];
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::None => l.t("Bisher kein Ausweis", "Nessun certificato"),
            Self::High => l.t("Gold, A oder B", "Oro, A o B"),
            Self::Low => l.t("Klasse C bis G", "Classe C–G"),
            Self::Legacy => l.t(
                "Ohne Gesamtenergieeffizienz",
                "Senza efficienza complessiva",
            ),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recipient {
    Private,
    Company,
    Public,
}
impl Recipient {
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Private => Group::Private,
            Self::Company => Group::Company,
            Self::Public => Group::Public,
        }
        .title(l)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Suap {
    Before,
    After,
}
impl Suap {
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Before => l.t("Vor dem 21.03.2025", "Prima del 21.03.2025"),
            Self::After => l.t("Nach dem 21.03.2025", "Dopo il 21.03.2025"),
        }
    }
    pub fn date(d: NaiveDate) -> Option<Self> {
        match d.cmp(&NaiveDate::from_ymd_opt(2025, 3, 21).unwrap()) {
            std::cmp::Ordering::Less => Some(Self::Before),
            std::cmp::Ordering::Greater => Some(Self::After),
            std::cmp::Ordering::Equal => None,
        }
    }
}
/// Estimated net amounts only. Public buildings can be exempt from
/// the energy charge. A separate Nature supplement remains for review.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fee {
    pub tariff: u8,
    pub area: Option<f64>,
    pub excess: Option<f64>,
    pub standard_cents: Option<u64>,
    pub nature_cents: Option<u64>,
    pub net_cents: Option<u64>,
    pub public: Option<bool>,
}
impl Fee {
    pub fn calculate(code: Code, area: Option<f64>, public: Option<bool>) -> Self {
        let area = area.filter(|n| n.is_finite() && *n > 0. && *n <= 1e8);
        let excess = area.map(|x| (x - 500.).max(0.));
        let rate = |base: u64| excess.map(|x| base * 100 + (90. * x + 1e-8).round() as u64);
        let tariff = code.tariff();
        let standard_cents = if public == Some(true) {
            Some(0)
        } else {
            match tariff {
                1..=3 => rate(900),
                4 => rate(380),
                _ => Some(19000),
            }
        };
        let nature_cents = if !code.nature() {
            Some(0)
        } else if public == Some(true) {
            None
        } else {
            rate(500)
        };
        let net_cents = standard_cents.zip(nature_cents).map(|(x, y)| x + y);
        Self {
            tariff,
            area,
            excess,
            standard_cents,
            nature_cents,
            net_cents,
            public,
        }
    }
    pub fn amount(n: Option<u64>) -> String {
        n.map(|v| format!("{},{:02} €", v / 100, v % 100))
            .unwrap_or_else(|| "–".to_owned())
    }
}
