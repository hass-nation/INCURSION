# INCURSION

**Every reality has a fault line.** An original strategy simulation about an interdimensional authority trying to keep interconnected realities alive.

INCURSION 0.7 adds selectable narrative campaigns, a guided Academy, procedural objectives, consequential crises and six endings atop the warfare and multi-layer deterministic simulation. Universes drift out of alignment, shared links accumulate pressure, and a dying universe can send destructive shocks through its neighbours. Limited energy forces you to choose which connections to sever and which realities to stabilise.

## Run

Install stable Rust using [rustup](https://rustup.rs/). The headless simulator needs no graphics libraries.

```sh
cargo run --bin incursion-cli -- 42 100 observe
cargo run --bin incursion-cli -- 42 100 defend
cargo run --bin incursion-cli -- 42 100 civilisations
cargo run --bin incursion-cli -- 42 100 council
cargo run --bin incursion-cli -- 42 100 frontier
cargo run --bin incursion-cli -- 42 100 director
cargo run --bin incursion-cli -- 42 150 timeline
cargo run --bin incursion-cli -- 42 150 campaign
cargo run --bin incursion-cli -- 42 150 warfare
cargo run --bin incursion-cli -- 42 150 warfront
cargo test
```

For the desktop client, install the platform dependencies described in the [Bevy setup guide](https://bevy.org/learn/quick-start/getting-started/setup/), then:

```sh
cargo run --release --features client --bin incursion
```

The desktop starts paused in Fracture, with warfare, timeline dynamics, research and autonomous civilisations enabled. Press O before starting to choose Academy, Sandbox, Exodus or Cold War. Headless `observe` and `defend` retain the original physics-only rules; `civilisations` enables self-governing factions, while `council` combines them with the forecasting intervention policy. The new `frontier` mode runs autonomous research and surveys; `director` adds global forecasting interventions. `timeline` runs the 150-tick dynamic-graph campaign without global player actions; `campaign` activates the forecasting controller. The optional `warfare` mode observes autonomous military factions; `warfront` adds the Authority forecasting policy. The map shows interconnected realities (diamonds), live coupling (lines), and a command panel with the selected reality, connection, and latest event.

| Key | Action |
|---|---|
| Space | Run / pause |
| N | Single tick while paused |
| Left / Right | Select reality |
| Tab | Cycle selected reality's incident connections |
| S | Stabilise selected reality: +220 stability, costs 28 energy |
| D | Separate a non-quiet connection permanently; costs 60 energy |
| A | Deliver supplies and cohesion aid (20 energy) |
| M | Mediate selected connection (+35 trust, 15 energy) |
| F | Cycle physics, civilisation, research, timeline, intelligence, genealogy, War Room and Campaign |
| Q / E | Select technology |
| P / U | Prioritise selected technology / restore autonomous research |
| G | Grant up to 35 insight (24 energy) |
| X | Launch a survey on the selected link (30 energy) |
| B | Branch selected reality (45 energy) |
| J | Merge selected link’s neighbour into selected reality (50 energy) |
| H | Purge entropy and local scars (35 energy) |
| R | Restart the same seeded campaign |
| F5 / F9 | Save / load live campaign |
| [ / ] | Move five ticks in read-only replay |
| Esc | Return to live campaign |
| Y | Cycle difficulty before any ticks or commands |
| T | Toggle warfare before any ticks or commands (compatible scenarios) |
| O | Cycle scenario before any ticks or commands |
| I | Focus current crisis or targeted mission |
| L / K | Protect / exploit pending crisis |
| C | Recruit 12 formations (12 energy, 24 treasury) |
| V | Deploy half the selected owned garrison along selected link (8 energy) |
| 1 / 2 / 3 | Peace / Alliance / War with selected faction (15 energy) |

Blue/green realities are healthy; redder ones are unstable; grey ones are collapsed. Orange/red connections indicate high pressure; gold highlights the selected connection. The campaign ends at tick 150 or earlier on population defeat.

## Code map

- `src/story.rs`: scenario setup, chapter goals, crisis decisions, narrative endings.
- `src/warfare.rs`: weighted territory assignment, fleet transit, symmetric faction treaties, military AI and battles.
- `src/persistence.rs`: versioned deterministic save, validation and decision replay.
- `src/intelligence.rs`: non-mutating conditional forecasts and risk ranking.
- `src/timeline.rs`: dynamic graph, lineage, mergers, entropy, crisis pulses and objectives.
- `src/research.rs`: technology prerequisites, laboratories, knowledge diffusion, and expedition lifecycle.
- `src/civilisation.rs`: autonomous economies, doctrines, treaties, trade, repairs and evacuation.
- `src/model.rs`: validated, canonical weighted graph and stage model.
- `src/generation.rs`: SplitMix64 procedural generation and connected topology.
- `src/simulation.rs`: tick, interventions, event stream and collapse propagation.
- `src/bin/cli.rs`: repeatable observe/defend experiments.
- `src/bin/client.rs`: Bevy presentation, command controls and fixed-period tick timer.
- `tests/engine.rs`: deterministic and invariant-based integration tests.
- `docs/architecture.md`: simulation contract and limitations.

No third-party fictional universes or characters are used. Bevy is an optional dependency pinned to 0.15.3; the simulation itself uses only Rust's standard library.

## Milestone boundary

No multi-faction elections, individual ship simulation, audio, online services or 3D assets yet. Military diplomacy is bilateral and distinct from representative civilisation trade agreements. Economic units and balance parameters are fictional gameplay abstractions. The map uses generated abstract markers. Future work should add balancing across many seeds and a longer strategy campaign.

## Autonomous civilisations

- **Custodians** prioritise dimensional repairs and cooperate readily.
- **Mercantile governments** generate more supplies, favour trade and tolerate greater physical instability.
- **Isolationists** require substantially more diplomatic trust before cooperating.
- Accords enable paid cross-reality supply shipments, jointly funded repairs, and emergency evacuation to safer neighbours. Physical separation and collapse immediately close diplomatic routes.
- Migration consumes the source civilisation's credits and reserves finite destination capacity. Population moved is not population created; a refugee can later be lost if the destination collapses.

See [civilisation rules](docs/civilisations.md) for formulas, ordering and limits.

## Research and expeditions

Eight technologies, including the relic-gated Null Lattice, are independently researched by each civilisation. Technologies change physical damage, supplies and evacuation throughput. Expeditions can fail, be cancelled by closed routes or reveal rare discoveries. See [research rules](docs/research.md).

## Timeline campaign

On Standard difficulty, preserve at least 65% of the original population, with entropy ≤700 and no more than three critical incursion links at tick 150. Branches split population; mergers preserve population by archiving the source into its surviving neighbour. Collapse creates persistent scars and entropy. See [timeline rules](docs/timelines.md).

## Save, resume and inspect

See [campaign persistence](docs/persistence.md) for the file format, difficulty rules, CLI commands and replay semantics.

## Multiversal warfare

See [warfare mechanics](docs/warfare.md) for territory, fleet combat, diplomacy, AI, controls and the persistent command-line War Room.

## Campaigns and narrative

Read [scenario and narrative rules](docs/story.md) for the Academy, chapter progression, crisis trade-offs, endings and CLI examples.
