use super::*;
use kh::review::renewables::{Energy, Method, Summary, Survey, THERMAL};

fn power(b: &mut Book, l: Lang, r: &kh::review::renewables::electricity::Electrical) {
    let exact = |v: Option<f64>| v.map(|x| l.num(x, 6)).unwrap_or_else(|| "–".into());
    b.page(l.t(
        "Erneuerbarer Strom   /   Zusatzprüfung",
        "Elettricità rinnovabile   /   Integrazione",
    ));
    b.para(
        "D.Lgs. 199/2021   ·   All. III B.3, B.5, C–E   /   D.Lgs. 5/2026",
        SLATE,
    );
    b.para(l.t("Die Landesprüfung wird separat ausgewiesen. Anwendbarkeit und Stichtag klären. Der Netzanschluss nach B.4 betrifft die Quoten nach B.1.","La verifica provinciale è separata. Controllare ambito e data. Il collegamento alla rete secondo B.4 riguarda le quote di B.1."),SLATE);
    if !r.current {
        b.para(
            l.t(
                "Geltung nicht bestätigt. Nur Vergleichswerte.",
                "Applicabilità non confermata. Solo confronto.",
            ),
            AMBER,
        );
    }
    b.sub(r.details.location.label(l));
    let head = [
        l.t("Bezugsgröße", "Parametro"),
        l.t("Wert", "Valore"),
        l.t("Einheit", "Unità"),
    ];
    let cols = [302., 142., 73.];
    b.row(&head, &cols, true);
    for (k, u, v) in r.rows(l) {
        b.wrapped_row(&head, &cols, &[k, &exact(v), u], 0.);
    }
    let head = [l.t("Bedingung", "Condizione"), l.t("Prüfung", "Verifica")];
    let widths = [325., 192.];
    b.row(&head, &widths, true);
    for (k, v) in r.checks(l) {
        b.wrapped_row(&head, &widths, &[k, v.label(l)], 0.);
    }
    b.para(r.details.reason.label(l), DARK);
    if !r.details.source.trim().is_empty() {
        b.para(&r.details.source, SLATE);
    }
    b.para(l.t("Bei einer Begründung nach D.1 alle Technologien behandeln. Bericht an die Gemeinde und Kopie für den GSE nach E.1 prüfen. Die App übermittelt keine Unterlagen.","Per D.1 esaminare tutte le tecnologie. Verificare relazione al Comune e copia al GSE secondo E.1. L’app non invia documenti."),SLATE);
    let Some(c) = &r.comparison else { return };
    b.page(l.t(
        "Ausnahme   /   Referenzgebäude",
        "Deroga   /   Edificio di riferimento",
    ));
    b.para(
        "D.Lgs. 199/2021   ·   All. III D.2–3   /   EP H+C+W,nren",
        SLATE,
    );
    b.para(l.t("Nur tatsächlich vorhandene Dienste berücksichtigen. Für die Referenz die jährlich vom Erzeuger abzugebende Wärme oder Kälte durch den saisonalen Wirkungsgrad teilen und die nicht erneuerbare Hilfsenergie addieren. Der Wirkungsgrad enthält bereits den Umrechnungsfaktor.","Considerare solo i servizi effettivi. Per il riferimento dividere il calore o il freddo annuo che il generatore deve fornire per il rendimento stagionale e sommare gli ausiliari non rinnovabili. Il rendimento include il fattore di conversione."),DARK);
    b.sub(l.t("Jahreswerte in kWh", "Valori annui in kWh"));
    let h = [
        l.t("Dienst", "Servizio"),
        "η",
        l.t("Bedarf", "Fabbisogno"),
        l.t("Hilfsenergie", "Ausiliari"),
        l.t("Referenz", "Riferimento"),
        l.t("Projekt", "Progetto"),
    ];
    let w = [85., 38., 97., 97., 100., 100.];
    b.row(&h, &w, true);
    for s in &c.services {
        let flag = match s.present {
            Some(true) => "",
            Some(false) => " (–)",
            None => " (?)",
        };
        b.wrapped_row(
            &h,
            &w,
            &[
                &format!("{}{flag}", s.service.label(l)),
                &l.num(s.efficiency, 2),
                &exact(s.input),
                &exact(s.aux),
                &exact(s.reference),
                &exact(s.project),
            ],
            0.,
        );
        if s.conflict {
            b.para(
                l.t(
                    "Dienst als abwesend angegeben, Projektenergie vorhanden.",
                    "Servizio indicato come assente con energia di progetto presente.",
                ),
                AMBER,
            );
        }
    }
    b.wrapped_row(
        &h,
        &w,
        &["H+C+W", "", "", "", &exact(c.reference), &exact(c.project)],
        0.,
    );
    b.para(
        &format!(
            "{}   {} m²",
            l.t("Bezugsfläche", "Superficie di riferimento"),
            exact(c.net_area)
        ),
        SLATE,
    );
    b.para(
        &format!(
            "{}    {} < {} kWh/m²a   /   {}",
            l.t("Projekt und Referenz", "Progetto e riferimento"),
            exact(c.project_index),
            exact(c.reference_index),
            c.outcome.label(l)
        ),
        if c.outcome == kh::review::Outcome::Met {
            PET
        } else {
            AMBER
        },
    );
    b.para(
        &format!(
            "{}   {} kWh/a",
            l.t("Referenz abzüglich Projekt", "Riferimento meno progetto"),
            exact(c.difference)
        ),
        DARK,
    );
    b.para(l.t("Nur eine positive Differenz erfüllt D.2. Die Eingaben zum staatlichen Referenzgebäude, die technischen Optionen und den Fachbericht belegen.","Solo una differenza positiva soddisfa D.2. Documentare i dati dell’edificio di riferimento nazionale, le alternative tecniche e la relazione."),DARK);
    if !r.details.reference_source.trim().is_empty() {
        b.para(&r.details.reference_source, SLATE);
    }
}
fn pct(l: Lang, v: Option<f64>) -> String {
    v.map(|p| format!("{} %", l.num(p, 4)))
        .unwrap_or_else(|| "–".into())
}
pub(super) fn append(b: &mut Book, q: &Survey, report: Option<&Summary>, l: Lang) {
    let Some(r) = report else { return };
    if let Some(q) = &r.electrical {
        power(b, l, q);
    }
    b.page(l.t(
        "Primärenergie   /   Energiedienste",
        "Energia primaria   /   Servizi energetici",
    ));
    b.para(l.t("Jahresenergien in kWh. Solarwärme ist in EP ren enthalten und in der Spalte Wärme ausgenommen. Die letzten beiden Spalten zeigen die Primärenergie einschließlich Umweltwärme und Rückgewinnung und die Emissionen in kg CO₂e. Der Vergleichsstandort ist kein staatliches Referenzgebäude.","Energie annuali in kWh. Il calore solare è incluso in EP ren ed escluso dalla colonna Termica. Le ultime due colonne riportano l’energia primaria con calore ambiente e recuperi e le emissioni in kg CO₂e. Il clima di confronto non rappresenta l’edificio nazionale di riferimento."),DARK);
    let head = [
        l.t("Dienst", "Servizio"),
        l.t("Wärme", "Termica"),
        l.t("Strom", "Elettrica"),
        "EP nren",
        "EP ren",
        l.t("Zusatz", "Apporti"),
        "EP tot",
        "CO₂e",
    ];
    let cols = [102., 58., 58., 62., 58., 60., 63., 56.];
    for station in [&r.site, &r.comparison].into_iter().flatten() {
        b.sub(station.label(l));
        b.row(&head, &cols, true);
        let n = |q| l.num(q, 2);
        for f in &station.flows {
            let extra = station.recovery.for_service(f.service);
            b.wrapped_row(
                &head,
                &cols,
                &[
                    f.service.label(l),
                    &n(f.heat),
                    &n(f.electricity),
                    &n(f.primary.nonrenewable),
                    &n(f.primary.renewable),
                    &n(extra),
                    &n(f.primary.total() + extra),
                    &n(f.emissions),
                ],
                0.,
            );
        }
        b.row(
            &[
                l.t("Summe", "Totale"),
                &n(station.flows.iter().map(|f| f.heat).sum()),
                &n(station.flows.iter().map(|f| f.electricity).sum()),
                &n(station.primary.nonrenewable),
                &n(station.flows.iter().map(|f| f.primary.renewable).sum()),
                &n(station.recovery.renewable),
                &n(station.primary.total()),
                &n(station.emissions),
            ],
            &cols,
            false,
        );
        b.para(
            &format!(
                "{}   {} kWh   /   {}   {} kWh   /   {}   {} kWh",
                l.t("PV genutzt", "FV usato"),
                n(station.flows.iter().map(|f| f.pv()).sum()),
                l.t("Einspeisung separat", "Cessione separata"),
                n(station.recovery.exported),
                l.t("EP ren aus Netzstrom", "EP ren da rete"),
                n(station.flows.iter().map(|f| f.grid()).sum())
            ),
            DARK,
        );
        if !station.verified {
            b.para(
                l.t(
                    "Energieträger und Summen prüfen.",
                    "Verificare vettori e totali.",
                ),
                AMBER,
            );
        }
    }
    if !r.missing.is_empty() {
        b.para(&r.missing.join(" · "), AMBER);
    }
    b.sub(l.t(
        "Standort   /   Hilfsstrom",
        "Località   /   Ausiliari elettrici",
    ));
    if let Some(aux) = r.site.as_ref().and_then(|s| s.auxiliary.as_ref()) {
        let h = [
            "H · I46",
            "C · I87",
            "W · I103",
            l.t("Solar · I108", "Solare · I108"),
            l.t("Lüftung · I125", "Ventilazione · I125"),
            l.t("Gesamt", "Totale"),
        ];
        let w = [78., 78., 78., 89., 109., 85.];
        b.row(&h, &w, true);
        let line = [
            aux.heating,
            aux.cooling,
            aux.water,
            aux.solar,
            aux.ventilation,
            aux.total,
        ]
        .map(|x| l.num(x, 3));
        b.row(&line.each_ref().map(String::as_str), &w, false);
        if !aux.verified {
            b.para(
                l.t(
                    "Summe der Hilfsgeräte prüfen.",
                    "Verificare il totale degli ausiliari.",
                ),
                AMBER,
            );
        }
    }
    b.para(
        "Energiedienste.csv   /   Energietraeger.csv   /   Rueckgewinnung.csv",
        SLATE,
    );
    b.page(l.t(
        "Erneuerbare Energien   /   Quoten",
        "Fonti rinnovabili   /   Quote",
    ));
    b.para(
        &format!(
            "{}   /   {}   /   {}",
            r.intervention.label(l),
            if r.public {
                l.t("Öffentlich", "Pubblico")
            } else {
                l.t("Privat", "Privato")
            },
            q.method.label(l)
        ),
        DARK,
    );
    b.sub(l.t(
        "ProCasaClima 1.3.7   /   Standort",
        "ProCasaClima 1.3.7   /   Località",
    ));
    let h = [
        l.t("Bezug", "Base"),
        "EP nren",
        "EP ren",
        "EP tot",
        l.t("Direkt", "Diretto"),
        "1.3.7",
        "Min. 1.3.7",
    ];
    let w = [83., 69., 69., 72., 76., 66., 82.];
    b.row(&h, &w, true);
    for f in &r.quotas {
        let raw = f.direct;
        b.wrapped_row(
            &h,
            &w,
            &[
                f.basis.code(),
                &number(l, raw.map(|q| q.nonrenewable)),
                &number(l, raw.map(|q| q.renewable)),
                &number(l, raw.map(Energy::total)),
                &pct(l, raw.and_then(Energy::percent)),
                &pct(l, f.program),
                &pct(l, f.program_minimum),
            ],
            0.,
        );
    }
    b.para(l.t("H Heizung, C Kühlung, W Warmwasser, L Beleuchtung, A Hilfsgeräte. Direktwerte in kWh/a enthalten den erneuerbaren Netzanteil und die Rückgewinnung. Programmwerte aus CO2!J36, J39, T29 und U29 haben eigene Bezugsgrößen.","H riscaldamento, C raffrescamento, W ACS, L illuminazione, A ausiliari. I valori diretti in kWh/a includono la componente rinnovabile di rete e i recuperi. I valori in CO2!J36, J39, T29 e U29 hanno basi specifiche."),DARK);
    b.sub(l.t(
        "Anhang III   /   B.1 und B.5   /   Vorprüfung",
        "Allegato III   /   B.1 e B.5   /   Verifica preliminare",
    ));
    let h = [
        "ID",
        l.t("Anrechenbar", "Ammissibile"),
        "EP tot",
        l.t("Anteil", "Quota"),
        "Min.",
        l.t("Prüfung", "Verifica"),
    ];
    let w = [58., 95., 79., 82., 79., 124.];
    if r.quotas.iter().any(|e| e.requirement.is_some()) {
        b.row(&h, &w, true);
        for f in &r.quotas {
            if let Some(v) = &f.requirement {
                b.wrapped_row(
                    &h,
                    &w,
                    &[
                        f.basis.code(),
                        &number(l, f.eligible),
                        &number(l, f.adjusted.map(Energy::total)),
                        &pct(l, v.value),
                        &pct(l, Some(v.minimum)),
                        v.state.label(l),
                    ],
                    0.,
                );
            }
        }
    } else {
        b.para(
            l.t(
                "Keine nationale Quote zugeordnet.",
                "Nessuna quota nazionale assegnata.",
            ),
            AMBER,
        );
    }
    if q.method != Method::Preview {
        let h = [
            "ID",
            l.t("Hilfsanteil", "Quota aus."),
            "EP nren",
            "EP ren",
            l.t("Abzüge", "Esclusioni"),
            l.t("Anrechenbar", "Ammissibile"),
        ];
        let w = [42., 85., 89., 91., 100., 110.];
        b.row(&h, &w, true);
        for s in THERMAL {
            let site = r.site.as_ref();
            let amount = q.service(site, s);
            let aux = site.and_then(|p| q.fraction(p, s)).map(|k| 100. * k);
            b.row(
                &[
                    s.code(),
                    &pct(l, aux),
                    &number(l, amount.map(|v| v.0.nonrenewable)),
                    &number(l, amount.map(|v| v.0.renewable)),
                    &number(l, amount.map(|(v, k)| v.renewable - k)),
                    &number(l, amount.map(|v| v.1)),
                ],
                &w,
                false,
            );
        }
        let yn = |v: Option<bool>| match v {
            Some(true) => l.t("Ja", "Sì"),
            Some(false) => l.t("Nein", "No"),
            _ => "–",
        };
        if q.method == Method::Model {
            b.para(
                &format!(
                    "{}   {}   /   {}   {}",
                    l.t("Netzanteil angerechnet", "Quota di rete inclusa"),
                    yn(q.grid),
                    l.t("Passive Rückgewinnung", "Recupero passivo"),
                    yn(q.passive)
                ),
                DARK,
            );
        }
        if !q.reference.trim().is_empty() {
            b.para(&q.reference, DARK);
        }
    } else {
        b.para(l.t("Prozentangaben ohne Energiemengen stammen aus den manuellen Eingaben. Die Direktwerte ersetzen keinen Dienstnachweis.","Le percentuali senza energie sono dati manuali. I valori diretti non sostituiscono il bilancio per servizio."),DARK);
    }
    if !r.issues.is_empty() {
        b.para(
            &r.issues
                .iter()
                .map(|k| Summary::issue_text(k, l))
                .collect::<Vec<_>>()
                .join("   /   "),
            AMBER,
        );
    }
    b.para("D.Lgs. 199/2021 · III   /   D.Lgs. 5/2026   /   D.M. 28.10.2025 · 1.4.1   /   Erneuerbare.csv",SLATE);
}
