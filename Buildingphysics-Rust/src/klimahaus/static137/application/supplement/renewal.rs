use super::*;
use chrono::Months;
pub(super) fn schema(s: &mut schema::List) {
    use Control::*;
    s.text(
        "certificate",
        89,
        "Ausweisnummer",
        "Numero certificato",
        true,
    );
    s.add(
        "issued",
        90,
        "Ausstellungsdatum",
        "Data di emissione",
        Date,
        "",
        true,
    );
    for (key, x, src) in [
        ("parcel", 91, Field::Parcel),
        ("cadastre", 94, Field::Cadastre),
        ("street", 95, Field::Street),
        ("house", 96, Field::House),
        ("subject", 97, Field::Title),
    ] {
        s.text(key, x, src.label(Lang::De), src.label(Lang::It), true);
        s.default(src);
    }
    s.add(
        "planned",
        0,
        "Geplanter Versand",
        "Invio previsto",
        Date,
        "",
        true,
    );
    s.yesno(
        "changed",
        "Änderung um mindestens eine Klasse",
        "Variazione di almeno una classe",
        0,
        0,
        true,
    );
    s.add(
        "heating_kw",
        0,
        "Nennleistung Heizung",
        "Potenza nominale riscaldamento",
        Amount,
        "kW",
        true,
    );
    s.add(
        "cooling_kw",
        0,
        "Nennleistung Kühlung",
        "Potenza nominale raffrescamento",
        Amount,
        "kW",
        true,
    );
    s.choice(
        "proof",
        "Bericht oder Vertrag",
        "Rapporto o contratto",
        &[
            (
                "report",
                0,
                "Energieeffizienzbericht",
                "Rapporto di efficienza energetica",
            ),
            (
                "contract",
                0,
                "Energieleistungsvertrag",
                "Contratto di rendimento energetico",
            ),
        ],
        false,
    );
}
#[derive(Clone, Debug, Serialize)]
pub struct Dates {
    pub issued: String,
    pub expiry: String,
    pub earliest: String,
    pub planned: Option<String>,
    pub over_70_kw: Option<bool>,
}
pub(super) fn dates(s: &Sheet) -> Option<Dates> {
    let issued = date(s.get("issued"))?;
    let expiry = issued.checked_add_months(Months::new(120))?;
    let earliest = expiry.checked_sub_months(Months::new(1))?;
    let power = match (s.number("heating_kw"), s.number("cooling_kw")) {
        (Some(x), _) | (_, Some(x)) if x > 70. => Some(true),
        (Some(_), Some(_)) => Some(false),
        _ => None,
    };
    Some(Dates {
        issued: issued.to_string(),
        expiry: expiry.to_string(),
        earliest: earliest.to_string(),
        planned: date(s.get("planned")).map(|d| d.to_string()),
        over_70_kw: power,
    })
}
pub(super) fn check(v: &mut Review, s: &Sheet) {
    use Outcome::*;
    let status = match s.get("changed") {
        "no" => Met,
        "yes" => Failed,
        _ => Missing,
    };
    v.add(
        "no-class-change",
        "Keine Änderung um eine oder mehrere Klassen",
        "Nessuna variazione di una o più classi",
        "",
        status,
    );
    let x = dates(s);
    if let Some(q) = &x {
        let when = match &q.planned {
            Some(n) if n < &q.earliest => Failed,
            Some(n) if n < &q.expiry => Review,
            Some(_) => Met,
            _ => Missing,
        };
        v.add(
            "expiry",
            "Zehn Jahre ab Ausstellung",
            "Dieci anni dall’emissione",
            &q.expiry,
            Met,
        );
        v.add(
            "window",
            "Früheste Übermittlung laut Formular",
            "Primo invio secondo il modulo",
            &q.earliest,
            when,
        );
        if when == Review {
            v.add(
                "effective",
                "Art. 7 sieht die Erneuerung nach Ablauf vor. Den wirksamen Termin klären.",
                "L’art. 7 prevede il rinnovo dopo la scadenza. Verificare la decorrenza.",
                "",
                Review,
            );
        }
        if q.over_70_kw != Some(false) {
            v.add("plant-proof","Über 70 kW den unterzeichneten Bericht oder Vertrag laut Formular binnen 60 Tagen einreichen. Fristbeginn prüfen.","Oltre 70 kW trasmettere il rapporto firmato o il contratto entro 60 giorni secondo il modulo. Verificare la decorrenza.",s.get("proof"),if s.marked("proof"){Review}else{Missing});
        }
    }
    v.dates = x;
    v.add("sign","Eigentümer oder Verwaltung unterschreiben. Bei handschriftlicher Unterschrift Ausweis beilegen.","Firma dei proprietari o dell’amministratore. Allegare il documento in caso di firma autografa.","",Review);
    v.add(
        "mail",
        "Unterzeichnete Eigenerklärung an die Agentur",
        "Dichiarazione firmata all’Agenzia",
        "technik@klimahausagentur.it · tecnica@agenziacasaclima.it",
        Review,
    );
}
