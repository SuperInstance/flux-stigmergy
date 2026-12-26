use flux_stigmergy::*;

fn one(strength: u32) -> SharedEnvironment {
    let mut env = SharedEnvironment::new();
    env.deposit(Trace::new(1, "k", "v", 0, strength, TraceType::Info));
    env
}

fn strength(env: &SharedEnvironment) -> u32 {
    env.strongest(1)[0].strength
}

#[test]
fn a_clock_behind_the_trace_does_not_panic() {
    let mut env = SharedEnvironment::new();
    env.deposit(Trace::new(1, "k", "v", 100, 500, TraceType::Info));
    env.decay(10, 0.0, 0, 50);
    assert_eq!(strength(&env), 500);
}

#[test]
fn repeated_decay_does_not_compound() {
    let mut env = one(800);
    env.decay(100, 0.0, 0, 100);
    env.decay(100, 0.0, 0, 100);
    assert_eq!(strength(&env), 400);
}

/// Compared with the closed form for random half-lives and step sizes.
#[test]
fn many_small_steps_match_one_half_life_formula() {
    let mut seed = 7u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 33) % n
    };
    for _ in 0..200 {
        let (start, half_life) = (next(1001) as u32, 1 + next(500));
        let mut env = one(start);
        let mut now = 0;
        for _ in 0..50 {
            now += next(20);
            env.decay(half_life, 0.0, 0, now);
        }
        let expected = f64::from(start) * 0.5f64.powf(now as f64 / half_life as f64);
        assert!((f64::from(strength(&env)) - expected).abs() <= 1.0);
    }
}

#[test]
fn each_read_boosts_once() {
    let mut env = one(100);
    env.read("k");
    env.decay(10, 50.0, 0, 0);
    env.decay(10, 50.0, 0, 0);
    assert_eq!(strength(&env), 150);
}

#[test]
fn huge_strength_add_is_capped() {
    let mut env = one(500);
    assert!(env.modify(1, "k", "w", u32::MAX));
    assert_eq!(strength(&env), 1000);
}

#[test]
fn the_latest_deposit_wins() {
    let mut env = one(500);
    env.deposit(Trace::new(2, "k", "new", 1, 500, TraceType::Info));
    assert_eq!(env.read("k").unwrap().value, "new");
}

#[test]
fn an_author_can_modify_and_erase_a_shared_key() {
    let mut env = one(500);
    env.deposit(Trace::new(2, "k", "a", 1, 500, TraceType::Info));
    env.deposit(Trace::new(2, "k", "b", 2, 500, TraceType::Info));
    assert!(env.modify(2, "k", "c", 0));
    assert!(env.erase(2, "k"));
    assert!(env.by_author(2).is_empty());
}

#[test]
fn impossible_decay_settings_change_nothing() {
    let mut env = one(500);
    assert_eq!(env.decay(0, 0.0, 1000, 10), None);
    assert_eq!(env.decay(10, f64::NAN, 1000, 10), None);
    assert_eq!(env.decay(10, -1.0, 1000, 10), None);
    assert_eq!(strength(&env), 500);
}
