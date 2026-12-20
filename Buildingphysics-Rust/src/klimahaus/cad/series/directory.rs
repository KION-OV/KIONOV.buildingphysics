//! Offline directory for the drawing set. All links point to files generated
//! here. User-supplied names are displayed as text only.
use super::*;
use std::fmt::Write as _;

const HEADER: &str = r#"<!doctype html>
<html lang="LANG"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; font-src 'self' file:; img-src 'self' file:; base-uri 'none'; form-action 'none'">
<title>TITLE</title>
<style>
@font-face{font-family:Inter;src:url('Verzeichnis/Inter-Regular.ttf')}
@font-face{font-family:Montserrat;src:url('Verzeichnis/Montserrat-SemiBold.ttf');font-weight:600}
*{box-sizing:border-box}
body{margin:0;color:#111827;background:#f7f8fa;font:14px/1.5 Inter,Arial,sans-serif}
header{height:60px;background:white;border-bottom:1px solid #d7dfe8}
header div,main{max-width:1184px;margin:auto;padding:0 24px}
header div{display:flex;align-items:center;height:100%;font-size:18px;color:#112033}
img{width:112px;height:auto}main{padding-bottom:48px}
h1,h2{color:#112033;font:600 30px/1.3 Montserrat,Arial,sans-serif;margin:32px 0 8px;overflow-wrap:anywhere}
h2{font-size:19px;margin:0;padding:20px 20px 12px}
p{margin:8px 0;color:#526278;max-width:88ch}
nav{display:flex;flex-wrap:wrap;gap:8px;margin:20px 0}
a{color:#006f82;text-underline-offset:3px;display:inline-block;padding:8px 4px}
a:hover{color:#112033;background:#edf7f8}
a:focus-visible{outline:2px solid #007f96;outline-offset:1px}
nav a{border:1px solid #d7dfe8;border-radius:9px;padding:8px 16px;background:white}
section{margin-top:24px;background:white;border:1px solid #d7dfe8;border-radius:14px;overflow:hidden}
.scroll{overflow:auto}table{width:100%;border-collapse:collapse;white-space:nowrap}
th,td{text-align:left;padding:4px 12px;border-top:1px solid #d7dfe8}
thead th{font-size:13px;font-weight:normal;background:#f7f8fa;padding:12px}
td:last-child{font-variant-numeric:tabular-nums}th:first-child{padding-left:20px}
td span{color:#914707;display:block;font-size:12px}
footer{padding:4px 16px;border-top:1px solid #d7dfe8}
@media(max-width:680px){header div,main{padding-left:12px;padding-right:12px}h1{font-size:24px}}
@media print{nav,footer{display:none}body{background:white;font:9pt Arial,sans-serif}section{break-before:page;border:0}
section:first-of-type{break-before:auto}.scroll,section{overflow:visible}td,th{white-space:normal;padding:3px}tr{break-inside:avoid}a{padding:1px}main{padding:0}}
</style></head>
<body id="top"><header><div><img src="Verzeichnis/Logo.png" alt="KIONOV">.buildingphysics</div></header>
<main>"#;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(super) fn render(root: &Path, label: &str, sheets: &[Sheet], l: Lang) -> Result<String> {
    let dir = root.join("Verzeichnis");
    fs::create_dir(&dir)?;
    macro_rules! copy {
        ($name:literal) => {
            store::write(
                &dir.join($name),
                include_bytes!(concat!("../../../../assets/", $name)),
            )?
        };
    }
    copy!("Logo.png");
    copy!("Inter-Regular.ttf");
    copy!("Inter-Lizenz.txt");
    copy!("Montserrat-SemiBold.ttf");
    copy!("Montserrat-Lizenz.txt");
    let title = l.t("Planverzeichnis", "Elenco tavole");
    let mut html = HEADER
        .replace("LANG", l.t("de", "it"))
        .replace("TITLE", title);
    let status = l.t(
        "Arbeitsstand · Vor der Einreichung prüfen",
        "Bozza · Verificare prima della consegna",
    );
    let count = sheets.len();
    let mut groups = BTreeMap::<&str, Vec<&Sheet>>::new();
    for row in sheets {
        groups.entry(&row.variant).or_default().push(row);
    }
    writeln!(
        html,
        "<h1>{title} · {}</h1><p>{count} {} · {status}</p>",
        esc(label),
        l.t("Zeichnungen", "tavole")
    )?;
    writeln!(html, "<p>{}</p><nav>", l.t(
        "Die PDFs enthalten die Druckblätter. KIONOV.plan öffnet die Arbeitskopien. Nur Grundrisse und Grundstücke lassen sich nach einer Prüfung ins Modell zurückgeben.",
        "I PDF contengono le tavole da stampare. KIONOV.plan apre le copie di lavoro. Solo piante e lotti possono rientrare nel modello dopo la verifica."))?;
    for (id, rows) in &groups {
        writeln!(
            html,
            r##"<a href="#{id}">{id} · {} ({})</a>"##,
            esc(&rows[0].case),
            rows.len()
        )?;
    }
    writeln!(
        html,
        r#"<a href="Planverzeichnis.csv">{}</a></nav>"#,
        l.t("Liste mit Prüfsummen", "Elenco con impronte")
    )?;
    for (id, rows) in groups {
        writeln!(
            html,
            r#"<section id="{id}"><h2>{id} · {}</h2><div class="scroll" tabindex="0"><table><thead><tr>"#,
            esc(&rows[0].case)
        )?;
        for col in [
            l.t("Plan", "Tavola"),
            l.t("PDF · Seite", "PDF · Pagina"),
            "KIONOV.plan",
            "DXF",
            l.t("Rückgabe ins Modell", "Rientro nel modello"),
            l.t("Blatt in KIONOV.plan", "Foglio in KIONOV.plan"),
        ] {
            write!(html, r#"<th scope="col">{col}</th>"#)?;
        }
        html.push_str("</tr></thead><tbody>");
        for row in rows {
            let code = &row.code;
            write!(html, r#"<tr><th scope="row">{code}</th><td>"#)?;
            let book = row
                .pdf
                .rsplit('/')
                .next()
                .context("PDF")?
                .trim_end_matches(".pdf");
            for n in &row.pdf_pages {
                write!(html, r#"<a href="{}#page={n}">{book} · {n}</a> "#, row.pdf)?;
            }
            let ext = if row.native_sha256.is_some() {
                ".kplan"
            } else {
                ".json"
            };
            write!(
                html,
                r#"</td><td><a href="{}">{code}{ext}</a></td><td><a aria-label="{code} DXF" href="{}">DXF</a></td>"#,
                row.working_file(),
                row.dxf
            )?;
            write!(
                html,
                "<td>{}</td><td>{} · 1:{}",
                row.return_to_model.label(l),
                row.paper,
                row.scale
            )?;
            if row.native_print_preview != Some(true) {
                write!(html, "<span>{}</span>", row.preview_label(l))?;
            }
            html.push_str("</td></tr>\n");
        }
        writeln!(
            html,
            r##"</tbody></table></div><footer><a href="#top">{}</a></footer></section>"##,
            l.t("Zum Anfang", "Torna in alto")
        )?;
    }
    html.push_str("</main></body></html>\n");
    Ok(html)
}
