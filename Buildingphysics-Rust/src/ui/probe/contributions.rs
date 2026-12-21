use super::station::reveal;
use super::*;

#[test]
#[ignore = "synthetic Nature systems study and local unmodified template"]
fn klimahaus_137_icc_drilldown() -> Result<()> {
    let source = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let pin = store::file_hash(&source)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    for (l, tag, idx, code, total, score) in [
        (Lang::De, "DE", 1, "BP01@2", "141,06", "ICC 514"),
        (Lang::It, "IT", 0, "BP01@1", "140,29", "ICC 389"),
    ] {
        let mut study = Study::open(&source)?;
        study.lang = l;
        study.selected = idx;
        ensure!(study.project.sample && study.project.cases.len() == 2);
        // No Excel file is required for the local take-off.
        for c in &mut study.project.cases {
            c.kh_static.as_mut().context("KlimaHaus")?.reference = None;
        }
        let before = study.case().kh_static.clone();
        let mut q = Rig::new(study);
        q.width = 1440;
        q.height = 980;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, l.t("Rechenklasse", "Classe di calcolo"), 160)?;
        let click = |q: &mut Rig, label: &str| -> Result<()> {
            reveal(q, label)?;
            q.click_label(label)?;
            q.idle();
            q.idle();
            Ok(())
        };
        let includes = |q: &Rig, name: &str| q.labels.iter().any(|(s, _)| s.contains(name));
        click(&mut q, l.t("Jahresbilanz", "Bilancio annuale"))?;
        click(&mut q, l.t("Ökobilanz im Detail", "Bilancio ambientale"))?;
        q.save(&dir, &format!("ICC-{tag}-Bilanz"))?;
        click(&mut q, l.t("ICC nach Produkt", "ICC per prodotto"))?;
        q.save(&dir, &format!("ICC-{tag}"))?;
        ensure!(
            includes(&q, score) && includes(&q, total) && includes(&q, code),
            "ICC {tag}"
        );
        ensure!(includes(
            &q,
            l.t("264 Punkte über 250", "139 punti sopra 250")
        ));
        click(&mut q, "GWP")?;
        ensure!(includes(&q, "kg CO₂e"));
        click(&mut q, "AP")?;
        ensure!(includes(&q, "kg SO₂e"));
        click(&mut q, "PENRT")?;
        ensure!(includes(&q, "MJ"));
        click(&mut q, "ICC")?;
        q.width = 660;
        q.height = 730;
        q.idle();
        q.idle();
        q.save(&dir, &format!("ICC-{tag}-660"))?;
        click(&mut q, code)?;
        q.save(&dir, &format!("ICC-{tag}-Schichten"))?;
        let title = "Stahlbeton / Calcestruzzo armato";
        click(&mut q, title)?;
        q.save(&dir, &format!("ICC-{tag}-Stahlbeton"))?;
        ensure!(includes(&q, code) && includes(&q, "1!H43"));
        click(&mut q, l.t("Zurück zur Liste", "Torna all’elenco"))?;
        click(&mut q, l.t("Alle Produkte", "Tutti i prodotti"))?;
        ensure!(includes(&q, score) && includes(&q, total));
        click(&mut q, code)?;
        click(&mut q, title)?;
        click(
            &mut q,
            l.t("Produktdaten bearbeiten", "Modifica dati prodotto"),
        )?;
        kh_wait_for(&mut q, l.t("Produkt und Quelle", "Prodotto e fonte"), 6)?;
        ensure!(includes(&q, code));
        q.save(&dir, &format!("ICC-{tag}-Eingabe"))?;
        ensure!(q.app.study.case().kh_static == before);
        ensure!(store::file_hash(&source)? == pin);
    }
    Ok(())
}
