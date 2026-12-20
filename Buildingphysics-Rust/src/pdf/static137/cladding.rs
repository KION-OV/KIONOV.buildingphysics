//! Physical make-up, excluded mass and the two independent resistance bounds.
use super::*;
use kh::cladding::Summary;

pub(super) fn append(b: &mut Book, summary: Option<&Summary>, l: Lang) {
    let Some(s) = summary.filter(|q| q.active()) else {
        return;
    };
    b.page(l.t(
        "Hinterlüftung   /   Schichtgrenzen",
        "Strati ventilati   /   Limiti termici",
    ));
    b.para(l.t("Die Ökobilanz erfasst alle Schichten, auch Ergänzungen außerhalb der Hinterlüftung. Die Zuordnung verändert keine Außenmaße im Modell.","Il bilancio ambientale comprende tutti gli strati, anche le integrazioni oltre la ventilazione. L’assegnazione conserva le dimensioni esterne del modello."), SLATE);
    if !s.verified() {
        b.para(l.t("Zuordnung prüfen. Manuelle Einzelmarkierungen gelten nur im Rechenblatt. Der Stundenlauf nutzt die Schichtgrenze des Modells.","Verificare l’assegnazione. Le singole caselle manuali valgono solo nel foglio di calcolo. Il calcolo orario usa il limite termico del modello."),AMBER);
    }
    let h = [
        l.t("Bauteil", "Elemento"),
        "Rsi",
        "Rse",
        "R'",
        "R''",
        "U",
        "Z19",
        "%",
    ];
    let cols = [128., 45., 45., 65., 65., 68., 55., 46.];
    b.row(&h, &cols, true);
    let num =
        |x: Option<f64>, decimals| x.map(|v| l.num(v, decimals)).unwrap_or_else(|| "–".into());
    for q in s.rows.iter().filter(|q| q.active()) {
        let r = q.resistance;
        b.wrapped_row(
            &h,
            &cols,
            &[
                &q.key,
                &num(r.map(|r| r.rsi), 2),
                &num(r.map(|r| r.rse), 2),
                &num(r.map(|r| r.upper), 4),
                &num(r.map(|r| r.lower), 4),
                &num(r.map(|r| r.u), 5),
                &num(q.program, 3),
                &num(r.map(|r| r.error_percent), 2),
            ],
            0.,
        );
    }
    b.para(l.t("R in m²K/W. R' über parallele Pfade, R'' über die Schichten. U = 2 / (R' + R'') in W/(m²K). Z19 zeigt den gerundeten Wert aus ProCasaClima. Die letzte Spalte zeigt den halben Abstand der Grenzen in Prozent des Mittelwerts.","R in m²K/W. R' per percorsi paralleli, R'' per strati. U = 2 / (R' + R'') in W/(m²K). Z19 indica il valore arrotondato di ProCasaClima. L’ultima colonna mostra la semidifferenza tra i limiti in percentuale della media."),SLATE);
    for q in s.rows.iter().filter(|q| q.active()) {
        b.space(90. + q.layers.len() as f32 * 21.);
        b.sub(&format!(
            "{}   /   {} {}    /    {} {}",
            q.key,
            l.t("Blatt", "Foglio"),
            q.sheet,
            l.t("Typ", "Tipo"),
            q.code
        ));
        b.para(
            &format!(
                "{} {} mm    /    {} {} mm    /    {} {} kg/m²",
                l.t("Gesamt", "Totale"),
                l.num(q.full_mm(), 2),
                l.t("Thermisch", "Termico"),
                l.num(q.thermal_mm(), 2),
                l.t("Außerhalb", "Oltre il limite"),
                l.num(q.outside_mass(), 3)
            ),
            if q.check() { SLATE } else { AMBER },
        );
        if !q.check() {
            b.para(
                l.t(
                    "Typ, markierte Schichten und U-Wert kontrollieren.",
                    "Controllare il tipo, gli strati selezionati e la trasmittanza.",
                ),
                AMBER,
            );
        }
        let h = [
            l.t("Außen nach innen", "Da esterno a interno"),
            "mm",
            "kg/m²",
            l.t("Zuordnung", "Assegnazione"),
            l.t("Dicke / Feld", "Spessore / cella"),
        ];
        let cols = [196., 52., 64., 104., 101.];
        b.row(&h, &cols, true);
        for layer in &q.layers {
            let name = layer
                .name
                .split(" + ")
                .map(|part| {
                    part.split_once(" / ")
                        .map(|(de, it)| l.t(de, it))
                        .unwrap_or(part)
                })
                .collect::<Vec<_>>()
                .join(" + ");
            let scope = if layer.extra {
                l.t("Ergänzung", "Integrazione")
            } else if layer.excluded {
                l.t("Außerhalb", "Oltre il limite")
            } else {
                l.t("Thermisch", "Termico")
            };
            let field = |raw: &str| raw.split('!').next_back().unwrap_or(raw).to_string();
            b.wrapped_row(
                &h,
                &cols,
                &[
                    &name,
                    &l.num(layer.mm, 2),
                    &l.num(layer.kg_m2, 3),
                    scope,
                    &format!("{} / {}", field(&layer.thickness), field(&layer.field)),
                ],
                0.,
            );
        }
    }
    b.para(l.t("Schichtgrenzen.csv enthält alle geprüften Schichten und Produkt-IDs.","Schichtgrenzen.csv riporta tutti gli strati verificati e gli identificativi dei prodotti."), SLATE);
}
