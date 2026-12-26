# flux-stigmergy

Stigmergic communication for multi-agent systems. Agents leave traces in a shared environment, and other agents react to those traces — indirect coordination through the environment.

## Core Concepts

- **Trace**: A message left by an agent (key-value with metadata)
- **SharedEnvironment**: The shared space where traces are deposited and consumed
- **Waypoint**: A list of positions in a slice of traces (positions shift when traces are removed)
- **Decay**: Calling `decay` weakens traces exponentially; each read adds a boost once

## Usage

```rust
use flux_stigmergy::{SharedEnvironment, Trace, TraceType};

let mut env = SharedEnvironment::new();
env.deposit(Trace::new(1, "location:door", "unlocked", 1000, 800, TraceType::Info));

if let Some(trace) = env.read("location:door") {
    println!("Found: {}", trace.value);
}
```

The environment lives in memory in one process.

## Install

```sh
cargo add flux-stigmergy
```

## Version history

- **0.2.0** — see `CHANGELOG.md`; release dates: see crates.io.
- **0.1.0** — a grid-based `Stigmergy` type. 0.2.0 does not include it.

## License

MIT
