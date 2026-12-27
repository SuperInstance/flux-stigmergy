# flux-stigmergy

An in-memory shared environment where agents coordinate indirectly by
depositing keyed traces (`Trace`) with an integer strength in
`0..=1000`; strength decays by an explicit half-life law with a per-read
boost, and weak traces are garbage-collected.

```toml
[dependencies]
flux-stigmergy = "0.2.1"
```

## Why it exists

How can agents that never address each other still coordinate? In
stigmergy (Grassé 1959; Theraulaz & Bonabeau 1999) the medium carries
the message: an agent modifies the environment, others sense the
modification later. This crate is that medium as a data structure — a
`Vec<Trace>` with deposit, keyed lookup, decay, and queries — and
nothing more.

What it deliberately is not:

- **Not a network or message bus.** One process, one `&mut` owner; no
  threads, no persistence, no delivery guarantees. For direct
  agent-to-agent messages use
  [flux-telepathy](https://github.com/SuperInstance/flux-telepathy).
- **Not a spatial pheromone grid.** Traces are keyed by `String`, not
  by coordinates; there is no diffusion between neighbours. (Version
  0.1.0 had a grid type `Stigmergy`; it was removed in 0.2.0.)
- **Not access-controlled.** `author_id` is whatever the depositor
  states; `modify`/`erase` check it for equality only.
- **No clock.** Time is a caller-supplied `u64` (seconds by
  convention); the crate never reads the system time.

## Theory

**State.** A `SharedEnvironment` is a sequence of traces in deposit
order. Each `Trace` has `author_id: u16`, `key: String`,
`value: String`, `timestamp: u64`, `strength: u32`, `reads: u32`,
`trace_type: TraceType`, plus private decay bookkeeping (last decay
time `τ`, exact strength `x: f64`, reads already credited `r₀`).

**Lookup.** `read(key)` returns the *most recent* trace with that exact
key; `read_all(prefix, max)` returns up to `max` prefix matches *oldest
first*. Both increment `reads` (saturating) on exactly the traces they
return. All other queries are not reads.

**Decay law.** `decay(h, β, m, now)` with half-life `h > 0` seconds,
read boost `β ≥ 0` (finite), threshold `m`:

```text
x ← min(1000, x · 2^(−max(0, now − τ)/h) + (reads − r₀) · β)
τ ← max(τ, now);  r₀ ← reads;  strength ← ⌊x + 10⁻⁹⌋
then remove every trace with strength < m
```

If `strength` was changed since the last decay (by `modify`, or a
direct write before deposit), `x` restarts from `min(strength, 1000)`.

Invariants (pinned in `tests/repair.rs` and
`tests/textbook_invariants.rs`):

1. **No compounding.** Decaying to `now` twice equals decaying once:
   each trace decays only for the time since `τ`.
2. **Step independence.** Many small steps to `now` match one step to
   `now` (within the integer floor), because the fractional strength
   `x` is carried, not the floored `strength`. Tested on random
   half-lives and step sizes.
3. **Each read boosts once.** A read is credited at the first `decay`
   after it and never again.
4. **Monotone clock.** A `now` earlier than `τ` causes no decay and no
   panic.
5. **Cap.** After any `Trace::new`, `modify`, or `decay`,
   `strength ≤ 1000`.
6. **Refusal.** `h == 0`, `β < 0`, or `β` NaN/±∞ → `None`, and nothing
   changes.

**Positions.** `deposit` returns the trace's index in `traces()`. These
are positions, not ids: `erase`, `gc` and `decay` close gaps, shifting
every later trace down. A `Waypoint` is a `Vec<usize>` of such
positions.

## Worked example

Deposit strength 800 and 1000 at `t = 0`, read the first once, decay
with half-life 10 s and boost 50 to `t = 10`: `800/2 + 1·50 = 450`
and `1000/2 = 500`. To `t = 20`: `450/2 = 225` (boost not re-added),
`500/2 = 250`. Threshold 230 removes the first.

```rust
use flux_stigmergy::{SharedEnvironment, Trace, TraceType, Waypoint};

let mut env = SharedEnvironment::new();
let door = env.deposit(Trace::new(1, "loc:door", "unlocked", 0, 800, TraceType::Info));
let hall = env.deposit(Trace::new(2, "loc:hall", "clear", 0, 1000, TraceType::Waypoint));
assert_eq!((door, hall), (0, 1));

assert_eq!(env.read("loc:door").map(|t| t.value.as_str()), Some("unlocked"));

assert_eq!(env.decay(10, 50.0, 0, 10), Some(0));
assert_eq!(env.traces()[door].strength, 450);
assert_eq!(env.traces()[hall].strength, 500);

assert_eq!(env.decay(10, 50.0, 0, 20), Some(0));
assert_eq!(env.traces()[door].strength, 225);
assert_eq!(env.traces()[hall].strength, 250);

// A path over positions; out-of-range positions are skipped.
let path = Waypoint::from_trace_ids(3, vec![hall, door, 7]);
let names: Vec<&str> = path.follow(env.traces()).iter().map(|t| t.key.as_str()).collect();
assert_eq!(names, ["loc:hall", "loc:door"]);

// Garbage-collect below 230: the door trace goes, hall shifts to 0.
assert_eq!(env.decay(10, 50.0, 230, 20), Some(1));
assert_eq!(env.traces()[0].key, "loc:hall");

// Refusal leaves state alone.
assert_eq!(env.decay(0, 1.0, 0, 30), None);
assert_eq!(env.stats().total_traces, 1);
```

## API guide

Nothing in the crate panics on any input. `Option` appears only on
`read` (no match) and `decay` (invalid parameters); `bool` on `modify`
and `erase` (no matching trace). Costs are linear in the number of
traces `t` unless noted.

**`Trace`** (`Debug`, `Clone`)

- `Trace::new(author_id: u16, key: impl Into<String>, value: impl Into<String>, timestamp: u64, strength: u32, trace_type: TraceType) -> Trace` — caps `strength` at 1000, `reads = 0`. The only constructor (a private field forbids struct literals).

**`TraceType`** — `Info | Warning | Claim | Waypoint | Boundary`; a
label only, no behaviour.

**`SharedEnvironment`** (`Debug`, `Default`)

| Signature | Does / failure mode |
|---|---|
| `fn new() -> Self` | empty |
| `fn deposit(&mut self, trace: Trace) -> usize` | append; returns position. O(1) amortised |
| `fn traces(&self) -> &[Trace]` | all traces, deposit order; not a read |
| `fn len(&self) -> usize`, `fn is_empty(&self) -> bool` | size |
| `fn read(&mut self, key: &str) -> Option<&Trace>` | newest exact match, `reads += 1`; `None` if none |
| `fn read_all(&mut self, prefix: &str, max: usize) -> Vec<&Trace>` | ≤ `max` prefix matches, oldest first, each `reads += 1` |
| `fn modify(&mut self, author: u16, key: &str, new_value: &str, strength_add: u32) -> bool` | newest trace by that author+key: set value, add strength (cap 1000); `false` if none. Timestamp unchanged |
| `fn erase(&mut self, author: u16, key: &str) -> bool` | remove **all** that author's traces with the key; `false` if none |
| `fn decay(&mut self, half_life_secs: u64, read_boost: f64, min_strength: u32, now: u64) -> Option<usize>` | law above, then `gc`; returns number removed; `None` on `h = 0`, `β < 0` or non-finite |
| `fn gc(&mut self, min_strength: u32) -> usize` | remove `strength < min_strength`; no decay |
| `fn by_author(&self, author_id: u16) -> Vec<&Trace>` | filter |
| `fn by_type(&self, trace_type: &TraceType) -> Vec<&Trace>` | filter |
| `fn strongest(&self, n: usize) -> Vec<&Trace>` | top-`n` by strength, stable; O(t log t) |
| `fn oldest(&self, n: usize) -> Vec<&Trace>` | top-`n` by smallest timestamp, stable; O(t log t) |
| `fn stats(&self) -> Stats` | `total_traces`, `total_reads: u64`, `avg_strength` (0.0 if empty), `by_type: [usize; 5]` indexed `[Info, Warning, Claim, Waypoint, Boundary]` |

**`Waypoint`** (`Debug`, `Clone`) — `path: Vec<usize>`,
`builder_id: u16`; `new(builder_id)`, `from_trace_ids(builder_id,
indices)`, `follow(&self, traces: &[Trace]) -> Vec<&Trace>` (skips
out-of-range positions).

## Honest limitations

- Every lookup is a linear scan; there is no key index. Suitable for
  thousands of traces, not millions (not benchmarked).
- Waypoint positions go stale after any removal; there are no stable
  trace ids.
- `strength` is an integer; sub-unit strength is tracked privately
  between decays but `gc` compares the floored value.
- Single-threaded; wrap in a `Mutex` for sharing, at the cost of
  serialising every read (reads mutate the counter).
- No serialisation of the environment.

Error corrected in 0.2.1 (pinned in `tests/textbook_invariants.rs`):
positions returned by `deposit` could not be used, because the trace
list was private and `Waypoint::follow` had no environment slice to
index — callers had to follow against a re-filtered copy whose
positions differ. `traces()` (plus `len`/`is_empty`) now exposes that
slice. The decay and lookup fixes of 0.2.0 are listed in
`CHANGELOG.md` and pinned in `tests/repair.rs`.

## Not this? Look next

- Need one agent to send a message *to* another, with priority and a
  trust threshold? Use
  [flux-telepathy](https://github.com/SuperInstance/flux-telepathy) —
  this crate never addresses a recipient.
- Need scheduled or recurring tasks with deadlines rather than decaying
  signals? Use
  [flux-dream-cycle](https://github.com/SuperInstance/flux-dream-cycle).
- Need a dependency graph so a change marks dependents stale (rather
  than letting signals fade)? Use
  [plato-tile-cascade](https://github.com/SuperInstance/plato-tile-cascade).
- Need a 2-D pheromone grid with diffusion? Not in this crate (the
  0.1.0 grid type was removed); use a grid or `ndarray` crate and apply
  the decay law above per cell.

## Goes with

Recipe: agents post claims here (`Trace` with `TraceType::Claim`, key
`"task:<id>"`) → a coordinator calls `decay(h, β, m, now)` once per
tick so abandoned claims fade below `m` and are collected → urgent
findings that must reach a specific agent go through
[flux-telepathy](https://github.com/SuperInstance/flux-telepathy)
instead → recurring ticks are scheduled with
[flux-dream-cycle](https://github.com/SuperInstance/flux-dream-cycle).
Handoff types: keys and values are `String`, time is a caller-supplied
`u64`, strength is `u32` in `0..=1000`.

## Help improve / expand

- **Stable ids.** Add a monotonically increasing `id: u64` assigned in
  `deposit` and `fn get(&self, id: u64) -> Option<&Trace>`; pin that an
  id still resolves after `erase` of an earlier trace. Touch
  `src/trace.rs` and `src/environment.rs`.
- **Key index.** Keep a `HashMap<String, Vec<usize>>` alongside the
  vector so `read` is O(1) average; done when all existing tests pass
  unchanged under `cargo test --all-targets`.
- **Non-counting peek.** `fn peek(&self, key: &str) -> Option<&Trace>`
  that does not increment `reads`; pin that a `peek` adds no boost at
  the next `decay`.

## References

- Grassé, P.-P. (1959). La reconstruction du nid et les coordinations
  interindividuelles chez *Bellicositermes natalensis* et *Cubitermes*
  sp. *Insectes Sociaux* 6(1), 41–80. (Origin of "stigmergy".)
- Theraulaz, G. & Bonabeau, E. (1999). A brief history of stigmergy.
  *Artificial Life* 5(2), 97–116.
- Dorigo, M. & Stützle, T. (2004). *Ant Colony Optimization*. MIT
  Press. (Evaporation as exponential decay of pheromone.)

MIT licensed. No dependencies.
