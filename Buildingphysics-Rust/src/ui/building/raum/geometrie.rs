//! Die Analyse liefert bereits rechtshändige Koordinaten in Metern.
//! Eine Zone hat Grenzflächen. Eine reale Dachform liefert nur das PLAN-Modell.
use super::{Bild, Modus, Pick};
use crate::{
    model::{Lang, Model},
    study::Study,
};
use ansicht3d::{
    Ansicht, Bezug, Kennung, Objekt, Paket, Quelle, Stand,
    bau::{Ausschnitt, Wand, horizontal},
};
use glam::DVec2;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
type R<T> = Result<T, String>;
pub(super) type Staende = BTreeMap<String, Stand>;

pub(super) fn staende(s: &Study, modus: Modus) -> R<Staende> {
    let m = &s.case().model;
    let mut h = Sha256::new();
    // Ein Variantenwechsel, eine verschobene Öffnung oder eine geänderte
    // Wanddicke muss auch bei unveränderter PLAN-Revisionsnummer sichtbar sein.
    serde_json::to_writer(
        &mut h,
        &(
            s.selected,
            s.lang,
            &s.case().name,
            &m.zones,
            &m.faces,
            &m.horizontal,
            m.stale,
            m.free_depth,
        ),
    )
    .map_err(|e| e.to_string())?;
    let fach = Stand {
        projekt: s.project.uid.clone(),
        modell: format!("buildingphysics/{}", s.selected),
        revision: m.revision.clone(),
        pruefwert: format!("{:x}", h.finalize()),
    };
    let mut werte = BTreeMap::from([("buildingphysics".into(), fach)]);
    if let Some(o) = s.link.as_ref().and_then(|l| l.ansicht.as_ref()) {
        match o.stand(s) {
            Ok(_) => {
                werte.insert("plan".into(), o.daten.gebaeude()?.stand().clone());
            }
            Err(e) if modus == Modus::Plan => return Err(e.to_string()),
            _ => {}
        }
    }
    if modus == Modus::Plan && !werte.contains_key("plan") {
        return Err("PLAN".into());
    }
    Ok(werte)
}

fn gruppe(ziel: Pick, m: &Model) -> String {
    match ziel {
        Pick::Wall(id) => format!("wall/{id}"),
        Pick::Opening(id) => format!("opening/{id}"),
        Pick::Room(i) => format!("zone/{}", m.zones[i].id),
        Pick::Roof => "top".into(),
    }
}

type Ring = Vec<[f64; 2]>;

// Die Wände liegen bei PLAN auf der Achse. Bei frei erstellten Einzelräumen
// sind Breite und Tiefe Innenmaße. Die Wand liegt dann außerhalb der Zone.
fn wandachsen(m: &Model, l: Lang) -> R<(Vec<Wand>, Vec<Vec<Ring>>)> {
    let mut achsen = Vec::with_capacity(m.faces.len());
    let mut kanten = vec![vec![]; m.zones.len()];
    for f in &m.faces {
        let z = &m.zones[f.from];
        let r = f.thickness * 0.5;
        let d = (f.b.v() - f.a.v()).normalize();
        let n = DVec2::new(-d.y, d.x) * r;
        let versatz = if m.free_depth && f.outside() {
            f.outward.v().normalize() * r
        } else {
            DVec2::ZERO
        };
        let a = f.a.v() + versatz;
        let b = f.b.v() + versatz;
        if !n.is_finite() || !a.is_finite() || !b.is_finite() || r <= 0. {
            return Err(l
                .t("Wandachse prüfen.", "Verificare l’asse della parete.")
                .into());
        }
        let ring = [a - n, b - n, b + n, a + n].map(|p| p.to_array());
        for i in std::iter::once(f.from).chain(f.to) {
            kanten[i].push(ring.to_vec());
        }
        achsen.push(Wand {
            a: a.to_array(),
            b: b.to_array(),
            z: z.z,
            dicke: [f.thickness; 2],
            hoehe: [z.height; 2],
            bogen: 0.,
            neigung: 0.,
        });
    }
    Ok((achsen, kanten))
}

fn fachmodell(s: &Study, staende: &Staende, ziele: &mut BTreeMap<String, Pick>) -> R<Paket> {
    let m = &s.case().model;
    let l = s.lang;
    m.validate().map_err(|e| e.to_string())?;
    let mut paket = Paket::default();
    paket.staende = staende.clone();
    let tokens = original(s, staende)?
        .into_iter()
        .flat_map(|p| p.objekte.iter().map(|o| o.kennung.id.as_str()))
        .collect::<BTreeSet<_>>();
    let mut objekt = |ziel: Pick, teil: &str, layer: &str, titel: String, token: &str| {
        let gruppe = gruppe(ziel, m);
        let id = format!("{gruppe}/{teil}");
        ziele.insert(id.clone(), ziel);
        let mut bezuege = vec![Bezug {
            stand: "buildingphysics".into(),
            quelle: Quelle::Fach {
                modul: "buildingphysics".into(),
                objekt: id.clone(),
            },
        }];
        if tokens.contains(token) {
            bezuege.push(Bezug {
                stand: "plan".into(),
                quelle: Quelle::Plan {
                    token: token.to_owned(),
                },
            });
        }
        Objekt::neu(Kennung {
            id,
            gruppe,
            layer: layer.into(),
            titel,
            bezuege,
        })
    };
    let (achsen, kanten) = wandachsen(m, l)?;
    for (i, z) in m.zones.iter().enumerate() {
        let kontur = z.outline().iter().map(|p| [p.x, p.y]).collect::<Ring>();
        // Keine doppelten Flächen auf Wandkronen. Auch bei gegenläufig
        // erfassten Innenwänden sind alle Wandgrundrisse gleich orientiert.
        let frei = if kanten[i].is_empty() {
            vec![vec![kontur]]
        } else {
            kontur.overlay(&kanten[i], OverlayRule::Difference, FillRule::NonZero)
        };
        if frei.is_empty() {
            return Err(format!(
                "{} · {}",
                z.name,
                l.t("Keine freie Zonenfläche.", "Nessuna superficie libera.")
            ));
        }
        let mut boden = objekt(
            Pick::Room(i),
            "base",
            l.t("Zonen", "Zone"),
            z.name.clone(),
            "",
        );
        let mut oben = objekt(
            Pick::Roof,
            &z.id,
            l.t("Zonenabschluss", "Limite superiore"),
            format!("{} · {}", z.name, l.t("Obere Grenze", "Limite superiore")),
            "",
        );
        for flaeche in &frei {
            let (rand, loecher) = flaeche.split_first().ok_or_else(|| z.name.clone())?;
            horizontal(
                &mut boden,
                rand,
                loecher,
                z.z,
                if z.inside {
                    [219, 199, 164]
                } else {
                    [157, 172, 184]
                },
            )?;
            horizontal(&mut oben, rand, loecher, z.z + z.height, [125, 161, 176])?;
        }
        paket.objekte.push(boden);
        paket.objekte.push(oben);
    }
    for (f, wand) in m.faces.iter().zip(achsen) {
        let z = &m.zones[f.from];
        // Eine CAD-Wand kann an mehreren thermischen Zonen liegen.
        let teil = format!(
            "{}/{:x}",
            z.id,
            Sha256::digest(serde_json::to_vec(&(&f.token, f.a, f.b)).map_err(|e| e.to_string())?)
        );
        let layer = if f.to.is_none() {
            l.t("Außenwände", "Pareti esterne")
        } else {
            l.t("Innenwände", "Pareti interne")
        };
        let mut o = objekt(
            Pick::Wall(f.wall),
            &teil,
            layer,
            format!("{} · {}", l.t("Wand", "Parete"), f.wall),
            &f.token,
        );
        let mut ausschnitte = Vec::new();
        for x in &f.openings {
            let fenster = x.window();
            let art = if fenster {
                l.t("Fenster", "Finestra")
            } else {
                l.t("Tür", "Porta")
            };
            let t = objekt(
                Pick::Opening(x.id),
                &teil,
                l.t("Öffnungen", "Aperture"),
                format!("{art} · {}", x.id),
                &x.token,
            );
            let a = Ausschnitt {
                mitte: (wand.anteil([x.a.x, x.a.y]) + wand.anteil([x.b.x, x.b.y])) * 0.5,
                breite: x.width(),
                bruestung: x.sill,
                hoehe: x.height,
                laibung: [0.; 2],
            };
            ausschnitte.push((
                a,
                t,
                if fenster {
                    [93, 173, 201]
                } else {
                    [176, 129, 85]
                },
            ));
        }
        wand.zeichnen(
            &mut o,
            if f.to.is_some() {
                [191, 211, 219]
            } else {
                [221, 220, 210]
            },
            &mut ausschnitte,
        )?;
        if !o.dreiecke.is_empty() {
            paket.objekte.push(o)
        }
        paket
            .objekte
            .extend(ausschnitte.into_iter().map(|(_, obj, _)| obj));
    }
    Ok(paket)
}

fn original<'a>(s: &'a Study, staende: &Staende) -> R<Option<&'a Paket>> {
    if !staende.contains_key("plan") {
        return Ok(None);
    }
    let o = s
        .link
        .as_ref()
        .and_then(|l| l.ansicht.as_ref())
        .ok_or("PLAN")?;
    o.stand(s).map_err(|e| e.to_string())?;
    Ok(Some(&o.daten.gebaeude()?.paket))
}

// Es werden ausschließlich die von PLAN erzeugten Titel im Anzeigepaket
// übersetzt. Projektbezeichnungen, freie Volumennamen und Token bleiben gleich.
pub(super) fn titel_it(k: &mut Kennung) {
    if !matches!(
        k.bezuege.as_slice(),
        [Bezug {
            quelle: Quelle::Plan { .. },
            ..
        }]
    ) {
        return;
    }
    for (de, it) in [
        ("Wand · ", "Parete · "),
        ("Fenster · ", "Finestra · "),
        ("Tür · ", "Porta · "),
        ("Zeichnung · ", "Disegno · "),
        ("Leuchte · ", "Apparecchio di illuminazione · "),
        ("Luftauslass · ", "Bocchetta d’aria · "),
        ("Decke · Ebene ", "Solaio · Livello "),
        ("Treppe ab Ebene ", "Scala dal livello "),
    ] {
        if let Some(n) = k
            .titel
            .strip_prefix(de)
            .filter(|n| n.parse::<u32>().is_ok())
        {
            k.titel = format!("{it}{n}");
            return;
        }
    }
    k.titel = match k.titel.as_str() {
        "Dachplatte" => "Solaio di copertura",
        "Dachaufbau" => "Stratigrafia della copertura",
        "Fußbodenaufbau" => "Stratigrafia del pavimento",
        _ => return,
    }
    .to_owned();
}

pub(super) fn aufbauen(s: &Study, modus: Modus, staende: &Staende) -> R<Bild> {
    let mut ziele = BTreeMap::new();
    let mut hinweise = Vec::new();
    let paket = if modus == Modus::Plan {
        let mut p = original(s, staende)?.ok_or("PLAN")?.clone();
        if let Some(o) = s.link.as_ref().and_then(|l| l.ansicht.as_ref()) {
            hinweise = o.daten.gebaeude()?.hinweise.clone();
        }
        p.staende = staende.clone();
        let mut abbildung = BTreeMap::new();
        for f in &s.case().model.faces {
            for (token, pick) in std::iter::once((&f.token, Pick::Wall(f.wall)))
                .chain(f.openings.iter().map(|x| (&x.token, Pick::Opening(x.id))))
            {
                let p = abbildung.entry(token).or_insert(Some(pick));
                if *p != Some(pick) {
                    *p = None
                }
            }
        }
        for o in &mut p.objekte {
            if let Some(Some(ziel)) = abbildung.get(&o.kennung.id) {
                ziele.insert(o.kennung.id.clone(), *ziel);
            }
            if s.lang == Lang::It {
                titel_it(&mut o.kennung);
                o.kennung.layer = match o.kennung.layer.as_str() {
                    "Wände" => "Pareti",
                    "Öffnungen" => "Aperture",
                    "Decken" => "Solai",
                    "Treppen" => "Scale",
                    "Dach" => "Tetto",
                    "Fußböden" => "Pavimenti",
                    "Haustechnik" => "Impianti",
                    "Zeichnung" => "Disegno",
                    "Baukörper" => "Volumi",
                    _ => continue,
                }
                .to_owned();
            }
        }
        p
    } else {
        fachmodell(s, staende, &mut ziele)?
    };
    let ansicht = Ansicht::neu(paket, staende)?;
    Ok(Bild {
        ansicht,
        ziele,
        hinweise,
    })
}
