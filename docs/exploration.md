# Exploration — v1.3 alpha (ruleset 11)

The original game now has an uncharted frontier outside its starting network. It is not a branch generator: expeditions reveal independent, previously uninhabited realities with abandoned archaeological caches. Existing realities remain visible; fog of war applies to the off-network signals only.

## Playing

Start Sandbox with the Exploration profile, choose a high-stability, well-supplied origin, and open Explore. Q/E or the Previous/Next buttons select a signal. Bearing denotes one of sixteen sectors, strength is a sensor reading; neither is a full survey. After scouting, the real coordinates, phase, hazard and cache type appear.

| Mission | Energy | Local supplies | Duration | Result |
|---|---:|---:|---:|---|
| Scout (B) | 16 | 90 | 3–5 ticks | Reveals coordinates, hazard and cache |
| Colonise (U) | 38 | 90 | 5–7 ticks | Adds a real connected universe |
| Excavate (X) | 20 | 90 | 4–6 ticks | Recovers one archaeological cache |

A fleet requires a living origin with at least 500 stability. Colonisation additionally needs at least 100 million population and free graph capacity. In warfare mode only Authority-controlled origins can launch; losing control or collapsing destroys the fleet. At most three fleets can be active and each origin supports at most one. Commit resources at launch; no refunds for a lost expedition. Successful arrival requires stability of at least 220 plus one-third of the signal hazard. A failure permanently exhausts that signal. Select the settled world before excavating; aid can replenish a new settlement's supply.

Archive caches give one authentic research relic (eligible for Null Lattice's relic prerequisite) and up to 45 insight; crystal vaults yield up to 50 Authority energy; derelict stations give up to 420 supplies. Gains are capped by existing storage limits; the ledger records actual quantities. Derelicts are salvaged rather than restored into live installations.

## Architecture and invariants

- `Exploration::new` deterministically creates 4–12 signals depending on initial map size, using a domain-specific integer mixer. Hidden details are private; the read-only `Signal::survey()` accessor returns nothing until a successful reconnaissance.
- `Intervention::Explore` uses normal atomic checks, campaign journalling and replay. A fleet stores mission, origin and immutable due tick. No wall clock, random device or graphics state is used.
- After simultaneous physical damage and cascades, `Exploration::advance` resolves fleets in stable signal-ID order. A living and sufficiently stable origin sends one quarter of its current population, supplies, credits and capacity into the new settlement. No external population is introduced. A single weighted route reflects surveyed hazard; the settlement is subsequently exposed to normal physics.
- Graph IDs and edge indices only append. Civilisation, research and lineage records grow together, followed by infrastructure, Chronicles and warfare synchronization. Lineage parent records the settlement origin, not a physical bifurcation. Settlement does not increase the branching counter.
- Audit checks conservation of original living plus lost population, graph bounds, fleet exclusivity and the exploration ledger. Advisor candidates are intentionally bounded and use visible signal state. The standard eight-tick forecast remains a deterministic approximation of longer-term strategy.
- Campaign terminal status freezes all later missions, as with other tick-driven systems. Signals are finite; there is no automatic infinite expansion, persistent cloud fleet or multiplayer yet.
- Ruleset 11 adds the exploration state to the complete fingerprint. Rulesets 7–10 retain the old debug projections; the v10 fixture is generated with the actual previous binary. Save format remains 1.

## Headless smoke

```sh
cargo run --bin incursion-cli -- exploration sandbox 42 16 story 0 /tmp/frontier.save observe
cargo run --bin incursion-cli -- order /tmp/frontier.save scout 8 0
cargo run --bin incursion-cli -- resume /tmp/frontier.save 5 observe
cargo run --bin incursion-cli -- order /tmp/frontier.save colonise 8 0
cargo run --bin incursion-cli -- resume /tmp/frontier.save 7 observe
cargo run --bin incursion-cli -- order /tmp/frontier.save aid 16
cargo run --bin incursion-cli -- order /tmp/frontier.save excavate 16 0
cargo run --bin incursion-cli -- resume /tmp/frontier.save 6 observe
cargo run --bin incursion-cli -- inspect /tmp/frontier.save
cargo run --bin incursion-cli -- replay /tmp/frontier.save 5
```

Audit with `cargo run --release --bin incursion-cli -- audit 180000 300 16 4 /tmp/frontier.csv exploration`. Results report expedition counts separately from infrastructure and campaign victories. Existing CSV columns retain their previous meanings.

## Verification (local, v1.3 alpha)

- 106 engine/integration tests and 6 headless Bevy desktop tests pass, including the v10 byte-exact fixture, fleet limits, loss, one-shot capped rewards and mouse-driven scouting/replay.
- Audio-enabled desktop typecheck passes; actual GPU presentation and sound-device playback were not exercised locally.
- 900 distinct seeded policy trials replayed exactly; the 600 16-world trials were repeated with one and four workers, yielding byte-identical CSVs (1,500 total executions).
- 16 worlds, seeds 180000–180299: triage 204/300 victories vs observe 78/300, 514 surveys, 420 settlements, 195 recoveries, five failed fleets.
- 64 worlds, seeds 181000–181149: triage 88/150 victories vs observe 41/150, 238 surveys, 188 settlements, 105 recoveries, zero failed fleets.
- Triage also uses infrastructure, stabilization, diplomacy and other interventions; these results do not establish exploration alone causes the observed victory improvement.

CI additionally exercises the full command-line lifecycle, deterministic audit and both desktop package targets.
