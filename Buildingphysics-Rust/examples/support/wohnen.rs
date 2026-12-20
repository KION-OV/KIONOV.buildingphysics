//! Two flat-roof studies of the synthetic residential building. Never update
//! a source study or transfer a saved Excel reference to a new geometry.
use super::{bp, dach};
use anyhow::{Context, Result, ensure};
use bp::{
    klimahaus::{
        derive,
        static137::{
            self, Input,
            review::sun::{Device, Kind},
        },
    },
    model::Case,
    study::Study,
};
use std::path::Path;

fn design(c: &mut Case) -> Result<()> {
    // Change the actual assigned products. All calculations, geometry and
    // drawings have to see the same thicknesses and window properties.
    let mut parts = c.parts.clone();
    for key in ["BP01@1", "DA02@1", "FE01@1", "FE02@1", "FE03@1"] {
        let mut next = parts
            .products
            .get(key)
            .with_context(|| key.to_owned())?
            .clone();
        let p = &mut next.part;
        p.source = "Entwurf am Hof / Progetto al maso · Beispiel / Esempio".into();
        p.revision += 1;
        p.r_db = None;
        p.ln_db = None;
        p.acoustic_source = None;
        match key {
            "BP01@1" | "DA02@1" => {
                let (material, old, mm) = if key == "BP01@1" {
                    ("X", 140., 240.)
                } else {
                    ("M", 220., 340.)
                };
                let layer = p
                    .layers
                    .iter_mut()
                    .find(|l| l.material == material)
                    .context("Dämmung / Isolamento")?;
                ensure!((layer.mm - old).abs() < 1e-8, "{key}");
                layer.mm = mm;
            }
            _ => {
                let window = p.window.as_mut().context("Fenster / Finestra")?;
                window.ug = 0.58;
                window.uf = 0.95;
                window.edge_psi = 0.032;
                window.declared_uw = None;
                p.opening_alpha = None;
            }
        }
        let targets = parts
            .assignments
            .iter()
            .filter(|(_, name)| name.as_str() == key)
            .map(|(id, _)| id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        ensure!(!targets.is_empty(), "{key}");
        parts
            .apply(&c.model.assignment_targets(), &targets, Some(&next))
            .map_err(anyhow::Error::msg)?;
    }
    c.set_parts(parts)?;
    Ok(())
}

pub fn build(source: &Path, improved: bool) -> Result<Study> {
    let s = dach::slabs(source)?;
    ensure!(
        s.project.weather.hours.len() == 8760,
        "Wetterjahr / Anno meteo"
    );
    let mut s = configure(s, improved)?;
    s.preset()?;
    Ok(s)
}

/// The caller checks the weather source and computes the final records once.
pub fn configure(mut s: Study, improved: bool) -> Result<Study> {
    let p = &s.project;
    ensure!(
        s.link.is_none()
            && p.site.country == "IT"
            && p.site.city == "Bolzano"
            && p.site.kind == "new"
            && p.site.use_case == "residential"
            && p.site.oriented
            && p.site.north.abs() < 1e-9
            && p.cases.len() == 2
            && p.cases[0].name == "A"
            && p.cases[1].name == "B"
            && p.cases.iter().all(|c| c.per_zone.is_empty()),
        "Haus am Hof · Bozen / Casa al maso · Bolzano"
    );
    s.project.name = if improved {
        "Haus am Hof · Entwurf / Casa al maso · Progetto"
    } else {
        "Haus am Hof · Außenmaße / Casa al maso · Misure esterne"
    }
    .into();
    s.selected = usize::from(improved);
    static137::apply(
        &mut s,
        include_bytes!("../../Beispiel/KlimaHaus-Wohnen-Aussen.json"),
    )?;
    for c in &mut s.project.cases {
        // The hourly solver counts people per zone. The workbook counts
        // people in the whole unit. Model the same four occupants here.
        ensure!(c.model.zones.len() == 9, "Zonen / Zone");
        c.usage.occupancy = 4. / c.model.zones.len() as f64;
    }
    if improved {
        design(&mut s.project.cases[1])?;
        for c in &mut s.project.cases {
            let v: f64 = c.model.zones.iter().map(|z| z.volume).sum();
            ensure!((v - 439.6031).abs() < 1e-6, "V");
            c.usage.air_change = 160. / v;
            c.usage.recovery = 0.80;
            let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
            for (addr, value) in [("G13", 160.), ("G14", 80.), ("G18", v), ("G19", 24.)] {
                cfg.fields.insert(
                    format!("Lüftung - ventilazione!{addr}"),
                    Input::Number(value),
                );
            }
            cfg.fields.insert(
                "Allg. Daten - dati generali!E13".into(),
                Input::Text(format!("KIONOV Hof Entwurf {}", c.name)),
            );
            let b = c.name == "B";
            let sun = &mut cfg.audit.sun;
            ensure!(sun.windows.is_empty(), "Sonnenschutz / Schermatura");
            for o in c
                .model
                .faces
                .iter()
                .flat_map(|f| &f.openings)
                .filter(|o| o.window())
            {
                let key = format!("F-{}", o.id);
                let id = c.parts.assignments.get(&key).with_context(|| key.clone())?;
                let g = c
                    .parts
                    .products
                    .get(id)
                    .and_then(|item| item.part.window.as_ref())
                    .with_context(|| id.to_owned())?
                    .g;
                // Assumption for the *closed* blind. Keep the hourly average
                // reduction separate from this static product input.
                let device = if b {
                    Device {
                        kind: Kind::Exterior,
                        product: 1,
                        gtot: Some(g * (1. - 0.82)),
                        reference: "Beispiel / Esempio".into(),
                        ..Default::default()
                    }
                } else {
                    Device {
                        kind: Kind::None,
                        ..Default::default()
                    }
                };
                ensure!(sun.windows.insert(o.id, device).is_none(), "{key}");
            }
            ensure!(sun.windows.len() == 15, "Fenster / Finestre");
            sun.complete = true;
            cfg.notes = concat!(
                "Bozen 262 m, Differenz 0 m, Nord 0°, vier Personen, Wärmepumpe, Bodenplatte, Flachdach. ",
                "Stündlich 4/9 Personen je Zone von 8 bis 18 Uhr. Beide Modelle mit 160 m³/h für 439,60 m³ ",
                "und 80 % Wärmerückgewinnung. Beispiel ohne Nachweise. / ",
                "Bolzano 262 m, dislivello 0 m, nord 0°, quattro persone, pompa di calore, platea e tetto piano. ",
                "Calcolo orario con 4/9 di persona per zona dalle 8 alle 18. Entrambi i modelli con ",
                "160 m³/h su 439,60 m³ e recupero 80 %. Esempio senza attestazioni."
            ).into();
            if b {
                cfg.solar.arrays.first_mut().context("PV")?.columns = 7;
                cfg.solar.reference = concat!(
                    "14 Module à 400 W, Abstände und Attika angenommen. / ",
                    "14 moduli da 400 W, distanze e parapetto ipotizzati."
                )
                .into();
                cfg.notes.push_str(concat!(
                    " B · PV 5,6 kWp, Dämmung Dach 340 mm und Boden 240 mm, Fenster Ug 0,58 und Uf 0,95 W/(m²K), ",
                    "Randverbund 0,032 W/(mK). Außenjalousien geschlossen −82 %, stündlich pauschal −38 % ",
                    "und Nachtlüftung. / B · FV 5,6 kWp, isolamento tetto 340 mm e pavimento 240 mm, ",
                    "finestre Ug 0,58 e Uf 0,95 W/(m²K), bordo 0,032 W/(mK). Frangisole chiusi −82 %, ",
                    "nel calcolo orario −38 % costante e ventilazione notturna."
                ));
            } else {
                cfg.notes.push_str(" A · PV 4 kWp ohne weiteren Sonnenschutz. / A · FV 4 kWp senza ulteriori schermature.");
            }
        }
    }
    for c in &s.project.cases {
        let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
        let inv = derive(&s.project, c)?;
        ensure!(
            cfg.reference.is_none()
                && cfg.example
                && !cfg.surfaces_confirmed
                && !cfg.solar.confirmed
                && inv.exterior.as_ref().is_some_and(|e| e.issues.is_empty())
                && (inv.totals.contour_m2 - 190.6592).abs() < 1e-6
                && (inv.totals.net_m3 - 439.6031).abs() < 1e-6,
            "Außenmaße / Misure esterne · {}",
            c.name
        );
    }
    Ok(s)
}
