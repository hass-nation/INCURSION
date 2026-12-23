# Architecture and simulation contract

## Determinism boundary

The renderer and real-time clock are outside the authoritative simulation. Starting from the same seed, universe count and ordered intervention sequence produces equal integer state after equal tick counts. The command UI may run multiple ticks after a slow frame; timing in a human play session is not a replay format. The bounded event log holds the most recent 256 events, not a complete journal. The Campaign wrapper records the accepted commands separately for deterministic persistence and replay; see [persistence](persistence.md).

## State

A universe has a stable contiguous ID, integer 2D position, circular phase in [0,999], drift, stability in [0,1000], population in millions, and terminal collapsed flag. The graph is an undirected collection of sorted unique links with positive coupling weights in [1,1000], pressure in [0,1000], separation state and adjacency indices. The constructor validates the connected topology, bounds, IDs and link invariants. Separation does not reorder edges or IDs. In timeline mode branching and merging append vertices and links; merged tombstones retain IDs with zero population. Historical adjacency/edge positions are preserved. See [timeline dynamics](timelines.md).

Generation uses SplitMix64 wrapping arithmetic with explicit integer coordinate distributions. Every node after the first connects to its nearest previous node, giving a spanning backbone. Two nearest-neighbour chords per node add local density; pairs are deduplicated and sorted. Coupling decreases with squared distance and is clamped. One seeded link begins in convergence. Generation is quadratic (plus per-node sorting); supported size is 2–256. No floating-point values enter authoritative state.

## Tick sequence

1. Replenish three energy, capped at 150; in timeline mode update entropy, crisis pulses and autonomous branching, then advance each living universe's phase modulo 1000. In civilisation mode run the economic, diplomatic, joint repair and migration phases before physics (see [civilisations](civilisations.md)). In research mode use existing technologies for civic actions, then resolve expeditions and research discoveries; newly completed physical technology affects this tick (see [research](research.md)).
2. For each surviving unseparated link, compute circular phase distance d, fragility f = floor((2000 - stability_a - stability_b)/85), and pressure change = trunc((260-d)*weight/5000) + f - 12. In research mode subtract both endpoints’ technological pressure damping. In timeline mode add entropy and scar pressure bias. Clamp pressure to [0,1000].
3. Stage is quiet (0–299), anomaly (300–499), contact (500–699), convergence (700–899), critical (900–1000). Damage to each endpoint is base stage damage (0,2,6,14,35 respectively) multiplied by ceil(weight/250). Record changes. In research mode reduce per-endpoint damage according to its technologies.
4. Accumulate all incident damage from the same state snapshot before applying it. Universes without damage regain three stability, capped at 1000.
5. Find all newly zero-stability universes, mark them collapsed together and count population lost once.
6. For each collapsed frontier node, each unseparated incident link to a still-living universe transfers shock floor(300*weight/1000) + floor(pressure/5), then pressure is cleared. In research mode apply each receiving world’s technological shock reduction. Aggregate shocks across all sources before applying damage. Repeat wave detection until no further collapse occurs. A collapsed endpoint cannot emit again. Work per cascade is bounded by at most V frontiers and each edge is visited at most twice, plus the frontier scan.

Worst-case tick complexity is O(E + V²) due to frontier scans, with O(E+V) temporary and persistent state beyond event capacity. No recursive stack growth. A world with no living universes stops advancing. Timeline campaigns also stop on terminal objectives. After collapse, mark lineage deaths once and add persistent scars and entropy. In civilisation mode, close treaties after collapse and separation; the additional civic tick costs O(E + V log V) due to evacuation priority sorting.

## Player actions

Interventions are validated before energy or state mutation. Stabilisation restores up to 220 stability and cannot revive a universe. Separation permanently disables an active (non-quiet) link, cancelling further pressure and shock across it. In civilisation mode, aid adds supplies and cohesion; mediation increases trust on a surviving link. Invalid or unaffordable commands are atomic no-ops.

## Verification plan

Integration tests assert equal replay state, generation constraints, graph validation, pressure thresholds and dissipation, multi-wave collapse, intervention rollback, severed-link insulation, bounded telemetry and population conservation under multiple seeds. CI runs the headless tests and all eight legacy CLI modes plus record/resume/replay/inspect and separately type-checks the Bevy client. Graphical playtesting remains a manual verification requirement; CI does not assert appearance or GPU support.

## Technical references

- [Bevy 0.15.3 API](https://docs.rs/bevy/0.15.3/bevy/)
- [Bevy getting started](https://bevy.org/learn/quick-start/getting-started/setup/)
- [Rust integer operations](https://doc.rust-lang.org/std/primitive.u64.html)

All narrative terms, constants and mechanics are original design choices for this fictional simulation.

## CLI intervention baseline

The optional defend policy evaluates doing nothing and every eligible separation or stabilisation, plus aid and mediation candidates in council mode. For each candidate it copies the authoritative world, executes the intervention and forecasts 20 steps with no further actions. The highest-scoring action is chosen only if it improves the no-action forecast. Its score prioritises population loss, living realities, stability, and remaining energy. This is an intentionally simple receding-horizon baseline, not an optimal strategy or a guarantee of improvement on every seed.

## Optional military strategy (0.6)

The warfare layer owns territorial control, fleet and treasury ledgers independent of civic population. It resolves arrivals and military strategy before the physical pressure/damage pass and synchronises lineage identities after branching, mergers and collapses. It is disabled in earlier campaign modes. See [warfare](warfare.md) for precise mechanics and ordering.

## Narrative director (0.7)

Scenario setup changes only the generated starting graph. The optional director schedules chapter objectives and crisis windows, adds pressure bias before physical resolution, and observes accepted commands and terminal outcomes. It has bounded histories and no external randomness. Narrative state is included in event-sourced saves and cloned intelligence forecasts. See [story](story.md).

## Client presentation boundary (0.8)

The Bevy desktop is optional and has no authority over simulation rules.
Pure projection/picking/clipping and PCM synthesis are independently testable
without Bevy. The command deck emits existing input commands; accepted
decisions still flow through the campaign journal and deterministic replay.
Effects and audio consume state transitions only. Menu drafts, camera
navigation, visual time and mute are presentation state and are not persisted.
See [desktop client architecture](client.md) for update ordering and controls.

## Production boundary (0.9)

Managed slots wrap the existing validated campaign serializer without changing
the journal grammar or ruleset version. Explicit recovery loads the previous
generation without rewriting the primary. An optional automated checkpoint
is isolated from manual slots. The audit uses independent campaigns and
per-worker deterministic state; worker count cannot affect final CSV ordering.
Campaign summary and accomplishments are derived data. Rendering caches are
keyed by session revision, tick and relevant inputs, not wall-clock time.
See [production guide](production.md) and [balance baseline](balance-v09.md).

## Playable alpha boundary (ruleset 8)

Balance is immutable campaign state inferred from the journal header. Ruleset 7
uses exact Classic tuning and reproduces the historical fingerprint by omitting
the newly appended profile field. Ruleset 8 includes it. The effective budget,
damage and objective limits are computed from initial universe count, not
current topology. Advisor candidate trials use cloned Simulation instances,
validate commands normally, and do not touch the decision journal. Suggested
scenario progression prepares a menu draft, not a new campaign.
See [alpha guide](alpha.md) for formulas and reproduction.

## Ruleset 9: Universe Chronicles

An optional `Chronicle` state is appended to Simulation. It is synchronized
with timeline lineage before civic/research phases and after topology commands;
existing ID/signature records never move. Its pending deadline pulse runs before
physics, culture trust bias runs inside diplomacy before relation transitions,
and affinity/capstone progress runs after ordinary project selection and funding.
The capstone pressure/shock effects enter the ordinary simultaneous damage and
cascade phases, while its civic effects enter the next civic tick. After terminal
objective evaluation, the incident scheduler either closes a pending incident
or opens a new one on a live route. The incident archive is bounded by the
150-tick campaign (at most 12 incidents); identity/capstone records are bounded
by MAX_UNIVERSES. Incident pressure lookup is O(12) per edge. All additional
state is fingerprinted in ruleset 9 and replayed from the same seed and commands.
Rulesets 7 and 8 retain historical debug fingerprints through a version-specific
projection. See [Chronicles](chronicles.md) for concrete mechanics and controls.

## Ruleset 10: Interdimensional infrastructure

An optional world-indexed Infrastructure state is appended to Simulation.
It extends alongside topology, retires destroyed slots on collapse/merge
and never copies installation state during branching. After timeline and
story pre-tick phases, advance the queue head, fund upkeep from local credits
and dispatch frozen-stock relay supplies before civic and research phases.
Lab insight enters existing research; powered anchor/bastion effects enter
the existing simultaneous pressure/damage and wave shock computations.
After each damage phase, apply aggregated world damage to each installation.
Cancelled jobs and destroyed assets are accounted for exactly once. The
construction ledger invariant is queued = completed + cancelled + pending;
refunds never exceed investment. Work and storage are bounded by four slots,
two queued projects per world, O(V+E) per ordinary tick and the existing
bounded cascade waves. Old rulesets omit the absent field from their historical
fingerprints. Full rules and controls: [infrastructure](infrastructure.md).
