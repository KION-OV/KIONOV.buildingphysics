//! Local thermal substitution above one explicit boundary of the slab.
//! The material data here are not a structural or moisture assessment.
use super::{Cut, Joint, Spec};
use crate::{
    library::{components, joints::Kind},
    model::Lang,
    store,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// The bearing layer is one-based, counted from the soil upwards. It
/// remains in place. Only *higher* layers stop at the room-side face.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Support {
    pub layer: usize,
    pub build: String,
    pub material: String,
    pub lambda: f64,
    pub source: String,
    pub assumed: bool,
}
impl Support {
    pub fn signature(part: &components::Spec) -> String {
        let layers = part
            .part
            .layers
            .iter()
            .map(|q| {
                (
                    q,
                    part.materials.get(&q.material),
                    q.parallel
                        .as_ref()
                        .and_then(|b| part.materials.get(&b.material)),
                )
            })
            .collect::<Vec<_>>();
        store::fingerprint(&("KH-support/1", part.part.key(), layers))
    }
    pub(super) fn valid(&self) -> bool {
        let label =
            |s: &str| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control);
        (1..40).contains(&self.layer)
            && self.build.len() == 64
            && self.build.bytes().all(|q| q.is_ascii_hexdigit())
            && label(&self.material)
            && label(&self.source)
            && (0.0001..=500.).contains(&self.lambda)
    }
    pub(crate) fn caption(&self, l: Lang) -> String {
        let value = self
            .material
            .split_once(" / ")
            .map(|(de, it)| l.t(de, it))
            .unwrap_or(self.material.as_str());
        format!("{} · {value}", l.t("Auflager", "Appoggio"))
    }
}
impl Spec {
    /// A change to a threshold must not invalidate an unrelated wall detail.
    pub(super) fn for_line(&self, kind: Kind) -> Self {
        let mut selected = self.clone();
        if kind != Kind::Ground {
            selected.wall_support = None;
        }
        if kind != Kind::Threshold {
            selected.door_support = None;
        }
        selected
    }
    pub(crate) fn selected(&self) -> Option<&Support> {
        self.wall_support.as_ref().or(self.door_support.as_ref())
    }
}

/// One common rectangle for the drawings and both FEM problems.
pub(crate) struct Seat<'a> {
    pub support: &'a Support,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
}
impl Seat<'_> {
    pub fn start(&self, bottom: f64) -> f64 {
        if bottom + 1e-9 >= self.y0 {
            self.x1
        } else {
            self.x0
        }
    }
}
impl Joint {
    pub(crate) fn assumed(&self) -> bool {
        self.spec.assumed || self.spec.selected().is_some_and(|s| s.assumed)
    }
    pub(crate) fn seat<'a>(
        &self,
        edge: &Cut,
        end: f64,
        layers: impl IntoIterator<Item = (&'a str, f64)>,
        l: Lang,
    ) -> Result<Option<Seat<'_>>> {
        let Some(s) = self.spec.selected() else {
            return Ok(None);
        };
        let check=l.t("Auflager prüfen. Plattenaufbau und Oberkante der tragenden Schicht neu zuordnen.",
               "Verificare l’appoggio. Riassociare la platea e la quota superiore dello strato portante.");
        ensure!(
            s.valid() && self.support_build.as_deref() == Some(s.build.as_str()),
            "{check}"
        );
        let mut height = 0.;
        let mut count = 0;
        for (i, (name, width)) in layers.into_iter().enumerate() {
            count = i + 1;
            ensure!(
                name == format!("B{count}") && width > 0. && width.is_finite(),
                "{check}"
            );
            if count > s.layer {
                height += width;
            }
        }
        ensure!(count>s.layer && height.is_finite() && height>=0.001 && end.is_finite() && end-edge.x1>=0.001,
            "{}",l.t("Auflagerbreite und Höhenlage prüfen. Mindestens 1 mm in beide Richtungen erforderlich.",
            "Verificare larghezza e quota dell’appoggio. Servono almeno 1 mm in entrambe le direzioni."));
        Ok(Some(Seat {
            support: s,
            x0: edge.x1,
            x1: end,
            y0: -height,
        }))
    }
}
