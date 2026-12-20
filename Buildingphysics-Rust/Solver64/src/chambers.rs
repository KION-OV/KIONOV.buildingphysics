// Optional laboratory protocol. Names identify physical chambers, not faces.
// The comparison case "published" intentionally reproduces the previous timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Turn {
    #[default]
    Published,
    Row747,
    HoldCold,
    EarlyWarm,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChamberSide {
    temp_k: f64,
    rh_pp: f64,
    transfer: f64,
    radiant_k: f64,
}
impl ChamberSide {
    fn check(&self) -> Result<()> {
        ensure!(
            self.temp_k.abs() <= 0.2
                && self.rh_pp.abs() <= 3.5
                && (0.8..=1.2).contains(&self.transfer)
                && self.radiant_k.abs() <= 1.,
            "Kammerwerte außerhalb des Prüfbereichs"
        );
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChamberTrial {
    cold: ChamberSide,
    warm: ChamberSide,
    turn: Turn,
    #[serde(default)]
    trace: bool,
}
impl ChamberTrial {
    // Index in the zero-based hourly array. At this index the new state
    // is applied without blending air from opposite sides of the specimen.
    fn change(self) -> usize {
        match self.turn {
            Turn::Published => 747,
            Turn::Row747 | Turn::HoldCold => 746,
            Turn::EarlyWarm => 744,
        }
    }
    fn oriented(self, second: bool) -> [ChamberSide; 2] {
        if second {
            [self.warm, self.cold]
        } else {
            [self.cold, self.warm]
        }
    }
    fn climate(self, climate: &mut [[f64; 4]]) -> Result<()> {
        self.cold.check()?;
        self.warm.check()?;
        if climate.len() > 746 {
            // The two unavailable rows are bounded by the last valid
            // pre-turn air sample and the first valid post-turn sample.
            match self.turn {
                Turn::HoldCold => {
                    let x = climate[743];
                    climate[744..746].fill(x);
                }
                Turn::EarlyWarm => {
                    let x = climate[746];
                    climate[744..746].fill(x);
                }
                _ => {}
            }
        }
        for (i, row) in climate.iter_mut().enumerate() {
            for (j, bc) in self.oriented(i >= self.change()).iter().enumerate() {
                row[j] += bc.temp_k;
                row[j + 2] += bc.rh_pp;
                ensure!(
                    (0.0..=100.0).contains(&row[j + 2]),
                    "Ungültige relative Kammerfeuchte"
                );
            }
        }
        Ok(())
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChamberRequest {
    case: usize,
    cells: usize,
    steps: usize,
    hours: usize,
    chamber: ChamberTrial,
}

pub fn chamber_case(path: &Path) -> Result<Value> {
    let s: ChamberRequest = serde_json::from_slice(&std::fs::read(path)?)?;
    let request = InverseRun {
        case: s.case,
        cells: s.cells,
        steps: s.steps,
        hours: s.hours,
        variant: solver::Variant::Base,
        chamber_delta: [0.; 4],
        parameters: JointParameters {
            cs_vapor: 1.,
            wf_vapor: 1.,
            cs_liquid: 1.,
            mw_mu: 1.,
            cs_lock: 1.,
            lambda_cs: 1.,
            lambda_wf: 1.,
            lambda_mw: 1.,
        },
        trial: Some(s.chamber),
    };
    run_inverse(request)
}

#[cfg(test)]
mod chamber_checks {
    use super::*;
    fn trial(turn: Turn) -> ChamberTrial {
        ChamberTrial {
            cold: ChamberSide {
                temp_k: 0.2,
                rh_pp: -3.5,
                transfer: 0.8,
                radiant_k: -1.,
            },
            warm: ChamberSide {
                temp_k: -0.2,
                rh_pp: 3.5,
                transfer: 1.2,
                radiant_k: 1.,
            },
            turn,
            trace: false,
        }
    }
    #[test]
    fn biases_rotate_with_chambers() -> Result<()> {
        for turn in [
            Turn::Published,
            Turn::Row747,
            Turn::HoldCold,
            Turn::EarlyWarm,
        ] {
            let k = trial(turn);
            let mut rows = vec![[2., 28., 80., 50.]; 1440];
            rows[744..746].fill([15., 15., 65., 65.]);
            rows[746..].fill([28., 2., 50., 80.]);
            k.climate(&mut rows)?;
            assert_eq!(rows[743], [2.2, 27.8, 76.5, 53.5]);
            assert_eq!(rows[747], [27.8, 2.2, 53.5, 76.5]);
            if turn == Turn::EarlyWarm {
                assert_eq!(rows[744], rows[747]);
            }
            if turn == Turn::HoldCold {
                assert_eq!(rows[745], rows[743]);
            }
            assert_eq!(k.oriented(false)[1].transfer, k.oriented(true)[0].transfer);
        }
        Ok(())
    }
    #[test]
    fn invalid_inputs_are_rejected() {
        let mut k = trial(Turn::Row747);
        assert!(k.climate(&mut [[0., 0., 5., 99.]]).is_err());
        k.warm.transfer = 0.0;
        assert!(k.climate(&mut [[0., 0., 5., 50.]]).is_err());
        assert!(
            serde_json::from_str::<ChamberRequest>(
                r#"{"case":2,"chamber":{},"hours":1440,"extra":1}"#
            )
            .is_err()
        );
    }
}
