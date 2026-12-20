use super::*;
use kh::solar::{Balance, Month, ORDER};
pub(super) fn append(b: &mut Book, data: Option<&Balance>, l: Lang) {
    let Some(s) = data else { return };
    if let Some(c) = &s.parking {
        carport(b, l, c);
    }
    if let Some(c) = &s.pvgis {
        resource(b, l, c, s);
    }
    if !s.thermal && !s.pv && s.layout.is_none() && s.limits.is_empty() {
        return;
    }
    let n = |x: Option<f64>| number(l, x);
    let exact = |x: Option<f64>| x.map(|v| l.num(v, 6)).unwrap_or_else(|| "–".into());
    let v = |id: &str| n(s.cell(id));
    b.page(l.t(
        "Solaranlagen   /   Leistung und Nutzung",
        "Impianti solari   /   Potenza e utilizzo",
    ));
    if !s.verified() {
        b.para(
            &format!(
                "{}   {}",
                l.t("Bilanz prüfen", "Verificare il bilancio"),
                s.issues
                    .iter()
                    .chain(&s.missing)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            AMBER,
        );
    }
    if s.pv {
        b.para(
            &format!(
                "{}  {} m²   /   {} %   /   {} kWp   /   {} W/m²   /   {}°   /   {}°",
                l.t("PV netto", "FV netto"),
                v("G40"),
                v("G41"),
                v("G42"),
                v("N42"),
                v("G43"),
                v("G44")
            ),
            DARK,
        );
        if !s.matches_kw() {
            b.para(l.t("Nettofläche und Wirkungsgrad ergeben eine andere Spitzenleistung als G42. Eingaben und Datenblatt prüfen.","Superficie netta ed efficienza indicano una potenza diversa da G42. Verificare dati e scheda tecnica."),AMBER)
        }
    }
    b.para(
        &format!(
            "ProCasaClima 1.3.7    /    J41   {} kWp    /    G45   {}",
            n(s.program_kw()),
            s.status()
        ),
        SLATE,
    );
    if let Some(notice) = s.program_note(l) {
        b.para(&notice, AMBER);
    }
    if !s.limits.is_empty() {
        b.sub(l.t(
            "Leistung aus der Gebäudeprojektion",
            "Potenza dalla proiezione dell’edificio",
        ));
        let h = [
            l.t("Grundlage", "Criterio"),
            "m²",
            "W/m²",
            l.t("Soll kWp", "Min. kWp"),
            l.t("Ist kWp", "Disp. kWp"),
            l.t("Fehlen kWp", "Mancano kWp"),
            l.t("Prüfung", "Verifica"),
        ];
        let cols = [78., 64., 47., 76., 59., 84., 109.];
        b.row(&h, &cols, true);
        for a in &s.limits {
            b.wrapped_row(
                &h,
                &cols,
                &[
                    a.label(),
                    &exact(a.area),
                    &n(Some(a.density)),
                    &exact(a.required),
                    &n(a.peak),
                    &exact(a.gap),
                    a.outcome.label(l),
                ],
                0.,
            );
        }
        b.para(l.t("Vergleich ohne Rundung. Leistungsgrenze und Programmstatus getrennt lesen. Ausnahmen und Nachweise unter Anforderungen prüfen.","Confronto senza arrotondamento. Leggere separatamente il limite e lo stato del programma. Controllare deroghe e allegati nei requisiti."),SLATE);
    }
    if let Some(q) = &s.layout {
        if !q.fields.is_empty() {
            b.space(88.);
            b.sub(&format!(
                "KH-29-{}   /   {}",
                q.roof.floor,
                l.t("Dachbelegung", "Disposizione sul tetto")
            ));
            let h = [
                "ID",
                l.t("Stück", "N."),
                l.t("Netto m²", "Netta m²"),
                l.t("Grundriss m²", "Pianta m²"),
                "kWp",
                "Az. / °",
                l.t("Neigung °", "Angolo °"),
                "C.3",
            ];
            let cols = [57., 43., 62., 80., 56., 49., 66., 104.];
            b.row(&h, &cols, true);
            for a in &q.fields {
                b.wrapped_row(
                    &h,
                    &cols,
                    &[
                        &a.id,
                        &a.count.to_string(),
                        &n(Some(a.surface)),
                        &n(Some(a.projected_m2)),
                        &n(a.kw),
                        &n(Some(a.module.azimuth)),
                        &n(Some(a.module.tilt)),
                        a.installation.label(l),
                    ],
                    0.,
                );
            }
            b.para(l.t("C.3 prüft die Montagegeometrie gemäß Anhang III, D.Lgs. 199/2021 in der Fassung 5/2026. Abstände und Tragfähigkeit separat prüfen.","C.3 controlla la geometria di posa ai sensi dell’allegato III, D.Lgs. 199/2021 come modificato dal D.Lgs. 5/2026. Verificare a parte le distanze e la portata."),SLATE);
        }
        if s.confirmed {
            b.para(&s.reference, SLATE)
        } else {
            b.para(
                l.t(
                    "Vollständigkeit der Gebäudeprojektion und Dachbelegung belegen.",
                    "Documentare la completezza della proiezione e della disposizione sul tetto.",
                ),
                AMBER,
            )
        }
    }
    if s.pv {
        b.space(142.);
        b.sub(l.t(
            "Jährliche Strombilanz in kWh",
            "Bilancio elettrico annuo in kWh",
        ));
        let h = [
            l.t("Erzeugung", "Produzione"),
            l.t("Bedarf", "Fabbisogno"),
            l.t("Eigenverbrauch", "Autoconsumo"),
            l.t("Überschuss", "Eccedenza"),
            l.t("Rückbezug", "Prelievo"),
            "Saldo",
        ];
        let cols = [85., 84., 92., 87., 86., 83.];
        b.row(&h, &cols, true);
        b.row(
            &["N63", "O63", "I48", "P63", "Q63", "I49"]
                .map(v)
                .each_ref()
                .map(String::as_str),
            &cols,
            false,
        );
        b.para(
            &format!(
                "{}    {} kWh/kWp   /   {}",
                l.t("Spezifischer Ertrag", "Resa specifica"),
                v("N65"),
                l.t(
                    "Für eine Ausnahme den Standortertrag separat belegen.",
                    "Per la deroga documentare separatamente la resa del sito."
                )
            ),
            SLATE,
        );
        let h = ORDER.map(|q| q.label(l));
        let widths = [104., 103., 103., 103., 104.];
        b.row(&h, &widths, true);
        b.row(
            &["R63", "S63", "T63", "U63", "V63"]
                .map(v)
                .each_ref()
                .map(String::as_str),
            &widths,
            false,
        );
    }
    if s.thermal {
        b.space(111.);
        b.sub(l.t("Solarwärme in kWh", "Calore solare in kWh"));
        b.para(
            &format!(
                "{} × {} m²    /    {}°    /    {}°",
                s.cell("G8")
                    .map(|a| l.num(a, 0))
                    .unwrap_or_else(|| "–".into()),
                v("G7"),
                v("G9"),
                v("G10")
            ),
            SLATE,
        );
        let h = [
            l.t("Verfügbar", "Disponibile"),
            l.t("Bedarf", "Fabbisogno"),
            l.t("Genutzt", "Utilizzato"),
            l.t("Warmwasser", "ACS"),
            l.t("Heizung", "Riscaldamento"),
        ];
        let cols = [104., 102., 103., 104., 104.];
        b.row(&h, &cols, true);
        b.row(
            &[
                &n(s.sum(|m| m.potential)),
                &n(s.sum(Month::thermal_load)),
                &n(s.sum(Month::thermal_used)),
                &v("I20"),
                &v("I21"),
            ],
            &cols,
            false,
        );
    }
    if let Some(q) = s
        .sum(|m| m.allocation.as_ref()?.chiller)
        .filter(|x| *x > 0.)
    {
        b.para(
            &format!(
                "{}  {} kWh     /     {}  {} kWh",
                l.t("Für Absorptionskälte", "Per l’assorbitore"),
                l.num(q, 2),
                l.t("Heizung und Warmwasser", "Riscaldamento e ACS"),
                v("I22")
            ),
            SLATE,
        );
    }
    if s.pv || s.thermal {
        months(b, s, l)
    }
}
fn months(b: &mut Book, s: &Balance, l: Lang) {
    let n = |x| number(l, x);
    b.page(l.t(
        "Solaranlagen   /   Monate in kWh",
        "Impianti solari   /   Mesi in kWh",
    ));
    let h = [
        l.t("Monat", "Mese"),
        l.t("PV", "FV"),
        l.t("Bedarf", "Consumo"),
        l.t("Direkt", "Diretto"),
        l.t("Netz", "Rete"),
        l.t("Übrig", "Esport."),
        l.t("Rückb.", "Prel."),
        l.t("ST max.", "ST max."),
        l.t("Bedarf", "Consumo"),
        l.t("Genutzt", "Usato"),
    ];
    let c = [41., 52., 56., 51., 51., 51., 50., 54., 58., 53.];
    b.para(l.t("Die ersten sechs Energiespalten betreffen Strom, die letzten drei Solarwärme. Direkter Verbrauch ist die im jeweiligen Monat nutzbare PV-Energie. Der Rückbezug ist ein rechnerischer Ausgleich über das Jahr.","Le prime sei colonne energetiche riguardano la corrente, le ultime tre il calore solare. Il consumo diretto indica il fotovoltaico utilizzabile nel mese. Il prelievo a saldo è una compensazione su base annua."),SLATE);
    b.row(&h, &c, true);
    for m in &s.months {
        let a = [
            m.generated,
            m.demand,
            m.direct(),
            m.grid(),
            m.surplus,
            m.returned,
            m.potential,
            m.thermal_load(),
            m.thermal_used(),
        ]
        .map(n);
        let mut row = vec![format!("{:02}", m.month)];
        row.extend(a);
        b.wrapped_row(
            &h,
            &c,
            &row.iter().map(String::as_str).collect::<Vec<_>>(),
            0.,
        );
    }
    let a = [
        s.cell("N63"),
        s.cell("O63"),
        s.cell("I48"),
        s.sum(Month::grid),
        s.cell("P63"),
        s.cell("Q63"),
        s.sum(|m| m.potential),
        s.sum(Month::thermal_load),
        s.sum(Month::thermal_used),
    ]
    .map(n);
    let mut row = vec!["Σ".to_string()];
    row.extend(a);
    b.wrapped_row(
        &h,
        &c,
        &row.iter().map(String::as_str).collect::<Vec<_>>(),
        0.,
    );
    if s.pv {
        b.sub(l.t("Eigenverbrauch je Dienst", "Autoconsumo per servizio"));
        let h = [
            l.t("Monat", "Mese"),
            l.t("Heizung", "Riscaldamento"),
            l.t("Warmwasser", "ACS"),
            l.t("Kühlung", "Raffrescamento"),
            l.t("Hilfsstrom", "Ausiliari"),
            l.t("Beleuchtung", "Illuminazione"),
        ];
        let c = [52., 93., 93., 94., 89., 96.];
        b.row(&h, &c, true);
        for m in &s.months {
            let mut row = vec![format!("{:02}", m.month)];
            row.extend(m.services.map(n));
            b.wrapped_row(
                &h,
                &c,
                &row.iter().map(String::as_str).collect::<Vec<_>>(),
                0.,
            );
        }
    }
}

fn carport(b: &mut Book, l: Lang, r: &kh::solar::parking::Report) {
    b.page(l.t(
        "Solarleistung   /   Parkplatz",
        "Potenza solare   /   Parcheggio",
    ));
    b.para(
        &format!(
            "Art. 4.4 d   ·   {}   /   {}   /   {}",
            r.year.map(|v| v.to_string()).unwrap_or_else(|| "–".into()),
            r.scope.label(l),
            r.outcome.label(l)
        ),
        if r.outcome == kh::review::Outcome::Met {
            PET
        } else {
            AMBER
        },
    );
    b.para(l.t("Ab 1. Januar 2030 gelten 50 W je m² neu überbauter Parkplatzfläche bei direktem Anschluss an das Gebäude.","Dal 1º gennaio 2030 si applicano 50 W per m² di nuova superficie coperta del parcheggio direttamente adiacente all’edificio."),SLATE);
    let yes = |q: Option<bool>| match q {
        Some(true) => l.t("Ja", "Sì"),
        Some(false) => l.t("Nein", "No"),
        None => "–",
    };
    let h = [
        l.t("Prüfung", "Verifica"),
        l.t("Wert", "Valore"),
        l.t("Einheit", "Unità"),
    ];
    let cols = [302., 142., 73.];
    b.row(&h, &cols, true);
    for (label, v) in r.flags(l) {
        b.wrapped_row(&h, &cols, &[label, yes(v), ""], 0.);
    }
    for (label, u, v) in r.rows(l) {
        let f = v.map(|v| l.num(v, 6)).unwrap_or_else(|| "–".into());
        b.wrapped_row(&h, &cols, &[label, &f, u], 0.);
    }
    if r.conflict {
        b.para(
            l.t(
                "Der angegebene Anteil am Parkplatz übersteigt G42.",
                "La quota sul parcheggio supera G42.",
            ),
            AMBER,
        );
    }
    if r.joint_refused {
        b.para(
            l.t(
                "Gemeinsame Anrechnung für diesen Eingriff nicht angesetzt.",
                "Computo congiunto non applicato a questo intervento.",
            ),
            AMBER,
        );
    }
    b.para(l.t("Leistung außerhalb von G42 ändert die örtliche Jahresbilanz nicht. Lage, Montage und gemeinsame Anrechnung gesondert belegen.","La potenza esterna a G42 non modifica il bilancio annuo locale. Documentare posizione, montaggio e computo congiunto."),SLATE);
    if !r.input.reference.trim().is_empty() {
        b.para(&r.input.reference, DARK);
    }
}
fn resource(b: &mut Book, l: Lang, c: &kh::solar::pvgis::Check, v: &Balance) {
    b.page(l.t(
        "PVGIS   /   Standort und Ertrag",
        "PVGIS   /   Località e resa",
    ));
    b.para(
        c.state(l),
        if c.matches() && c.orientation == Some(true) {
            PET
        } else {
            AMBER
        },
    );
    b.para(&format!("SHA-256    {}", c.source.sha256), SLATE);
    let Some(r) = &c.report else { return };
    b.para(
        &format!(
            "{}°   /   {}°   /   {} m    ·    {}   {} m",
            l.num(r.lat, 6),
            l.num(r.lon, 6),
            l.num(r.elevation, 0),
            l.t("Abstand zum Projekt", "Distanza dal progetto"),
            number(l, c.distance_m)
        ),
        DARK,
    );
    b.para(
        &format!(
            "{}   ·   {}–{}   /   {}   /   {}   /   {}    {} %",
            r.database,
            r.first,
            r.last,
            r.mounting,
            r.technology,
            l.t("Verluste", "Perdite"),
            l.num(r.loss, 2)
        ),
        SLATE,
    );
    b.para(
        &format!(
            "{}   {} kWp   /   {}   {}°    /    {}   {}°",
            l.t("Anlage", "Impianto"),
            l.num(r.kw, 3),
            l.t("Azimut", "Azimut"),
            l.num(r.azimuth, 2),
            l.t("Neigung", "Inclinazione"),
            l.num(r.tilt, 2)
        ),
        SLATE,
    );
    if r.optimal || !r.horizon {
        b.para(
            l.t(
                "Optimierung der Winkel oder fehlenden Abschattungshorizont prüfen.",
                "Verificare ottimizzazione degli angoli o assenza dell’orizzonte.",
            ),
            AMBER,
        )
    }
    b.sub(l.t("Spezifischer Jahresertrag", "Resa specifica annua"));
    b.para(
        &format!(
            "PVGIS   {} kWh / {} kWp   =   {} kWh/kWp",
            l.num(r.annual, 2),
            l.num(r.kw, 3),
            l.num(r.specific, 4)
        ),
        DARK,
    );
    if v.pv {
        b.para(
            &format!(
                "ProCasaClima 1.3.7    N65    {} kWh/kWp",
                number(l, v.cell("N65"))
            ),
            SLATE,
        )
    }
    b.para(l.t("Die Datei liefert einen eigenen Vergleichswert. Für Art. 4.6 muss der Standortertrag unter 800 kWh/kWp liegen, für Nature 1.2 unter 900. Quelle, Annahmen und Nachweis getrennt prüfen.","Il file fornisce un confronto separato. Per l’art. 4.6 la resa del sito deve essere inferiore a 800 kWh/kWp, per Nature 1.2 inferiore a 900. Verificare fonte, ipotesi e documenti."),SLATE);
    b.sub(l.t("Monatliche Erträge je kWp", "Rese mensili per kWp"));
    let h = [
        l.t("Monat", "Mese"),
        "PVGIS kWh",
        "PVGIS kWh/kWp",
        "1.3.7 kWh/kWp",
        "Δ kWh/kWp",
    ];
    let widths = [67., 108., 121., 118., 103.];
    b.row(&h, &widths, true);
    for (i, k) in r.months.iter().enumerate() {
        let a = k / r.kw;
        let local = v
            .cell("G42")
            .filter(|x| *x > 0.)
            .and_then(|kw| v.months.get(i)?.generated.map(|w| w / kw));
        b.wrapped_row(
            &h,
            &widths,
            &[
                &format!("{:02}", i + 1),
                &l.num(*k, 2),
                &l.num(a, 3),
                &number(l, local),
                &number(l, local.map(|v| v - a)),
            ],
            0.,
        );
    }
    b.para(l.t("Δ ist der Wert aus ProCasaClima abzüglich PVGIS. Die Prüfsumme bindet die gewählte Datei. Die Herkunft und die Ausführung bleiben zu belegen.","Δ è il valore di ProCasaClima meno PVGIS. L’impronta lega il file scelto. Documentare provenienza e realizzazione."),SLATE);
}
