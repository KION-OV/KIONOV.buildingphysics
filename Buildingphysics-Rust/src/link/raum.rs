//! Geometrie aus der vom installierten PLAN-Reader geprüften Transaktion.
//! Die Berechnungsvariante darf eigene Maße haben. Der Dateistand bleibt separat.
use crate::{plan::Revision, study::Study};
use ansicht3d::plan::{Grundlage, Zeile};
use anyhow::{Context, Result, ensure};
use serde_json::Value;

#[derive(Clone, Debug)]
pub(crate) struct Original {
    pub daten: Grundlage,
    pub version: String,
    pub modell: String,
    pub revision: Revision,
}

impl Original {
    pub fn stand<'a>(&'a self, s: &'a Study) -> Result<(&'a str, &'a str, &'a str, &'a str)> {
        let link = s.link.as_ref().context("PLAN")?;
        ensure!(
            link.issue.is_none()
                && link.revision == self.revision.number
                && s.project.uid == link.base.uid
                && Revision::of(&s.project).as_ref() == Some(&self.revision),
            "PLAN-Stand geändert / Versione PLAN modificata"
        );
        let stand = (
            s.project.uid.as_str(),
            self.modell.as_str(),
            self.version.as_str(),
            self.revision.digest.as_str(),
        );
        self.daten
            .abgleichen(stand.0, stand.1, stand.2, stand.3)
            .map_err(anyhow::Error::msg)?;
        Ok(stand)
    }
}

/// Es werden weder Projektdatei noch Rechte ein zweites Mal geöffnet.
pub(super) fn lesen(
    tx: &rusqlite::Transaction<'_>,
    data: &Value,
    json: &Value,
) -> Result<Original> {
    let revision = Revision::parse(&data["commit"]).context("Planrevision / Revisione")?;
    let version = format!(
        "{} · Stand {}",
        json["book"]["meta"]["revision"]
            .as_str()
            .unwrap_or_default(),
        revision.number
    );
    let mut stmt = tx.prepare(
        "SELECT token,storey,local_id,kind,host,body FROM objects ORDER BY token COLLATE BINARY",
    )?;
    let mut rows = stmt.query([])?;
    let mut liste = Vec::new();
    let mut gesamt = 0usize;
    while let Some(row) = rows.next()? {
        let daten: Vec<u8> = row.get(5)?;
        gesamt += daten.len();
        ensure!(
            liste.len() < 1_000_000 && daten.len() <= 4096 && gesamt <= 256 * 1024 * 1024,
            "KIONOV.plan · Modellgröße / Dimensioni modello"
        );
        liste.push((
            row.get::<_, String>(0)?,
            row.get::<_, u32>(1)?,
            row.get::<_, u32>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
            daten,
        ));
    }
    let daten = Grundlage::kplan(
        &serde_json::to_vec(json)?,
        liste
            .iter()
            .map(|(token, geschoss, lokal, klasse, wand, daten)| Zeile {
                token,
                geschoss: *geschoss,
                lokal: *lokal,
                klasse,
                wand: wand.as_deref(),
                daten,
            }),
        revision.number,
        &revision.digest,
    );
    Ok(Original {
        daten,
        version,
        modell: json["modelId"]
            .as_str()
            .or_else(|| json["book"]["meta"]["modelId"].as_str())
            .or_else(|| data["meta"]["uid"].as_str())
            .context("PLAN-ID")?
            .to_owned(),
        revision,
    })
}

pub(crate) fn abgleich() -> Result<()> {
    let dateien = std::env::args_os()
        .skip(1)
        .filter(|a| a != "--plan-3d" && a != "--check")
        .collect::<Vec<_>>();
    ensure!(
        dateien.len() == 1,
        "KIONOV.buildingphysics --plan-3d --check Projekt.kplan"
    );
    let pfad = std::path::absolute(&dateien[0])?;
    let (bericht, _) = super::checked_project(&pfad, |tx, data, json, _| {
        let o = lesen(tx, &data, &json)?;
        let projekt = data["meta"]["uid"].as_str().context("PLAN-ID")?;
        let g = o
            .daten
            .abgleichen(projekt, &o.modell, &o.version, &o.revision.digest)
            .map_err(anyhow::Error::msg)?;
        g.pruefbericht().map_err(anyhow::Error::msg)
    })?;
    println!("{bericht}");
    Ok(())
}
