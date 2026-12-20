use super::*;
use kh::review::generator::{self as data, Summary, Survey};
pub(super) fn append(b: &mut Book, cfg: &Survey, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    if s.units.is_empty() {
        return;
    }
    b.page(l.t(
        "Anlagenprüfung   /   Wärmeerzeuger",
        "Verifica impianti   /   Generatori",
    ));
    let label = if s.new {
        "6.1"
    } else if s.repair {
        "7.1 · R"
    } else {
        "7.1"
    };
    b.para(
        &format!(
            "{} · {label}   /   {} {}   /   {} {} W/m²",
            l.t("Anlage 8", "Allegato 8"),
            l.t("Klimazone", "Zona climatica"),
            s.zone,
            l.t("Spezifische Heizlast", "Carico termico specifico"),
            number(l, s.heating_load)
        ),
        PET,
    );
    b.para(l.t("Prüfung der im Rechenblatt aktiven Geräte und der separat angegebenen Erzeuger. Empfehlungen sind von den Mindestanforderungen getrennt. Belege fachlich prüfen.","Verifica dei dispositivi attivi nel foglio e dei generatori indicati separatamente. Consigli separati dai requisiti minimi. Verificare i documenti."),SLATE);
    if !cfg.reference.is_empty() {
        b.para(&cfg.reference, DARK);
    }
    for v in &s.units {
        b.space(180.);
        let q = cfg.units.get(&v.id).cloned().unwrap_or_default();
        let kind = if v.id == "R" {
            l.t("Einzelangaben", "Dati singoli")
        } else {
            v.kind.label(l)
        };
        b.sub(&format!("{}   /   {}", v.id, kind));
        if v.id != "R" {
            let origin = if data::extra(&v.id) {
                l.t("Zusatzgerät", "Apparecchio aggiuntivo")
            } else {
                v.slot.as_str()
            };
            let kw = v
                .rated
                .map_or(String::new(), |n| format!("   ·   {} kW", l.num(n, 2)));
            b.para(
                &format!("{origin}   ·   {}{kw}   {}", v.stage.label(l), q.installed),
                DARK,
            );
            if !q.title.is_empty() {
                b.para(&q.title, SLATE);
            }
            if !q.reference.is_empty() {
                b.para(&q.reference, SLATE);
            }
        }
        if !v.points.is_empty() {
            b.space(122.);
            b.para(
                &format!(
                    "{} · {}   /   {}",
                    v.medium.label(l),
                    v.sink.label(l),
                    q.source.label(l)
                ),
                PET,
            );
            let head = [
                l.t("Feld", "Campo"),
                l.t("Quelle °C", "Fonte °C"),
                l.t("Abgabe °C", "Uscita °C"),
                l.t("Eingabe", "Input"),
                l.t("COP oder GUE in Bilanz", "COP o GUE nel bilancio"),
            ];
            let widths = [70., 90., 90., 90., 177.];
            b.row(&head, &widths, true);
            let f = |v: Option<f64>| v.map_or_else(|| "–".into(), |x| l.num(x, 3));
            for p in &v.points {
                b.wrapped_row(
                    &head,
                    &widths,
                    &[
                        p.address.rsplit('!').next().unwrap_or_default(),
                        &number(l, p.source),
                        &number(l, p.delivery),
                        &f(p.input),
                        &f(p.effective),
                    ],
                    0.,
                );
            }
            b.y += 5.;
        }
        if v.checks.is_empty() {
            continue;
        }
        let head = [
            l.t("Kriterium", "Criterio"),
            l.t("Wert und Grenze", "Valore e limite"),
            "Status",
            l.t("Bezug", "Rif."),
        ];
        let widths = [224., 115., 100., 78.];
        b.space(53.);
        b.row(&head, &widths, true);
        for f in &v.checks {
            let val = if matches!(f.value.as_str(), "✓" | "×" | "") {
                "–"
            } else {
                f.value.as_str()
            };
            let status = f
                .outcome
                .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l));
            b.wrapped_row(&head, &widths, &[f.label(l), val, status, &f.section], 0.);
        }
    }
}
