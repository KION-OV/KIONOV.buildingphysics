//! A4 report for preliminary stationary junction checks. The embedded
//! colour image and the interactive view use exactly the same raster.
use super::*;
use crate::{
    engine::fem::Side,
    klimahaus::static137::review::joint::numerical::{
        self,
        map::{self, Map},
        output::{Entry, Report},
    },
};
use std::collections::BTreeSet;

pub(crate) struct Pages;
impl Pages {
    pub fn render(title: &str, l: Lang, r: &Report<'_>) -> Result<Vec<u8>> {
        let mut b = Book::new(l, title.into())?;
        let heading = l.t(
            "Wärmebrücken · 2D-Vorprüfung",
            "Ponti termici · Verifica preliminare 2D",
        );
        b.page(heading);
        let c = &r.coverage;
        let widths = [108., 103., 108., 97., 101.];
        b.row(
            &[
                l.t("Positionen", "Posizioni"),
                l.t("Berechnet", "Calcolate"),
                l.t("Konvergent", "Convergenti"),
                l.t("Unter A.11", "Sotto A.11"),
                l.t("Offen", "Aperte"),
            ],
            &widths,
            true,
        );
        b.row(
            &[
                &c.positions.to_string(),
                &c.calculated.to_string(),
                &c.converged.to_string(),
                &format!("{} / {}", c.below_a11, c.a11_compared),
                &r.positions
                    .iter()
                    .filter(|p| p.reason.is_some())
                    .count()
                    .to_string(),
            ],
            &widths,
            false,
        );
        b.y += 10.;
        let threshold = if l == Lang::De {
            format!(
                "Bewertbare Positionen nach 4.1 oder 5.6   {} von {}. Davon unterschreiten {} den Grenzwert. Der Vergleich mit A.11 in der Tabelle betrifft nur die Temperatur für einen möglichen Bilanzabzug.",
                c.compared, c.converged, c.below_minimum
            )
        } else {
            format!(
                "Posizioni valutabili secondo 4.1 o 5.6   {} su {}. Di queste, {} risultano sotto il limite. Il confronto con A.11 in tabella riguarda solo la temperatura per una possibile esclusione dal bilancio.",
                c.compared, c.converged, c.below_minimum
            )
        };
        b.para(&threshold, SLATE);
        if !c.benchmark_passed {
            b.para(
                l.t(
                    "Prüfreferenzfälle nicht bestanden. Ergebnisse gesperrt.",
                    "Casi di riferimento non superati. Risultati bloccati.",
                ),
                AMBER,
            );
        }
        b.para(l.t("Die Modellannahmen und die Ausführung gesondert prüfen. Die Bilanz verwendet weiterhin die Eingaben und Belege nach A.11.",
            "Verificare le ipotesi e l’esecuzione. Il bilancio mantiene i dati e i documenti secondo A.11."),AMBER);
        b.para(l.t("Innen 20 °C, außen das kälteste Monatsmittel. Wärmeverluste nach Außenmaßen. Für Wärmeverluste sind die Schnittgrenzen adiabatisch. FEM.csv enthält je Position die Beurteilung, FEM.json die vollständigen Rechenmodelle.",
            "Interno a 20 °C ed esterno alla media del mese più freddo. Dispersioni su misure esterne. Per le dispersioni i piani di taglio sono adiabatici. FEM.csv riporta gli esiti per posizione, FEM.json i modelli di calcolo."),SLATE);
        b.sub(l.t("Berechnete Schnitte", "Sezioni calcolate"));
        let head = [
            "ID",
            l.t("Detail", "Dettaglio"),
            "θsi °C",
            "fRsi",
            "ψe W/(mK)",
            l.t("Netz", "Griglia"),
        ];
        let cols = [63., 176., 61., 57., 86., 74.];
        b.row(&head, &cols, true);
        for e in &r.sections {
            let ids = details(e, r);
            let x = &e.results;
            let surface = x.temperature.fine.surface;
            let state =
                if x.converged && e.positions.iter().all(|&i| r.positions[i].reason.is_none()) {
                    "OK"
                } else {
                    l.t("Prüfen", "Verificare")
                };
            b.wrapped_row(
                &head,
                &cols,
                &[
                    &e.id,
                    &ids,
                    &l.num(surface.c, 3),
                    &l.num(surface.factor, 5),
                    &l.num(x.psi_external_w_mk, 5),
                    state,
                ],
                0.,
            );
        }
        let mut reasons = BTreeMap::new();
        for p in &r.positions {
            if let Some(message) = &p.reason {
                *reasons.entry(message.as_str()).or_insert(0usize) += 1;
            }
        }
        if !reasons.is_empty() {
            b.sub(l.t("Offene Positionen", "Posizioni aperte"));
            for (note, count) in reasons {
                b.para(&format!("{count} ×   {note}"), SLATE);
            }
        }
        b.para(l.t("Grundlagen · Anlage 8 §§ 4.2 und 5.6, A.11 · UNI EN ISO 10211 · Nationale Festlegungen und Konstruktion fachlich prüfen.",
            "Riferimenti · Allegato 8 §§ 4.2 e 5.6, A.11 · UNI EN ISO 10211 · Verificare le scelte nazionali e la costruzione."),DARK);
        let mut materials = Materials::default();
        for e in &r.sections {
            sheet(&mut b, e, r, &mut materials)?;
        }
        earth(&mut b, r);
        materials.appendix(&mut b);
        b.finish()
    }
}
fn earth(b: &mut Book, r: &Report<'_>) {
    let l = b.l;
    let mut groups = BTreeMap::<String, Vec<&Entry>>::new();
    for e in &r.sections {
        if let Some(q) = &e.model.soil {
            groups.entry(q.joint.assembly.clone()).or_default().push(e);
        }
    }
    for (product, entries) in groups {
        let Some(q) = entries[0].model.soil.as_ref() else {
            continue;
        };
        let j = &q.joint;
        let t = &q.climate;
        b.page(&format!(
            "F2   /   {}   /   {product}",
            l.t("Bodenplatte und Erdreich", "Platea e terreno")
        ));
        b.para(
            &format!(
                "{} · {}",
                if j.spec.assumed {
                    l.t("Annahme", "Ipotesi")
                } else {
                    l.t("Quelle", "Fonte")
                },
                j.spec.source
            ),
            if j.spec.assumed { AMBER } else { SLATE },
        );
        b.para(l.t("Vorprüfung am Sockel und an der Schwelle. Die wirksame Bodenfläche, der Umfang und Hg stammen aus der detaillierten Erdreichrechnung. Der lineare Wärmeverlust bleibt in der Bilanz unverändert.",
        "Verifica preliminare dello zoccolo e della soglia. Area, perimetro e Hg derivano dal calcolo analitico del terreno. Il flusso lineico nel bilancio rimane invariato."),DARK);
        b.sub(l.t("Gründungsplatte", "Platea"));
        let head = [
            l.t("Zeile", "Riga"),
            "A m²",
            "P m",
            "B′ m",
            "Hg W/K",
            "Hg / A W/(m²K)",
        ];
        let cols = [52., 85., 81., 80., 92., 127.];
        b.row(&head, &cols, true);
        b.wrapped_row(
            &head,
            &cols,
            &[
                &j.spec.row.to_string(),
                &l.num(q.area_m2, 4),
                &l.num(q.perimeter_m, 4),
                &l.num(q.characteristic_m, 4),
                &l.num(q.hg_w_k, 5),
                &l.num(q.hg_w_k / q.area_m2, 6),
            ],
            0.,
        );
        b.para(
            &format!(
                "{} {} mm   /   λ {} W/(mK)   /   {} {} mm",
                l.t("Bodenplatte", "Platea"),
                l.num(q.slab_m * 1000., 1),
                l.num(j.lambda.unwrap_or_default(), 3),
                l.t(
                    "Gelände unter Fertigfußboden",
                    "Terreno sotto pavimento finito"
                ),
                l.num(j.spec.drop_mm, 1)
            ),
            SLATE,
        );
        if let Some(v) = j.rim {
            b.para(
                &format!(
                    "{}   Rn {} m²K/W   /   dn {} mm   /   D {} mm   /   λ {} W/(mK)",
                    l.t("Randdämmung", "Isolamento perimetrale"),
                    l.num(v.resistance, 3),
                    l.num(1000. * v.width_m, 1),
                    l.num(1000. * v.depth_m, 1),
                    l.num(v.lambda(), 4)
                ),
                SLATE,
            );
            if j.spec.continuous {
                b.para(
                    &format!(
                        "{} {} mm. {}",
                        l.t(
                            "Bündig bis Fertigfußboden. Gesamthöhe",
                            "A filo fino al pavimento finito. Altezza totale"
                        ),
                        l.num(1000. * v.depth_m + j.spec.drop_mm, 1),
                        l.t(
                            "D ab Gelände. Auflager und Abdichtung prüfen.",
                            "D dal terreno. Verificare appoggio e impermeabilizzazione."
                        )
                    ),
                    SLATE,
                );
            }
        } else {
            b.para(
                l.t(
                    "Ohne vertikale Randdämmung.",
                    "Senza isolamento perimetrale verticale.",
                ),
                SLATE,
            );
        }
        b.sub(l.t(
            "Klima und Randbedingungen",
            "Clima e condizioni al contorno",
        ));
        let head = [
            l.t("Monat", "Mese"),
            "Te °C",
            l.t("Vormonat °C", "Precedente °C"),
            l.t("Jahr °C", "Anno °C"),
            l.t("Erdreich °C", "Terreno °C"),
            "fi",
        ];
        let cols = [60., 86., 104., 86., 98., 83.];
        b.row(&head, &cols, true);
        b.wrapped_row(
            &head,
            &cols,
            &[
                &t.month.to_string(),
                &l.num(t.outside_c, 4),
                &l.num(t.previous_c, 4),
                &l.num(t.annual_c, 4),
                &l.num(t.ground_c, 4),
                &l.num(t.fi, 6),
            ],
            0.,
        );
        b.para(l.t("Temperaturprüfung im kältesten Monat. Am tiefen Rand gilt der Mittelwert aus Vormonat und Jahr mit Rse = 0,04 m²K/W. Der Wärmestrom an diesem Rand ist nach außen positiv. Bei der Berechnung von L2D ist dieser Rand adiabatisch.",
            "Verifica nel mese più freddo. Al bordo inferiore si usa la media tra mese precedente e anno con Rse = 0,04 m²K/W. Flusso positivo verso l’esterno. Il bordo è adiabatico per il calcolo di L2D."),DARK);
        b.para(
            &format!(
                "{}   x = {} … {} m   /   y = {} m",
                l.t("Schnittgrenzen", "Piani di taglio"),
                l.num(q.left_m, 3),
                l.num(q.right_m, 3),
                l.num(q.bottom_m, 3)
            ),
            SLATE,
        );
        b.sub(l.t(
            "Vergleich der beiden Lastfälle",
            "Confronto delle due condizioni",
        ));
        let head = [
            "ID",
            "θsi °C",
            l.t("Φ Boden W/m", "Φ terreno W/m"),
            "L2D W/(mK)",
            "ψe W/(mK)",
        ];
        let cols = [87., 89., 120., 109., 112.];
        b.row(&head, &cols, true);
        for e in &entries {
            let x = &e.results;
            let surface = x.temperature.fine;
            let soil = surface
                .flux
                .and_then(|v| v.soil_w_m)
                .map(|d| l.num(d, 6))
                .unwrap_or_default();
            let loss = x
                .heat
                .fine
                .flux
                .map(|v| l.num(v.l2d_w_mk, 6))
                .unwrap_or_default();
            b.wrapped_row(
                &head,
                &cols,
                &[
                    &e.id,
                    &l.num(surface.surface.c, 4),
                    &soil,
                    &loss,
                    &l.num(x.psi_external_w_mk, 6),
                ],
                0.,
            );
        }
        b.para(l.t("Das Bodenbezugsmaß beträgt B′/2 im Außenmaß. Die Bezugslänge der aufstehenden Wand reicht bis zum Gelände. Für die Türschwelle gilt die sichtbare Rahmenhöhe. Die konkrete Ausführung und die Eignung des Temperaturansatzes sind fachlich zu prüfen.",
        "Il riferimento del pavimento è B′/2 in misura esterna. La parete arriva alla quota del terreno. Per la soglia si considera il telaio visibile. Verificare in dettaglio la costruzione e le ipotesi sulle temperature."),AMBER);
        if entries.iter().any(|e| {
            e.model
                .soil
                .as_ref()
                .is_some_and(|s| s.joint.spec.selected().is_some())
        }) {
            b.page(&format!(
                "F2   /   {}   /   {product}",
                l.t("Auflager", "Appoggi")
            ));
            b.para(l.t("Im 2D-Modell endet der Fußbodenaufbau an der Innenseite der Wand oder des Schwellenprofils. T reicht von der Oberkante der gewählten Schicht bis zum Fertigfußboden. Breite und Höhe in mm.",
              "Nel modello 2D il pacchetto del pavimento termina sul lato interno del muro o del profilo della soglia. T va dal lato superiore dello strato scelto al pavimento finito. Larghezza e altezza in mm."),DARK);
            let head = [
                "ID",
                "T",
                l.t("Ab", "Da"),
                "mm × mm",
                "λ W/(mK)",
                l.t("Material und Quelle", "Materiale e fonte"),
            ];
            let widths = [67., 68., 38., 91., 66., 187.];
            b.row(&head, &widths, true);
            for e in entries {
                let Some(s) = e.model.soil.as_ref().and_then(|b| b.joint.spec.selected()) else {
                    continue;
                };
                let Some(r) = e.model.loss.regions.iter().find(|r| r.id == "T") else {
                    continue;
                };
                let kind = if e.model.mount.is_some() {
                    l.t("Schwelle", "Soglia")
                } else {
                    l.t("Wand", "Parete")
                };
                b.wrapped_row(
                    &head,
                    &widths,
                    &[
                        &e.id,
                        kind,
                        &format!("B{}", s.layer),
                        &format!(
                            "{} × {}",
                            l.num((r.b[0] - r.a[0]) * 1000., 1),
                            l.num(-r.a[1] * 1000., 1)
                        ),
                        &l.num(s.lambda, 4),
                        &format!(
                            "{}   /   {} · {}",
                            s.caption(l),
                            if s.assumed {
                                l.t("Annahme", "Ipotesi")
                            } else {
                                l.t("Quelle", "Fonte")
                            },
                            s.source
                        ),
                    ],
                    0.,
                );
            }
            b.para(l.t("Die Angaben gelten für die Temperatur- und Wärmeflussrechnung am Anschluss. Tragfähigkeit, Lastverteilung, Abdichtung und Feuchteschutz separat prüfen. Die Jahresbilanz bleibt unverändert.",
               "I dati valgono per temperatura e flusso termico nel nodo. Verificare a parte portata, distribuzione dei carichi, impermeabilizzazione e protezione dall’umidità. Il bilancio annuale resta invariato."),AMBER);
        }
    }
}

fn details(e: &Entry, r: &Report<'_>) -> String {
    e.positions
        .iter()
        .map(|&i| r.positions[i].detail)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ")
}

fn image(b: &mut Book, map: &Map, y: f32) -> Result<()> {
    // Inline image with ASCIIHexDecode keeps the deterministic text-based
    // PDF content stream intact. The enclosing stream already uses Flate.
    writeln!(
        b.content,
        "q 256 0 0 200 {X} {:.2} cm\nBI /W {} /H {} /CS /RGB /BPC 8 /F /AHx ID",
        H - y - 200.,
        map::WIDTH,
        map::HEIGHT
    )?;
    let table = b"0123456789ABCDEF";
    b.content.reserve(map.rgb.len() * 2 + 8);
    for &v in &map.rgb {
        b.content.push(table[usize::from(v >> 4)] as char);
        b.content.push(table[usize::from(v & 15)] as char);
    }
    b.content.push_str(">\nEI\nQ\n");
    for i in 0..128 {
        let [red, green, blue] = map::colour(i as f64 / 127.).map(|q| q as f32 / 255.);
        b.rect(
            X + 2. * i as f32,
            y + 203.,
            2.05,
            5.,
            &format!("{red:.4} {green:.4} {blue:.4}"),
        );
    }
    Ok(())
}
fn sheet(b: &mut Book, e: &Entry, r: &Report<'_>, materials: &mut Materials) -> Result<()> {
    let l = b.l;
    let x = &e.results;
    let m = &e.model;
    let temp = &m.surface;
    let t = x.temperature.fine.surface;
    let flux = x.heat.fine.flux.context("FEM · Φ")?;
    let rsi = temp
        .edges
        .iter()
        .filter(|q| q.side == Side::Inside)
        .max_by(|a, b| a.r.total_cmp(&b.r))
        .context("FEM · Rsi")?
        .r;
    let ids = details(e, r);
    b.page(&format!("{}   /   {}", e.id, ids));
    let y = b.y;
    image(b, &e.map, y)?;
    b.text(
        X,
        y + 222.,
        &format!("{} °C", l.num(temp.outside_c, 2)),
        9.,
        0,
        SLATE,
        76.,
    );
    b.right(
        X + 256.,
        y + 222.,
        &format!("{} °C", l.num(temp.inside_c, 1)),
        9.,
        0,
        SLATE,
        75.,
    );
    b.text(
        X + 83.,
        y + 222.,
        if m.mount.is_some() || m.soil.is_some() {
            l.t("Ausschnitt", "Dettaglio")
        } else {
            l.t("Temperatur", "Temperatura")
        },
        9.,
        1,
        DARK,
        92.,
    );
    let start = X + 275.;
    b.text(
        start,
        y + 15.,
        l.t("Kältester Innenpunkt", "Punto interno più freddo"),
        11.,
        1,
        DARK,
        R - start,
    );
    b.text(
        start,
        y + 40.,
        &format!("{} °C", l.num(t.c, 3)),
        18.,
        1,
        PET,
        132.,
    );
    b.right(
        R,
        y + 39.,
        &format!("fRsi  {}", l.num(t.factor, 5)),
        10.,
        1,
        DARK,
        107.,
    );
    let line = |b: &mut Book, i: usize, label: &str, value: String| {
        let v = y + 62. + i as f32 * 20.;
        b.rect(start, v + 5., R - start, 0.5, GREY);
        b.text(start, v, label, 9., 0, SLATE, 114.);
        b.right(R, v, &value, 9., 1, DARK, 123.);
    };
    line(
        b,
        0,
        "x / y   [m]",
        format!("{} / {}", l.num(t.at[0], 4), l.num(t.at[1], 4)),
    );
    line(
        b,
        1,
        if m.mount.is_some() {
            l.t("Rsi opak / Rse", "Rsi opaco / Rse")
        } else {
            "Rsi / Rse   [m²K/W]"
        },
        format!("{} / 0,04", l.num(rsi, 2)),
    );
    line(b, 2, "Φ   [W/m]", l.num(flux.in_w_m, 6));
    line(b, 3, "L2D   [W/(mK)]", l.num(flux.l2d_w_mk, 6));
    line(b, 4, "Σ U·l   [W/(mK)]", l.num(x.reference_w_mk, 6));
    line(b, 5, "ψe   [W/(mK)]", l.num(x.psi_external_w_mk, 6));
    let uncertain = x
        .samples()
        .filter(|_| e.positions.iter().any(|&i| r.positions[i].reason.is_some()));
    b.text(
        start,
        y + 192.,
        if uncertain.is_some() {
            l.t("Grenzwert prüfen", "Verificare il limite")
        } else if x.converged {
            l.t("Netzvergleich erfüllt", "Confronto griglie soddisfatto")
        } else {
            l.t("Netz verfeinern", "Raffinare la griglia")
        },
        10.,
        1,
        if x.converged && uncertain.is_none() {
            PET
        } else {
            AMBER
        },
        R - start,
    );
    b.text(
        start,
        y + 213.,
        &format!("SHA-256   {}…", &x.model_sha256[..28]),
        8.5,
        0,
        SLATE,
        R - start,
    );
    b.y = y + 236.;
    b.para(&m.note(l), DARK);
    if let Some(pair) = uncertain {
        b.para(&pair.label(l), AMBER);
    }
    if let Some(target) = r.positions[e.positions[0]].a11_minimum {
        let below = r.positions[e.positions[0]].below_a11;
        let text = if below.is_none() {
            l.t("ohne Wertung", "senza valutazione")
        } else if below == Some(true) {
            l.t("Temperatur unterschritten", "temperatura sotto il limite")
        } else {
            l.t("Temperatur erreicht", "temperatura raggiunta")
        };
        b.para(
            &format!("A.11   {} °C   /   {text}", l.num(target, 2)),
            if below != Some(false) { AMBER } else { DARK },
        );
    }
    let list = e
        .positions
        .iter()
        .map(|&ix| r.positions[ix].id)
        .collect::<Vec<_>>()
        .join(", ");
    b.para(&format!("{ids}   /   {list}"), SLATE);
    if x.homogenised {
        b.para(l.t("Parallele Materialien sind flächengewichtet. Stege und örtliche Temperaturminima gesondert prüfen.",
            "Materiali paralleli mediati per area. Verificare i montanti e i minimi locali."),AMBER);
    }
    b.sub(l.t(
        "Netzvergleich · stationäre Dreieckselemente",
        "Confronto griglie · elementi triangolari stazionari",
    ));
    let head = [
        l.t("Fall", "Caso"),
        l.t("Dreiecke", "Triangoli"),
        "ΔΦ %",
        "ΔfRsi",
        "Δθsi K",
        "ΣΦ %",
    ];
    let cols = [106., 116., 73., 72., 72., 78.];
    b.row(&head, &cols, true);
    for (name, q) in [
        (l.t("Temperatur", "Temperatura"), &x.temperature),
        (l.t("Wärmeverlust", "Dispersione"), &x.heat),
    ] {
        let f = q.fine.flux.context("FEM · L")?;
        b.wrapped_row_spacing(
            &head,
            &cols,
            &[
                name,
                &format!("{} / {}", q.coarse.elements, q.fine.elements),
                &l.num(q.flow_delta.context("FEM · ΔΦ")? * 100., 5),
                &l.num(q.factor_delta, 6),
                &l.num(q.surface_delta_k, 5),
                &l.num(f.imbalance * 100., 7),
            ],
            0.,
            4.,
        );
    }
    b.sub(l.t(
        "Bezugslängen außen · Wärmeverlust",
        "Lunghezze esterne · Dispersione",
    ));
    let head = [
        l.t("Aufbau", "Stratigrafia"),
        "l [m]",
        "Rsi",
        "Rse",
        "U [W/(m²K)]",
        "U·l [W/(mK)]",
    ];
    let cols = [92., 74., 66., 66., 108., 111.];
    b.row(&head, &cols, true);
    for q in &m.references {
        b.wrapped_row_spacing(
            &head,
            &cols,
            &[
                &q.arm,
                &l.num(q.length_m, 4),
                &l.num(q.rsi, 2),
                &l.num(q.rse, 2),
                &l.num(q.u_w_m2k, 6),
                &l.num(q.u_w_m2k * q.length_m, 6),
            ],
            0.,
            4.,
        );
    }
    if let (Some(q), Some(p)) = (&m.mount, &x.installation) {
        b.sub(l.t(
            "Einbauschnitt mit Ersatzprofil",
            "Sezione con telaio equivalente",
        ));
        b.para(&q.label(l), if q.assumed { AMBER } else { SLATE });
        let head = [
            l.t("Temperatur", "Temperatura"),
            "x [m]",
            "y [m]",
            "θ [°C]",
            "fRsi",
        ];
        let cols = [180., 80., 80., 88., 89.];
        b.row(&head, &cols, true);
        for (label, t) in [
            (
                if m.soil.is_some() {
                    l.t("Platte an der Fuge", "Platea al giunto")
                } else {
                    l.t("Wand an der Fuge", "Parete al giunto")
                },
                p.wall,
            ),
            (l.t("Rahmen an der Fuge", "Telaio al giunto"), p.frame),
        ] {
            b.wrapped_row_spacing(
                &head,
                &cols,
                &[
                    label,
                    &l.num(t.at[0], 4),
                    &l.num(t.at[1], 4),
                    &l.num(t.c, 3),
                    &l.num(t.factor, 5),
                ],
                0.,
                4.,
            );
        }
        let one = if l == Lang::De {
            format!(
                "Freier Rahmen   {} °C   /   Uf {} W/(m²K)   /   Rsi Rahmen 0,13 m²K/W",
                l.num(p.frame_1d_c, 3),
                l.num(q.uf, 3)
            )
        } else {
            format!(
                "Telaio isolato   {} °C   /   Uf {} W/(m²K)   /   Rsi telaio 0,13 m²K/W",
                l.num(p.frame_1d_c, 3),
                l.num(q.uf, 3)
            )
        };
        b.para(&one, SLATE);
        let dims = [q.x_m, q.depth_m, q.visible_m, q.gap_m, q.cover_m]
            .map(|v| l.num(v * 1000., 1))
            .join(" / ");
        b.para(
            &format!(
                "{}   {dims}",
                l.t(
                    "Rücksprung, Tiefe, Sichtbreite, Fuge, Überdeckung [mm]",
                    "Rientro, profondità, vista, giunto, sormonto [mm]"
                )
            ),
            SLATE,
        );
    }
    let names = materials.identify(&m.layers);
    b.para(
        &format!(
            "{}   {}",
            l.t("Schichten im Anhang", "Strati in appendice"),
            names
        ),
        SLATE,
    );
    Ok(())
}

#[derive(Default)]
struct Materials {
    entries: Vec<(String, numerical::Layer)>,
}
impl Materials {
    fn identify(&mut self, layers: &[numerical::Layer]) -> String {
        let mut families = Vec::<(String, Vec<String>)>::new();
        for p in layers {
            let arm = p.code.trim_end_matches(|c: char| c.is_ascii_digit());
            let key = crate::store::fingerprint(&(&p.material, p.width_m, p.lambda, &p.branch));
            let i = self
                .entries
                .iter()
                .position(|(k, _)| *k == key)
                .unwrap_or_else(|| {
                    self.entries.push((key, p.clone()));
                    self.entries.len() - 1
                });
            if families.last().is_none_or(|(a, _)| a != arm) {
                families.push((arm.into(), vec![]));
            }
            families
                .last_mut()
                .unwrap()
                .1
                .push(format!("M{:02}", i + 1));
        }
        families
            .into_iter()
            .map(|(id, stack)| format!("{id}  {}", stack.join(" + ")))
            .collect::<Vec<_>>()
            .join("   /   ")
    }

    fn appendix(self, b: &mut Book) {
        if self.entries.is_empty() {
            return;
        }
        let l = b.l;
        b.page(l.t(
            "Schichten der Rechenmodelle",
            "Strati dei modelli di calcolo",
        ));
        b.para(l.t("Die Liste enthält jede Kombination aus Material, Dicke und Wärmeleitfähigkeit einmal. Die Zuordnung zu den einzelnen Schnitten steht auf dem jeweiligen Detailblatt. Reihenfolge laut Modell von außen nach innen.",
            "Ogni combinazione di materiale, spessore e conduttività compare una sola volta. Le schede dei nodi indicano gli strati in ordine di modello dall’esterno verso l’interno."),SLATE);
        if self.entries.iter().any(|(_, p)| p.code == "F") {
            b.para(l.t("An Öffnungen bezeichnet F das aus Uf abgeleitete Rahmenprofil, J die Montagefuge und L die Laibungsdämmung. Die angegebene Dicke ist für J die Fugenbreite und für L die Breite aus Fuge und Überdeckung. Ug und der Glasrand gehören zur separaten Produktberechnung.",
                "Nei serramenti F indica il telaio equivalente da Uf, J il giunto e L l’isolante della spalletta. Lo spessore di J è la larghezza del giunto e quello di L include anche il sormonto. Ug e bordo vetro rientrano nel calcolo separato del prodotto."),DARK);
        }
        let head = ["ID", l.t("Material", "Materiale"), "d [mm]", "λ [W/(mK)]"];
        let widths = [52., 285., 75., 105.];
        b.row(&head, &widths, true);
        for (i, (_, p)) in self.entries.iter().enumerate() {
            let mut label = p.material.clone();
            if let Some(q) = &p.branch {
                label.push_str(&format!(
                    " / {} % {}",
                    l.num(q.fraction * 100., 1),
                    q.material
                ));
            }
            b.wrapped_row_spacing(
                &head,
                &widths,
                &[
                    &format!("M{:02}", i + 1),
                    &label,
                    &l.num(p.width_m * 1000., 3),
                    &l.num(p.lambda, 5),
                ],
                0.,
                7.,
            );
        }
    }
}
