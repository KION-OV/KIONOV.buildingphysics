use super::*;
use kh::review::moisture::{self as data, Entry, Month, Summary, Survey, Year, saturation};

pub(super) fn append(b: &mut Book, cfg: &Survey, s: Option<&Summary>, l: Lang) {
    let Some(s) = s.filter(|_| !cfg.empty()) else {
        return;
    };
    b.page(l.t(
        "Feuchteschutz   /   Umfang",
        "Condensa   /   Campo di verifica",
    ));
    b.para(l.t("Anlage 8 · 4.3, 4.4, 5.8 und D.2. Die lokale Monatsrechnung bewertet die Dampfdiffusion in jedem Materialpfad. Feuchteabhängige Stoffwerte, kapillare Leitung, Luftströmung und hygroskopische Speicherung bleiben unberücksichtigt.","Allegato 8 · 4.3, 4.4, 5.8 e D.2. Il calcolo mensile locale considera la diffusione del vapore per ogni percorso. Sono esclusi proprietà variabili con l’umidità, capillarità, flussi d’aria e accumulo igroscopico."),SLATE);
    let ext = if cfg.outside.is_some() {
        l.t("Eigene Außendaten", "Dati esterni propri")
    } else {
        "ProCasaClima 1.3.7"
    };
    b.para(&format!("{ext} · {}", cfg.interior.label(l)), PET);
    if !cfg.source.trim().is_empty() {
        b.para(&cfg.source, DARK);
    }
    let head = [
        "ID",
        l.t("Positionen", "Posizioni"),
        l.t("Aufbau", "Stratigrafia"),
        l.t("Pflicht", "Obbligo"),
        l.t("D.2 · Prüfung", "D.2 · Verifica"),
    ];
    let w = [80., 130., 133., 65., 109.];
    b.row(&head, &w, true);
    for v in &s.elements {
        let q = cfg.elements.get(&v.key).cloned().unwrap_or_default();
        let state = if q.external {
            l.t("Extern", "Esterno")
        } else if v.years.is_empty() && v.required == Some(false) {
            "–"
        } else {
            v.outcome.label(l)
        };
        let yes = match v.required {
            Some(true) => l.t("Ja", "Sì"),
            Some(false) => l.t("Nein", "No"),
            _ => l.t("Offen", "Aperto"),
        };
        b.wrapped_row(
            &head,
            &w,
            &[
                &v.key,
                &v.positions.join(" · "),
                q.system.label(l),
                yes,
                state,
            ],
            0.,
        );
    }
    for id in &s.orphan {
        b.para(
            &format!(
                "{id} · {}",
                l.t("Keine zugeordnete Fläche", "Nessuna superficie associata")
            ),
            AMBER,
        );
    }
    for v in &s.elements {
        let q = cfg.elements.get(&v.key).cloned().unwrap_or_default();
        if v.reasons.is_empty() && !v.etics && q.reference.is_empty() {
            continue;
        }
        b.sub(&v.key);
        if v.etics {
            let proof = |p: &str| {
                if p.trim().is_empty() {
                    l.t("offen", "aperto").to_string()
                } else {
                    p.to_string()
                }
            };
            b.para(
                &format!(
                    "{} · {}   /   {} · {}",
                    l.t("WDVS, Verarbeitung", "ETICS, posa"),
                    proof(&q.installation),
                    l.t("ETA, empfohlen", "ETA, consigliata"),
                    proof(&q.eta)
                ),
                DARK,
            );
            b.para(l.t("Normverweis zur Ausführung klären. Die Richtlinie nennt UNI 15715, der Bauteilkatalog UNI/TR 11715.","Chiarire il riferimento normativo per la posa. La direttiva cita UNI 15715, il catalogo UNI/TR 11715."),AMBER);
        }
        if !q.reference.is_empty() {
            b.para(&q.reference, DARK);
        }
        for id in &v.reasons {
            b.para(data::reason(id, l), AMBER);
        }
    }
    b.para(l.t("Bei externer instationärer Rechnung die Randbedingungen sowie Bericht und Berechnungsdatei gemäß D.3 und D.4 prüfen. Rechenwerte, Schichten und Knoten stehen in Feuchteschutz.csv, Tauwasser.csv und Dampfdruck.csv.","Per una simulazione dinamica esterna verificare condizioni, relazione e file di calcolo secondo D.3 e D.4. Dati, strati e nodi in Feuchteschutz.csv, Tauwasser.csv e Dampfdruck.csv."),SLATE);
    for v in &s.elements {
        for (i, y) in v.years.iter().enumerate() {
            path(b, v, i + 1, y, l);
        }
    }
}
fn path(b: &mut Book, v: &Entry, i: usize, y: &Year, l: Lang) {
    let name = format!(
        "D.2   /   {}   /   {} {i}  ·  {} %",
        v.key,
        l.t("Pfad", "Percorso"),
        l.num(y.section.fraction * 100., 1)
    );
    b.page(&name);
    let msg = if !y.dry() {
        l.t("Rücktrocknung unvollständig", "Rievaporazione incompleta")
    } else if y.peak >= v.limit {
        l.t(
            "Grenze erreicht oder überschritten",
            "Limite raggiunto o superato",
        )
    } else {
        l.t("Rechnerisch eingehalten", "Entro i limiti di calcolo")
    };
    b.para(
        &format!(
            "{}  ·  {} {}  ·  {} {}  ·  {} < {} g/m²",
            msg,
            l.t("Maximum", "Massimo"),
            l.num(y.peak, 3),
            l.t("Rest", "Residuo"),
            l.num(y.remaining, 3),
            l.t("Grenze", "Limite"),
            l.num(v.limit, 2)
        ),
        if y.within(v.limit) { PET } else { AMBER },
    );
    if !v.reasons.is_empty() {
        b.para(l.t("Die Anwendbarkeit und den gesamten Aufbau gesondert beurteilen. Siehe Übersicht zum Feuchteschutz.","Verificare l’applicabilità e l’intera stratigrafia. Vedere il riepilogo della condensa."),AMBER);
    }
    let head = [
        l.t("Monat", "Mese"),
        "Te [°C]",
        "φe [%]",
        "Ti [°C]",
        "φi [%]",
        l.t("Anfall g/m²", "Condensa g/m²"),
        l.t("Verdunstung g/m²", "Evaporazione g/m²"),
        l.t("Vorrat g/m²", "Accumulo g/m²"),
    ];
    let w = [46., 49., 49., 49., 49., 85., 104., 86.];
    b.row(&head, &w, true);
    for m in &y.months {
        let c = m.boundary;
        b.row(
            &[
                &format!("{:02}", m.month),
                &l.num(c.te, 2),
                &l.num(c.rh_e, 2),
                &l.num(c.ti, 2),
                &l.num(c.rh_i, 2),
                &l.num(m.condensed, 3),
                &l.num(m.evaporated, 3),
                &l.num(m.total, 3),
            ],
            &w,
            false,
        );
    }
    let m = y
        .months
        .iter()
        .find(|m| m.month == y.peak_month)
        .unwrap_or(&y.months[0]);
    chart(b, y, m, l);
    for (i, &w) in m.stores.iter().enumerate().filter(|(_, w)| **w > 1e-8) {
        b.para(
            &format!(
                "{} mm   /   {}   /   {} g/m²",
                l.num(y.section.nodes[i].mm, 2),
                y.section.plane(i, l),
                l.num(w, 3)
            ),
            DARK,
        );
    }
    let head = [
        "#",
        l.t(
            "Material von außen nach innen",
            "Materiale dall’esterno all’interno",
        ),
        "d [mm]",
        "λ [W/(m K)]",
        "μ",
        "sd [m]",
    ];
    let cols = [31., 223., 57., 74., 70., 62.];
    b.space(45.);
    b.row(&head, &cols, true);
    for (i, p) in y.section.layers.iter().enumerate() {
        let name = p
            .name
            .split_once(" / ")
            .map_or(p.name.as_str(), |v| l.pair(v));
        b.wrapped_row(
            &head,
            &cols,
            &[
                &(i + 1).to_string(),
                name,
                &l.num(p.mm, 1),
                &l.num(p.lambda, 4),
                &l.num(p.mu, 1),
                &l.num(p.mm * p.mu / 1000., 3),
            ],
            0.,
        );
    }
}
fn chart(b: &mut Book, y: &Year, m: &Month, l: Lang) {
    b.space(139.);
    let start = b.y + 17.;
    b.text(
        X,
        start,
        &format!(
            "{} {:02}   ·   {}",
            l.t("Monat", "Mese"),
            m.month,
            l.t("Schichtquerschnitt", "Sezione della stratigrafia")
        ),
        10.,
        1,
        DARK,
        204.,
    );
    for (left, name, c) in [
        (206., l.t("Dampfdruck", "Pressione di vapore"), PET),
        (326., l.t("Sättigungsdruck", "Saturazione"), AMBER),
        (443., l.t("Tauwasser", "Condensa"), DARK),
    ] {
        b.rect(X + left, start - 5., 6., if c == DARK { 5. } else { 2. }, c);
        b.text(
            X + left + 10.,
            start,
            name,
            8.5,
            1,
            c,
            if c == DARK { 64. } else { 103. },
        );
    }
    let left = X + 53.;
    let right = R - 4.;
    let top = start + 11.;
    let height = 81.;
    let nodes = &y.section.nodes;
    let last = nodes.last().unwrap().mm;
    let max = m
        .temperature
        .iter()
        .map(|t| saturation(*t))
        .chain(m.pressure.iter().copied())
        .fold(100., f64::max);
    let ymax = (max / 500.).ceil() * 500.;
    let x = |i: usize| left + (right - left) * (nodes[i].mm / last) as f32;
    let sy = |v: f64| top + height * (1. - (v / ymax) as f32);
    let mut xx = left;
    for (i, t) in y.section.layers.iter().enumerate() {
        let d = (right - left) * (t.mm / last) as f32;
        if i % 2 == 0 {
            b.rect(xx, top, d, height, PALE);
        }
        if d >= 20. {
            b.text(
                xx + d / 2. - 4.,
                top + height + 13.,
                &(i + 1).to_string(),
                8.,
                0,
                SLATE,
                16.,
            );
        }
        xx += d;
    }
    for scale in [0., 0.5, 1.] {
        let y = sy(ymax * scale);
        b.rect(left, y, right - left, 0.5, GREY);
        b.right(
            left - 5.,
            y + 3.,
            &format!("{:.0} Pa", ymax * scale),
            8.,
            0,
            SLATE,
            50.,
        );
    }
    for (color, sat) in [(AMBER, true), (PET, false)] {
        writeln!(b.content, "q {color} RG 1.3 w").unwrap();
        for i in 0..nodes.len() {
            let v = if sat {
                saturation(m.temperature[i])
            } else {
                m.pressure[i]
            };
            writeln!(
                b.content,
                "{:.3} {:.3} {}",
                x(i),
                H - sy(v),
                if i == 0 { "m" } else { "l" }
            )
            .unwrap();
        }
        writeln!(b.content, "S Q").unwrap();
    }
    for (i, _) in m.stores.iter().enumerate().filter(|(_, w)| **w > 1e-8) {
        b.rect(x(i) - 2., sy(m.pressure[i]) - 2., 4., 4., DARK);
    }
    b.y += 132.;
}
