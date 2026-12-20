use super::*;
use crate::{
    expertise::{File as Dossier, stamp},
    klimahaus::static137::review::moisture::saturation,
};
use std::path::Path;
fn tr(s: &str, l: Lang) -> &str {
    s.split_once(" / ").map_or(s, |x| l.pair(x))
}
fn chart(b: &mut Book, lines: &[(&str, Vec<(f64, f64)>)], left: &str, right: &str, unit: &str) {
    b.space(166.);
    let y = b.y + 11.;
    let x = X + 44.;
    let w = R - x - 3.;
    let max = lines
        .iter()
        .flat_map(|(_, v)| v)
        .map(|p| p.1)
        .fold(1., f64::max)
        * 1.03;
    for i in 0..=4 {
        let h = i as f32 * 30.;
        b.rect(x, y + 120. - h, w, 0.5, GREY);
        b.right(
            x - 6.,
            y + 123. - h,
            &format!("{:.1}", max * i as f64 / 4.),
            8.,
            0,
            SLATE,
            40.,
        );
    }
    for (col, line) in lines {
        let last = line.last().map_or(1., |p| p.0).max(1e-10);
        for (i, (a, v)) in line.iter().enumerate() {
            let px = x + w * (a / last) as f32;
            let py = y + 120. - 120. * (v / max) as f32;
            if i == 0 {
                writeln!(b.content, "{col} RG 1.4 w {px:.3} {:.3} m", H - py).unwrap()
            } else {
                writeln!(b.content, "{px:.3} {:.3} l", H - py).unwrap()
            }
        }
        if !line.is_empty() {
            b.content.push_str("S\n");
            if line.len() < 24 {
                for (a, v) in line {
                    b.rect(
                        x + w * (a / last) as f32 - 1.6,
                        y + 120. - 120. * (v / max) as f32 - 1.6,
                        3.2,
                        3.2,
                        col,
                    );
                }
            }
        }
    }
    b.text(x, y + 137., left, 9., 0, SLATE, 150.);
    b.text(x + 165., y + 137., unit, 9., 1, PET, 160.);
    b.right(R, y + 137., right, 9., 0, SLATE, 150.);
    b.y += 162.;
}
pub fn report(f: &Dossier, l: Lang) -> Result<Vec<u8>> {
    let a = &f.assembly;
    let (s, m, id) = f.critical()?;
    let t = |de, it| l.t(de, it);
    let mut b = Book::new(
        l,
        format!(
            "{}   /   {}   /   {}   /   {}",
            t("ENTWURF", "BOZZA"),
            f.date,
            f.revision,
            &stamp(f)[..12]
        ),
    )?;
    b.page(t(
        "Bauphysikalisches Gutachten",
        "Perizia di fisica tecnica edile",
    ));
    b.sub(tr(&f.title, l));
    b.para(&f.site, PET);
    b.row(
        &[
            t("Auftraggeber", "Committente"),
            &f.client,
            t("Verfasser", "Redazione"),
            &f.author,
        ],
        &[100., 155., 85., 177.],
        false,
    );
    b.sub(t(
        "Bauteil von außen nach innen",
        "Elemento dall’esterno verso l’interno",
    ));
    b.para(
        &format!(
            "{} · {}",
            tr(&a.cover, l),
            if a.ventilated {
                t(
                    "Hinterlüftung als Randbedingung",
                    "Ventilazione come condizione al contorno",
                )
            } else {
                t("Ohne Hinterlüftung", "Senza ventilazione")
            }
        ),
        SLATE,
    );
    let mut x = X;
    let width = R - X;
    let sum = a.layers.iter().map(|p| p.mm.max(1.) as f32).sum::<f32>();
    for (i, p) in a.layers.iter().enumerate() {
        let w = 4. + (width - 4. * a.layers.len() as f32) * p.mm.max(1.) as f32 / sum;
        b.rect(
            x,
            b.y,
            w - 0.6,
            41.,
            if p.sd.is_some() {
                PET
            } else {
                [GREY, "0.84 0.72 0.56", PALE][i % 3]
            },
        );
        if p.rib.is_some() {
            b.rect(x, b.y, w - 0.6, 41. * a.fraction() as f32, "0.65 0.46 0.30")
        }
        if w > 18. {
            b.text(
                x + w / 2. - 5.,
                b.y + 26.,
                &(i + 1).to_string(),
                10.,
                1,
                DARK,
                17.,
            )
        }
        x += w;
    }
    b.y += 50.;
    let cols = [25., 181., 52., 64., 62., 65., 68.];
    b.row(
        &[
            "#",
            t("Schicht", "Strato"),
            "mm",
            "λ W/mK",
            "μ",
            "sd m",
            "kg/m³",
        ],
        &cols,
        true,
    );
    for (i, p) in a.layers.iter().enumerate() {
        let mat = &p.mat;
        let sd = s
            .nodes
            .iter()
            .filter(|n| n.layer == i + 1)
            .last()
            .unwrap()
            .sd
            - s.nodes.iter().filter(|n| n.layer == i).last().unwrap().sd;
        let v = |n: f64| {
            if p.sd.is_some() {
                "–".to_owned()
            } else {
                format!("{n:.3}")
            }
        };
        b.row(
            &[
                &(i + 1).to_string(),
                mat.title(l),
                &v(p.mm),
                &v(mat.lambda),
                &v(mat.mu),
                &format!("{sd:.3}"),
                &v(mat.density),
            ],
            &cols,
            false,
        );
        if let Some(q) = &p.rib {
            b.row(
                &[
                    "+",
                    q.title(l),
                    &v(p.mm),
                    &v(q.lambda),
                    &v(q.mu),
                    &v(p.vapor(true, 50.)),
                    &v(q.density),
                ],
                &cols,
                false,
            )
        }
    }
    b.sub(t("Wärmedurchgang", "Trasmittanza termica"));
    b.para(
        &format!(
            "U ≈ {:.3} W/(m²K)   ·   Rse {:.4}   ·   Rsi {:.4} m²K/W",
            a.u(),
            a.rse,
            a.rsi
        ),
        PET,
    );
    if a.fraction() > 0. {
        b.para(
            &format!(
                "{} {:.0} / {:.0} mm  ·  {:.1} %",
                t(
                    "Flächengewichtete Pfade, Breite / Achsabstand",
                    "Percorsi ponderati per area, larghezza / interasse"
                ),
                a.width,
                a.pitch,
                a.fraction() * 100.
            ),
            DARK,
        )
    }
    b.sub(t("Materialgrundlage", "Fonti dei materiali"));
    for p in &a.layers {
        for q in std::iter::once(&p.mat).chain(&p.rib) {
            b.para(
                &format!(
                    "{} · {}{} ",
                    q.title(l),
                    tr(&q.source, l),
                    if p.sd.is_some() {
                        String::new()
                    } else {
                        format!(" · c {:.1} J/(kg K)", q.capacity)
                    }
                ),
                SLATE,
            )
        }
    }
    b.page(t("Glaserdiagramm", "Diagramma di Glaser"));
    let c = m.boundary;
    b.sub(if id.is_empty() {
        t("Bemessungsmonat", "Mese di calcolo")
    } else {
        t(
            "Kritischster Monatsfall im Gefach",
            "Mese più critico tra i travetti",
        )
    });
    b.para(
        &format!(
            "{}  ·  {:02}    {} {:.2} °C / {:.1} %    {} {:.2} °C / {:.1} %",
            id.rsplit_once(" · ")
                .map_or_else(String::new, |(name, date)| format!(
                    "{} · {}",
                    tr(name, l),
                    date
                )),
            m.month,
            t("Außen", "Esterno"),
            c.te,
            c.rh_e,
            t("Innen", "Interno"),
            c.ti,
            c.rh_i
        ),
        DARK,
    );
    b.para(t("Petrol zeigt den Dampfdruck, Braun den Sättigungsdruck in Pa. Die x-Achse folgt der diffusionsäquivalenten Luftschichtdicke.","In petrolio la pressione di vapore, in marrone quella di saturazione in Pa. Ascissa in spessore equivalente d’aria."),SLATE);
    chart(
        &mut b,
        &[
            (
                AMBER,
                s.nodes
                    .iter()
                    .zip(&m.temperature)
                    .map(|(n, v)| (n.sd, saturation(*v)))
                    .collect(),
            ),
            (
                PET,
                s.nodes
                    .iter()
                    .zip(&m.pressure)
                    .map(|(n, v)| (n.sd, *v))
                    .collect(),
            ),
        ],
        t("Außen", "Esterno"),
        t("Innen", "Interno"),
        "sd [m]",
    );
    let cols = [200., 75., 72., 80., 90.];
    b.row(
        &[t("Ebene", "Piano"), "sd m", "°C", "p Pa", "psat Pa"],
        &cols,
        true,
    );
    for (i, n) in s.nodes.iter().enumerate() {
        if s.nodes.get(i + 1).is_some_and(|q| q.layer == n.layer) {
            continue;
        }
        b.row(
            &[
                &s.plane(i, l),
                &format!("{:.3}", n.sd),
                &format!("{:.2}", m.temperature[i]),
                &format!("{:.1}", m.pressure[i]),
                &format!("{:.1}", saturation(m.temperature[i])),
            ],
            &cols,
            false,
        )
    }
    b.sub(t("Einordnung", "Interpretazione"));
    b.para(
        &format!(
            "{} {:.3} g/m² · {} {:.1} Pa",
            t(
                "Tauwasser bei trockenem Start",
                "Condensa da stato asciutto"
            ),
            m.total,
            t("Kleinste Druckreserve", "Margine minimo"),
            m.temperature
                .iter()
                .zip(&m.pressure)
                .map(|(v, p)| saturation(*v) - p)
                .fold(f64::INFINITY, f64::min)
        ),
        PET,
    );
    b.para(
        if m.total > 1e-8 || m.outside_surface || m.inside_surface {
            t(
                "Kondensation prüfen. Austrocknung und Oberflächen separat bewerten.",
                "Verificare la condensazione. Valutare separatamente asciugatura e superfici.",
            )
        } else {
            t(
                "Im dargestellten Fall ergibt sich rechnerisch kein Tauwasser.",
                "Nel caso rappresentato non risulta formazione di condensa.",
            )
        },
        DARK,
    );
    b.para(t("Stationärer Einzelmonat ohne Feuchteübertrag. Kein Jahresnachweis. Bei Zeitreihen Auswahl nach größter Tauwassermenge und kleinster Druckreserve. Randmonate können unvollständig sein.","Mese stazionario senza riporto di umidità. Non costituisce verifica annuale. Selezione per massima condensa e minimo margine di pressione. I mesi estremi possono essere parziali."),SLATE);
    if a.variable() {
        b.para(
            t(
                "Variables sd iterativ angenähert.",
                "sd variabile stimato iterativamente.",
            ),
            AMBER,
        )
    }
    if f.current() {
        b.page(t(
            "Instationäre Feuchteberechnung",
            "Simulazione igrotermica dinamica",
        ));
        let first = a.layers.iter().find(|p| p.sd.is_none()).unwrap();
        b.sub(first.mat.title(l));
        b.para(&format!("{} 20 °C / {:.1} % · {} · {} 1 h",t("Start","Inizio"),a.initial_rh,t("Feuchtegehalt in Masseprozent, Mittel über die erste massive Schicht im Hauptpfad","Umidità in massa, media del primo strato solido nel percorso principale"),t("Ausgabe","Uscita")),SLATE);
        let cols = [160., 68., 71., 74., 71., 73.];
        b.row(
            &[
                t("Szenario", "Scenario"),
                t("Mittel", "Media"),
                "Max %",
                "30 d %",
                t("Ende", "Fine"),
                ">95 % h",
            ],
            &cols,
            true,
        );
        for r in &f.runs {
            b.row(
                &[
                    tr(&r.name, l),
                    &format!("{:.3}", r.mean),
                    &format!("{:.3}", r.peak),
                    &r.rolling.map_or("–".into(), |x| format!("{x:.3}")),
                    &format!("{:.3}", r.last),
                    &r.h95.map_or("–".into(), |x| x.to_string()),
                ],
                &cols,
                false,
            )
        }
        let r = f
            .runs
            .iter()
            .max_by(|a, b| a.peak.total_cmp(&b.peak))
            .unwrap();
        b.sub(&format!(
            "{} · {}",
            t("Monatsspitzen", "Massimi mensili"),
            tr(&r.name, l)
        ));
        chart(
            &mut b,
            &[(
                PET,
                r.maxima
                    .iter()
                    .enumerate()
                    .map(|(i, x)| (i as f64, *x))
                    .collect(),
            )],
            &r.climates.first().context("CSV")?.0,
            &r.climates.last().unwrap().0,
            "M %",
        );
        b.para(&format!("{} {:.3} % · {} · {}",t("Höchster Schichtmittelwert","Massima media di strato"),r.peak,r.when,t("30 d bezeichnet das höchste gleitende Mittel über 720 Stunden. Stunden über 95 % r. F. beziehen sich auf die innere Grenzfläche dieser Schicht im Gefach.","30 d indica la massima media mobile su 720 ore. Le ore oltre il 95 % UR riguardano la superficie interna dello strato tra i travetti.")),DARK);
        b.sub(t(
            "Randbedingungen und Bilanz",
            "Condizioni al contorno e bilancio",
        ));
        for (r, q) in f.runs.iter().zip(&f.scenarios) {
            if let Some(h) = q.equivalent_h {
                b.para(
                    &format!(
                        "{} · {} · h = {:.2} W/(m² K)",
                        tr(&r.name, l),
                        t(
                            "Äquivalente Temperatur am Stundenende",
                            "Temperatura equivalente a fine ora"
                        ),
                        h
                    ),
                    SLATE,
                );
            }
            if q.sdirk2 {
                b.para(&format!("{} · SDIRK2 · max. 30 min", tr(&r.name, l)), SLATE);
            }
            if let Some(c) = &r.control {
                b.para(
                    &format!(
                        "{} · {} {} · Δt {:.4}–{:.1} s · {} 0,04 K",
                        tr(&r.name, l),
                        c.steps,
                        t("adaptive Schritte", "passi adattivi"),
                        c.min_s,
                        c.max_s,
                        t("lokale Toleranz", "tolleranza locale")
                    ),
                    SLATE,
                );
            }

            b.para(&format!("{} · {} h · {} {} · {:.3}°, {:.3}° · {} {:.1}° / {:.1}° · α {:.2} · ε {:.2} · {} {:.2}\n",tr(&q.name,l),q.hours,r.cells,t("Zellen","celle"),q.lat,q.lon,t("Neigung / Azimut","Pendenza / azimut"),q.tilt,q.azimuth,q.absorption,q.emissivity,t("Regenanteil","Quota pioggia"),q.rain),DARK);
            b.para(
                &format!(
                    "{} / {} · Δm {:.2e} kg · ΔQ {:.2e} J",
                    Path::new(&q.weather)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                    Path::new(&q.inside)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                    r.mass_error_kg,
                    r.heat_error_j
                ),
                SLATE,
            );
        }
    }
    if f.current() && f.runs.iter().any(|r| r.refinement.is_some()) {
        for group in f.runs.chunks(2) {
            b.page(t("Gitter und Zeitschritt", "Griglia e passo temporale"));
            b.para(t("L0–L3 verfeinern beide Seiten der Materialgrenzen von höchstens 1 auf 0,125 mm. Zahlen ohne L bezeichnen Zellen der Außenschicht. Feste Messbreiten erfassen Viertel, Hälfte und ganze Schicht.","L0–L3 raffinano entrambi i lati delle interfacce da massimo 1 a 0,125 mm. Senza L si contano le celle dello strato esterno. Spessori fissi di un quarto, metà e strato intero."),SLATE);
            b.para(t("Grenzen der stündlichen Differenzen je Paar für die letzten zwei Vergleiche je Folge. Wasser 0,5 Prozentpunkte, relative Feuchte 1 Prozentpunkt, Temperatur 0,2 K. Dauer über 80 und 95 % jeweils höchstens 24 h Differenz. Zeittest auf Stufe zwei.","Limiti degli scarti orari per le ultime due coppie di ogni serie. Acqua 0,5 punti percentuali, umidità relativa 1 punto, temperatura 0,2 K. Differenza di durata oltre 80 e 95 % entro 24 h ciascuna. Prova temporale sul secondo livello."),SLATE);
            for r in group {
                b.sub(tr(&r.name, l));
                let Some(q) = &r.refinement else {
                    b.para(t("Nicht geprüft", "Non verificato"), AMBER);
                    continue;
                };
                b.para(
                    &format!(
                        "{} · y {:.1}–{:.1} mm",
                        q.summary(l),
                        q.field_mm[0],
                        q.field_mm[1]
                    ),
                    if q.stable() { PET } else { AMBER },
                );
                b.para(&q.details(l), DARK);
                if q.hours < r.hours {
                    b.para(
                        t(
                            "Teilzeitraum ab Start. Keine Konvergenzaussage für die gesamte Reihe.",
                            "Periodo parziale dall’inizio. Nessuna verifica per la serie completa.",
                        ),
                        AMBER,
                    )
                }
                let w = [120., 85., 84., 81., 72., 75.];
                b.row(
                    &[
                        t("Vergleich", "Confronto"),
                        t("Fest [pp]", "Fissi [pp]"),
                        t("Rand [pp]", "Bordo [pp]"),
                        "RH [pp]",
                        "T [K]",
                        "Δh",
                    ],
                    &w,
                    true,
                );
                let space = if q.bilateral {
                    ["L0 → L1", "L1 → L2", "L2 → L3"]
                } else {
                    ["4 → 8", "8 → 16", "16 → 32"]
                };
                let time = if q.sdirk2 {
                    ["30 → 15 min", "15 → 5 min"]
                } else {
                    ["60 → 30 min", "30 → 15 min"]
                };
                for (pair, name) in q
                    .grid
                    .iter()
                    .chain(&q.time)
                    .zip(space.into_iter().chain(time))
                {
                    let [a, e, rh, temp] = pair.deviations();
                    b.row(
                        &[
                            name,
                            &format!("{a:.3}"),
                            &format!("{e:.3}"),
                            &format!("{rh:.3}"),
                            &format!("{temp:.3}"),
                            &pair.duration().to_string(),
                        ],
                        &w,
                        false,
                    );
                }
            }
        }
    }
    b.page(t("Bewertung und Prüfvermerk", "Valutazione e riesame"));
    b.sub(t("Bauphysikalische Bewertung", "Valutazione igrotermica"));
    if f.current() {
        let r = f.runs.iter().max_by_key(|r| r.h95).unwrap();
        if let Some(n) = r.h95 {
            b.para(
                &format!(
                    "{} · {} {n} h. {}",
                    tr(&r.name, l),
                    t(
                        "Längste Exposition über 95 % r. F.",
                        "Esposizione più lunga oltre il 95 % UR per un totale di"
                    ),
                    t(
                        "Lokale Spitzen, Dauer und Materialgrenzen gesondert beurteilen.",
                        "Valutare separatamente picchi locali, durata e limiti del materiale."
                    )
                ),
                DARK,
            )
        }
        b.para(t("Die Auswertung gilt für das angegebene Gitter. Lokale Spitzen sind gitterabhängig. Die numerische Prüfung ersetzt keine Schimmel- oder Schadensprognose. Luftströmung und Leckagen sind nicht explizit modelliert.","Risultati riferiti alla griglia indicata. I picchi locali dipendono dalla discretizzazione. La verifica numerica non sostituisce una previsione di muffa o danni. Flussi d’aria e infiltrazioni non modellati esplicitamente."),AMBER);
    } else {
        b.para(t("Nur stationäre Vorprüfung. Keine aktuelle dynamische Rechnung.","Solo valutazione preliminare stazionaria. Manca una simulazione dinamica aggiornata."),AMBER)
    }
    b.sub(t(
        "Projektbezogene Beurteilung",
        "Considerazioni sul progetto",
    ));
    for line in f.comments[usize::from(l == Lang::It)].lines() {
        b.para(line, DARK)
    }
    b.sub(t("Freigabe", "Approvazione"));
    b.para(t("Entwurf zur fachlichen Prüfung. Annahmen und Produktdaten am konkreten Bauteil bestätigen. Keine Ausführungsfreigabe.","Bozza per il riesame tecnico. Confermare ipotesi e dati di prodotto sull’elemento specifico. Nessuna autorizzazione all’esecuzione."),SLATE);
    b.space(75.);
    b.y += 42.;
    b.rect(X, b.y, 205., 0.6, GREY);
    b.rect(X + 260., b.y, 255., 0.6, GREY);
    b.y += 4.;
    b.para(t("Ort und Datum                                                        Prüfung und Unterschrift","Luogo e data                                                          Verifica e firma"),SLATE);
    b.finish()
}
