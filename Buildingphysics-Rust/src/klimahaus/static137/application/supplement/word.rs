//! User-supplied agency originals. DOCX identifiers are logical positions in
//! the SHA-bound version, not PDF object numbers or editable OOXML controls.
use super::{schema::List, *};
mod package;
pub(super) use package::fill;

pub(super) fn certificate(l: &mut List) {
    l.text(
        "project_number",
        1,
        "Projektnummer",
        "Numero di progetto",
        true,
    );
    l.text(
        "owner_de",
        2,
        "Name auf dem Ausweis · Deutsch",
        "Nome sul certificato · tedesco",
        true,
    );
    l.text(
        "owner_it",
        3,
        "Name auf dem Ausweis · Italienisch",
        "Nome sul certificato · italiano",
        true,
    );
    l.section(1);
    l.text(
        "town_de",
        4,
        "PLZ und Gemeinde · Deutsch",
        "CAP e comune · tedesco",
        true,
    );
    l.text(
        "town_it",
        5,
        "PLZ und Gemeinde · Italienisch",
        "CAP e comune · italiano",
        true,
    );
    l.text(
        "address_de",
        6,
        "Gebäudeadresse · Deutsch",
        "Indirizzo edificio · tedesco",
        true,
    );
    l.text(
        "address_it",
        7,
        "Gebäudeadresse · Italienisch",
        "Indirizzo edificio · italiano",
        true,
    );
    l.section(2);
    l.text(
        "cadastre_de",
        8,
        "Katastralgemeinde · Deutsch",
        "Comune catastale · tedesco",
        true,
    );
    l.text(
        "cadastre_it",
        9,
        "Katastralgemeinde · Italienisch",
        "Comune catastale · italiano",
        true,
    );
    l.text("parcel", 10, "Bauparzelle", "Particella edificiale", true);
    l.default(Field::Parcel);
    l.text(
        "units",
        11,
        "Zertifizierte Baueinheiten",
        "Subalterni certificati",
        true,
    );
}
const LIMITS: [(&str, &str, &str); 7] = [
    ("monument", "Denkmalschutz", "Tutela monumentale"),
    ("ensemble", "Ensembleschutz", "Tutela degli insiemi"),
    ("landscape", "Landschaftsschutz", "Tutela paesaggistica"),
    (
        "urban",
        "Baurechtliche Abstände und Auflagen",
        "Vincoli urbanistici e distanze",
    ),
    (
        "height",
        "Hygienevorschriften zur Raumhöhe",
        "Requisiti igienici per le altezze interne",
    ),
    (
        "area",
        "Hygienevorschriften zur Nutzfläche",
        "Requisiti igienici per le superfici calpestabili",
    ),
    (
        "other",
        "Andere technische Einschränkung",
        "Altro vincolo tecnico",
    ),
];
pub(super) fn restrictions(l: &mut List) {
    l.text("declarant", 1, "Erklärende Person", "Dichiarante", true);
    l.text("town", 2, "Ort und Gemeinde", "Località e comune", true);
    l.default(Field::Town);
    l.text(
        "address",
        3,
        "Straße, Hausnummer, interne Nummer",
        "Via, civico e interno",
        true,
    );
    l.text("province", 4, "Provinz", "Provincia", true);
    l.section(1);
    for (i, (key, de, it)) in LIMITS.into_iter().enumerate() {
        let yes = 11 + i as u32 * 2;
        l.yesno(key, de, it, yes, yes + 1, true);
    }
    for i in 1..=10 {
        l.section(if i <= 5 { 2 } else { 3 });
        let id = 29 + i * 2;
        l.text(
            &format!("element_{i}"),
            id,
            &format!("{i} · Bauteil oder Anlage"),
            &format!("{i} · Elemento o impianto"),
            false,
        );
        l.text(
            &format!("reason_{i}"),
            id + 1,
            &format!("{i} · Beschreibung"),
            &format!("{i} · Descrizione"),
            false,
        );
    }
}

pub(super) fn check(v: &mut Review, s: &Sheet, a: &Application, plan: &Fields) {
    use Outcome::{Failed, Met, Missing, Review as Recheck};
    let mut count = 0;
    for f in fields(v.kind, Lang::De) {
        let value = f.value(s, a, plan);
        if value.is_empty() {
            continue;
        }
        count += 1;
        if !package::fits(v.kind, f.widget, &value) {
            let it = fields(v.kind, Lang::It)
                .into_iter()
                .find(|t| t.key == f.key)
                .unwrap();
            v.add(
                &format!("width-{}", f.key),
                &format!("Kürzen oder in der Vorlage eintragen · {}", f.title),
                &format!("Abbreviare o compilare nell’originale · {}", it.title),
                "",
                Failed,
            );
        }
    }
    v.add(
        "draft-fields",
        "Einträge für die Arbeitskopie",
        "Voci per la bozza",
        &count.to_string(),
        if count > 0 { Met } else { Missing },
    );
    if v.kind == Kind::CertificateData {
        let parcel = a.field(plan, Field::Parcel);
        if !parcel.is_empty() && s.marked("parcel") && s.get("parcel") != parcel {
            v.add(
                "parcel",
                "Abweichende Bauparzelle im Ansuchen prüfen",
                "Verificare la particella diversa nella domanda",
                "",
                Recheck,
            );
        }
        v.add("completion","Bei Bauende beide Sprachfassungen und die Einheiten prüfen. Gewünschtes Foto separat beilegen.","A fine lavori verificare entrambe le lingue e i subalterni. Allegare separatamente l’eventuale foto scelta.","",Recheck);
        return;
    }
    if a.code.is_none() {
        v.add(
            "m2-procedure",
            "Verfahren der Sanierung prüfen",
            "Verificare la procedura di risanamento",
            "",
            Recheck,
        );
    }
    let other = if v.kind == Kind::M2 {
        Kind::M2It
    } else {
        Kind::M2
    };
    let mut restricted = false;
    let mut all_no = true;
    for (key, de, it) in LIMITS {
        restricted |= s.yes(key);
        all_no &= s.get(key) == "no";
        if let Some(alternate) = a.sheets.get(&other)
            && s.marked(key)
            && alternate.marked(key)
            && s.get(key) != alternate.get(key)
        {
            v.add(
                &format!("m2-conflict-{key}"),
                &format!("M2 · Sprachfassungen widersprechen sich bei „{de}“"),
                &format!("M2 · Le versioni discordano su «{it}»"),
                "",
                Failed,
            );
        }
    }
    let mut any_detail = false;
    for i in 1..=10 {
        let element = format!("element_{i}");
        let reason = format!("reason_{i}");
        if s.marked(&element) || s.marked(&reason) {
            any_detail = true;
            v.require(s, &element);
            v.require(s, &reason);
        }
    }
    if all_no && any_detail {
        v.add(
            "m2-detail",
            "Betroffene Teile trotz sieben Nein-Angaben",
            "Elementi interessati nonostante sette risposte negative",
            "",
            Failed,
        );
    }
    if restricted {
        v.add(
            "m2-opinion",
            "Gutachten der zuständigen Behörde beilegen",
            "Allegare il parere dell’autorità competente",
            "",
            Recheck,
        );
        if !any_detail {
            v.add(
                "m2-parts",
                "Auswirkungen auf Hülle und Anlagen prüfen",
                "Verificare gli effetti su involucro e impianti",
                "",
                Recheck,
            );
        }
    }
    if s.yes("other") {
        v.add(
            "m2-committee",
            "Zustimmung des Fachausschusses prüfen",
            "Verificare l’approvazione della Commissione tecnica",
            "",
            Recheck,
        );
    }
    v.add(
        "m2-sign",
        "Die erklärende Person prüft Angaben und Anlagen und ergänzt Ort, Datum und Unterschrift.",
        "Il dichiarante verifica i dati e gli allegati e completa luogo, data e firma.",
        "",
        Recheck,
    );
}
