use super::*;

/// Independent owner ledger. A replacement exactly at the end is paired
/// with its full negative residual at the same discount date.
pub(super) fn schedule(items: &[Item], horizon: u32, growth: f64, real: f64) -> Option<Vec<Year>> {
    if !PERIODS.contains(&horizon)
        || growth <= -1.
        || real <= -1.
        || items.iter().any(|i| {
            !i.years.is_some_and(|y| LIVES.contains(&y)) || i.unit.is_none() || i.amount.is_none()
        })
    {
        return None;
    }
    (0..=horizon)
        .map(|year| {
            let mut base = 0.;
            let mut residual = 0.;
            let mut positions = Vec::new();
            for i in items {
                let life = i.years?;
                let price = i.unit? * i.amount?;
                if year % life == 0 {
                    base += price;
                    positions.push(i.row);
                }
                if year == horizon {
                    let age = year % life;
                    let paid = price * (1. + growth).powi((year - age) as i32);
                    residual -= paid * (life - age) as f64 / life as f64;
                }
            }
            let base = number(base)?;
            let residual = number(residual)?;
            let purchases = number(base * (1. + growth).powi(year as i32))?;
            let discount = number((1. + real).powi(-(year as i32)))?;
            let present = number((purchases + residual) * discount)?;
            Some(Year {
                year,
                positions,
                base,
                purchases,
                residual,
                discount,
                present,
            })
        })
        .collect()
}
