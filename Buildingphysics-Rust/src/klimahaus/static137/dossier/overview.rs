//! Read-only overview of the same results and evidence as the frozen dossier.
//! Only known output paths and internally assigned V01, V02, … are linked.
use super::*;
use crate::klimahaus::offline::{esc, write_assets};
use review::Outcome;
use std::fmt::Write as _;

pub(super) const FILE: &str = "Pruefstand.html";

#[derive(Default)]
pub(super) struct Overview {
    rows: String,
    sections: String,
}

fn number(l: Lang, n: Option<f64>) -> String {
    n.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".to_owned())
}

fn links(html: &mut String, root: &Path, tag: &str, list: &[(String, &str)]) -> Result<()> {
    write!(html, "<{tag} class=\"links\">")?;
    for (name, label) in list {
        if root.join(name).is_file() {
            write!(html, "<a href=\"{}\">{}</a>", esc(name), esc(label))?;
        }
    }
    write!(html, "</{tag}>")?;
    Ok(())
}

fn findings(html: &mut String, r: &ResultSet, l: Lang) -> Result<()> {
    for outcome in [
        Outcome::Failed,
        Outcome::Missing,
        Outcome::Document,
        Outcome::Review,
        Outcome::Exception,
        Outcome::Met,
    ] {
        let group = r.review.checks.iter().filter(|x| x.outcome == outcome);
        let count = group.clone().count();
        if count == 0 {
            continue;
        }
        let (open, color) = match outcome {
            Outcome::Failed => (" open", "bad"),
            Outcome::Met => ("", "ok"),
            _ => ("", "warn"),
        };
        write!(
            html,
            r#"<details{open}><summary class="{color}">{} · {count}</summary>
<table class="list"><thead><tr><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>"#,
            outcome.label(l),
            l.t("Anforderung", "Requisito"),
            l.t("Wert und Maßstab", "Valore e criterio"),
            l.t("Quelle", "Fonte")
        )?;
        for item in group {
            write!(
                html,
                "<tr><th scope=\"row\">{}</th><td>{}</td><td>{} {}</td></tr>",
                esc(item.label(l)),
                esc(&item.value),
                esc(&item.source),
                esc(&item.section)
            )?;
        }
        html.push_str("</tbody></table></details>");
    }
    if !r.issues.is_empty() || !r.errors.is_empty() {
        write!(
            html,
            "<details><summary class=\"warn\">{} · {}</summary><ul>",
            l.t("Rechenhinweise", "Avvisi di calcolo"),
            r.issues.len() + r.errors.len()
        )?;
        for k in &r.issues {
            write!(html, "<li>{}</li>", esc(&issue(l, k)))?;
        }
        for (k, v) in &r.errors {
            write!(html, "<li>{} · {}</li>", esc(k), esc(v))?;
        }
        html.push_str("</ul></details>");
    }
    Ok(())
}

fn comparison(html: &mut String, key: &str, a: Option<&Comparison>, l: Lang) -> Result<()> {
    let Some(a) = a else {
        write!(
            html,
            r#"<p><span id="{key}-comparison">{}</span></p>"#,
            l.t(
                "Kein Vergleich mit Excel geladen",
                "Nessun confronto con Excel caricato"
            )
        )?;
        return Ok(());
    };
    let (state, label) = if a.matches() {
        (
            "ok",
            l.t(
                "Excel-Abgleich stimmt überein",
                "Confronto con Excel riuscito",
            ),
        )
    } else if a.control_agrees() {
        (
            "warn",
            l.t(
                "Nur die Kontrollrechnung stimmt überein",
                "Solo il calcolo di controllo coincide",
            ),
        )
    } else {
        (
            "bad",
            l.t("Excel-Abgleich prüfen", "Verificare il confronto con Excel"),
        )
    };
    write!(
        html,
        r#"<p><span id="{key}-comparison" class="{state}">{label} · {} {}</span></p>"#,
        a.results.len(),
        l.t("Ergebnisfelder verglichen", "risultati confrontati")
    )?;
    if let Some(cells) = &a.cells {
        let d = &cells.total;
        write!(
            html,
            "<p>{} {} · {} {} · {} {}.</p>",
            d.evaluated,
            l.t("Formelpositionen", "celle con formula"),
            d.changed,
            l.t("geändert", "modificate"),
            d.same_errors,
            l.t(
                "übereinstimmende Fehlerzustände ohne Zahlenwert",
                "errori coincidenti privi di valore numerico"
            )
        )?;
    }
    write!(
        html,
        "<p>Excel · SHA-256<br><code>{}</code></p>",
        esc(&a.source_sha256)
    )?;
    Ok(())
}

fn energy(html: &mut String, key: &str, annual: methods::Annual, l: Lang) -> Result<()> {
    let heading = l.t("Jahresbedarf", "Fabbisogno annuo");
    let local = l.t("Statik", "Statico");
    let hourly = l.t("Stundenrechnung", "Calcolo orario");
    write!(
        html,
        r#"<h3>{heading}</h3>
<div class="scroll" tabindex="0" role="region" aria-label="{heading}"><table><thead>
<tr><th scope="col">kWh/a</th><th scope="col">{local}</th>
<th scope="col">ProCasaClima {VERSION}</th><th scope="col">{hourly}</th></tr></thead><tbody>"#
    )?;
    for row in annual.items {
        let v = row.energy;
        let id = v.id;
        write!(
            html,
            r#"<tr><th scope="row" data-label="kWh/a">{}</th>
<td id="{key}-{id}-static" data-label="{local}">{}</td>
<td id="{key}-{id}-excel" data-label="ProCasaClima {VERSION}">{}</td>
<td id="{key}-{id}-hourly" data-label="{hourly}">{}</td></tr>"#,
            v.label(l),
            number(l, v.local),
            number(l, v.excel),
            number(l, v.hourly)
        )?;
    }
    html.push_str("</tbody></table></div>");
    if let Some(hours) = annual.hours {
        write!(
            html,
            "<p>{hours} h · {}. {}</p>",
            annual.place.label(l),
            l.t(
                "Wetter, Wärmebrücken, Lüftung und Rechenverfahren können abweichen.",
                "Meteo, ponti termici, ventilazione e metodo di calcolo possono differire."
            )
        )?;
    } else {
        write!(
            html,
            "<p>{}</p>",
            l.t(
                "Für diesen Stand liegt kein passender Jahreslauf im Stundenmodell vor.",
                "Per questa versione non è disponibile un calcolo orario annuale corrispondente."
            )
        )?;
    }
    Ok(())
}

pub(super) struct Variant<'a> {
    pub(super) root: &'a Path,
    pub(super) study: &'a Study,
    pub(super) ordinal: usize,
    pub(super) result: &'a ResultSet,
    pub(super) source: Option<&'a Comparison>,
    pub(super) fem: Option<&'a review::joint::numerical::output::Coverage>,
    pub(super) l: Lang,
}

fn headings(l: Lang) -> [&'static str; 8] {
    [
        l.t("Variante", "Variante"),
        l.t("Rechenklasse", "Classe di calcolo"),
        l.t("Heizwärme kWh/a", "Riscaldamento kWh/a"),
        l.t("Sensible Kühlung kWh/a", "Raffrescamento sensibile kWh/a"),
        l.t("Gesamtkosten €", "Costo globale €"),
        l.t("Jahre", "Anni"),
        l.t("Verfehlt", "Non conformi"),
        l.t("Offen", "Da verificare"),
    ]
}

impl Overview {
    pub(super) fn add(&mut self, data: Variant<'_>) -> Result<()> {
        let Variant {
            root,
            study,
            ordinal,
            result: r,
            source,
            fem,
            l,
        } = data;
        let key = format!("V{:02}", ordinal + 1);
        let name = esc(&r.variant);
        let checks = &r.review.checks;
        let failed = checks
            .iter()
            .filter(|x| x.outcome == Outcome::Failed)
            .count();
        let pending = checks
            .iter()
            .filter(|x| !matches!(x.outcome, Outcome::Met | Outcome::Failed))
            .count();
        let cost = r.review.economics.as_ref().filter(|b| b.entered());
        let class = if failed > 0 { "bad" } else { "" };
        let [variant, rating, heat, cool, total, years, fail, open] = headings(l);
        write!(
            self.rows,
            r##"<tr><th scope="row" data-label="{variant}"><a href="#{key}">{name}</a></th>
<td id="{key}-class" data-label="{rating}">{}</td>
<td id="{key}-heat" data-label="{heat}">{}</td>
<td id="{key}-cool" data-label="{cool}">{}</td>
<td id="{key}-cost" data-label="{total}">{}</td>
<td data-label="{years}">{}</td>
<td id="{key}-failed" data-label="{fail}" class="{class}">{failed}</td>
<td id="{key}-open" data-label="{open}">{pending}</td></tr>"##,
            esc(&r.string("rating")),
            number(l, r.num("heat")),
            number(l, r.num("cool")),
            number(l, cost.and_then(|b| b.total)),
            cost.and_then(|b| b.years)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "–".into())
        )?;
        let out = &mut self.sections;
        write!(
            out,
            r#"<section id="{key}"><h2 id="{key}-name">{} {name} · {key}</h2>"#,
            l.t("Variante", "Variante")
        )?;
        if r.example {
            write!(
                out,
                "<p class=\"warn\">{}</p>",
                l.t(
                    "Beispiel mit angenommenen Eingaben",
                    "Esempio con dati ipotetici"
                )
            )?;
        }
        let calc = format!("Berechnung/{key}");
        let plans = format!("Plaene/{key}");
        links(
            out,
            root,
            "nav",
            &[
                (
                    format!("{calc}/Berechnung.pdf"),
                    l.t("Berechnung", "Calcolo"),
                ),
                (
                    format!("{plans}/Einreichplan.pdf"),
                    l.t("Einreichplan", "Tavola di certificazione"),
                ),
                (
                    format!("{plans}/Anschluesse.pdf"),
                    l.t("Anschlüsse", "Nodi costruttivi"),
                ),
                (
                    format!("{plans}/KlimaHaus.pdf"),
                    l.t("Planblätter", "Tavole"),
                ),
                (
                    format!("{calc}/FEM/FEM.pdf"),
                    l.t("Temperaturen", "Temperature"),
                ),
                (
                    format!("Belege/{key}/Unterlagen.csv"),
                    l.t("Unterlagen · CSV", "Documenti · CSV"),
                ),
            ],
        )?;
        energy(out, &key, methods::annual(study, ordinal, r, source), l)?;
        comparison(out, &key, source, l)?;
        if cost.is_some_and(|b| !b.complete()) {
            write!(
                out,
                "<p class=\"warn\">{}</p>",
                l.t(
                    "Kostenansatz unvollständig. Vor einem Vergleich die Annahmen prüfen.",
                    "Costi incompleti. Verificare le ipotesi prima del confronto."
                )
            )?;
        }
        links(
            out,
            root,
            "div",
            &[
                (
                    format!("{calc}/Methodenvergleich.csv"),
                    l.t("Rechenwege · CSV", "Metodi di calcolo · CSV"),
                ),
                (
                    format!("{calc}/Methodenansaetze.csv"),
                    l.t("Ansätze · CSV", "Ipotesi · CSV"),
                ),
                (
                    format!("{calc}/ProCasaClima/Abgleich.csv"),
                    l.t("Excel-Abgleich · CSV", "Confronto Excel · CSV"),
                ),
                (
                    format!("{calc}/Kostenannahmen.csv"),
                    l.t("Kostenannahmen · CSV", "Ipotesi sui costi · CSV"),
                ),
                (
                    format!("{plans}/Einreichplan/KH-00-01.dxf"),
                    l.t("Einreichplan · DXF", "Tavola di certificazione · DXF"),
                ),
            ],
        )?;
        if let Some(f) = fem {
            let level = if f.below_minimum > 0 || f.below_a11 > 0 {
                "bad"
            } else {
                "warn"
            };
            let count = |below: usize, checked: usize| {
                if checked == 0 {
                    l.t("kein Vergleich", "nessun confronto").to_string()
                } else {
                    format!("{below}/{checked}")
                }
            };
            write!(out,r#"<h3>{}</h3><p>{} {}/{} · {} {}.</p>
<p class="{level}">{} {} · A.11 {}.</p><p>{}</p>"#,
                l.t("Oberflächentemperatur","Temperatura superficiale"),
                l.t("Berechnete Anschlüsse","Nodi calcolati"), f.calculated,f.positions,
                l.t("Konvergiert","Convergenti"),count(f.converged,f.calculated),
                l.t("Unter Grenzwert","Sotto il limite"),count(f.below_minimum,f.compared),count(f.below_a11,f.a11_compared),
                l.t("2D-Vorprüfung. Die Werte ändern den Ansatz der Wärmebrücken in der Jahresbilanz nicht.",
                    "Preverifica 2D. I valori non modificano i ponti termici nel bilancio annuale."))?;
        }
        write!(
            out,
            "<h3>{}</h3>",
            l.t("Anforderungen und Belege", "Requisiti e allegati")
        )?;
        findings(out, r, l)?;
        write!(
            out,
            r##"<p>{} · SHA-256<br><code>{}</code></p><div class="links"><a href="#top">{}</a></div></section>"##,
            l.t("Eingaben", "Dati"),
            esc(&r.input_sha256),
            l.t("Zur Übersicht", "Torna al riepilogo")
        )?;
        Ok(())
    }

    pub(super) fn save(self, root: &Path, project: &str, l: Lang) -> Result<()> {
        write_assets(root)?;
        let mut html = String::new();
        let title = l.t("KlimaHaus · Projektmappe", "CasaClima · Dossier");
        let table = l.t("Variantenvergleich", "Confronto varianti");
        write!(html,r#"<!doctype html>
<html lang="{}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; font-src 'self' file:; img-src 'self' file:; base-uri 'none'; form-action 'none'">
<title>{title} · {}</title><style>{}</style></head>
<body id="top"><header><div><img src="Verzeichnis/Logo.png" alt="KIONOV">.buildingphysics<span>{title}</span></div></header>
<main><div class="intro"><p class="warn">{}</p><h1 id="project">{}</h1><p>{}</p></div>
<section><h2>{table}</h2><div class="scroll" tabindex="0" role="region" aria-label="{table}">
<table><thead><tr>"#,l.t("de","it"),esc(project),include_str!("overview.css"),
            l.t("Arbeitsstand · Keine Zertifizierung","Bozza · Nessuna certificazione"),esc(project),
            l.t("Wähle die Variante für Pläne, Excel-Abgleich und offene Nachweise. Auch bei gleichen Ergebnissen müssen die fachlichen Anforderungen geprüft werden.",
                "Scegli una variante per le tavole, il confronto con Excel e gli allegati mancanti. Anche se i risultati coincidono, verifica i requisiti tecnici."))?;
        for label in headings(l) {
            write!(html, "<th scope=\"col\">{label}</th>")?;
        }
        write!(html,"</tr></thead><tbody>{}</tbody></table></div><p>{}</p>",self.rows,
            l.t("Die Tabelle zeigt die lokale Statik. Ein Strich steht für einen fehlenden Wert. Kosten nur bei gleicher Laufzeit und Kostenbasis vergleichen.",
                "La tabella riporta il calcolo statico locale. Un trattino indica un dato assente. Confronta i costi solo a parità di durata e ipotesi."))?;
        links(
            &mut html,
            root,
            "div",
            &[
                (
                    "Berechnung/Jahreswerte.csv".into(),
                    l.t("Jahreswerte · CSV", "Valori annui · CSV"),
                ),
                (
                    "Berechnung/Kostenvergleich.csv".into(),
                    l.t("Kostenvergleich · CSV", "Confronto costi · CSV"),
                ),
                (
                    STATUS.into(),
                    l.t("Prüfstand · JSON", "Stato delle verifiche · JSON"),
                ),
            ],
        )?;
        write!(
            html,
            "</section>{}<footer><p>KIONOV.buildingphysics {} · ProCasaClima {VERSION}</p></footer></main></body></html>",
            self.sections,
            env!("CARGO_PKG_VERSION")
        )?;
        store::write(&root.join(FILE), html.as_bytes())?;
        Ok(())
    }
}
