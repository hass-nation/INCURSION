# Milestone 4: Timeline dynamics and campaign

## Campaign

`Simulation::with_timelines(graph, seed)` activates research, civilisations and an evolving graph. It retains separate legacy constructors; all six previous command-line modes continue using their previous rules. The desktop starts in campaign mode. The headless `timeline` mode has autonomous governments/research, with no global player interventions; `campaign` adds the existing 20-tick forecasting controller.

The campaign ends at tick 150. Losing more than 35% of the initial population causes immediate defeat (before the deadline). Otherwise, the deadline is won if entropy is at most 700 and at most three live links are critical (pressure ≥900); otherwise it ends in defeat with the violated objective. A terminal simulation rejects all further interventions and no longer advances. Population survival is based on the original population ledger, not the universe count, so branching cannot manufacture a victory.

## Dynamic topology

Universe IDs and edge indices remain permanent. A newly created universe appends its metadata, adjacency list, civilisation, laboratory and origin reservation slot. New edges append to the graph and update both endpoint adjacency lists, diplomacy and survey records. Old links keep their IDs, including permanently retired links. Endpoints are always canonical (a < b), and pairs are unique. Initial graph links are sorted by endpoint pair; after dynamic additions iteration uses append order. A graph can represent inactive tombstones that no longer satisfy the fresh-world constructor's nonzero population requirement; 0.5 reconstructs these states from seed and decisions (see [persistence](persistence.md)).

### Branching

- A living parent needs stability ≥700, at least 100 million people, and no branch in the previous 20 ticks. New child IDs can never exceed the 256-universe engine limit or 12 additions per campaign. The player spends 45 global energy. Each fifteenth tick, the strongest eligible world with stability ≥850 may branch autonomously, with deterministic signature-based tie-breaking.
- A child gets floor(parent population/4), the same fraction of existing supplies, credits and capacity, the parent's doctrine, and cohesion reduced by 50. The same amounts are deducted from the parent. Cumulative research, repair, trade and migration logs are not copied. The new laboratory starts empty.
- Parent stability decreases by 60. Child stability is initial parent stability minus 130, capped at 850. Its position, phase offset (160–359 modulo 1000), and drift variation are derived from a deterministic hash of the seed, tick, child ID and parent ID. Position and drift are clamped to normal graph bounds.
- The new child connects to its parent (weight 650, pressure 330) and, if present, the nearest other living world (weight 350, pressure 200). It also adds 30 entropy. The parent and child both enter the branching cooldown.

This is a population-partitioning timeline model, not a duplicated-world population model.

### Controlled merging

Select a surviving target and an incident live link. The target needs Phase anchors and an accord with the source; target stability ≥600, source stability ≥200, pressure ≤750, and the combined population must fit in u32. A merger costs 50 global energy.

1. Add source population to the target; stability becomes the population-weighted average of both values minus 80, floored at 1. Combine available supplies/credits at their normal stock caps and combine capacity (saturating). The target's cohesion becomes a population-weighted average minus 80. Overflow resources above stock caps are discarded. Origin/target historical ledgers stay attached to their previous IDs. Source knowledge is archived rather than unioned into the target.
2. Retire the source: physical inactive flag true, zero stability and zero population, source lineage fate is `Merged { into, tick }`. It has no collapse event, shock wave or population-loss increment. Zero source stocks, cohesion and capacity; retain its historical counters.
3. Mark every old source edge separated with zero pressure. For each previously live source neighbour, append a replacement target-neighbour edge at half old weight and pressure (minimum weight one), except when the pair already exists. An existing live pair gains max(current pressure, half transferred pressure); an existing separated pair stays permanently separated. No link index is reassigned. Diplomacy and research records for new edges start fresh. Cancel all missions on newly inactive edges.
4. Reduce entropy by up to 60. Target scar becomes max(target, source scar) + 20, capped at 200.

Merged realities remain visible as archived tombstones, and their survivor lineage can be followed through subsequent merges. The purple map marker differentiates a merged world from the grey collapse marker.

## Entropy, scars and crises

- Each tick increases entropy by 2 + floor(min(critical links,20)/2) + floor(min(previously collapsed realities,20)/4), clamped to 1,000.
- Epoch thresholds: Calm 0–249, Strain 250–499, Rupture 500–749, Extinction 750–1,000. Every twentieth tick, the highest-pressure live link receives a pulse of 150, 230, 310 or 400 pressure for its epoch, clamped to the pressure cap. Equal-pressure ties use an immutable deterministic seed/tick/link hash. No live route means no pulse.
- Physical pressure gains floor(entropy/90) plus floor(scar_a/30) plus floor(scar_b/30) on each live edge, in addition to all previous mechanics.
- A true physical collapse changes its lineage fate exactly once. It adds 45 entropy and each still-living neighbour on an unseparated edge receives a scar increment 30 + floor(weight/20); simultaneous losses aggregate and scars are capped at 200. Scars persist independent of the bounded event log. A controlled merger does not cause this process.
- A player purge costs 35 global energy, removes up to 110 entropy and up to 45 scar from the selected live reality. At zero entropy and zero scar it is rejected atomically.

## Tick and controller

The timeline pre-phase runs after global energy replenishment and before phase drift. Branches participate in the same tick's civic, research and physical phases. After physical collapse and diplomacy/expedition cleanup, the timeline post-phase records permanent scars and checks campaign objectives. User branch/merge/purge commands run between ticks and check eligibility before spending energy. The automated campaign policy uses the same 20-tick rollout, prioritising preserved population rather than world count, then average stability, entropy, critical links, remaining energy and terminal outcome. It evaluates eligible mergers, one purge on the most scarred reality and one branch candidate along with previous actions.

Time costs: normal timeline phases visit each world and edge once O(V+E); branching searches the nearest neighbour O(V) and extends indexed state; merging traverses source neighbours and searches target adjacency O(degree(source) × degree(target)), with O(E+V) persistent topology/ledger storage. A maximum of 256 identities and 12 dynamic additions bounds the state. Previous cascade complexity remains dominant.

## UI

The map rebuilds its world/connection entities only when topology size changes (including restart); selected IDs index the current dynamic graph. Press F to cycle the physical, civic, research and timeline telemetry pages. B branches the selected reality, J merges the neighbouring source into the selected reality via the selected link, H purges entropy/scars. The campaign page displays the deadline, population percentage, critical links, entropy, lineage and operation eligibility. The original keys remain.

## Limits

This is a first campaign ruleset, not a final balanced campaign. No real-world physics is claimed. No graphical asset overhaul has been added in 0.4; persistence arrived in 0.5. New worlds have only an abstract population split, and mergers archive source institutions rather than simulating complex integration. Existing graph IDs are intentionally not compacted.
