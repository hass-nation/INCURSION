# INCURSION

**Every reality has a fault line.** An original strategy simulation about an interdimensional authority trying to keep interconnected realities alive.

INCURSION 1.3 alpha introduces off-network exploration, expedition fleets, surveyed realities, settlement and archaeological recovery atop Infrastructure. Earlier campaign saves remain compatible. Universes drift out of alignment, shared links accumulate pressure, and a dying universe can send destructive shocks through its neighbours. Limited energy forces you to choose which connections to sever and which realities to stabilise.

## Run

Download an x86-64 Windows or Linux archive from a successful [Desktop packages workflow](https://github.com/hass-nation/INCURSION/actions/workflows/package.yml) run. See [production guide](docs/production.md) for launch, save paths, recovery and packaging details.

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

For original ambient audio and event cues, use `--features client-audio` instead (Linux also requires `libasound2-dev`).

The desktop opens to Academy on Story difficulty with the Exploration profile. Choose Academy to learn the controls, Fracture for a resonance crisis, Exodus for evacuation, Cold War for territorial conflict, or Sandbox for open survival. Choose the difficulty, seed, universe count and compatible warfare mode before launching. The campaign starts paused. Open Intelligence for eight-tick counterfactual advice and explicitly apply a recommendation with Z. Complete Academy and select Next campaign in the menu to prepare Fracture. See [alpha guide](docs/alpha.md) and [Chronicles guide](docs/chronicles.md) and [infrastructure guide](docs/infrastructure.md) and [exploration guide](docs/exploration.md).

Left-click a reality or connection to select it; right-drag to pan, scroll to zoom, and click **Fit map** to reset the viewport. Ten tabs expose physics, civilisation, research, timelines, intelligence, archive, warfare, campaign information, infrastructure and exploration. The contextual command row and run/step/save/replay controls use the same validated commands as the keyboard. Press F10 or Escape to open the pause menu (Escape returns to live when in replay).

**Explore tab:** choose a healthy origin and a signal, then Scout (B), Colonise (U), and select the settled reality before Excavate (X). Each mission consumes local supplies as well as energy.

Existing headless modes and save/replay rules remain compatible. Managed slots replace the desktop quicksave; import any old quicksave explicitly with the CLI. The [alpha balance report](docs/balance-alpha.md) records 12,600 held-out policy/profile trials. Classic (7), Alpha (8) and Chronicles (9) remain selectable; Infrastructure (10) remains selectable; Exploration saves use ruleset 11. See [client architecture and controls](docs/client.md) for the presentation layer and [verification](docs/verification.md) for test status.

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
| F | Cycle physics, civilisation, research, timeline, intelligence, Archive, War Room, Campaign, Build and Explore |
| Q / E | Select technology, installation or exploration signal in the relevant tab |
| P / U | Prioritise selected technology / restore autonomous research |
| G | Grant up to 35 insight (24 energy) |
| X | Launch a survey on the selected link (30 energy) |
| B | Branch selected reality (45 energy) |
| J | Merge selected link’s neighbour into selected reality (50 energy) |
| H | Purge entropy and local scars (35 energy) |
| R | Restart the same seeded campaign |
| F5 / F9 | Save / load selected campaign slot |
| [ / ] | Move five ticks in read-only replay |
| Esc / F10 | Return to live from replay (Esc), otherwise pause menu; F10 always opens menu |
| Y | Cycle difficulty before any ticks or commands |
| T | Toggle warfare before any ticks or commands (compatible scenarios) |
| O | Cycle scenario before any ticks or commands |
| I | Focus current incident in Archive, or scripted crisis / targeted mission elsewhere |
| Z | Apply current Intelligence advice (paused live view only) |
| L / K | Protect / exploit pending Archive incident or scripted crisis |
| Build tab Q/E, B/U/H/X | Select facility, build/upgrade/repair/cancel |
| C | Recruit 12 formations (12 energy, 24 treasury) |
| V | Deploy half the selected owned garrison along selected link (8 energy) |
| 1 / 2 / 3 | Peace / Alliance / War with selected faction (15 energy) |

Cyan/green realities are healthy; redder ones are unstable; grey ones are collapsed. Orange/red connections indicate high pressure; gold highlights the selected connection. The campaign ends at tick 150 or earlier on population defeat.

## Code map

- `src/story.rs`: scenario setup, chapter goals, crisis decisions, narrative endings.
- `src/exploration.rs`: hidden signals, fleet lifecycle, conservation-preserving settlement, archaeological rewards.
- `src/infrastructure.rs`: construction queues, local investment/upkeep, damage, upgrades, deterministic relay logistics.
- `src/warfare.rs`: weighted territory assignment, fleet transit, symmetric faction treaties, military AI and battles.
- `src/persistence.rs`: versioned deterministic save, validation and decision replay.
- `src/intelligence.rs`: non-mutating conditional forecasts and risk ranking.
- `src/balance.rs`: immutable Classic / Alpha tuning.
- `src/advisor.rs`: bounded counterfactual command recommendation.
- `src/progression.rs`: suggested next-campaign selection.
- `src/timeline.rs`: dynamic graph, lineage, mergers, entropy, crisis pulses and objectives.
- `src/research.rs`: technology prerequisites, laboratories, knowledge diffusion, and expedition lifecycle.
- `src/civilisation.rs`: autonomous economies, doctrines, treaties, trade, repairs and evacuation.
- `src/model.rs`: validated, canonical weighted graph and stage model.
- `src/generation.rs`: SplitMix64 procedural generation and connected topology.
- `src/simulation.rs`: tick, interventions, event stream and collapse propagation.
- `src/bin/cli.rs`: repeatable observe/defend experiments.
- `src/audit.rs`: paired policy audit, full reconstruction checks and campaign summary.
- `src/save_store.rs`: managed save generations, import/export and recovery.
- `src/bin/client.rs`: Bevy session, authoritative command dispatch and tick timer.
- `src/bin/client/{deck,effects,audio}.rs`: mouse command deck, visual effects and optional playback.
- `src/presentation.rs`: tested viewport projection, clipping and picking.
- `src/soundscape.rs`: original deterministic PCM synthesis.
- `tests/engine.rs`: deterministic and invariant-based integration tests.
- `docs/architecture.md`: simulation contract and limitations.

No third-party fictional universes or characters are used. Bevy is an optional dependency pinned to 0.15.3; the simulation itself uses only Rust's standard library.

## Milestone boundary

No multi-faction elections, individual ship simulation, online services or 3D assets yet. Military diplomacy is bilateral and distinct from representative civilisation trade agreements. Economic units and balance parameters are fictional gameplay abstractions. The desktop uses original procedural 2D art and a fixed 1280 × 800 logical canvas. Future work should add balancing across many seeds and a longer strategy campaign.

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
