//! Static results and checks, with explicit provenance for each comparison.
use super::*;
use crate::klimahaus::static137::{self as kh, Comparison, Input, Run, Settings, review::Outcome};

mod adjacent;
mod automation;
mod bridges;
mod cladding;
mod dimensions;
mod district;
mod dormer;
mod economics;
mod generator;
mod materials;
mod mechanical;
mod methods;
mod mobility;
mod moisture;
mod production;
mod products;
mod renewables;
mod shaft;
mod solar;
mod stock;
mod supply;
mod water;
mod wood;
fn number(l: Lang, x: Option<f64>) -> String {
    x.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into())
}
fn value(l: Lang, item: Option<&Input>) -> String {
    match item {
        Some(Input::Number(n)) => l.num(*n, if *n != 0. && n.abs() < 1. { 5 } else { 2 }),
        Some(Input::Text(s)) if !s.trim().is_empty() => s.clone(),
        Some(Input::Flag(b)) => if *b {
            l.t("Ja", "Sì")
        } else {
            l.t("Nein", "No")
        }
        .into(),
        _ => "–".to_owned(),
    }
}
pub fn render(
    s: &Study,
    idx: usize,
    run: &Run,
    reference: Option<&Comparison>,
    l: Lang,
) -> Result<Vec<u8>> {
    let r = &run.result;
    let c = &s.project.cases[idx];
    let cfg = Settings::for_case(&s.project, c);
    let mut b = Book::new(
        l,
        format!(
            "{}   /   {}   /   Rev. {}   /   {}",
            s.project.name,
            c.name,
            c.model.revision,
            &r.model_sha256[..12]
        ),
    )?;
    let checks = &r.review.checks;
    let status = r.review.status();
    let fail = status.failed;
    let open = status.open();
    b.page(l.t("KlimaHaus    Jahresbilanz", "CasaClima    Bilancio annuale"));
    b.para(
        &format!(
            "KIONOV.buildingphysics   /   {} {}   /   {}   /   {}",
            l.t("Rechenvorlage ProCasaClima", "Modello ProCasaClima"),
            r.version,
            r.climate_label(),
            r.string("zone")
        ),
        PET,
    );
    b.para(
        &r.elevation.summary(l),
        if r.elevation.issue().is_some() {
            AMBER
        } else {
            SLATE
        },
    );
    if let Some(weather) = &r.weather {
        b.para(&weather.summary(l), PET);
    } else {
        b.para(
            l.t(
                "Stundenklima · Vorlagenwerte. Für den Abgleich die Klimastation prüfen.",
                "Dati orari del modello. Verificare la stazione per il confronto.",
            ),
            AMBER,
        );
    }
    if cfg.example {
        b.para(l.t("Synthetisches Projekt mit Beispielannahmen. Die Werte dienen zur Prüfung der Software.","Progetto sintetico con ipotesi di esempio. Valori per la verifica del software."),AMBER);
    }
    let heading = [
        l.t("Kennwert", "Indicatore"),
        l.t("Einheit", "Unità"),
        "KIONOV",
        "Excel",
        "Δ",
    ];
    let cols = [176., 77., 86., 96., 82.];
    b.row(&heading, &cols, true);
    for m in kh::metrics().iter().filter(|m| m.group == 0) {
        let comp = reference.and_then(|v| v.results.iter().find(|q| q.id == m.id));
        let local = value(l, r.values.get(m.id));
        let other = value(l, comp.map(|q| &q.reference));
        let diff = number(l, comp.and_then(|q| q.difference));
        b.wrapped_row(
            &heading,
            &cols,
            &[m.label(l), m.unit, &local, &other, &diff],
            0.,
        );
    }
    if let Some(q) = r.cooling_check() {
        b.para(&q.summary(l), if q.needs_review() { AMBER } else { SLATE });
        if q.needs_review() {
            b.para(q.explanation(l), SLATE);
        }
    }
    if let Some(gap) = r.review.production.as_ref().and_then(|b| b.cooling_gap()) {
        b.para(&gap.label(l), AMBER);
    }
    if let Some(label) = r.review.icc_summary(l) {
        b.para(
            &label,
            if r.review.preliminary || r.num("icc").is_none_or(|v| v > 250.) {
                AMBER
            } else {
                SLATE
            },
        );
    }
    b.sub(l.t("Abgleich und Voraussetzungen", "Confronto e condizioni"));
    if let Some(q) = reference {
        b.para(
            &format!(
                "{} {}   /   {} {}   /   {} {}   /   {} {}   /   {} {}",
                q.fields,
                l.t("Eingaben", "dati"),
                q.results.len(),
                l.t("Ergebnisse", "risultati"),
                q.deviations,
                l.t("Abweichungen", "differenze"),
                q.extra.len(),
                l.t("Zusatzwerte", "dati aggiuntivi"),
                q.missing.len(),
                l.t("offen", "mancanti")
            ),
            if q.matches() { PET } else { AMBER },
        );
        if let Some(weather) = &q.weather {
            b.para(
                &weather.detail(l),
                if weather.matches() { SLATE } else { AMBER },
            );
        }
        if let Some(audit) = &q.cells {
            let c = &audit.total;
            b.para(
                &format!(
                    "{} {}   /   {} {}   /   {} {}   /   {} {}   ·   Zellvergleich.csv",
                    c.values(),
                    l.t("gleiche Zellwerte", "valori uguali"),
                    c.blank,
                    l.t("leer", "celle vuote"),
                    c.same_errors,
                    l.t("gleiche Fehler", "errori uguali"),
                    c.differences(),
                    l.t("Zellabweichungen", "celle discordanti"),
                ),
                if audit.matches() { SLATE } else { AMBER },
            );
        }
        if let Some(structure) = &q.structure {
            b.para(
                &structure.summary(l),
                if structure.matches() { SLATE } else { AMBER },
            );
        }
        if let Some(precision) = &q.precision {
            let cause = if precision.windows_decimal {
                "Windows PowerShell 5.1"
            } else {
                l.t("Ursache prüfen", "Verificare la causa")
            };
            let count = precision.inputs.len();
            b.para(
                &format!(
                    "{count} {} · {cause} · Zahlenuebergabe.csv",
                    l.t(
                        "Eingabezahlen mit Rundungsdifferenz",
                        "input con differenza di arrotondamento"
                    ),
                ),
                SLATE,
            );
            if let Some(control) = &precision.control {
                b.para(
                    &format!(
                        "{} · {} {} · {} {} · Rundungsprobe/Zellvergleich.csv",
                        l.t("Separate Rundungsprobe", "Prova di arrotondamento separata"),
                        control.total.evaluated,
                        l.t("Zellen", "celle"),
                        control.total.differences(),
                        l.t("Abweichungen", "differenze"),
                    ),
                    if q.control_agrees() { SLATE } else { AMBER },
                );
            }
        }
        if !q.identical_inputs() {
            b.para(
                &format!(
                    "{} · {} {} · {}",
                    l.t("Eingabestand abweichend", "Dati di input diversi"),
                    q.caption_count(),
                    l.t("fehlende Typtexte", "testi tipo mancanti"),
                    "ProCasaClima/Eingabeabweichungen.csv"
                ),
                AMBER,
            );
        }
    } else {
        b.para(
            l.t(
                "Keine Vergleichsmappe für diese Variante angegeben.",
                "Nessun file di confronto indicato per questa variante.",
            ),
            SLATE,
        );
    }
    b.para(
        &format!(
            "{}   /   {} {}   /   {} {}",
            l.t("Fachliche Vorprüfung", "Verifica preliminare"),
            fail,
            l.t("verfehlt", "non conformi"),
            open,
            l.t("offen", "da verificare")
        ),
        if open + fail > 0 { AMBER } else { PET },
    );
    b.para(l.t("Die statische Rechnung und der Excel-Abgleich ersetzen weder den offiziellen XLSX-Export noch die Beurteilung der Agentur.","Calcolo statico e confronto Excel richiedono comunque l’esportazione XLSX ufficiale e la valutazione dell’Agenzia."),SLATE);
    b.page(l.t("Monatswerte", "Valori mensili"));
    b.para(l.t("Energie in kWh. Heiz- und Kühlmonate werden in der Jahresauswertung getrennt berücksichtigt.","Energia in kWh. I mesi di riscaldamento e raffrescamento vengono considerati separatamente nel bilancio annuale."),SLATE);
    let head = [
        l.t("Monat", "Mese"),
        "Qh",
        "Qc,sens",
        "Qh ref",
        "Qc ref",
        l.t("WW", "ACS"),
        "PV",
    ];
    let widths = [67., 75., 75., 75., 75., 75., 75.];
    b.row(&head, &widths, true);
    for m in &r.months {
        b.row(
            &[
                &m.month.to_string(),
                &number(l, m.heating),
                &number(l, m.cooling),
                &number(l, m.heating_ref),
                &number(l, m.cooling_ref),
                &number(l, m.hot_water),
                &number(l, m.pv),
            ],
            &widths,
            false,
        );
    }
    b.sub(l.t("Prüfhinweise", "Avvisi"));
    for k in &r.issues {
        b.para(&kh::issue(l, k), AMBER);
    }
    if !cfg.notes.is_empty() {
        b.para(&cfg.notes, SLATE);
    }
    if let Some(p) = &r.usage {
        b.page(l.t("Nutzung und Warmwasser", "Utilizzo e acqua calda"));
        b.sub(&p.kind.label(p.activity.unwrap_or_default(), l));
        b.para(p.kind.hint(l), SLATE);
        let widths = [67., 115., 145., 102., 88.];
        b.row(
            &[
                l.t("Monat", "Mese"),
                p.kind.first(l),
                p.kind.second(l).unwrap_or("–"),
                l.t("WW kWh", "ACS kWh"),
                l.t("Eingaben", "Dati"),
            ],
            &widths,
            true,
        );
        for m in &p.months {
            b.row(
                &[
                    &m.month.to_string(),
                    &number(l, m.count),
                    &number(l, m.factor.map(|v| v * p.kind.scale())),
                    &number(l, m.hot_water),
                    if m.complete && p.activity.is_some() {
                        l.t("erfasst", "completi")
                    } else {
                        l.t("offen", "mancanti")
                    },
                ],
                &widths,
                false,
            );
        }
        b.sub(&format!(
            "{}  {} kWh",
            l.t("Jahresbedarf", "Fabbisogno annuo"),
            number(l, p.hot_water)
        ));
        if p.complete() {
            b.para(
                l.t(
                    "Alle Monate sind erfasst. Ihre Summe entspricht dem Jahresbedarf.",
                    "Tutti i mesi sono compilati. La somma corrisponde al fabbisogno annuo.",
                ),
                PET,
            );
        } else {
            if !p.missing.is_empty() {
                b.para(&kh::issue(l, "usage-missing"), AMBER);
            }
            if !p.sum_ok {
                b.para(&kh::issue(l, "usage-sum"), AMBER);
            }
        }
        b.para(l.t("Quelle in ProCasaClima 1.3.7 · Objektdaten I6 und F39 bis F50, bei Hotel und Gastronomie zusätzlich G39 bis G50. Warmwasser L8 und I10, Monatswerte H158 bis H169. Die Wasserbilanz für Nature wird getrennt erfasst.","Fonte in ProCasaClima 1.3.7 · Dati oggetto I6 e F39–F50, per alberghi e ristorazione anche G39–G50. ACS L8 e I10, valori mensili H158–H169. Il bilancio idrico Nature richiede dati separati."), SLATE);
    }
    methods::page(&mut b, s, idx, r, reference, l);
    for (g, title) in [
        (1, l.t("Gebäude und Anlagen", "Edificio e impianti")),
        (
            2,
            l.t("Nature und Landesvorgaben", "Nature e norme provinciali"),
        ),
        (3, l.t("Wirtschaftlichkeit", "Analisi economica")),
    ] {
        b.page(title);
        if g == 3
            && let Some(data) = &r.review.economics
        {
            economics::summary(&mut b, data, l);
        }
        if g == 2 {
            b.para(l.t("Ergebnisse der Vorlage. Die Prüfung nach den ausgewählten Richtlinien folgt getrennt. Leere Felder und Fehlermeldungen gelten nicht als Nachweis.","Risultati del modello. Segue la verifica normativa separata. Celle vuote o con errori non attestano la conformità."),SLATE);
        }
        let head = [
            l.t("Kennwert", "Indicatore"),
            l.t("Wert", "Valore"),
            l.t("Einheit", "Unità"),
            l.t("Rechenfeld", "Campo"),
        ];
        let cols = [177., 104., 83., 153.];
        b.row(&head, &cols, true);
        for m in kh::metrics().iter().filter(|m| m.group == g) {
            let mut item = value(l, r.values.get(m.id));
            if let Some(e) = r.errors.get(m.id) {
                item = format!("{} · {e}", l.t("Offen", "Aperto"));
            }
            b.wrapped_row(&head, &cols, &[m.label(l), &item, m.unit, &m.addr()], 0.);
        }
    }
    materials::append(&mut b, &r.review, l);
    products::append(&mut b, &cfg.audit.products, r.review.products.as_ref(), l);
    water::append(&mut b, &r.review, l);
    wood::append(&mut b, r.review.wood.as_ref(), l);
    cladding::append(&mut b, r.review.cladding.as_ref(), l);
    dimensions::append(&mut b, r.review.dimensions.as_ref(), l);
    bridges::append(&mut b, r, l);
    for room in &r.review.light_rooms {
        daylight_page(&mut b, c, room, l);
    }
    generator::append(
        &mut b,
        &cfg.audit.generators,
        r.review.generators.as_ref(),
        l,
    );
    district::append(&mut b, r.review.district.as_ref(), l);
    renewables::append(
        &mut b,
        &cfg.audit.renewables,
        r.review.renewables.as_ref(),
        l,
    );
    solar::append(&mut b, r.review.solar.as_ref(), l);
    production::append(&mut b, r.review.production.as_ref(), l);
    economics::append(&mut b, r.review.economics.as_ref(), l);
    supply::append(&mut b, &cfg.audit.supply, r.review.supply.as_ref(), l);
    mechanical::append(
        &mut b,
        &cfg.audit.mechanical,
        r.review.mechanical.as_ref(),
        l,
    );
    mobility::append(&mut b, &cfg.audit.mobility, r.review.mobility.as_ref(), l);
    automation::append(
        &mut b,
        &cfg.audit.automation,
        r.review.automation.as_ref(),
        l,
    );
    moisture::append(&mut b, &cfg.audit.moisture, r.review.moisture.as_ref(), l);
    b.page(l.t("Anforderungen und Belege", "Requisiti e allegati"));
    b.para(l.t("Eine erreichte Rechengrenze gilt jeweils nur für die angegebene Größe. Ausnahmen, Eingriff und Geltungszeitraum bleiben fachlich zu prüfen. Quellenlinks stehen in Regelpruefung.csv.","Il rispetto delle soglie si riferisce ai singoli valori. Verificare deroghe, tipologia d’intervento e periodo di applicazione. Fonti in Regelpruefung.csv."),SLATE);
    let head = [
        l.t("Anforderung", "Requisito"),
        l.t("Vergleich", "Confronto"),
        "Status",
        l.t("Bezug", "Rif."),
    ];
    let cols = [190., 130., 92., 105.];
    b.row(&head, &cols, true);
    for q in checks {
        let origin = match q.source.as_str() {
            "1327" => "A8",
            "1367" => "Nature",
            "1045" => "BDT",
            "1265" | "62025" => "DLH 6",
            "32026" => "DLH 32",
            "fer" => "199/21",
            "province" => "TAR",
            _ => "–",
        };
        b.wrapped_row(
            &head,
            &cols,
            &[
                q.label(l),
                &q.value,
                q.outcome.label(l),
                &format!("{origin} · {}", q.section),
            ],
            0.,
        );
    }
    shaft::append(&mut b, &r.review, l);
    dormer::append(&mut b, r.review.dormers.as_ref(), l);
    stock::append(&mut b, &r.review.stock, l);
    adjacent::append(&mut b, &r.review, l);
    if run.plan.voids.active() {
        b.page(l.t(
            "A.3   /   Lufträume und Treppen",
            "A.3   /   Doppie altezze e scale",
        ));
        b.para(l.t("Treppen zählen auf jedem beheizten Geschoss zur Bruttogeschossfläche. Zusätzliche Öffnungen werden oben ab einer lichten Höhe von 1,50 m abgezogen. Das äußere Volumen bleibt gleich.","Le scale contano nella superficie lorda di ogni piano riscaldato. Gli altri fori si deducono al piano superiore da un’altezza netta di 1,50 m. Il volume lordo rimane invariato."),DARK);
        let head = [
            "ID",
            l.t("Unten / oben", "Sotto / sopra"),
            l.t("Öffnung m²", "Foro m²"),
            l.t("Abzug BGF m²", "Rid. lorda m²"),
            l.t("Abzug NGF m²", "Rid. netta m²"),
            l.t("Luft plus m³", "Aria in più m³"),
        ];
        let widths = [54., 80., 86., 101., 101., 95.];
        b.row(&head, &widths, true);
        for o in &run.plan.voids.rows {
            b.wrapped_row(
                &head,
                &widths,
                &[
                    &o.id,
                    &o.rooms(),
                    &l.num(o.projection_m2, 4),
                    &l.num(o.gross_deduction_m2, 4),
                    &l.num(o.net_deduction_m2, 4),
                    &l.num(o.air_added_m3, 4),
                ],
                0.,
            );
        }
        b.sub(l.t("Modellannahme und Planbezug", "Ipotesi di modello e tavole"));
        b.para(l.t("Die Raumvolumen umfassen bereits die Luft unter und über der Zwischendecke. Für neue Ausschnitte kommt die Luft im ehemaligen Deckenquerschnitt zum unteren Raum hinzu. Lichte Höhen, Luftverbund und Nutzung prüfen.","I volumi dei locali comprendono già l’aria sopra e sotto il solaio. Per i nuovi fori il volume prima occupato dal solaio si aggiunge al locale sottostante. Verificare altezze, comunicazione d’aria e uso."),SLATE);
        for o in run.plan.voids.rows.iter().filter(|o| !o.stair) {
            b.para(
                &format!(
                    "{}   /   KH-25-{} · KH-25-{}   /   {} m² × {} m = {} m³",
                    o.id,
                    o.floor - 1,
                    o.floor,
                    l.num(o.projection_m2, 4),
                    l.num(o.gap_m, 4),
                    l.num(o.air_added_m3, 4)
                ),
                PET,
            );
            if !o.note.trim().is_empty() {
                b.para(&o.note, SLATE);
            }
        }
    }
    b.page(l.t("Berechnungsstand", "Stato del calcolo"));
    for (k, v) in [
        (l.t("Projekt", "Progetto"), r.project.as_str()),
        (l.t("Variante", "Variante"), &r.variant),
        (l.t("Modell", "Modello"), &r.model_sha256),
        (l.t("Eingaben", "Dati"), &r.input_sha256),
        (l.t("Vorlage", "Modello Excel"), &r.template_sha256),
    ] {
        b.sub(k);
        b.para(v, SLATE);
    }
    if let Some(weather) = &r.weather {
        b.sub(&format!(
            "{} · clima_{}.csv",
            l.t("Klimadatei", "File climatico"),
            weather.source.station
        ));
        b.para(&weather.source.sha256, SLATE);
    }
    if let Some(q) = reference {
        b.sub(l.t("Vergleichsmappe", "File di confronto"));
        b.para(&q.source_sha256, SLATE);
    }
    b.sub(l.t("Umfang", "Ambito"));
    b.para(
        &format!(
            "{} {}   /   {} {}   /   {} {}   /   {} {}",
            run.plan.fields.len(),
            l.t("Eingaben", "dati"),
            r.evaluated,
            l.t("berechnete Felder", "celle calcolate"),
            r.sections.len(),
            l.t("Tabellen", "fogli"),
            r.sections.iter().map(|s| s.engine_errors).sum::<usize>(),
            l.t("Rechenfehler der Programmfunktion", "errori del motore")
        ),
        SLATE,
    );
    b.para(l.t("Alle Prüfsummen verwenden SHA-256. Das Protokoll Statik.json enthält die Belegung, Fehler und nicht verfügbaren Ergebnisse je Bereich.","Le impronte usano SHA-256. Statik.json riporta valori, errori e risultati non disponibili per settore."),SLATE);
    if !r.exports.is_empty() {
        b.sub(l.t("ProCasaClima    XLSX-Eingaben", "ProCasaClima    Dati XLSX"));
        for e in &r.exports {
            b.para(&e.label(l), DARK);
            b.para(&e.message(l), if e.warning() { AMBER } else { SLATE });
            b.para(&e.sha256, SLATE);
        }
        b.para(l.t("Die Zuordnung der Eingaben ist von der Herkunftsprüfung und der fachlichen Beurteilung zu trennen.","La verifica dei dati è distinta dal controllo della provenienza e dalla valutazione tecnica."),SLATE);
    }
    b.finish()
}

fn daylight_page(b: &mut Book, c: &Case, s: &kh::review::daylight::Space, l: Lang) {
    b.page(l.t("Nature   /   Tageslicht", "Nature   /   Luce naturale"));
    b.sub(&format!("{}   /   {}", s.room, s.role.label(l)));
    b.para(
        &format!("{}    ·    {}", s.outcome.label(l), s.method(l)),
        if s.outcome == Outcome::Met {
            PET
        } else {
            AMBER
        },
    );
    let head = [
        l.t("Raumfläche", "Superficie"),
        l.t("Klarglas", "Vetro trasparente"),
        l.t("Außenwand", "Parete esterna"),
        l.t("Glas je Raum", "Vetro per locale"),
        l.t("Glas je Wand", "Vetro per parete"),
    ];
    let w = [100., 106., 111., 100., 100.];
    b.row(&head, &w, true);
    let fmt = |v: Option<f64>, u: &str| {
        v.map(|n| format!("{} {u}", l.num(n, 2)))
            .unwrap_or_else(|| "–".into())
    };
    b.row(
        &[
            &fmt(Some(s.net_m2), "m²"),
            &fmt(s.glass_m2, "m²"),
            &fmt(s.wall_m2, "m²"),
            &fmt(s.over_floor, "%"),
            &fmt(s.over_wall, "%"),
        ],
        &w,
        false,
    );
    for q in &s.dormers {
        b.para(
            &format!(
                "{} · KH-28-{} · DoP   {}   /   {}",
                q.id,
                s.floor,
                fmt(q.applied_m2, "m²"),
                q.source()
            ),
            DARK,
        );
    }
    for code in &s.notes {
        b.para(kh::review::daylight::message(code, l), AMBER);
    }
    let Some(g) = &s.grid else {
        b.para(l.t("Für diesen Raum liegt kein berechnetes Raster vor. Bei Bedarf die Tageslichtberechnung im Raum aktivieren.","Griglia non disponibile. Se necessario, attivare il calcolo della luce nel locale."),SLATE);
        return;
    };
    let m = &g.map;
    let (width, height) = (g.span_m[0] as f32, g.span_m[1] as f32);
    let scale = (292. / height).min(334. / width);
    let dx = scale * width / m.cols as f32;
    let dy = scale * height / m.rows as f32;
    let start = X + (344. - scale * width) / 2.;
    b.y += 14.;
    b.space(303.);
    let top = b.y + (296. - scale * height) / 2.;
    let bottom = top + scale * height;
    let color = |n: f64| {
        if n >= 5. {
            DARK
        } else if n >= 2. {
            PET
        } else if n >= 1. {
            "0.643 0.870 0.894"
        } else {
            "1 0.902 0.792"
        }
    };
    let project = |pt: Pt| {
        (
            start + scale * (pt.x - g.origin_m[0]) as f32,
            bottom - scale * (pt.y - g.origin_m[1]) as f32,
        )
    };
    let zone = c.model.zones.iter().enumerate().find(|(_, z)| z.id == s.id);
    let path = |b: &mut Book, z: &Zone| {
        for (i, &pt) in z.outline().iter().enumerate() {
            let (x, y) = project(pt);
            writeln!(
                b.content,
                "{x:.3} {:.3} {}",
                H - y,
                if i == 0 { "m" } else { "l" }
            )
            .unwrap();
        }
        b.content.push_str("h\n");
    };
    b.content.push_str("q\n");
    if let Some((_, z)) = zone {
        path(b, z);
        b.content.push_str("W n\n");
    }
    for (i, sample) in m.values.iter().enumerate() {
        let Some(v) = sample else { continue };
        let x = start + (i % m.cols) as f32 * dx;
        let y = bottom - (i / m.cols + 1) as f32 * dy;
        b.rect(
            x + 0.35,
            y + 0.35,
            (dx - 0.7).max(0.1),
            (dy - 0.7).max(0.1),
            color(*v),
        );
        if dx >= 19. && dy >= 13. {
            let value = l.num(*v, 1);
            let pt = 7.5;
            let w = b.fonts[0].measure(&value, pt);
            if w <= dx - 1. {
                b.text(
                    x + (dx - w) / 2.,
                    y + dy / 2. + 2.5,
                    &value,
                    pt,
                    0,
                    if *v < 2. { DARK } else { "1 1 1" },
                    dx,
                );
            }
        }
    }
    b.content.push_str("Q\n");
    if let Some((i, z)) = zone {
        b.content.push_str("q 1.1 w 0.067 0.125 0.2 RG\n");
        path(b, z);
        b.content.push_str("S\n3 w 0 0.706 0.8 RG\n");
        for (f, o) in c.model.openings() {
            if f.from != i || !f.outside() || !o.window() {
                continue;
            }
            let (x1, y1) = project(o.a);
            let (x2, y2) = project(o.b);
            writeln!(
                b.content,
                "{x1:.3} {:.3} m {x2:.3} {:.3} l S",
                H - y1,
                H - y2
            )
            .unwrap();
        }
        b.content.push_str("Q\n");
    }
    let right = X + 360.;
    b.text(right, b.y + 18., "FLD  /  %", 10., 1, DARK, 152.);
    for (i, (x, label)) in [
        (0., "< 1 %"),
        (1., "1 – < 2 %"),
        (2., "2 – < 5 %"),
        (5., "≥ 5 %"),
        (-1., l.t("Fenster", "Finestra")),
    ]
    .into_iter()
    .enumerate()
    {
        let y = b.y + 29. + i as f32 * 20.;
        if x < 0. {
            b.rect(right, y + 5., 15., 3., "0 0.706 0.8");
        } else {
            b.rect(right, y, 15., 13., color(x));
        }
        b.text(right + 23., y + 10., label, 9., 0, DARK, 130.);
    }
    for (i, (name, v)) in [("FLDm", g.mean), ("Min.", g.low), ("Max.", g.high)]
        .into_iter()
        .enumerate()
    {
        let y = b.y + 158. + i as f32 * 20.;
        b.text(right, y, name, 9.5, 1, SLATE, 56.);
        b.text(right + 58., y, &fmt(Some(v), "%"), 9.5, 1, DARK, 86.);
    }
    b.y += 304.;
    b.sub(l.t("Rechenansatz und Grenzen", "Metodo e limiti"));
    b.para(
        &format!(
            "{}   ·   {} × {}   ·   {} {}   ·   {} {}   ·   h = {} m",
            l.t("Raster", "Griglia"),
            m.cols,
            m.rows,
            g.points,
            l.t("Punkte", "punti"),
            g.rays,
            l.t("Strahlen je Punkt", "raggi per punto"),
            l.num(g.workplane_m, 2)
        ),
        DARK,
    );
    b.para(
        &format!(
            "{}    {} / {} / {} %   ·   {} {} %   ·   {} {}",
            l.t(
                "Reflexion Boden / Wand / Decke",
                "Riflessione pavimento / parete / soffitto"
            ),
            l.num(100. * g.reflectance[0], 1),
            l.num(100. * g.reflectance[1], 1),
            l.num(100. * g.reflectance[2], 1),
            l.t("Verschattung", "Ombreggiamento"),
            l.num(100. * g.shade, 1),
            g.bounces,
            l.t("Reflexionen", "riflessioni")
        ),
        SLATE,
    );
    b.para(l.t("CIE-Himmel bedeckt, ohne Sonne, Bodenreflexion 20 %. Flächen und Fenster aus dem Modell. Darstellung in Modellrichtung. Das Raster enthält Werte an den innen liegenden Zellmitten.","Cielo coperto CIE, senza sole, riflessione del terreno 20 %. Superfici e finestre del modello. Orientamento del modello. Valori nei centri delle celle interni al locale."),SLATE);
    b.para(l.t("Vorprüfung nach Nature 6.1. Die äußere Umgebung, bauliche Verschattungen und die Oberflächen sind vor Nutzung als Nachweis fachlich zu kontrollieren.","Verifica preliminare Nature 6.1. Controllare l’intorno, le schermature e le finiture prima di utilizzare il calcolo come documentazione."),AMBER);
}
