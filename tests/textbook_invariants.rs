//! Invariants stated in the README, plus regression pins for corrected errors.

use flux_stigmergy::{SharedEnvironment, Trace, TraceType, Waypoint};

/// Regression: positions returned by `deposit` had no slice to index —
/// traces were private, so a `Waypoint` built from them could only be
/// followed against a re-filtered copy. `traces()` is that slice.
#[test]
fn deposit_positions_index_traces() {
    let mut env = SharedEnvironment::new();
    let a = env.deposit(Trace::new(1, "x", "first", 0, 100, TraceType::Info));
    let b = env.deposit(Trace::new(1, "wp:1", "second", 0, 100, TraceType::Waypoint));
    let c = env.deposit(Trace::new(1, "wp:2", "third", 0, 100, TraceType::Waypoint));
    assert_eq!((a, b, c), (0, 1, 2));
    let wp = Waypoint::from_trace_ids(1, vec![c, b, 99]);
    let vals: Vec<&str> = wp
        .follow(env.traces())
        .iter()
        .map(|t| t.value.as_str())
        .collect();
    assert_eq!(vals, ["third", "second"]); // 99 skipped
                                           // Removing an earlier trace shifts positions.
    assert!(env.erase(1, "x"));
    assert_eq!(env.traces()[0].value, "second");
}

/// Half-life law: s(t) = s0 · 2^(−Δt/h) + reads·boost, capped at 1000,
/// floored to a whole number.
#[test]
fn decay_half_life_worked_numbers() {
    let mut env = SharedEnvironment::new();
    env.deposit(Trace::new(1, "a", "v", 0, 800, TraceType::Info));
    env.deposit(Trace::new(1, "b", "v", 0, 1000, TraceType::Info));
    env.read("a");
    assert_eq!(env.decay(10, 50.0, 0, 10), Some(0));
    assert_eq!(env.traces()[0].strength, 450); // 800/2 + 1·50
    assert_eq!(env.traces()[1].strength, 500);
    // Another half-life: boosts are not re-added.
    assert_eq!(env.decay(10, 50.0, 0, 20), Some(0));
    assert_eq!(env.traces()[0].strength, 225);
    assert_eq!(env.traces()[1].strength, 250);
    // Threshold: remove strength < 230.
    assert_eq!(env.decay(10, 50.0, 230, 20), Some(1));
    assert_eq!(env.len(), 1);
}

#[test]
fn decay_refusals_change_nothing() {
    let mut env = SharedEnvironment::new();
    env.deposit(Trace::new(1, "a", "v", 0, 800, TraceType::Info));
    assert_eq!(env.decay(0, 0.0, 0, 100), None);
    assert_eq!(env.decay(10, -1.0, 0, 100), None);
    assert_eq!(env.decay(10, f64::NAN, 0, 100), None);
    assert_eq!(env.decay(10, f64::INFINITY, 0, 100), None);
    assert_eq!(env.traces()[0].strength, 800);
}

/// A `strength` written directly before deposit may exceed 1000; the next
/// `decay` caps it.
#[test]
fn direct_strength_write_is_capped_by_decay() {
    let mut t = Trace::new(1, "a", "v", 0, 10, TraceType::Info);
    t.strength = 5000;
    let mut env = SharedEnvironment::new();
    env.deposit(t);
    assert_eq!(env.traces()[0].strength, 5000);
    assert_eq!(env.decay(10, 0.0, 0, 0), Some(0));
    assert_eq!(env.traces()[0].strength, 1000);
    assert!(env.modify(1, "a", "w", u32::MAX));
    assert_eq!(env.traces()[0].strength, 1000);
}

#[test]
fn read_newest_read_all_oldest_first() {
    let mut env = SharedEnvironment::new();
    env.deposit(Trace::new(1, "k", "old", 0, 100, TraceType::Info));
    env.deposit(Trace::new(2, "k", "new", 0, 100, TraceType::Info));
    assert_eq!(env.read("k").map(|t| t.value.clone()), Some("new".into()));
    let all: Vec<String> = env
        .read_all("k", 1)
        .iter()
        .map(|t| t.value.clone())
        .collect();
    assert_eq!(all, ["old"]);
    // reads: old 1 (read_all), new 1 (read)
    assert_eq!(env.stats().total_reads, 2);
    assert!(env.read_all("k", 0).is_empty());
    assert_eq!(env.stats().total_reads, 2);
}

#[test]
fn strength_never_exceeds_1000() {
    let mut env = SharedEnvironment::new();
    env.deposit(Trace::new(1, "a", "v", 0, u32::MAX, TraceType::Info));
    for _ in 0..1000 {
        env.read("a");
    }
    env.decay(1, 1e9, 0, 0);
    assert_eq!(env.traces()[0].strength, 1000);
}
