use super::*;
use crate::model::{OpeningSize, Project};
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput};

fn bild(ctx: &Context, s: &mut Study, v: &mut View, events: Vec<Event>) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(740., 510.))),
            events,
            ..Default::default()
        },
        |c| {
            egui::CentralPanel::default().show(c, |ui| {
                if let Some(t) = zeichnen(ui, ui.available_rect_before_wrap(), s, v) {
                    v.choose(s, t);
                }
            });
        },
    );
}

#[test]
fn erste_ansicht_zeigt_die_gewaehlte_aussenoeffnung() {
    let ctx = Context::default();
    let mut study = Study::sample();
    let mut view = View::new(&study);
    view.choose(&mut study, Pick::Opening(21));
    let before = serde_json::to_vec(&study.project).unwrap();
    bild(&ctx, &mut study, &mut view, vec![]);
    let a = &mut view.raum.bild.as_mut().unwrap().ansicht;
    let (b, r) = a.viewer.bildstand(a.sichtbar()).unwrap();
    let model = &study.case().model;
    let (face, opening) = model.opening(21).unwrap();
    let mid = (opening.a.v() + opening.b.v()) * 0.5;
    let z = model.zones[face.from].z + opening.sill + opening.height * 0.5;
    let pixel = b
        .cam
        .screen(ansicht3d::welt(
            [mid.x, mid.y, z],
            a.sichtbar().szene().mitte,
        ))
        .to_vec2()
        / b.ss as f32;
    assert!(r.contains(r.min + pixel));
    let hit = a.sichtbar().kennung(b.hit(pixel)).unwrap();
    assert_eq!(hit.gruppe, "opening/21");
    a.viewer.blick.yaw = 0.36;
    a.viewer.blick.pitch = 0.12;
    study.lang = Lang::It;
    bild(&ctx, &mut study, &mut view, vec![]);
    let a = &view.raum.bild.as_ref().unwrap().ansicht;
    assert_eq!(a.viewer.blick.yaw, 0.36);
    assert_eq!(a.viewer.blick.pitch, 0.12);
    assert_eq!(a.viewer.gruppe.as_deref(), Some("opening/21"));
    assert_eq!(serde_json::to_vec(&study.project).unwrap(), before);
}

#[test]
fn aussenblick_nutzt_die_tatsaechliche_fassade() {
    let study = Study::sample();
    assert!(aussenblick(&study, Pick::Room(0)).is_none());
    assert!(aussenblick(&study, Pick::Opening(u32::MAX)).is_none());
    let mut count = 0;
    for (face, opening) in study.case().model.openings() {
        let view = aussenblick(&study, Pick::Opening(opening.id));
        if face.outside() {
            let (yaw, _) = view.unwrap();
            let (s, c) = (yaw as f64).sin_cos();
            let n = face.outward.v().normalize();
            assert!(-s * n.x - c * n.y > 0.8);
            count += 1;
        } else {
            assert!(view.is_none());
        }
    }
    assert!(count > 5);
}

#[test]
fn variante_und_fensterbezug_bleiben_in_der_bauphysik() {
    let ctx = Context::default();
    let mut s = Study::new(Project::new_room("Synthetische Messung", 7.5, 4.2, 2.9).unwrap());
    let mut v = View::new(&s);
    v.choose(&mut s, Pick::Room(0));
    let vorher = serde_json::to_vec(&s.project).unwrap();
    bild(&ctx, &mut s, &mut v, vec![]);
    let a = &mut v.raum.bild.as_mut().unwrap().ansicht;
    a.viewer.blick.yaw = std::f32::consts::PI;
    a.viewer.blick.pitch = 0.;
    bild(&ctx, &mut s, &mut v, vec![]);
    let a = &v.raum.bild.as_ref().unwrap().ansicht;
    assert!(!a.paket().staende.contains_key("plan"));
    let (b, r) = a.viewer.bildstand(a.sichtbar()).unwrap();
    let szene = a.sichtbar().szene();
    let pos = r.min
        + b.cam
            .screen(ansicht3d::welt([3.75, 4.2, 1.3], szene.mitte))
            .to_vec2()
            / b.ss as f32;
    assert!(r.contains(pos));
    for pressed in [true, false] {
        bild(
            &ctx,
            &mut s,
            &mut v,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert_eq!(v.pick, Pick::Opening(1));
    assert_eq!(s.opening, Some(1));
    assert_eq!(serde_json::to_vec(&s.project).unwrap(), vorher);
    let quelle = geometrie::staende(&s, Modus::Variante).unwrap();
    let alt = s.case().model.clone();
    s.selected = s.project.add_variant(0).unwrap();
    s.project.cases[s.selected]
        .model
        .change_opening(
            1,
            OpeningSize {
                offset: 1.75,
                width: 1.8,
                height: 1.4,
                sill: 0.8,
            },
        )
        .unwrap();
    s.lang = Lang::It;
    bild(&ctx, &mut s, &mut v, vec![]);
    let a = &v.raum.bild.as_ref().unwrap().ansicht;
    assert!(a.abgleichen(&quelle).is_err());
    assert!(a.ebenen().any(|(n, an)| n == "Aperture" && an));
    assert_eq!(a.viewer.gruppe.as_deref(), Some("opening/1"));
    assert_eq!(
        serde_json::to_vec(&s.project.cases[0].model).unwrap(),
        serde_json::to_vec(&alt).unwrap()
    );
}

#[test]
fn haus_mit_mehreren_zonen_ohne_erfundene_plan_token() {
    let s = Study::sample();
    let erwartet = geometrie::staende(&s, Modus::Variante).unwrap();
    let bild = geometrie::aufbauen(&s, Modus::Variante, &erwartet).unwrap();
    assert!(bild.ziele.values().any(|p| *p == Pick::Opening(21)));
    for i in 0..s.case().model.zones.len() {
        assert!(bild.ziele.values().any(|p| *p == Pick::Room(i)));
    }
    assert!(
        bild.ansicht
            .paket()
            .objekte
            .iter()
            .flat_map(|o| &o.kennung.bezuege)
            .all(|b| matches!(&b.quelle, ansicht3d::Quelle::Fach { .. }))
    );
}

#[test]
fn zonengrenzen_lassen_wandkoepfe_frei_und_bewahren_innenmasse() {
    for (s, netto) in [
        (Study::sample(), (5.6 - 0.18 - 0.06) * (3.25 - 0.18 - 0.06)),
        (
            Study::new(Project::new_room("Innenmaß", 7.5, 4.2, 2.9).unwrap()),
            7.5 * 4.2,
        ),
    ] {
        let vorher = serde_json::to_vec(&s.case().model).unwrap();
        let erwartet = geometrie::staende(&s, Modus::Variante).unwrap();
        let bild = geometrie::aufbauen(&s, Modus::Variante, &erwartet).unwrap();
        let raum = &s.case().model.zones[0];
        let oben = format!("top/{}", raum.id);
        let mut gefunden = 0;
        for o in &bild.ansicht.paket().objekte {
            if bild.ziele.get(&o.kennung.id) != Some(&Pick::Room(0)) && o.kennung.id != oben {
                continue;
            }
            let sichtbar = o
                .dreiecke
                .iter()
                .map(|([a, b, c], _)| {
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() * 0.5
                })
                .sum::<f64>();
            assert!(
                (sichtbar - netto).abs() < 1e-6,
                "{} · {sichtbar} / {netto}",
                o.kennung.id
            );
            gefunden += 1;
        }
        assert_eq!(gefunden, 2);
        assert_eq!(serde_json::to_vec(&s.case().model).unwrap(), vorher);
    }
}

#[test]
fn kleine_starttextur_bei_wgpu() {
    let c = Context::default();
    let _ = c.run(
        egui::RawInput {
            max_texture_side: Some(1024),
            ..Default::default()
        },
        |c| {
            let bild =
                crate::ui::style::fensterbild(c, include_bytes!("../../../../assets/Logo.png"));
            assert!(bild.width() <= 1024 && bild.height() <= 1024);
            let _logo = c.load_texture("KIONOV", bild, egui::TextureOptions::LINEAR);
        },
    );
}

#[test]
fn geschosse_beziehen_sich_auf_das_erdgeschoss_der_variante() {
    use crate::library::joints::{Shell, Storey};
    use crate::ui::pages::floor;
    let mut shell = Shell::default();
    shell.ground = 1;
    shell.levels = ["1. UG", "EG", "1. OG", "Galerie"]
        .into_iter()
        .enumerate()
        .map(|(i, label)| Storey {
            id: i.to_string(),
            name: label.into(),
            z: (i as f64 - 1.) * 3.,
            clear: 2.7,
            slab: 0.3,
            outline: vec![],
        })
        .collect();
    assert_eq!(floor(Lang::De, &shell, 0), "Untergeschoss 1");
    assert_eq!(floor(Lang::De, &shell, 1), "Erdgeschoss");
    assert_eq!(floor(Lang::It, &shell, 1), "Piano terra");
    assert_eq!(floor(Lang::De, &shell, 2), "Obergeschoss 1");
    assert_eq!(floor(Lang::It, &shell, 3), "Galerie");
}

#[test]
fn italienisch_uebersetzt_nur_erzeugte_titel() {
    use ansicht3d::{Bezug, Kennung, Quelle};
    let mut k = Kennung {
        id: "p21".into(),
        gruppe: "p21".into(),
        layer: "Öffnungen".into(),
        titel: "Fenster · 21".into(),
        bezuege: vec![Bezug {
            stand: "plan".into(),
            quelle: Quelle::Plan {
                token: "p21".into(),
            },
        }],
    };
    geometrie::titel_it(&mut k);
    assert_eq!(k.titel, "Finestra · 21");
    assert_eq!(k.id, "p21");
    k.titel = "Fenster · Gartenseite".into();
    geometrie::titel_it(&mut k);
    assert_eq!(k.titel, "Fenster · Gartenseite");
    k.titel = "Dachplatte".into();
    k.bezuege.clear();
    geometrie::titel_it(&mut k);
    assert_eq!(k.titel, "Dachplatte");
}
