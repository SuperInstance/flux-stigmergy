use crate::trace::{Trace, TraceType};

/// Aggregate statistics about the shared environment.
#[derive(Debug, Default)]
pub struct Stats {
    /// Number of traces currently stored.
    pub total_traces: usize,
    /// Sum of every stored trace's `reads` counter.
    pub total_reads: u64,
    /// Mean `strength` over stored traces; `0.0` when empty.
    pub avg_strength: f64,
    /// Trace counts indexed `[Info, Warning, Claim, Waypoint, Boundary]`.
    pub by_type: [usize; 5],
}

/// Shared environment where agents deposit and consume stigmergic traces.
#[derive(Debug, Default)]
pub struct SharedEnvironment {
    traces: Vec<Trace>,
}

impl SharedEnvironment {
    /// An empty environment.
    pub fn new() -> Self {
        Self::default()
    }

    /// All stored traces in deposit order (removals close gaps). The
    /// position of a trace in this slice is what [`Self::deposit`] returned,
    /// until something earlier is removed; it is the index space a
    /// [`crate::Waypoint`] follows. Does not count as a read.
    pub fn traces(&self) -> &[Trace] {
        &self.traces
    }

    /// Number of stored traces.
    pub fn len(&self) -> usize {
        self.traces.len()
    }

    /// `true` iff no traces are stored.
    pub fn is_empty(&self) -> bool {
        self.traces.is_empty()
    }

    /// Append `trace` and return its current position in [`Self::traces`].
    /// Never panics. Keys need not be unique; later deposits shadow earlier
    /// ones for [`Self::read`].
    pub fn deposit(&mut self, trace: Trace) -> usize {
        let idx = self.traces.len();
        self.traces.push(trace);
        idx
    }

    /// The most recently deposited trace whose key equals `key` exactly,
    /// incrementing its `reads` (saturating). `None` if no key matches.
    pub fn read(&mut self, key: &str) -> Option<&Trace> {
        self.traces.iter_mut().rfind(|t| t.key == key).map(|t| {
            t.reads = t.reads.saturating_add(1);
            &*t
        })
    }

    /// Up to `max` traces whose key starts with `prefix`, **oldest deposit
    /// first** (unlike [`Self::read`]). Only the returned traces have their
    /// `reads` incremented. `prefix = ""` matches all; `max = 0` returns
    /// nothing and counts nothing.
    pub fn read_all(&mut self, prefix: &str, max: usize) -> Vec<&Trace> {
        self.traces
            .iter_mut()
            .filter(|t| t.key.starts_with(prefix))
            .take(max)
            .map(|t| {
                t.reads = t.reads.saturating_add(1);
                &*t
            })
            .collect()
    }

    /// Modify the author's most recent trace with this key and add to its
    /// strength (capped at 1000). Returns false if the author has none.
    pub fn modify(&mut self, author: u16, key: &str, new_value: &str, strength_add: u32) -> bool {
        let found = self
            .traces
            .iter_mut()
            .rfind(|t| t.key == key && t.author_id == author);
        if let Some(t) = found {
            t.value = new_value.to_string();
            t.strength = t.strength.saturating_add(strength_add).min(1000);
            true
        } else {
            false
        }
    }

    /// Erase all of the author's traces with this key. Returns false if there
    /// were none.
    pub fn erase(&mut self, author: u16, key: &str) -> bool {
        let before = self.traces.len();
        self.traces
            .retain(|t| !(t.key == key && t.author_id == author));
        self.traces.len() < before
    }

    /// Apply exponential decay up to `now`, then remove traces weaker than
    /// `min_strength`. Returns the number removed.
    ///
    /// Each trace decays only for the time since it was last decayed (or since
    /// its timestamp), and each read adds `read_boost` once. A `now` earlier
    /// than that time causes no decay. Returns `None`, changing nothing, if
    /// `half_life_secs` is zero or `read_boost` is negative or not finite.
    pub fn decay(
        &mut self,
        half_life_secs: u64,
        read_boost: f64,
        min_strength: u32,
        now: u64,
    ) -> Option<usize> {
        if half_life_secs == 0 || !read_boost.is_finite() || read_boost < 0.0 {
            return None;
        }

        for t in &mut self.traces {
            // `strength` was changed since the last decay: start from it.
            if t.strength != whole(t.decay.exact) {
                t.decay.exact = f64::from(t.strength.min(1000));
            }
            let age = now.saturating_sub(t.decay.at) as f64;
            let kept = 0.5f64.powf(age / half_life_secs as f64);
            let new_reads = t.reads.saturating_sub(t.decay.reads);
            let exact = t.decay.exact * kept + f64::from(new_reads) * read_boost;
            t.decay.exact = exact.min(1000.0);
            t.decay.at = t.decay.at.max(now);
            t.decay.reads = t.reads;
            t.strength = whole(t.decay.exact);
        }

        Some(self.gc(min_strength))
    }

    /// Remove every trace with `strength < min_strength` (no decay applied);
    /// returns how many were removed. `gc(0)` removes nothing.
    pub fn gc(&mut self, min_strength: u32) -> usize {
        let before = self.traces.len();
        self.traces.retain(|t| t.strength >= min_strength);
        before - self.traces.len()
    }

    /// Traces whose `author_id` matches, deposit order. Not a read.
    pub fn by_author(&self, author_id: u16) -> Vec<&Trace> {
        self.traces
            .iter()
            .filter(|t| t.author_id == author_id)
            .collect()
    }

    /// Traces of the given type, deposit order. Not a read.
    pub fn by_type(&self, trace_type: &TraceType) -> Vec<&Trace> {
        self.traces
            .iter()
            .filter(|t| &t.trace_type == trace_type)
            .collect()
    }

    /// The `n` traces of highest `strength`; ties keep deposit order
    /// (stable sort). O(t log t). Not a read.
    pub fn strongest(&self, n: usize) -> Vec<&Trace> {
        let mut refs: Vec<&Trace> = self.traces.iter().collect();
        refs.sort_by_key(|t| std::cmp::Reverse(t.strength));
        refs.truncate(n);
        refs
    }

    /// The `n` traces of smallest `timestamp`; ties keep deposit order.
    /// O(t log t). Not a read.
    pub fn oldest(&self, n: usize) -> Vec<&Trace> {
        let mut refs: Vec<&Trace> = self.traces.iter().collect();
        refs.sort_by_key(|t| t.timestamp);
        refs.truncate(n);
        refs
    }

    /// Aggregate counts and mean strength. O(t). Not a read.
    pub fn stats(&self) -> Stats {
        let total_traces = self.traces.len();
        let total_reads: u64 = self.traces.iter().map(|t| t.reads as u64).sum();
        let avg_strength = if total_traces > 0 {
            self.traces.iter().map(|t| t.strength as f64).sum::<f64>() / total_traces as f64
        } else {
            0.0
        };
        let mut by_type = [0usize; 5];
        for t in &self.traces {
            match t.trace_type {
                TraceType::Info => by_type[0] += 1,
                TraceType::Warning => by_type[1] += 1,
                TraceType::Claim => by_type[2] += 1,
                TraceType::Waypoint => by_type[3] += 1,
                TraceType::Boundary => by_type[4] += 1,
            }
        }
        Stats {
            total_traces,
            total_reads,
            avg_strength,
            by_type,
        }
    }
}

/// Whole strength of an exact one, forgiving rounding error just below a whole.
fn whole(exact: f64) -> u32 {
    (exact + 1e-9) as u32
}
