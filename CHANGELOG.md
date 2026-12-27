# Changelog

## 0.2.1
- Added `SharedEnvironment::traces`, `len`, `is_empty`: positions returned by `deposit` can now be followed by a `Waypoint`.
- Rustdoc on every public item; README rewritten and doctested.

## 0.2.0
- Breaking: the 0.1.0 grid API (`Stigmergy`) is replaced by `SharedEnvironment`, `Trace` and `Waypoint`.
- `decay` no longer compounds across calls, panics on an earlier `now`, or re-adds read boosts. It returns `Option<usize>`.
- `read` and `modify` act on the most recent matching trace; `erase` removes all of the author's traces with the key.
- Large `strength_add` values are capped instead of overflowing.
- `Trace` has a private field, so build it with `Trace::new`.
