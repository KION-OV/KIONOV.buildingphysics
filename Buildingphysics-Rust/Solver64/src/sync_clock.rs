//! A supplemental space/time experiment with a shared dyadic subdivision.
//! The first pass is the ordinary study. We never replace the unrefined user
//! case. Only the six comparison cases can acquire additional time limits.
//! Each rerun starts from the original material state (including warm-up).
use super::*;
use std::sync::Arc;
type Key = (DateTime<Utc>, u16, u16);
type Cuts = BTreeMap<Key, u8>;
const MAX_ROUNDS: usize = 6;
const MAX_EXTRA: u8 = 6;

#[derive(Debug)]
pub(super) struct Control {
    level: u8,
    limits: Option<Arc<Cuts>>,
    votes: Cuts,
}
impl Control {
    fn count(&self, k: Key, nominal: usize) -> Result<usize> {
        let scale = 1usize << self.level;
        let seconds = usize::from(k.2 - k.1);
        ensure!(
            nominal > 0 && nominal % scale == 0 && seconds > 0,
            "Die nominelle Zeitfolge ist nicht teilbar."
        );
        // Round the base count up ONCE at each forcing discontinuity.
        // On finer time levels every one of these intervals is split in two.
        let base = (nominal / scale * seconds).div_ceil(3600);
        let Some(limits) = &self.limits else {
            return Ok((nominal * seconds).div_ceil(3600));
        };
        let power = limits.get(&k).copied().unwrap_or_default();
        let n = base * scale * (1usize << power);
        ensure!(
            power <= MAX_EXTRA && n > 0 && n <= seconds * 1000,
            "Kleinstes gemeinsames Intervall unterschritten."
        );
        Ok(n)
    }
    fn observe(&mut self, k: Key, expected: usize, accepted: usize) {
        if accepted <= expected {
            return;
        }
        let current = self
            .limits
            .as_ref()
            .and_then(|q| q.get(&k))
            .copied()
            .unwrap_or_default();
        let factor = accepted.div_ceil(expected).next_power_of_two().ilog2() as u8;
        self.votes
            .insert(k, current.saturating_add(factor).min(MAX_EXTRA));
    }
}

impl Domain {
    pub(in crate::solver) fn segment_steps(
        &self,
        hour: DateTime<Utc>,
        from: u16,
        to: u16,
        nominal: usize,
    ) -> Result<usize> {
        if let Some(clock) = &self.study_clock {
            let c = clock.borrow();
            if let Some(r) = &c.1 {
                return r.count((hour, from, to), nominal);
            }
        }
        Ok((nominal * usize::from(to - from)).div_ceil(3600))
    }
    pub(in crate::solver) fn segment_observed(
        &self,
        hour: DateTime<Utc>,
        from: u16,
        to: u16,
        n: usize,
        accepted: usize,
    ) {
        if let Some(clock) = &self.study_clock {
            if let Some(q) = &mut clock.borrow_mut().1 {
                let paired = !self.kinetics.is_empty();
                q.observe((hour, from, to), n * if paired { 2 } else { 1 }, accepted);
            }
        }
    }
}

#[derive(Debug, Serialize)]
struct Adjustment {
    end_utc: DateTime<Utc>,
    from_s: u16,
    to_s: u16,
    extra_halvings: u8,
}
#[derive(Debug, Serialize)]
pub(crate) struct Round {
    pub synchronized: bool,
    pub cells_times_steps: u64,
    pub largest_space: [f64; 2],
    pub largest_time: [f64; 2],
    pub steps: [usize; 7],
    pub seconds: f64,
    pub segments: usize,
    // Settings applied to this round. The native round has no imposed cuts.
    changes: Vec<Adjustment>,
    pub all_budgets: bool,
}
fn largest(p: Pair) -> [f64; 2] {
    [p.by_probe[p.worst[0]][0].abs, p.by_probe[p.worst[1]][1].abs]
}
#[derive(Default, Debug, Serialize)]
pub(crate) struct Audit {
    pub synchronized: bool,
    pub rounds: Vec<Round>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<serde_json::Value>,
}
fn same_schedule(rows: &[Run]) -> bool {
    rows[1].clock == rows[3].clock
        && rows[3].clock == rows[6].clock
        && rows[2].clock == rows[5].clock
        && rows[4].clock.halved(&rows[5].clock)
        && rows[5].clock.halved(&rows[6].clock)
}
fn archived(runs: &[Run]) -> Result<serde_json::Value> {
    Ok(serde_json::json!({"cases":runs,
        "space":[pair(&runs[1],&runs[3])?,pair(&runs[3],&runs[6])?],
        "time":[pair(&runs[4],&runs[5])?,pair(&runs[5],&runs[6])?],
        "mixed":interaction(&runs[2],&runs[3],&runs[5],&runs[6]),
        "actual":pair(&runs[0],&runs[6])?}))
}
#[derive(Default)]
pub(super) struct Coordinator {
    rules: Option<Arc<Cuts>>,
    votes: Cuts,
    pub audit: Audit,
}
impl Coordinator {
    pub fn clock(&self, t: u8) -> Clock {
        Clock(
            Vec::new(),
            Some(Control {
                level: t,
                limits: self.rules.clone(),
                votes: Cuts::new(),
            }),
        )
    }
    pub fn collect(&mut self, clock: &mut Clock) {
        if let Some(v) = clock.1.take() {
            for (k, val) in v.votes {
                let n = self.votes.entry(k).or_default();
                *n = (*n).max(val);
            }
        }
    }
    pub fn repeat(&mut self, runs: &[Run]) -> Result<bool> {
        ensure!(runs.len() == 7, "Sieben Vergleichsfälle erforderlich");
        let round = self.audit.rounds.len();
        let synchronized = same_schedule(runs);
        let current = self.rules.as_deref();
        let changes: Vec<_> = current
            .into_iter()
            .flatten()
            .map(|(&(end_utc, from_s, to_s), &extra_halvings)| Adjustment {
                end_utc,
                from_s,
                to_s,
                extra_halvings,
            })
            .collect();
        let executed = &runs[usize::from(round > 0)..];
        self.audit.rounds.push(Round {
            synchronized,
            segments: changes.len(),
            changes,
            cells_times_steps: executed
                .iter()
                .map(|q| q.cells as u64 * (q.steps + q.antecedent) as u64)
                .sum(),
            largest_space: largest(pair(&runs[3], &runs[6])?),
            largest_time: largest(pair(&runs[5], &runs[6])?),
            steps: std::array::from_fn(|i| runs[i].steps + runs[i].antecedent),
            seconds: executed.iter().map(|r| r.seconds).sum(),
            all_budgets: runs.iter().all(|q| q.ledger.passed),
        });
        self.audit.synchronized = synchronized;
        if synchronized || round >= MAX_ROUNDS {
            return Ok(false);
        }
        let mut next = current.cloned().unwrap_or_default();
        for (k, val) in std::mem::take(&mut self.votes) {
            let n = next.entry(k).or_default();
            *n = (*n).max(val);
        }
        // No differences that a time-only experiment could eliminate remain.
        if current == Some(&next) {
            return Ok(false);
        }
        if round == 0 {
            self.audit.original = Some(archived(runs)?);
        }
        self.rules = Some(Arc::new(next));
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn additional_bisections_follow_the_most_demanding_grid_and_only_the_affected_segment()
    -> Result<()> {
        let t = DateTime::<Utc>::from_timestamp(1730000000, 0).unwrap();
        let k = (t, 0, 1800);
        let j = (t, 1800, 3600);
        let mut team = Coordinator::default();
        for (level, corrected) in [(0, 3), (2, 19), (1, 4)] {
            let mut clock = team.clock(level);
            let c = clock.1.as_mut().unwrap();
            let n = c.count(k, 4 << level)?;
            c.observe(k, n, corrected);
            c.observe(j, n, n);
            team.collect(&mut clock);
        }
        assert_eq!(team.votes.len(), 1);
        assert_eq!(team.votes[&k], 2);
        team.rules = Some(Arc::new(std::mem::take(&mut team.votes)));
        for i in 0..3 {
            let control = team.clock(i).1.unwrap();
            assert_eq!(control.count(k, 4 << i)?, 8 << i);
            assert_eq!(control.count(j, 4 << i)?, 2 << i);
            assert_eq!(control.count((t, 0, 1), 4 << i)?, 1 << i);
        }
        Ok(())
    }
}
