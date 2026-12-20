//! Anlage 8 C1–C8. Make a separate, reversible product assignment in this
//! case. All solvers read the same physical part. Library files stay intact.
use super::*;
use crate::library::components::{Bindings, Kind, Spec};
mod table;
pub use table::*;
mod product;
pub use product::create;
mod attach;
mod report;
#[cfg(test)]
mod tests;
pub use attach::{base, prepare, source_id};
pub(super) use report::{verify, write};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub items: Vec<Entry>,
    /// Original revisions are retained even if the last use was reassigned.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub originals: BTreeMap<String, Spec>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self.items.is_empty() && self.originals.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Entry {
    pub product: String,
    /// Explicit set, never silently extend a confirmed selection after a plan change.
    pub targets: BTreeSet<String>,
    pub year: Option<u16>,
    pub materials: BTreeMap<String, Layer>,
    pub door: Option<Door>,
    pub glass: Option<Glass>,
    pub glass_year: Option<u16>,
    pub gap_mm: Option<f64>,
    pub frame: Option<Frame>,
    pub frame_size: Option<f64>,
    /// Explicitly withdraw a previously declared Uw before using C5–C8.
    pub replace_uw: bool,
    pub floor_heat: Option<bool>,
    pub audited: Option<bool>,
    pub confirmed: bool,
    pub reference: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub value: Option<Material>,
    pub year: Option<u16>,
    pub lambda: Option<f64>,
    pub position: Option<Position>,
    /// Separate measurement of the actual retained insulation thickness.
    pub measured: bool,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValueRow {
    pub table: String,
    pub field: String,
    pub property: String,
    pub year: Option<u16>,
    pub before: f64,
    pub after: f64,
    pub cells: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Limit {
    pub position: Position,
    pub year: Option<u16>,
    pub mm: f64,
    pub limits_mm: Option<[f64; 2]>,
    pub measured: bool,
    pub status: review::Outcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub input: Entry,
    pub revision: String,
    pub changes: Vec<ValueRow>,
    pub insulation: Vec<Limit>,
    pub notes: Vec<String>,
    pub outcome: review::Outcome,
}
impl Record {
    pub fn label(&self, q: &ValueRow, l: Lang) -> String {
        let d = &self.input;
        match q.property.as_str() {
            "Ud" => d.door.map(|v| v.label(l)),
            "Uf" => d.frame.map(|v| v.label(l)),
            "Ug" | "g" => d.glass.map(|v| v.label(l)),
            "λ" => d
                .materials
                .get(&q.field)
                .and_then(|v| v.value)
                .map(|v| v.label(l)),
            _ => None,
        }
        .unwrap_or("–")
        .into()
    }
    pub fn unit(q: &ValueRow) -> &'static str {
        match q.property.as_str() {
            "g" => "–",
            "λ" => "W/(m·K)",
            _ => "W/(m²·K)",
        }
    }
    fn add(
        &mut self,
        table: &'static str,
        property: &'static str,
        field: &str,
        year: Option<u16>,
        before: f64,
        after: f64,
    ) {
        self.changes.push(ValueRow {
            table: table.into(),
            field: field.into(),
            property: property.into(),
            year,
            before,
            after,
            cells: vec![],
        });
    }
}
pub fn message(id: &str, l: Lang) -> &'static str {
    match id {
        "1979"=>l.t("Für 1979 folgt der Wert der eindeutigen italienischen Zeile. Die deutsche Tabelle C3 nennt 1979 in zwei Zeilen.","Per il 1979 vale la riga italiana univoca. La tabella C3 tedesca riporta due volte il 1979."),
        "door"=>l.t("C4 nennt cm, obwohl die Schichten in mm angegeben sind. Den Türtyp anhand des Aufbaus prüfen.","La C4 indica cm e riporta gli strati in mm. Verificare la tipologia dalla stratigrafia."),
        "combined"=>l.t("C3 umfasst beide Schalen samt Luftschicht. Die Luftschicht nur einmal ansetzen.","C3 include le due pareti e la cavità. Contare l’intercapedine una sola volta."),
        "year"=>l.t("Überlappende Baujahre in C2. Ohne gesonderten Nachweis gilt hier der kleinere Wert.","Anni sovrapposti in C2. Senza prova specifica si usa il valore minore."),
        "audit"=>l.t("Bestehende Dämmung beim Audit bestätigen lassen.","Far confermare l’isolante esistente in sede di audit."),
        "proof"=>l.t("Für die tatsächliche Dämmdicke einen eigenen Nachweis zuordnen.","Allegare una prova separata dello spessore di isolamento effettivo."),
        "size"=>l.t("Die angesetzte Dämmdicke braucht einen weiteren Nachweis.","Lo spessore di isolamento richiede una prova aggiuntiva."),
        "floor"=>l.t("C2 gilt oben nur mit Fußbodenheizung.","C2 si applica al lato superiore solo con riscaldamento a pavimento."),
        "uw"=>l.t("Die Berechnung verwendet die Einzelwerte anstelle des zuvor erklärten Uw.","Si usano i valori dei componenti al posto del precedente Uw dichiarato."),
        "reference"=>l.t("Zuordnung, Aufmaß und Herkunft bestätigen.","Confermare assegnazione, rilievo e provenienza."),
        "shade"=>l.t("Für festen Sonnenschutz geht gtot in die Energiebilanz ein.","Per la schermatura fissa si usa gtot nel bilancio energetico."),
        "buffer"=>l.t("Fenster zum unbeheizten Raum mit Uw der ganzen Öffnung.","Finestra verso vano non riscaldato con Uw del serramento."),
        "location"=>l.t("Lage der Dämmung und angrenzenden Raum prüfen.","Controllare la posizione dell’isolante e il vano adiacente."),
        "unused"=>l.t("Mindestens ein Wert hat keine direkte Zelle in der Energiebilanz.","Almeno un valore non ha una cella diretta nel bilancio energetico."),
        "kind"=>l.t("Bestandswerte und Art des Eingriffs abgleichen.","Verificare i valori esistenti e il tipo di intervento."),
        _=>l.t("Zuordnung prüfen.","Verificare l’assegnazione.")
    }
}
