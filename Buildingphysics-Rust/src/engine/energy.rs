//! Implicit hourly zone balance with ideal heating/cooling. Each opaque internal
//! separator is counted once. Air quality and water vapour use mixed zone balances.
use super::Cancel;
use crate::model::*;
use crate::weather::Hour;
use anyhow::{Result, ensure};
use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct ZoneHour {
    pub air: f64,
    #[serde(default)]
    pub surface: f64,
    pub operative: f64,
    pub co2: f64,
    pub rh: f64,
    pub heat: f64,
    pub cool: f64,
    pub solar: f64,
    pub condensate_g: f64,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Monthly {
    pub year: i32,
    pub month: u32,
    pub heat: f64,
    pub cool: f64,
    pub solar: f64,
    pub hours: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Energy {
    pub start: DateTime<Utc>,
    pub hours: usize,
    pub monthly: Vec<Monthly>,
    pub zones: Vec<Vec<ZoneHour>>,
    pub heat: f64,
    pub cool: f64,
    pub peak_heat: f64,
    pub peak_cool: f64,
    pub imbalance_wh: f64,
    pub free_zone_hours: u64,
    pub summer_hours: u64,
    pub solar_available: bool,
    pub heating_area: f64,
}
#[derive(Clone, Copy)]
struct Window {
    a: f64,
    g: Option<f64>,
    angle: f64,
}
#[derive(Default)]
struct Node {
    h_air: f64,
    h_ground: f64,
    area: f64,
    windows: Vec<Window>,
    links: Vec<(usize, f64)>,
}
#[derive(Default, Clone, Copy)]
struct Row {
    diag: f64,
    rhs: f64,
    ach: f64,
    people: f64,
    solar: f64,
    active: bool,
}
pub fn saturation_g(t: f64) -> f64 {
    let es = if t >= 0. {
        610.94 * (17.625 * t / (243.04 + t)).exp()
    } else {
        610.94 * (22.587 * t / (273.86 + t)).exp()
    };
    1000. * es / (461.5 * (273.15 + t))
}
pub fn operating(hour: u32, u: &Usage) -> bool {
    if u.start_hour < u.end_hour {
        hour >= u.start_hour && hour < u.end_hour
    } else {
        hour >= u.start_hour || hour < u.end_hour
    }
}
pub(crate) fn controlled(c: &Case, z: &Zone) -> bool {
    z.inside && !c.usage_for(z).free_floating && !c.model.shell.boundary.unheated.contains(&z.id)
}
pub(crate) fn ventilation(volume: f64, ach: f64, recovery: f64) -> f64 {
    0.335 * volume * ach * (1. - recovery)
}
pub(crate) fn internal_gain(u: &Usage, area: f64) -> f64 {
    u.occupancy * 75. + u.watt_per_m2 * area
}
fn row(hour: &Hour, n: &Node, z: &Zone, u: &Usage, site: &Site, temperature: f64, dt: f64) -> Row {
    let local = hour.middle() + Duration::minutes((site.utc_offset * 60.).round() as i64);
    let active = operating(local.hour(), u);
    let people = if active { u.occupancy } else { 0. };
    // Use the same fixed site offset and midpoint as the occupancy schedule.
    // The energy report separately groups observations by their UTC midpoint.
    let summer = (5..=9).contains(&local.month());
    let shade = if summer || !u.summer_shade {
        u.shade
    } else {
        0.
    };
    let ach = u.air_change
        + if (summer || !u.summer_night_air)
            && !active
            && hour.t < temperature
            && temperature > u.heat
        {
            u.night_air
        } else {
            0.
        };
    let vent = ventilation(z.volume, ach, u.recovery);
    let sun = hour.sun(site);
    let solar = n
        .windows
        .iter()
        .map(|w| {
            hour.solar_vertical(sun, w.angle) * w.a * w.g.unwrap_or(u.gain_factor) * (1. - shade)
        })
        .sum();
    let intern = if active { internal_gain(u, z.area) } else { 0. };
    let c = (u.capacity * z.area / 3.6 + z.volume * 0.335) / dt;
    let diag = c + n.h_air + n.h_ground + vent + n.links.iter().map(|(_, h)| *h).sum::<f64>();
    let rhs = temperature * c + (n.h_air + vent) * hour.t + n.h_ground * u.ground + solar + intern;
    Row {
        diag,
        rhs,
        ach,
        people,
        solar,
        active,
    }
}
pub(crate) fn validate_usage(u: &Usage) -> Result<()> {
    ensure!(
        u.heat <= u.cool
            && u.heat >= -30.
            && u.cool <= 70.
            && (0.0..=50.).contains(&u.air_change)
            && (0.0..=50.).contains(&u.night_air)
            && (0.0..=100000.0).contains(&u.occupancy)
            && (0.0..=10000.).contains(&u.capacity)
            && (-90.0..=120.).contains(&u.ground)
            && (-90.0..=120.).contains(&u.start_t)
            && (0.0..=10000.).contains(&u.watt_per_m2)
            && u.start_hour <= 23
            && u.end_hour <= 24
            && (0.0..=100.0).contains(&u.initial_rh)
            && [u.gain_factor, u.recovery, u.shade]
                .iter()
                .all(|v| (0.0..=1.0).contains(v)),
        "Nutzungsprofil / Parametri d’uso"
    );
    Ok(())
}
pub fn calculate(p: &Project, c: &Case, stop: &Cancel) -> Result<Energy> {
    p.check_weather()?;
    c.model.ready()?;
    c.fabric.validate()?;
    c.require_envelope()?;
    let ventilated = crate::klimahaus::static137::cladding::Local::for_case(c)?;
    let panes = c.window_data()?;
    // The local profile's surface resistance is not a building-wide adjustment.
    let rsi = if c.assigned_walls() {
        0.13
    } else {
        c.fabric.rsi
    };
    ensure!(
        p.site.oriented,
        "Nordrichtung bestätigen / Confermare il nord"
    );
    let model = &c.model;
    let f = &c.fabric;
    let n = model.zones.len();
    let hours = p.weather.hours.len();
    let u = f.u();
    ensure!(
        n.saturating_mul(hours) <= 6_000_000,
        "Zeitfenster oder Zonenzahl reduzieren / Ridurre ore o zone"
    );
    let mut nodes: Vec<Node> = (0..n).map(|_| Node::default()).collect();
    let mut unique = BTreeSet::new();
    for face in &model.faces {
        let i = face.from;
        if let Some(j) = face.to {
            let key = (
                face.wall,
                i.min(j),
                i.max(j),
                face.a.x.min(face.b.x).to_bits(),
                face.a.y.min(face.b.y).to_bits(),
                face.a.x.max(face.b.x).to_bits(),
                face.a.y.max(face.b.y).to_bits(),
            );
            if !unique.insert(key) {
                continue;
            }
            let separator = c
                .wall_part(face)
                .map_or(1. / (2. * rsi + face.thickness / 0.8), |p| p.opaque_u());
            let g = face.opaque * separator
                + face
                    .openings
                    .iter()
                    .map(|o| {
                        o.area
                            * if o.window() {
                                panes.get(&o.id).map_or(f.uw, |w| w.uw)
                            } else {
                                c.door_u(o.id)
                            }
                    })
                    .sum::<f64>();
            nodes[i].links.push((j, g));
            nodes[j].links.push((i, g));
            nodes[i].area += face.gross;
            nodes[j].area += face.gross;
        } else {
            nodes[i].area += face.gross;
            let wall_u = ventilated
                .face(c, face)
                .unwrap_or_else(|| c.wall_part(face).map_or(u, |p| p.opaque_u()));
            let wall_h = face.opaque * wall_u;
            if model.shell.boundary.buried.contains(&face.wall) {
                nodes[i].h_ground += wall_h;
            } else {
                nodes[i].h_air += wall_h;
            }
            for op in &face.openings {
                if op.window() {
                    let pane = panes.get(&op.id);
                    nodes[i].h_air += op.area * pane.map_or(f.uw, |p| p.uw);
                    nodes[i].windows.push(Window {
                        a: op.area * pane.map_or(1., |p| p.glass_share),
                        g: c.parts
                            .get(&crate::library::components::window(op.id))
                            .and_then(|s| s.part.window.as_ref())
                            .map(|w| w.g),
                        angle: face.bearing(p.site.north),
                    })
                } else {
                    nodes[i].h_air += op.area * c.door_u(op.id)
                }
            }
        }
    }
    let mut decks = BTreeSet::new();
    for d in &model.horizontal {
        if d.junction {
            continue;
        }
        let i = d.from;
        let local = ventilated
            .deck(c, d)
            .or_else(|| c.parts.get(&model.slab_key(d)).map(|p| p.opaque_u()));
        if let Some(j) = d.to {
            if !decks.insert((i.min(j), i.max(j))) {
                continue;
            }
            let g = d.area * local.unwrap_or(1. / (2. * rsi + 0.22 / 1.6));
            nodes[i].links.push((j, g));
            nodes[j].links.push((i, g));
            nodes[i].area += d.area;
            nodes[j].area += d.area;
        } else {
            if d.top {
                nodes[i].h_air += d.area * local.unwrap_or(f.roof_u)
            } else {
                let h = d.area * local.unwrap_or(f.floor_u);
                if model.zones[i].floor > model.shell.ground {
                    nodes[i].h_air += h
                } else {
                    nodes[i].h_ground += h
                }
            }
            nodes[i].area += d.area
        }
    }
    let lines = c.checked_lines()?;
    let unheated = &model.shell.boundary.unheated;
    let sum_area = model.zones.iter().map(|z| z.area).sum::<f64>();
    let mut t = Vec::new();
    let mut vapor = Vec::new();
    for (i, z) in model.zones.iter().enumerate() {
        let use_ = c.usage_for(z);
        validate_usage(use_)?;
        t.push(use_.start_t);
        vapor.push(saturation_g(use_.start_t) * use_.initial_rh * 0.01);
        if let Some(b) = &lines {
            nodes[i].h_air += b.air[i] + f.chi * z.area / sum_area;
            nodes[i].h_ground += b.soil[i];
            ensure!(nodes[i].h_ground >= 0., "Erdkontakt / Terreno");
        } else {
            nodes[i].h_air += (c.edge_length() * f.psi + f.chi) * z.area / sum_area;
        }
        ensure!(nodes[i].h_air >= 0., "Wärmebrücken / Ponti termici");
    }
    let regulated: Vec<_> = model.zones.iter().map(|z| controlled(c, z)).collect();
    let mut co2 = vec![420.; n];
    let mut rows = vec![Row::default(); n];
    let mut months = BTreeMap::new();
    let mut out = Energy {
        start: p.weather.hours[0].time,
        hours,
        monthly: vec![],
        zones: (0..n).map(|_| Vec::with_capacity(hours)).collect(),
        heat: 0.,
        cool: 0.,
        peak_heat: 0.,
        peak_cool: 0.,
        imbalance_wh: 0.,
        free_zone_hours: 0,
        summer_hours: 0,
        heating_area: model
            .zones
            .iter()
            .filter(|z| !unheated.contains(&z.id))
            .map(|z| z.area)
            .sum(),
        solar_available: p.weather.hours.iter().all(|h| h.ghi.is_some()),
    };
    let steps = c.energy_steps;
    ensure!(
        [1, 2, 4, 8].contains(&steps),
        "Zeitschritte / Passi temporali"
    );
    let dt = 1. / steps as f64;
    let mut totals = vec![ZoneHour::default(); n];
    for (k, hour) in p.weather.hours.iter().enumerate() {
        if k % 8 == 0 {
            stop.check()?
        }
        let mid = hour.middle();
        let mon: &mut Monthly = months.entry((mid.year(), mid.month())).or_default();
        mon.year = mid.year();
        mon.month = mid.month();
        mon.hours += 1;
        totals.fill(ZoneHour::default());
        for step in 0..steps {
            let last = step + 1 == steps;
            for i in 0..n {
                let z = &model.zones[i];
                rows[i] = row(hour, &nodes[i], z, c.usage_for(z), &p.site, t[i], dt)
            }
            let mut err = 0.;
            for _ in 0..400 {
                err = 0.;
                for i in 0..n {
                    let z = &model.zones[i];
                    let a = c.usage_for(z);
                    let r = rows[i];
                    let b = r.rhs + nodes[i].links.iter().map(|(j, g)| t[*j] * g).sum::<f64>();
                    let uncon = b / r.diag;
                    let next = if !regulated[i] {
                        uncon
                    } else {
                        uncon.clamp(a.heat, a.cool)
                    };
                    err = f64::max(err, (next - t[i]).abs());
                    t[i] = next;
                }
                if err < 1e-9 {
                    break;
                }
            }
            ensure!(
                err < 1e-7,
                "Zonen ohne Konvergenz / Zone senza convergenza · {k}"
            );
            let mut heating = 0.;
            let mut cooling = 0.;
            for i in 0..n {
                let z = &model.zones[i];
                let a = c.usage_for(z);
                let r = rows[i];
                let node = &nodes[i];
                let b = r.rhs + node.links.iter().map(|(j, g)| t[*j] * g).sum::<f64>();
                let residual = t[i] * r.diag - b;
                let load = if !regulated[i] {
                    0.
                } else if (t[i] - a.heat).abs() < 1e-8 || (t[i] - a.cool).abs() < 1e-8 {
                    residual
                } else {
                    0.
                };
                let ht = load.max(0.) / 1000.;
                let cl = (-load).max(0.) / 1000.;
                heating += ht;
                cooling += cl;
                out.imbalance_wh += (residual - load).abs() * dt;
                let air_flow = node.h_air * (t[i] - hour.t)
                    + node.h_ground * (t[i] - a.ground)
                    + node
                        .links
                        .iter()
                        .map(|(j, g)| g * (t[i] - t[*j]))
                        .sum::<f64>();
                let operative = t[i] - 0.5 * rsi * air_flow / node.area.max(1e-6);
                let outdoor = saturation_g(hour.t) * hour.rh / 100.;
                let mixing = (-r.ach * dt).exp();
                let add = if r.ach > 1e-9 {
                    (1. - mixing) / r.ach
                } else {
                    dt
                };
                co2[i] = 420. + (co2[i] - 420.) * mixing + r.people * 18000. / z.volume * add;
                let humidity =
                    outdoor + (vapor[i] - outdoor) * mixing + r.people * 50. / z.volume * add;
                let sat = saturation_g(t[i]);
                vapor[i] = humidity.min(sat);
                if last && !regulated[i] {
                    out.free_zone_hours += 1
                }
                if last && r.active && operative > a.cool {
                    out.summer_hours += 1
                }
                let result = &mut totals[i];
                result.air = t[i];
                result.surface = 2. * operative - t[i];
                result.operative = operative;
                result.co2 = co2[i];
                result.rh = 100. * vapor[i] / sat;
                result.heat += ht * dt;
                result.cool += cl * dt;
                result.solar += r.solar * dt / 1000.;
                result.condensate_g += (humidity - vapor[i]).max(0.) * z.volume;
                ensure!(
                    [t[i], operative, result.rh, result.co2, load]
                        .iter()
                        .all(|x| x.is_finite()),
                    "Zonenbilanz / Bilancio della zona"
                );
                if last {
                    mon.solar += result.solar;
                    out.zones[i].push(*result);
                }
            }
            out.heat += heating * dt;
            out.cool += cooling * dt;
            mon.heat += heating * dt;
            mon.cool += cooling * dt;
            out.peak_heat = out.peak_heat.max(heating);
            out.peak_cool = out.peak_cool.max(cooling);
        }
    }
    out.monthly = months.into_values().collect();
    Ok(out)
}

#[cfg(test)]
mod seasonal_tests {
    use super::*;
    use chrono::TimeZone;

    fn usage(night: bool, shade: bool) -> Usage {
        let u = Usage {
            night_air: 1.5,
            shade: 0.38,
            ..Default::default()
        };
        let mut v = serde_json::to_value(u).unwrap();
        v["summer_night_air"] = night.into();
        v["summer_shade"] = shade.into();
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn periods_can_limit_one_gain_or_air_change_at_a_time() {
        let p = Project::sample();
        let z = &p.cases[0].model.zones[0];
        let mut site = p.site.clone();
        site.utc_offset = 1.;
        let mut n = Node::default();
        n.windows.push(Window {
            a: 2.,
            g: Some(0.5),
            angle: 0.,
        });
        let mut h = p.weather.hours[0];
        h.t = 10.;
        h.ghi = Some(0.);
        h.dni = Some(0.);
        h.dhi = Some(200.);
        for (m, d, he, season) in [
            (4, 30, 23, false),
            (5, 1, 0, true),
            (5, 1, 1, true),
            (9, 30, 23, true),
            (10, 1, 0, false),
            (12, 25, 0, false),
        ] {
            // Fixed site offset. With end stamps the 23:00 UTC observation
            // covers 22:30 UTC, i.e. 23:30 locally at UTC+1.
            h.time = Utc.with_ymd_and_hms(2022, m, d, he, 0, 0).unwrap();
            for night in [false, true] {
                for shade in [false, true] {
                    let u = usage(night, shade);
                    let r = row(&h, &n, z, &u, &site, 23., 1.);
                    let extra = if !night || season { 1.5 } else { 0. };
                    let solar = if !shade || season { 62. } else { 100. };
                    assert!(
                        (r.ach - u.air_change - extra).abs() < 1e-10,
                        "vent {m} {d} {he} {night}"
                    );
                    assert!(
                        (r.solar - solar).abs() < 1e-10,
                        "solar {m} {d} {he} {shade}"
                    );
                }
            }
        }
    }

    #[test]
    fn old_usage_round_trip_has_no_optional_keys() {
        let data = serde_json::to_value(usage(false, false)).unwrap();
        assert!(data.get("summer_night_air").is_none());
        assert!(data.get("summer_shade").is_none());
        let next = serde_json::to_value(usage(true, true)).unwrap();
        assert_eq!(next["summer_night_air"], true);
        assert_eq!(next["summer_shade"], true);
    }
}
