use super::*;
pub(super) fn schema(s: &mut schema::List) {
    use Control::*;
    s.text("supplier", 396, "Betonlieferant", "Fornitore", true);
    s.text("vat", 413, "MwSt.-Nr.", "Partita IVA", true);
    s.text("email", 414, "E-Mail", "E-mail", true);
    s.text("phone", 415, "Telefon", "Telefono", true);
    s.text(
        "address",
        416,
        "Lieferstraße und Hausnummer",
        "Via e numero di consegna",
        true,
    );
    for (key, x, f) in [("zip", 418, Field::Zip), ("town", 419, Field::Town)] {
        s.text(key, x, f.label(Lang::De), f.label(Lang::It), true);
        s.default(f);
    }
    s.yesno(
        "all",
        "Alle Ortbetone des Gebäudes erfasst",
        "Inseriti tutti i getti in opera dell’edificio",
        0,
        0,
        true,
    );
    s.yesno(
        "precast",
        "Fertigbauteile vorhanden",
        "Presenti elementi prefabbricati",
        0,
        0,
        true,
    );
    s.add(
        "precast_min",
        0,
        "Kleinster Recyclinganteil der Fertigteile",
        "Quota minima dei prefabbricati",
        Percent,
        "%",
        false,
    );
    s.text(
        "precast_evidence",
        0,
        "Nachweis für Fertigteile",
        "Documento per prefabbricati",
        false,
    );
    s.section(1);
    for r in 1..=12 {
        let x = 423 + (r - 1) * 5;
        let k = |key: &str| format!("{key}_{r}");
        s.text(
            &k("name"),
            x,
            "Bezeichnung im Beleg",
            "Denominazione nel documento",
            false,
        );
        s.add(
            &k("volume"),
            x + 1,
            "Volumen",
            "Volume",
            Positive,
            "m³",
            false,
        );
        s.add(
            &k("share"),
            x + 2,
            "Recyclinganteil ohne Wasser",
            "Quota riciclata senza acqua",
            Percent,
            "%",
            false,
        );
        s.add(
            &k("density"),
            x + 3,
            "Rohdichte",
            "Densità",
            Positive,
            "kg/m³",
            false,
        );
        s.mark(
            &k("reference"),
            0,
            "Bei fehlenden Angaben 2.300 kg/m³ ansetzen",
            "In mancanza di dati usare 2.300 kg/m³",
        );
        s.text(
            &k("cam"),
            0,
            "CAM-Zertifikat und Gültigkeit",
            "Certificato CAM e validità",
            false,
        );
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Batch {
    pub row: u32,
    pub name: String,
    pub volume: Option<f64>,
    pub density: Option<f64>,
    pub reference: bool,
    pub share: Option<f64>,
    pub mass: Option<f64>,
    pub recycled: Option<f64>,
    pub evidence: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct Concrete {
    pub rows: Vec<Batch>,
    pub mass: Option<f64>,
    pub recycled: Option<f64>,
    pub share: Option<f64>,
}
impl Concrete {
    pub(super) fn calculate(s: &Sheet) -> Self {
        let mut rows = Vec::new();
        for row in 1..=12 {
            let key = |id: &str| format!("{id}_{row}");
            if !["name", "volume", "density", "share", "cam"]
                .iter()
                .any(|id| s.marked(&key(id)))
                && !s.yes(&key("reference"))
            {
                continue;
            }
            let name = s.get(&key("name")).to_owned();
            let volume = s.number(&key("volume")).filter(|v| *v > 0.);
            let reference = s.yes(&key("reference")) && !s.marked(&key("density"));
            let density = if reference {
                Some(2300.)
            } else {
                s.number(&key("density")).filter(|v| *v > 0.)
            };
            let share = s
                .number(&key("share"))
                .filter(|v| (0.0..=100.0).contains(v));
            let mass = volume.zip(density).map(|(v, d)| v * d);
            let recycled = mass.zip(share).map(|(m, p)| m * p / 100.);
            rows.push(Batch {
                row,
                name,
                volume,
                density,
                reference,
                share,
                mass,
                recycled,
                evidence: s.get(&key("cam")).into(),
            });
        }
        let mass = rows
            .iter()
            .map(|r| r.mass)
            .sum::<Option<f64>>()
            .filter(|v| *v > 0.);
        let recycled = if rows.is_empty() {
            None
        } else {
            rows.iter().map(|r| r.recycled).sum::<Option<f64>>()
        };
        Self {
            share: mass.zip(recycled).map(|(m, r)| r / m * 100.),
            mass,
            recycled,
            rows,
        }
    }
}
pub(super) fn check(v: &mut Review, s: &Sheet) {
    use Outcome::*;
    let c = Concrete::calculate(s);
    if c.rows.is_empty() {
        v.add(
            "mixtures",
            "Ortbeton erfassen",
            "Inserire il calcestruzzo gettato in opera",
            "",
            Missing,
        );
    }
    for r in &c.rows {
        let id = r.row;
        if r.name.is_empty() || r.mass.is_none() || r.recycled.is_none() {
            v.add(
                &format!("row-{id}"),
                "Bezeichnung, Volumen, Dichte und Anteil prüfen",
                "Verificare nome, volume, densità e quota",
                &id.to_string(),
                Missing,
            );
        }
        if s.yes(&format!("reference_{id}")) && s.marked(&format!("density_{id}")) {
            v.add(
                &format!("density-source-{id}"),
                "Eingegebene Dichte hat Vorrang vor dem Referenzwert",
                "La densità indicata ha precedenza sul valore di riferimento",
                &id.to_string(),
                Review,
            );
        }
        if r.reference {
            v.add(
                &format!("density-{id}"),
                "Referenzdichte laut Formular",
                "Densità di riferimento del modulo",
                &format!("{id} · 2300 kg/m³"),
                Review,
            );
        }
        v.add(
            &format!("cam-{id}"),
            "Gültiges CAM-Zertifikat beilegen",
            "Allegare il certificato CAM valido",
            &format!("{id} · {}", r.evidence),
            if r.evidence.is_empty() {
                Missing
            } else {
                Review
            },
        );
    }
    v.add(
        "total",
        "Alle Ortbetone zusammen beurteilen",
        "Valutare insieme tutti i getti in opera",
        "",
        if s.yes("all") { Met } else { Missing },
    );
    let fraction = match c.share {
        Some(p) if p < 10. - 16. * f64::EPSILON * 10. => Failed,
        Some(_) if s.yes("all") => Met,
        _ => Missing,
    };
    v.add(
        "share",
        "Ortbeton mindestens 10 Gewichtsprozent",
        "Getti in opera almeno 10% in peso",
        &c.share.map(|x| format!("{x:.6} %")).unwrap_or_default(),
        fraction,
    );
    if s.get("precast") == "no" && (s.marked("precast_min") || s.marked("precast_evidence")) {
        v.add(
            "precast-conflict",
            "Fertigteilangaben und Auswahl prüfen",
            "Verificare dati e selezione dei prefabbricati",
            "",
            Failed,
        );
    }
    if s.yes("precast") {
        let q = s.number("precast_min");
        v.add(
            "precast",
            "Fertigteile getrennt mit mindestens 5 %",
            "Prefabbricati separati con almeno il 5%",
            &q.map(|x| format!("{x:.6} %")).unwrap_or_default(),
            match q {
                Some(p) if p < 5. => Failed,
                Some(_) if s.marked("precast_evidence") => Review,
                _ => Missing,
            },
        );
    }
    v.add("signature","Der Lieferant prüft, unterzeichnet digital und übergibt die Bestätigung mit allen Belegen an die Bauleitung.","Il fornitore verifica, firma digitalmente e consegna alla direzione lavori con tutti gli allegati.","",Review);
    v.concrete = Some(c);
}
