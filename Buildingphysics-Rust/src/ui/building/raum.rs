//! Gemeinsame 3D-Ansicht für das verknüpfte Original und die aktive Variante.
use super::{Pick, View};
use crate::{model::Lang, study::Study};
use ansicht3d::{Ansicht, Sprache};
use egui::{Rect, Ui, UiBuilder, vec2};
use std::collections::BTreeMap;
mod geometrie;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Modus {
    Plan,
    #[default]
    Variante,
    Beschriftung,
}
impl Modus {
    fn name(self, l: Lang) -> &'static str {
        match self {
            Modus::Plan => l.t("PLAN-Original", "Originale PLAN"),
            Modus::Variante => l.t("Berechnungsmodell", "Modello di calcolo"),
            Modus::Beschriftung => l.t("Beschriftung", "Etichette"),
        }
    }
}

struct Bild {
    ansicht: Ansicht,
    ziele: BTreeMap<String, Pick>,
    hinweise: Vec<String>,
}

// Nur das Berechnungsmodell nutzt die nach außen gerichtete Flächennormale.
// Das PLAN-Original hat eigene Koordinaten und behält seinen Startwinkel.
fn aussenblick(s: &Study, pick: Pick) -> Option<(f32, String)> {
    let Pick::Opening(id) = pick else { return None };
    let (face, opening) = s.case().model.opening(id)?;
    let normal = face.outward.v().try_normalize()?;
    if !face.outside() {
        return None;
    }
    let code = if opening.window() {
        "F"
    } else {
        s.lang.t("T", "P")
    };
    // Leicht schräg auf die Öffnung blicken, damit die seitliche Wand sichtbar bleibt.
    let yaw = (-normal.x).atan2(-normal.y) as f32 - 0.54;
    Some((yaw, format!("{code}-{id:02}")))
}

fn zur_oeffnung(a: &mut Ansicht, yaw: f32) {
    a.viewer.einpassen();
    a.viewer.blick.yaw = yaw;
    a.viewer.blick.pitch = 0.43;
}

#[derive(Default)]
pub(super) struct Raum {
    modus: Modus,
    bild: Option<Bild>,
    lokal: Option<(String, Pick)>,
}

impl Raum {
    pub(super) fn neu(s: &Study) -> Self {
        let plan = s.link.as_ref().is_some_and(|l| l.ansicht.is_some());
        Self {
            modus: if plan { Modus::Plan } else { Modus::Variante },
            ..Default::default()
        }
    }
    pub(super) fn fit(&mut self) {
        if let Some(b) = &mut self.bild {
            b.ansicht.viewer.einpassen()
        }
    }
    fn modell(
        &mut self,
        ui: &mut Ui,
        s: &Study,
        pick: Pick,
        zoom: &mut f32,
    ) -> Result<Option<Pick>, String> {
        let l = s.lang;
        let erwartet = geometrie::staende(s, self.modus)?;
        let aussen = if self.modus == Modus::Variante {
            aussenblick(s, pick)
        } else {
            None
        };
        if self
            .bild
            .as_ref()
            .is_none_or(|b| b.ansicht.abgleichen(&erwartet).is_err())
        {
            let alt = self.bild.take();
            self.lokal = None;
            let mut b = geometrie::aufbauen(s, self.modus, &erwartet)?;
            if let Some(alt) = alt
                .filter(|a| a.ansicht.paket().staende["buildingphysics"].projekt == s.project.uid)
            {
                let v = &mut b.ansicht.viewer;
                v.blick.yaw = alt.ansicht.viewer.blick.yaw;
                v.blick.pitch = alt.ansicht.viewer.blick.pitch;
            } else {
                if let Some((yaw, _)) = &aussen {
                    zur_oeffnung(&mut b.ansicht, *yaw);
                }
                *zoom = 1.;
            }
            self.bild = Some(b);
        }
        let b = self.bild.as_mut().expect("3D");
        let a = &mut b.ansicht;
        if self.lokal.as_ref().is_some_and(|(_, p)| *p != pick) {
            self.lokal = None;
        }
        let lokal = self.lokal.as_ref().map(|(id, _)| id);
        let ziel = a.sichtbar().kennungen().iter().find(|k| match lokal {
            Some(id) => id == &k.id,
            None => b.ziele.get(&k.id) == Some(&pick),
        });
        let name = ziel.map(|k| k.titel.clone());
        a.viewer.gruppe = ziel.map(|k| k.gruppe.clone());
        a.viewer.blick.zoom = *zoom;
        ui.horizontal_wrapped(|ui| -> Result<(), String> {
            let sprache = if l == Lang::It {
                Sprache::It
            } else {
                Sprache::De
            };
            a.kurzleiste(ui, sprache)?;
            if !b.hinweise.is_empty() {
                ui.menu_button(l.t("Hinweise", "Note"), |ui| {
                    ui.set_max_width(320.);
                    egui::ScrollArea::vertical()
                        .max_height(240.)
                        .show(ui, |ui| {
                            for text in b.hinweise.iter().take(100) {
                                ui.label(text);
                            }
                        });
                });
            }
            if let Some((yaw, code)) = aussen.filter(|_| name.is_some()) {
                let action = if l == Lang::It {
                    format!("Mostra {code}")
                } else {
                    format!("{code} zeigen")
                };
                if ui
                    .button(action)
                    .on_hover_text(l.t(
                        "Zur Außenansicht der Öffnung drehen und das Gebäude einpassen",
                        "Ruota verso l’apertura dal lato esterno e inquadra l’edificio",
                    ))
                    .clicked()
                {
                    zur_oeffnung(a, yaw);
                }
            } else if let Some(t) = name.filter(|_| ui.available_width() > 100.) {
                ui.add(egui::Label::new(&t).truncate()).on_hover_text(t);
            }
            Ok(())
        })
        .inner?;
        if a.sichtbar().kennungen().is_empty() {
            ui.label(l.t(
                "Wähle mindestens eine Ebene.",
                "Seleziona almeno un livello.",
            ));
            return Ok(None);
        }
        if ui.available_height() < 8. || ui.available_width() < 8. {
            return Ok(None);
        }
        let aktion = a.bild(ui, &erwartet, ui.available_size())?;
        *zoom = a.viewer.blick.zoom;
        if let Some(hit) = aktion.treffer {
            let k = a.aufloesen(&hit, &erwartet)?;
            let auswahl = b.ziele.get(&k.id).copied();
            self.lokal = if auswahl.is_none() {
                Some((k.id.clone(), pick))
            } else {
                None
            };
            return Ok(auswahl);
        } else if aktion.geklickt {
            self.lokal = None;
        }
        Ok(None)
    }
}

pub(super) fn zeichnen(ui: &mut Ui, r: Rect, s: &Study, v: &mut View) -> Option<Pick> {
    let l = s.lang;
    let vorher = v.raum.modus;
    let plan = s.link.as_ref().is_some_and(|q| q.ansicht.is_some());
    if !plan && v.raum.modus == Modus::Plan {
        v.raum.modus = Modus::Variante;
    }
    let mut teil = ui.new_child(
        UiBuilder::new()
            .id_salt("buildingphysics-ansicht3d")
            .max_rect(r)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    teil.set_clip_rect(r.intersect(ui.clip_rect()));
    teil.horizontal_wrapped(|ui| {
        ui.menu_button(v.raum.modus.name(l), |ui| {
            for m in [Modus::Plan, Modus::Variante, Modus::Beschriftung] {
                if m == Modus::Plan && !plan {
                    continue;
                }
                if ui
                    .selectable_value(&mut v.raum.modus, m, m.name(l))
                    .clicked()
                {
                    ui.close_menu();
                }
            }
        });
        if v.raum.modus == Modus::Plan {
            if let Some(o) = s.link.as_ref().and_then(|q| q.ansicht.as_ref()) {
                ui.small(format!(
                    "{} {}",
                    l.t("Stand", "Revisione"),
                    o.revision.number
                ));
            }
        } else if s.case().model.stale || s.link.as_ref().is_some_and(|q| q.issue.is_some()) {
            ui.small(l.t("Stand prüfen", "Verificare i dati"));
        } else {
            ui.small(l.t("Thermische Zonen", "Zone termiche"))
                .on_hover_text(l.t(
                "Obere und untere Zonengrenzen zeigen die Rechengeometrie.",
                "I limiti superiore e inferiore delle zone rappresentano la geometria di calcolo.",
            ));
        }
    });
    if vorher != v.raum.modus {
        v.raum.bild = None;
        v.raum.lokal = None;
        v.fit();
    }
    if v.raum.modus == Modus::Beschriftung {
        let unten = teil.available_rect_before_wrap().shrink2(vec2(0., 2.));
        if unten.is_positive() {
            return super::draw(&teil, unten, s, v);
        }
        return None;
    }
    match v.raum.modell(&mut teil, s, v.pick, &mut v.zoom) {
        Ok(wahl) => wahl,
        Err(e) => {
            v.raum.bild = None;
            v.raum.lokal = None;
            teil.label(format!(
                "{} · {e}",
                l.t("3D-Modell prüfen", "Verificare il modello 3D")
            ));
            None
        }
    }
}
