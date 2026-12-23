# INCURSION

**Every reality has a fault line.** An original strategy simulation about an interdimensional authority trying to keep interconnected realities alive.

Milestone 1 is a seeded simulation engine and a playable 2D Bevy command map. Universes drift out of alignment, shared links accumulate pressure, and a dying universe can send destructive shocks through its neighbours. Limited energy forces you to choose which connections to sever and which realities to stabilise.

## Run

Install stable Rust using [rustup](https://rustup.rs/). The headless simulator needs no graphics libraries.

```sh
cargo run --bin incursion-cli -- 42 100 observe
cargo run --bin incursion-cli -- 42 100 defend
cargo test
```

For the desktop client, install the platform dependencies described in the [Bevy setup guide](https://bevy.org/learn/quick-start/getting-started/setup/), then:

```sh
cargo run --release --features client --bin incursion
```

The campaign starts paused. The map shows interconnected realities (diamonds), live coupling (lines), and a command panel with the selected reality, connection, and latest event.

| Key | Action |
|---|---|
| Space | Run / pause |
| N | Single tick while paused |
| Left / Right | Select reality |
| Tab | Cycle selected reality's incident connections |
| S | Stabilise selected reality: +220 stability, costs 28 energy |
| D | Separate a non-quiet connection permanently; costs 60 energy |
| R | Restart the same seeded campaign |

Blue/green realities are healthy; redder ones are unstable; grey ones are collapsed. Orange/red connections indicate high pressure; gold highlights the selected connection. The prototype is a survival sandbox rather than a completed campaign.

## Code map

- `src/model.rs`: validated, canonical weighted graph and stage model.
- `src/generation.rs`: SplitMix64 procedural generation and connected topology.
- `src/simulation.rs`: tick, interventions, event stream and collapse propagation.
- `src/bin/cli.rs`: repeatable observe/defend experiments.
- `src/bin/client.rs`: Bevy presentation, command controls and fixed-period tick timer.
- `tests/engine.rs`: deterministic and invariant-based integration tests.
- `docs/architecture.md`: simulation contract and limitations.

No third-party fictional universes or characters are used. Bevy is an optional dependency pinned to 0.15.3; the simulation itself uses only Rust's standard library.

## Milestone boundary

No persistence, diplomacy, research tree, audio, online services or 3D assets yet. The map uses generated abstract markers. Future work should add replay serialization, balancing across many seeds, and a longer strategy campaign.
