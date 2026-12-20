//! Nature 2026 tables 4 to 7. A substance can have a different limit for
//! product testing than for air sampled in a finished room.
use super::*;

pub const HCHO: &str = "50-00-0";
pub const VOC: &str = "tvoc";
pub const MICRO: &str = "µg/m³";

#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub code: &'static str,
    pub de: &'static str,
    pub it: &'static str,
    pub unit: &'static str,
    pub max: f64,
    pub strict: bool,
}
impl Limit {
    pub fn label(&self, l: Lang) -> &'static str {
        l.t(self.de, self.it)
    }
    pub fn sign(&self) -> &'static str {
        if self.strict { "<" } else { "≤" }
    }
    pub fn criterion(&self) -> String {
        format!("{} {} {}", self.sign(), self.max, self.unit)
    }
    pub fn evaluate(self, v: Option<Reading>) -> Outcome {
        match v {
            None => Outcome::Missing,
            Some(Reading::Under { lt }) if lt <= self.max => Outcome::Met,
            Some(Reading::Under { .. }) => Outcome::Review,
            Some(Reading::Value(n)) => observed(Some(if self.strict {
                n < self.max
            } else {
                n <= self.max
            })),
        }
    }
}

const fn limit(code: &'static str, de: &'static str, it: &'static str, max: f64) -> Limit {
    Limit {
        code,
        de,
        it,
        max,
        strict: true,
        unit: MICRO,
    }
}

pub const ROOM: &[Limit] = &[
    limit("71-43-2", "Benzol", "Benzene", 1.),
    limit(
        "71-55-6",
        "1,1,1-Trichlorethan",
        "1,1,1-tricloroetano",
        1000.,
    ),
    limit("75-01-4", "Vinylchlorid", "Cloruro di vinile", 100.),
    limit("75-09-2", "Dichlormethan", "Diclorometano", 200.),
    limit("78-93-3", "Methylethylketon", "Metiletilchetone", 2600.),
    limit("79-01-6", "Trichlorethylen", "Tricloroetilene", 1.),
    limit("91-20-3", "Naphthalin", "Naftalene", 4.),
    limit("100-41-4", "Ethylbenzol", "Etilbenzene", 200.),
    limit("107-02-8", "Acrolein", "Acroleina", 1.),
    limit("107-13-1", "Acrylnitril", "Acrilonitrile", 1.),
    limit(
        "108-10-1",
        "Methylisobutylketon",
        "Metilisobutilchetone",
        100.,
    ),
    limit("108-88-3", "Toluol", "Toluene", 300.),
    limit(HCHO, "Formaldehyd", "Formaldeide", 60.),
    limit("75-07-0", "Acetaldehyd", "Acetaldeide", 100.),
    limit("127-18-4", "Tetrachlorethylen", "Tetracloroetilene", 100.),
    limit("1330-20-7", "Xylol", "Xilene", 100.),
    limit("100-42-5", "Styrol", "Stirene", 30.),
    limit(
        "95-63-6",
        "1,2,4-Trimethylbenzol",
        "1,2,4-trimetilbenzene",
        300.,
    ),
    limit("106-46-7", "1,4-Dichlorbenzol", "1,4-diclorobenzene", 30.),
    limit("111-76-2", "2-Butoxyethanol", "2-butossietanolo", 100.),
];

pub const LIQUID: &[Limit] = &[
    limit("71-43-2", "Benzol", "Benzene", 1.),
    limit("79-01-6", "Trichlorethylen", "Tricloroetilene", 1.),
    limit("117-81-7", "DEHP", "DEHP", 1.),
    limit("84-74-2", "DBP", "DBP", 1.),
    limit(HCHO, "Formaldehyd", "Formaldeide", 60.),
    limit("75-07-0", "Acetaldehyd", "Acetaldeide", 200.),
    limit("108-88-3", "Toluol", "Toluene", 300.),
    limit("127-18-4", "Tetrachlorethylen", "Tetracloroetilene", 250.),
    limit("1330-20-7", "Xylol", "Xilene", 200.),
    limit(
        "95-63-6",
        "1,2,4-Trimethylbenzol",
        "1,2,4-trimetilbenzene",
        1000.,
    ),
    limit("106-46-7", "1,4-Dichlorbenzol", "1,4-diclorobenzene", 60.),
    limit("100-41-4", "Ethylbenzol", "Etilbenzene", 750.),
    limit("111-76-2", "2-Butoxyethanol", "2-butossietanolo", 1000.),
    limit("100-42-5", "Styrol", "Stirene", 250.),
    limit(VOC, "TVOC · 28 d", "TVOC · 28 gg", 1000.),
];

pub fn product(kind: Category, method: Method) -> Vec<Limit> {
    if kind == Category::Liquid {
        return LIQUID.to_vec();
    }
    let (max, unit) = match method {
        Method::ChamberPpm | Method::AirPpm => (0.05, "ppm"),
        Method::Chamber | Method::Air => (0.062, "mg/m³"),
        Method::Gas => (1.5, "mg/(h·m²)"),
        Method::Perforator => (4., "mg/100 g"),
        Method::Desiccator => (0.3, "mg/l"),
    };
    let mut list = vec![Limit {
        code: HCHO,
        de: "Formaldehyd",
        it: "Formaldeide",
        unit,
        max,
        strict: false,
    }];
    if kind == Category::Insulation {
        list.push(Limit {
            code: VOC,
            de: "TVOC · 28 d",
            it: "TVOC · 28 gg",
            unit: MICRO,
            max: 300.,
            strict: false,
        });
    }
    list
}
