//! Source of truth for the desktop examples, packaging and integrity check.
use crate::{
    project::{Project, WeatherMode},
    solver,
    weather::Weather,
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Serialize)]
pub struct Row {
    pub title: &'static str,
    pub hours: usize,
    /// Label, base filename, expected dimension.
    pub items: &'static [(&'static str, &'static str, usize)],
}
#[derive(Serialize)]
pub struct Group {
    pub title: &'static str,
    pub note: &'static str,
    pub rows: &'static [Row],
}
pub const GROUPS: &[Group] = &[
    Group {
        title: "DTU · 96 h mit Regen",
        note: "Ausschnitte ohne Vorlauf. Die Punkte im Wandprofil und der Schnitt am Holzbalken ergänzen sich.",
        rows: &[
            Row {
                title: "G4 · Südwest",
                hours: 96,
                items: &[
                    ("Profil", "G4-wall-achtel", 2),
                    ("Balken 2D", "G4-beam-achtel", 2),
                    ("Detail 3D", "G4-3d-achtel", 3),
                ],
            },
            Row {
                title: "G13 · Nordost",
                hours: 96,
                items: &[
                    ("Profil", "G13-wall-achtel", 2),
                    ("Balken 2D", "G13-beam-achtel", 2),
                    ("Detail 3D", "G13-3d-achtel", 3),
                ],
            },
            Row {
                title: "G4 · Dezember 2018 · stündlich gleichmäßig",
                hours: 96,
                items: &[
                    ("Balken 2D", "G4-2018-r12-beam-stunde-60s-LimitedMean", 2),
                    ("Detail 3D", "G4-2018-r12-3d-stunde-60s-LimitedMean", 3),
                ],
            },
            Row {
                title: "G4 · Dezember 2018 · Minutenverteilung",
                hours: 96,
                items: &[
                    ("Balken 2D", "G4-2018-r12-beam-minute-60s-LimitedMean", 2),
                    ("Detail 3D", "G4-2018-r12-3d-minute-60s-LimitedMean", 3),
                ],
            },
            Row {
                title: "G13 · Dezember 2018 · stündlich gleichmäßig",
                hours: 96,
                items: &[
                    ("Balken 2D", "G13-2018-r12-beam-stunde-60s-LimitedMean", 2),
                    ("Detail 3D", "G13-2018-r12-3d-stunde-60s-LimitedMean", 3),
                ],
            },
            Row {
                title: "G13 · Dezember 2018 · Minutenverteilung",
                hours: 96,
                items: &[
                    ("Balken 2D", "G13-2018-r12-beam-minute-60s-LimitedMean", 2),
                    ("Detail 3D", "G13-2018-r12-3d-minute-60s-LimitedMean", 3),
                ],
            },
        ],
    },
    Group {
        title: "DTU · 2017 und 2018",
        note: "2017 zum Einschwingen. Das Prüfjahr ist 2018. Die Zusatzläufe haben eine eigene Prognose.",
        rows: &[
            Row {
                title: "G4 · Südwest · Kalziumsilikat",
                hours: 17520,
                items: &[
                    ("Profil", "G4-wall-fein", 2),
                    ("Balken 2D", "G4-beam-fein", 2),
                    ("Detail 3D", "G4-3d-fein", 3),
                ],
            },
            Row {
                title: "G13 · Nordost · Kalziumsilikat",
                hours: 17520,
                items: &[
                    ("Profil", "G13-wall-fein", 2),
                    ("Balken 2D", "G13-beam-fein", 2),
                    ("Detail 3D", "G13-3d-fein", 3),
                ],
            },
            Row {
                title: "X2 · Porenbeton · Entwicklung",
                hours: 17520,
                items: &[
                    ("Profil", "X2-wall", 2),
                    ("Balken 2D", "X2-beam", 2),
                    ("Detail 3D", "X2-3d", 3),
                ],
            },
            Row {
                title: "G4 · Zusatzlauf mit Regensteuerung",
                hours: 17520,
                items: &[
                    ("Profil", "G4-wall-zweites36", 2),
                    ("Balken 2D", "G4-beam-zweites36", 2),
                    ("Detail 3D", "G4-3d-zweites36", 3),
                ],
            },
            Row {
                title: "G13 · Zusatzlauf mit Regensteuerung",
                hours: 17520,
                items: &[
                    ("Profil", "G13-wall-zweites36", 2),
                    ("Balken 2D", "G13-beam-zweites36", 2),
                    ("Detail 3D", "G13-3d-zweites36", 3),
                ],
            },
        ],
    },
    Group {
        title: "DTU · Bohrkerne der Holzschwelle",
        note: "Mai 2015 bis 8. Oktober 2019. Zylindrische Probe mit 80 mm Durchmesser unter dem Balken. Angenommene Bohrlage. Die Trockenmasse folgt der Dichte der Kiefernkennlinie.",
        rows: &[
            Row {
                title: "G4 · Kalziumsilikat",
                hours: 38928,
                items: &[
                    ("Schnitt 2D", "Kern47-G4-beam-g1", 2),
                    ("3D", "Kern47-G4-3d-g1", 3),
                    ("3D lokal feiner", "Kern47-G4-3d-g2", 3),
                ],
            },
            Row {
                title: "X2 · Porenbeton",
                hours: 38928,
                items: &[
                    ("Schnitt 2D", "Kern47-X2-beam-g1", 2),
                    ("3D", "Kern47-X2-3d-g1", 3),
                    ("3D lokal feiner", "Kern47-X2-3d-g2", 3),
                ],
            },
        ],
    },
    Group {
        title: "Lido · Starkregen mit Vorlauf",
        note: "Vor den vier ausgewerteten Tagen laufen 365 Tage mit dem tatsächlichen Verlauf der Wetterdatei. Dadurch sind auch die Feuchte im Holz und der Wasserfilm am Beginn des Ausschnitts berechnet. Schlagregen aus dem einfachen Ansatz.",
        rows: &[
            Row {
                title: "Südwest · September 2024",
                hours: 96,
                items: &[
                    ("Profil", "Vorlauf48-SW-wall-365", 2),
                    ("Balken 2D", "Vorlauf48-SW-beam-365", 2),
                    ("Detail 3D", "Vorlauf48-SW-3d-365", 3),
                ],
            },
            Row {
                title: "Nordost · Oktober 2024",
                hours: 96,
                items: &[
                    ("Profil", "Vorlauf48-NE-wall-365", 2),
                    ("Balken 2D", "Vorlauf48-NE-beam-365", 2),
                    ("Detail 3D", "Vorlauf48-NE-3d-365", 3),
                ],
            },
        ],
    },
    Group {
        title: "Lido · 96 h Starkregen",
        note: "September 2024 im Südwesten und Oktober 2024 im Nordosten. Die Lastmodelle sind Annahmen.",
        rows: &[
            Row {
                title: "SW · einfacher Ansatz",
                hours: 96,
                items: &[
                    ("Profil", "Lido-wall-SW-eben", 2),
                    ("Balken 2D", "Lido-beam-SW-eben", 2),
                    ("Detail 3D", "Lido-3d-SW-eben", 3),
                ],
            },
            Row {
                title: "SW · Spektrum am Bezugspunkt",
                hours: 96,
                items: &[
                    ("Profil", "Lido-wall-SW-mitte", 2),
                    ("Balken 2D", "Lido-beam-SW-mitte", 2),
                    ("Detail 3D", "Lido-3d-SW-mitte", 3),
                ],
            },
            Row {
                title: "SW · lokales Spektrum",
                hours: 96,
                items: &[
                    ("Balken 2D", "Lido-beam-SW-lokal", 2),
                    ("Detail 3D", "Lido-3d-SW-lokal", 3),
                ],
            },
            Row {
                title: "NE · einfacher Ansatz",
                hours: 96,
                items: &[
                    ("Profil", "Lido-wall-NE-eben", 2),
                    ("Balken 2D", "Lido-beam-NE-eben", 2),
                    ("Detail 3D", "Lido-3d-NE-eben", 3),
                ],
            },
            Row {
                title: "NE · Spektrum am Bezugspunkt",
                hours: 96,
                items: &[
                    ("Profil", "Lido-wall-NE-mitte", 2),
                    ("Balken 2D", "Lido-beam-NE-mitte", 2),
                    ("Detail 3D", "Lido-3d-NE-mitte", 3),
                ],
            },
            Row {
                title: "NE · lokales Spektrum",
                hours: 96,
                items: &[
                    ("Balken 2D", "Lido-beam-NE-lokal", 2),
                    ("Detail 3D", "Lido-3d-NE-lokal", 3),
                ],
            },
            Row {
                title: "SW · Vergleich mit älterer Klimareihe",
                hours: 96,
                items: &[
                    ("Profil", "Lido-wall-mix-fein", 2),
                    ("Balken 2D", "Lido-beam-mix-fein", 2),
                    ("Detail 3D", "Lido-3d-mix-fein", 3),
                ],
            },
        ],
    },
    Group {
        title: "Lido · 1996 bis 2025",
        note: "30 Jahre in UTC. Unter Klima lässt sich vor dem Rechnen auch ein kürzerer Ausschnitt wählen.",
        rows: &[
            Row {
                title: "Ortsklima · Südwest",
                hours: 262992,
                items: &[
                    ("Profil", "Lido-wall-ort35", 2),
                    ("Balken 2D", "Lido-beam-ort35", 2),
                    ("Detail 3D", "Lido-3d-ort35", 3),
                ],
            },
            Row {
                title: "Ortsklima · Nordost",
                hours: 262992,
                items: &[
                    ("Profil", "Lido-wall-nordost35", 2),
                    ("Balken 2D", "Lido-beam-nordost35", 2),
                    ("Detail 3D", "Lido-3d-nordost35", 3),
                ],
            },
            Row {
                title: "Südwest · Spektrum am Bezugspunkt",
                hours: 262992,
                items: &[
                    ("Profil", "Lido-wall-platte35", 2),
                    ("Balken 2D", "Lido-beam-platte35", 2),
                    ("Detail 3D", "Lido-3d-platte35", 3),
                ],
            },
            Row {
                title: "Stationsvergleich · Südwest",
                hours: 262992,
                items: &[
                    ("Profil", "Lido-wall-kontrolle14", 2),
                    ("Balken 2D", "Lido-beam-kontrolle14", 2),
                    ("Detail 3D", "Lido-3d-kontrolle14", 3),
                ],
            },
            Row {
                title: "ERA5 · Südwest",
                hours: 262992,
                items: &[
                    ("Profil", "Lido-wall-lidoraster", 2),
                    ("Balken 2D", "Lido-beam-lidoraster", 2),
                    ("Detail 3D", "Lido-3d-lidoraster", 3),
                ],
            },
        ],
    },
    Group {
        title: "Leuven · Balken im Prüfstand",
        note: "18 Tage. Die Fugenvarianten bilden mögliche Luftwege ab. Die Spaltweiten sind Annahmen.",
        rows: &[
            Row {
                title: "Wand 1 · Kalziumsilikat",
                hours: 432,
                items: &[("Balken 2D", "KUL-1-2d", 2), ("Detail 3D", "KUL-1-3d", 3)],
            },
            Row {
                title: "Wand 1 · seitliche Fugen in 3D",
                hours: 432,
                items: &[
                    ("Dicht", "KUL-1-3d-fuge-dicht-g1-s1800-gekoppelt", 3),
                    ("Schlitz", "KUL-1-3d-fuge-rest-g1-s1800-gekoppelt", 3),
                    ("Offen", "KUL-1-3d-fuge-offen-g1-s1800-gekoppelt", 3),
                ],
            },
            Row {
                title: "Wand 4 · ohne Dämmung",
                hours: 432,
                items: &[("Balken 2D", "KUL-4-2d", 2), ("Detail 3D", "KUL-4-3d", 3)],
            },
            Row {
                title: "Wand 4 · seitliche Fugen in 3D",
                hours: 432,
                items: &[
                    ("Dicht", "KUL-4-3d-fuge-dicht-g1-s1800-gekoppelt", 3),
                    ("Schlitz", "KUL-4-3d-fuge-rest-g1-s1800-gekoppelt", 3),
                    ("Offen", "KUL-4-3d-fuge-offen-g1-s1800-gekoppelt", 3),
                ],
            },
        ],
    },
    Group {
        title: "Wassertransport in den Fugen",
        note: "Kleiner Ausschnitt für positive Wasserdrücke. Beispielhafte Mörtelfugen im Mauerwerk.",
        rows: &[
            Row {
                title: "Lido · Südwest · 96 h",
                hours: 96,
                items: &[
                    ("Lagerfuge 2D", "Druck42-SW-schnitt-g0-s120-darcy", 2),
                    ("Stoßfuge 3D", "Druck42-SW-stoss-g0-s120-darcy", 3),
                ],
            },
            Row {
                title: "Lido · Südwest · Stoßfuge 3D",
                hours: 96,
                items: &[
                    ("Netz 0", "Druck42-SW-stoss-g0-s30-darcy", 3),
                    ("Netz 1", "Druck42-SW-stoss-g1-s30-darcy", 3),
                    ("Netz 2", "Druck42-SW-stoss-g2-s30-darcy", 3),
                ],
            },
            Row {
                title: "Lido · Nordost · Messstelle P2",
                hours: 96,
                items: &[
                    ("Bezugspunkt", "Lido-NE-P2-mitte-g4-s30", 3),
                    ("Lokale Last", "Lido-NE-P2-lokal-g4-s30", 3),
                ],
            },
        ],
    },
];

fn inspect(
    file: &Path,
    expected: usize,
    dimension: usize,
    forecasts: &mut BTreeMap<String, Weather>,
) -> Result<Value> {
    let p = Project::read(file)?;
    ensure!(
        p.climate.mode == WeatherMode::Csv && p.climate.csv_text.is_none(),
        "Erwartete eine Wetterdatei"
    );
    ensure!(!p.probes.is_empty(), "Beispiel enthält keine Fühler");
    let id = format!("{}|{}|{}", p.climate.csv, p.climate.lat, p.climate.lon);
    if !forecasts.contains_key(&id) {
        // Keep only one big 30-year series in memory at once.
        if expected > 200_000 {
            forecasts.retain(|_, w| w.hours.len() < 200_000);
        }
        forecasts.insert(id.clone(), Weather::load(&p.climate, &|_, _| Ok(()))?);
    }
    let report = solver::input_audit(&p, &forecasts[&id])?;
    ensure!(report["dimension"] == dimension, "Dimension stimmt nicht");
    ensure!(
        report["weather"]["hours"] == expected,
        "Zeitraum stimmt nicht"
    );
    ensure!(
        report["active_cells"].as_u64().unwrap_or(0) > 0,
        "Keine aktiven Zellen"
    );
    Ok(
        json!({"name":p.name,"weather":report["weather"],"dimension":dimension,
        "cells":report["active_cells"],"min_cell_mm":report["min_cell_mm"],
        "probes":p.probes.len(),"flux_probes":p.flux_probes.len(),"air_ports":p.air_ports.len(),
        "dt_minutes":p.step_minutes,"mixed_pressure":p.mixed_pressure}),
    )
}
pub fn check(base: &Path) -> Result<Value> {
    let mut files = BTreeMap::new();
    let mut forecasts = BTreeMap::new();
    let mut problems = vec![];
    for group in GROUPS {
        for row in group.rows {
            for &(_, key, dimension) in row.items {
                ensure!(!files.contains_key(key), "Doppelter Eintrag {key}");
                let file = base.join(format!("{key}.hygro.json"));
                let case = inspect(&file, row.hours, dimension, &mut forecasts)
                    .with_context(|| format!("{} · {} · {key}", group.title, row.title));
                match case {
                    Ok(report) => {
                        files.insert(key, report);
                    }
                    Err(e) => {
                        problems.push(format!("{e:#}"));
                    }
                }
            }
        }
    }
    Ok(
        json!({"passed":problems.is_empty(),"groups":GROUPS,"checked":files.len(),
        "projects":files,"errors":problems}),
    )
}
#[test]
fn unique_examples() {
    let mut keys = BTreeSet::new();
    for g in GROUPS {
        assert!(!g.rows.is_empty());
        for r in g.rows {
            assert!(r.hours > 0 && !r.items.is_empty());
            for &(label, key, d) in r.items {
                assert!(keys.insert(key) && !label.is_empty() && matches!(d, 2 | 3));
                assert!(
                    key.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
                );
            }
        }
    }
}
