//! Independent monthly engineering estimate. No Excel values are used here.
use super::{Inventory, derive};
use crate::{engine::energy::operating, model::*};
use anyhow::{Result, bail, ensure};
use chrono::{Datelike, Duration, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub version: u8,
    pub source: String,
    pub heating_degree_days: f64,
    pub reference_degree_days: f64,
    pub reference_heat_kwh_m2: Option<f64>,
    pub gross_volume_m3: f64,
    pub loss_area_m2: f64,
    pub use_type: Use,
    pub hot_water_kwh: [f64; 12],
    pub dehumidification_kwh: [f64; 12],
    pub lighting_kwh: [f64; 12],
    pub auxiliary_kwh: [f64; 12],
    pub solar_thermal_kwh: [f64; 12],
    pub pv_kwh: [f64; 12],
    pub pv_self_use_limit_kwh: [f64; 12],
    pub grid: Carrier,
    pub generators: Vec<Generator>,
    pub economy: Option<Economy>,
    pub nature: Option<Nature>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Use {
    Residential,
    NonResidential,
    Hotel,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carrier {
    pub name: String,
    pub primary_nonrenewable: f64,
    pub primary_renewable: f64,
    pub co2_kg_kwh: f64,
    pub local_fossil_kg_kwh: f64,
    pub price_eur_kwh: f64,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Service {
    Heating,
    Cooling,
    HotWater,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generator {
    pub name: String,
    pub service: Service,
    pub share: f64,
    pub efficiency: [f64; 12],
    pub delivery: f64,
    pub distribution: f64,
    pub regulation: f64,
    pub storage_loss_kwh: [f64; 12],
    /// None means electricity from the common grid / PV bus.
    pub fuel: Option<Carrier>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Economy {
    pub investment_eur: f64,
    pub grant_eur: f64,
    pub yearly_maintenance_eur: f64,
    pub baseline_energy_eur: f64,
    pub baseline_maintenance_eur: f64,
    pub discount: f64,
    pub escalation: f64,
    pub years: usize,
    pub replacements_eur: Vec<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nature {
    pub icc: Option<f64>,
    pub water_percent: Option<f64>,
}
#[derive(Default, Serialize, Clone)]
pub struct Month {
    pub month: usize,
    pub hours: usize,
    pub outdoor_c: f64,
    pub solar_kwh: f64,
    pub internal_kwh: f64,
    pub heating_loss_kwh: f64,
    pub cooling_loss_kwh: f64,
    pub heating_kwh: f64,
    pub cooling_kwh: f64,
    pub services: Option<Supply>,
}
#[derive(Default, Serialize, Clone)]
pub struct Supply {
    pub generators_kwh: Vec<f64>,
    pub dhw_solar_kwh: f64,
    pub electric_kwh: f64,
    pub grid_kwh: f64,
    pub pv_used_kwh: f64,
    pub pv_excess_kwh: f64,
    pub nonrenewable_kwh: f64,
    pub renewable_kwh: f64,
    pub co2_kg: f64,
    pub local_fossil_kg: f64,
    pub cost_eur: f64,
}
#[derive(Serialize, Clone)]
pub struct Output {
    pub method: &'static str,
    pub issues: Vec<String>,
    pub year: i32,
    pub months: [Month; 12],
    pub heating_kwh: f64,
    pub cooling_kwh: f64,
    pub plant: Option<Annual>,
}
#[derive(Serialize, Clone)]
pub struct Annual {
    pub nonrenewable_kwh: f64,
    pub renewable_kwh: f64,
    pub co2_kg: f64,
    pub local_fossil_kg: f64,
    pub cost_eur: f64,
    pub class_check: Option<Classification>,
    pub economics: Option<Cashflow>,
    pub nature_icc_ok: Option<bool>,
    pub nature_water_ok: Option<bool>,
}
#[derive(Serialize, Clone)]
pub struct Cashflow {
    pub discounted_net_eur: Vec<f64>,
    pub npv_eur: f64,
    pub discounted_payback_year: Option<usize>,
}
#[derive(Serialize, Clone)]
pub struct Classification {
    pub source: &'static str,
    pub specific_values: [f64; 4],
    pub limits: [[f64; 4]; 8],
    pub components: [&'static str; 4],
    pub worst: &'static str,
}
fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.
}
fn ok(v: f64) -> bool {
    v.is_finite() && v >= 0.
}
impl Carrier {
    fn account(&self, kwh: f64, r: &mut Supply) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && [
                    self.primary_nonrenewable,
                    self.primary_renewable,
                    self.co2_kg_kwh,
                    self.local_fossil_kg_kwh,
                    self.price_eur_kwh,
                    kwh
                ]
                .into_iter()
                .all(ok),
            "Energieträger / Vettore"
        );
        r.nonrenewable_kwh += kwh * self.primary_nonrenewable;
        r.renewable_kwh += kwh * self.primary_renewable;
        r.co2_kg += kwh * self.co2_kg_kwh;
        r.local_fossil_kg += kwh * self.local_fossil_kg_kwh;
        r.cost_eur += kwh * self.price_eur_kwh;
        Ok(())
    }
}
impl Economy {
    pub fn cashflow(&self, cost: f64) -> Result<Cashflow> {
        ensure!(
            (1..=100).contains(&self.years)
                && self.replacements_eur.len() == self.years
                && [
                    self.investment_eur,
                    self.grant_eur,
                    self.yearly_maintenance_eur,
                    self.baseline_energy_eur,
                    self.baseline_maintenance_eur,
                    cost
                ]
                .into_iter()
                .chain(self.replacements_eur.iter().copied())
                .all(ok)
                && self.discount > -1.
                && self.escalation > -1.,
            "Wirtschaftlichkeit / Economia"
        );
        let mut net = self.grant_eur - self.investment_eur;
        let mut values = vec![net];
        for i in 1..=self.years {
            let saving = (self.baseline_energy_eur - cost)
                * (1. + self.escalation).powi(i as i32 - 1)
                + self.baseline_maintenance_eur
                - self.yearly_maintenance_eur
                - self.replacements_eur[i - 1];
            net += saving / (1. + self.discount).powi(i as i32);
            ensure!(net.is_finite(), "Kapitalwert / VAN");
            values.push(net);
        }
        let payback = values.iter().position(|v| *v >= 0.);
        Ok(Cashflow {
            discounted_net_eur: values,
            npv_eur: net,
            discounted_payback_year: payback,
        })
    }
}
/// Anlage 8 §§3.1–3.2. Comparisons before display rounding.
pub fn classify(
    use_type: Use,
    site_ref_ratio: f64,
    net: f64,
    volume: f64,
    sv: f64,
    values: [f64; 4],
) -> Result<Classification> {
    ensure!(
        [site_ref_ratio, net, volume, sv].into_iter().all(positive) && values.into_iter().all(ok),
        "Klasseneingaben / Dati classe"
    );
    let mut limits = [
        [10., 100., 15., 0.],
        [27., 135., 27., 0.],
        [30., 150., 30., 30.],
        [50., 200., 50., 50.],
        [70., 250., 70., 70.],
        [90., 300., 90., 90.],
        [120., 340., 120., 120.],
        [160., 400., 160., 160.],
    ];
    let names = ["Gold", "A0", "A", "B", "C", "D", "E", "F", "G"];
    let small = if net <= 130. && sv > 0.7 {
        sv / 0.7
    } else {
        1.
    };
    let height = match use_type {
        Use::Residential => 1.,
        _ => (volume / (3. * net)).max(1.),
    };
    for row in &mut limits {
        for (i, v) in row.iter_mut().enumerate() {
            *v *= small
                * if i == 0 {
                    1.
                } else {
                    site_ref_ratio
                        * if i == 2 && matches!(use_type, Use::Hotel) {
                            2.
                        } else {
                            height
                        }
                };
            ensure!(ok(*v), "Grenzwert / Limite");
        }
    }
    let levels: [usize; 4] =
        std::array::from_fn(|i| limits.iter().position(|r| values[i] <= r[i]).unwrap_or(8));
    Ok(Classification {
        source: "DLH 6/2025 · Anlage 8 §3 · Tab. 3, (1)–(4.4)",
        specific_values: values,
        limits,
        components: levels.map(|i| names[i]),
        worst: names[*levels.iter().max().unwrap()],
    })
}
impl Input {
    pub fn supply(&self, m: &Month) -> Result<Supply> {
        ensure!(
            self.version == 1 && !self.source.trim().is_empty() && (1..=12).contains(&m.month),
            "Version / Quelle / Fonte"
        );
        let i = m.month - 1;
        let hot = self.hot_water_kwh[i];
        let pv = self.pv_kwh[i];
        ensure!(
            [
                hot,
                pv,
                self.lighting_kwh[i],
                self.auxiliary_kwh[i],
                self.solar_thermal_kwh[i],
                self.pv_self_use_limit_kwh[i],
                self.dehumidification_kwh[i],
                m.heating_kwh,
                m.cooling_kwh
            ]
            .into_iter()
            .all(ok),
            "Monat / Mese {}",
            m.month
        );
        let mut r = Supply::default();
        r.dhw_solar_kwh = self.solar_thermal_kwh[i].min(hot);
        r.electric_kwh = self.lighting_kwh[i] + self.auxiliary_kwh[i];
        let needs = [
            m.heating_kwh,
            m.cooling_kwh + self.dehumidification_kwh[i],
            hot - r.dhw_solar_kwh,
        ];
        let mut shares = [0.; 3];
        for g in &self.generators {
            let service = g.service as usize;
            ensure!(
                !g.name.trim().is_empty()
                    && [g.share, g.delivery, g.distribution, g.regulation]
                        .into_iter()
                        .all(|v| positive(v) && v <= 1.)
                    && positive(g.efficiency[i])
                    && ok(g.storage_loss_kwh[i]),
                "Anlage / Impianto {}",
                g.name
            );
            shares[service] += g.share;
            let kwh = (needs[service] * g.share / (g.delivery * g.distribution * g.regulation)
                + g.storage_loss_kwh[i])
                / g.efficiency[i];
            if let Some(carrier) = &g.fuel {
                carrier.account(kwh, &mut r)?
            } else {
                r.electric_kwh += kwh;
            }
            r.generators_kwh.push(kwh);
        }
        for j in 0..3 {
            ensure!(
                (shares[j] - 1_f64).abs() < 1e-8 || (needs[j] == 0. && shares[j] == 0.),
                "Deckung / Copertura {}",
                ["H", "C", "WW"][j]
            );
        }
        r.pv_used_kwh = pv.min(self.pv_self_use_limit_kwh[i]).min(r.electric_kwh);
        r.pv_excess_kwh = pv - r.pv_used_kwh;
        r.grid_kwh = r.electric_kwh - r.pv_used_kwh;
        self.grid.account(r.grid_kwh, &mut r)?;
        r.renewable_kwh += r.pv_used_kwh + r.dhw_solar_kwh;
        Ok(r)
    }
    fn annual(&self, months: &mut [Month; 12], inv: &Inventory) -> Result<Annual> {
        let mut a = Annual {
            nonrenewable_kwh: 0.,
            renewable_kwh: 0.,
            co2_kg: 0.,
            local_fossil_kg: 0.,
            cost_eur: 0.,
            class_check: None,
            economics: None,
            nature_icc_ok: None,
            nature_water_ok: None,
        };
        for m in months {
            let r = self.supply(m)?;
            a.nonrenewable_kwh += r.nonrenewable_kwh;
            a.renewable_kwh += r.renewable_kwh;
            a.co2_kg += r.co2_kg;
            a.local_fossil_kg += r.local_fossil_kg;
            a.cost_eur += r.cost_eur;
            m.services = Some(r);
        }
        ensure!(
            [
                self.reference_degree_days,
                self.heating_degree_days,
                self.loss_area_m2,
                self.gross_volume_m3
            ]
            .into_iter()
            .all(positive),
            "HGT · S/V"
        );
        if let Some(v) = self.reference_heat_kwh_m2 {
            let net = inv.totals.net_m2;
            a.class_check = Some(classify(
                self.use_type,
                self.heating_degree_days / self.reference_degree_days,
                net,
                inv.totals.net_m3,
                self.loss_area_m2 / self.gross_volume_m3,
                [
                    v,
                    (a.nonrenewable_kwh + a.renewable_kwh) / net,
                    a.co2_kg / net,
                    a.local_fossil_kg / net,
                ],
            )?);
        }
        if let Some(e) = &self.economy {
            a.economics = Some(e.cashflow(a.cost_eur)?);
        }
        if let Some(n) = &self.nature {
            if let Some(v) = n.icc {
                ensure!(v.is_finite(), "ICC");
                a.nature_icc_ok = Some(v <= 250.);
            }
            if let Some(v) = n.water_percent {
                ensure!(v.is_finite(), "WKW");
                a.nature_water_ok = Some(v >= 30.);
            }
        }
        Ok(a)
    }
}

// Return the part of a demand which remains after utilisation of the
// opposing flow. exp_m1 avoids cancellation around a gain ratio of one.
fn residual(need: f64, available: f64, exponent: f64) -> f64 {
    if need <= 0. {
        return 0.;
    }
    if available <= 0. {
        return need - available;
    }
    let log = (available / need).ln();
    if log.abs() < 1e-10 {
        return need / (1. + exponent);
    }
    need * log.exp_m1() / ((1. + exponent) * log).exp_m1()
}
pub fn calculate(p: &Project, c: &Case) -> Result<Output> {
    p.check_weather()?;
    c.require_envelope()?;
    let inv = derive(p, c)?;
    let q = &inv.totals;
    let weather = &p.weather.hours;
    ensure!(p.site.oriented, "Nordrichtung / Nord");
    ensure!(
        matches!(weather.len(), 8760 | 8784),
        "Vollständiges UTC-Jahr / Anno UTC completo"
    );
    let year = weather[0].middle().year();
    ensure!(
        weather[0].middle().ordinal() == 1
            && weather[0].middle().hour() == 0
            && weather.last().unwrap().middle().year() == year
            && weather.last().unwrap().middle().hour() == 23
            && weather.last().unwrap().middle().month() == 12
            && weather.last().unwrap().middle().day() == 31,
        "UTC"
    );
    let mut ground = 0.;
    let mut air = c.bridge_h()?;
    for a in &inv.surfaces {
        match a.boundary {
            "ground" => ground += a.area_m2 * a.u,
            "unheated" => bail!(
                "Temperaturkorrektur fehlt / Correzione termica mancante · {}",
                a.id
            ),
            _ => air += a.area_m2 * a.u,
        }
    }
    let panes = c.window_data()?;
    let mut solar = vec![];
    let mut zones = vec![];
    let mut capacity = 0.;
    let mut vent = 0.;
    let u = &c.usage;
    for z in &c.model.zones {
        if !z.inside || c.model.shell.boundary.unheated.contains(&z.id) {
            continue;
        }
        let v = c.usage_for(z);
        crate::engine::energy::validate_usage(v)?;
        ensure!(
            !v.free_floating && v.heat == u.heat && v.cool == u.cool && v.ground == u.ground,
            "Einheitliche Solltemperaturen erforderlich / Temperature uniformi richieste"
        );
        capacity += v.capacity * z.area / 3.6 + 0.335 * z.volume;
        vent += 0.335 * z.volume * v.air_change * (1. - v.recovery);
        zones.push((v, z));
    }
    for (f, o) in c.model.openings() {
        if !o.window()
            || f.to.is_some()
            || !c.model.zones[f.from].inside
            || c.model
                .shell
                .boundary
                .unheated
                .contains(&c.model.zones[f.from].id)
        {
            continue;
        }
        let v = c.usage_for(&c.model.zones[f.from]);
        let g = c
            .parts
            .get(&crate::library::components::window(o.id))
            .and_then(|s| s.part.window.as_ref())
            .map_or(v.gain_factor, |w| w.g);
        let glass = panes.get(&o.id).map_or(1., |w| w.glass_share);
        solar.push((f.bearing(p.site.north), o.area * glass * g * (1. - v.shade)));
    }
    ensure!(
        air >= 0. && positive(air + vent + ground) && positive(q.net_m2),
        "H / A"
    );
    let mut months: [Month; 12] = Default::default();
    let mut extra_vent = [0.; 12];
    for h in weather {
        ensure!(
            h.ghi.is_some() && h.dni.is_some() && h.dhi.is_some(),
            "GHI / DNI / DHI"
        );
        let i = h.middle().month0() as usize;
        let m = &mut months[i];
        m.month = i + 1;
        m.hours += 1;
        m.outdoor_c += h.t;
        let sun = h.sun(&p.site);
        let local = h.middle() + Duration::minutes((p.site.utc_offset * 60.).round() as i64);
        for (v, z) in &zones {
            if operating(local.hour(), v) {
                m.internal_kwh += (v.occupancy * 75. + v.watt_per_m2 * z.area) / 1000.;
            } else if h.t < v.cool {
                extra_vent[i] +=
                    0.335 * z.volume * v.night_air * (1. - v.recovery) * (v.cool - h.t) / 1000.;
            }
        }
        for &(az, aperture) in &solar {
            m.solar_kwh += h.solar_vertical(sun, az) * aperture / 1000.;
        }
    }
    let mut heating_kwh = 0.;
    let mut cooling_kwh = 0.;
    let a = 1. + capacity / (air + vent + ground) / 15.;
    for (i, m) in months.iter_mut().enumerate() {
        ensure!(m.hours > 0, "Monat / Mese");
        let hours = m.hours as f64;
        m.outdoor_c /= hours;
        let loss =
            |t: f64| ((air + vent) * (t - m.outdoor_c) + ground * (t - u.ground)) * hours / 1000.;
        let gains = m.internal_kwh + m.solar_kwh;
        m.heating_loss_kwh = loss(u.heat);
        m.cooling_loss_kwh = loss(u.cool) + extra_vent[i];
        m.heating_kwh = residual(m.heating_loss_kwh, gains, a);
        m.cooling_kwh = if m.cooling_loss_kwh < 0. {
            gains - m.cooling_loss_kwh
        } else {
            residual(gains, m.cooling_loss_kwh, a)
        };
        ensure!(ok(m.heating_kwh) && ok(m.cooling_kwh), "Energie / Energia");
        heating_kwh += m.heating_kwh;
        cooling_kwh += m.cooling_kwh;
    }
    let plant =
        c.kh.as_ref()
            .map(|settings| settings.annual(&mut months, &inv))
            .transpose()?;
    let mut issues = inv.issues;
    issues.push("engineering-estimate-not-validated".into());
    if plant.is_none() {
        issues.push("plant-input-missing".into());
    }
    Ok(Output {
        method: "KIONOV monthly / 1",
        issues,
        year,
        months,
        heating_kwh,
        cooling_kwh,
        plant,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn class_edges() -> Result<()> {
        for (values, expected) in [
            ([10., 100., 15., 0.], "Gold"),
            ([27., 135., 27., 0.], "A0"),
            ([10., 80., 8., 0.0001], "A"),
            ([30., 151., 27., 0.], "B"),
            ([161., 0., 0., 0.], "G"),
        ] {
            assert_eq!(
                classify(Use::Residential, 1., 150., 410., 0.8, values)?.worst,
                expected
            );
        }
        assert_eq!(
            classify(Use::Residential, 1., 130., 300., 1.4, [20., 200., 30., 0.])?.worst,
            "Gold"
        );
        assert_eq!(
            classify(
                Use::NonResidential,
                1.2,
                150.,
                900.,
                0.7,
                [10., 240., 36., 0.]
            )?
            .worst,
            "Gold"
        );
        assert!(classify(Use::Hotel, 0., 150., 900., 0.7, [0.; 4]).is_err());
        Ok(())
    }
    #[test]
    fn stable_utilisation() {
        assert_eq!(residual(100., 100., 3.), 25.);
        assert!((residual(100., 100.000001, 3.) - 25.).abs() < 1e-5);
        assert_eq!(residual(100., 0., 2.), 100.);
        assert_eq!(residual(-10., 10., 2.), 0.);
    }
    #[test]
    fn investment() -> Result<()> {
        let e = Economy {
            investment_eur: 1100.,
            grant_eur: 100.,
            yearly_maintenance_eur: 50.,
            baseline_energy_eur: 750.,
            baseline_maintenance_eur: 0.,
            discount: 0.,
            escalation: 0.,
            years: 3,
            replacements_eur: vec![0., 0., 100.],
        };
        let f = e.cashflow(200.)?;
        assert_eq!(f.discounted_payback_year, Some(2));
        assert_eq!(f.npv_eur, 400.);
        Ok(())
    }
}
