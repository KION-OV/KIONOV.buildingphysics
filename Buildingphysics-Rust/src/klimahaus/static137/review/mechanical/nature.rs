//! Nature 4.1 compares the total design flow of a row with its volume.
//! The device count applies only to reference capacity. Type B uses half
//! the gross supply, both for the draft and for available reference flow.
use super::super::flow::{RESIDENTIAL_RATE, effective};
use super::{Kind, Lang, Reading};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NatureFlow {
    pub minimum: f64,
    pub shortfall: f64,
    pub effective_reference: Option<f64>,
    pub trial_gross: Option<f64>,
}

impl NatureFlow {
    pub fn shortfall_label(&self, l: Lang) -> String {
        if self.shortfall > 0. && self.shortfall < 0.001 {
            "< 0,001".to_owned()
        } else {
            l.num(self.shortfall, 3)
        }
    }

    pub fn caution(&self, l: Lang, kind: Kind) -> &'static str {
        if kind == Kind::Alternating {
            l.t(
                "Zuluft vor Halbierung. Räume, Geräte und Verteilung je Einheit gesondert prüfen.",
                "Immissione prima del dimezzamento. Verificare locali, apparecchi e ripartizione per unità.",
            )
        } else {
            l.t(
                "Rechenprobe für die Gerätezeile. Räume und Luftverteilung je Einheit gesondert prüfen.",
                "Prova per la riga VMC. Verificare separatamente locali e distribuzione per unità.",
            )
        }
    }
}

impl Reading {
    pub(in super::super) fn nature_flow(&self) -> Option<NatureFlow> {
        let volume = self.volume.filter(|v| v.is_finite() && *v > 0.)?;
        let flow = self.flow.filter(|v| v.is_finite() && *v > 0.)?;
        let minimum = volume * RESIDENTIAL_RATE;
        let shortfall = (minimum - flow).max(0.);
        let factor = self.kind.factor();
        let reference = self.reference.filter(|q| q.is_finite() && *q > 0.);
        let effective_reference = effective(self.count, reference, factor);
        // Whole m³/h at the form input, before the type-B reduction.
        let gross = (minimum / factor).ceil();
        let gross = if (gross - 1.) * factor / volume >= RESIDENTIAL_RATE {
            gross - 1.
        } else if gross * factor / volume < RESIDENTIAL_RATE {
            gross + 1.
        } else {
            gross
        };
        let trial_gross = (flow / volume < RESIDENTIAL_RATE
            && self.kind != Kind::Unknown
            && (self.kind != Kind::Alternating || self.count.is_some_and(|n| n >= 2.))
            && gross > 0.
            && gross <= 1e9
            && effective_reference.is_some_and(|q| q >= gross * factor)
            && reference
                .zip(self.maximum)
                .is_some_and(|(r, m)| m.is_finite() && m > 0. && 100. * r / m <= 70.))
        .then_some(gross);
        Some(NatureFlow {
            minimum,
            shortfall,
            effective_reference,
            trial_gross,
        })
    }
}
