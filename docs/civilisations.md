# Milestone 2: Autonomous civilisations

## Scope and compatibility

`Simulation::with_civilisations(graph)` enables society and diplomacy state on top of the original deterministic engine. `Simulation::new(graph)` continues to run the original physics-only rules. The graphical client starts with society state enabled; the CLI exposes both modes. The feature adds no dependencies and uses no external AI or services.

Civilisation IDs equal universe IDs. Political identity is an abstract doctrine, deterministically chosen from initial phase and ID. Each universe has one representative government. This milestone does not simulate parties, elections, class structures or military conflict. Resource units are fictional, not physical estimates.

## Data model

| State | Range or units |
|---|---|
| Supplies and credits | 0–5,000 each |
| Cohesion | 0–1,000 |
| Capacity | Initial population + floor(population/2) + 100 million, saturating |
| Trust | −100 to +100, one score per physical link |
| Relation | Neutral, Accord, Closed |
| Migrated population | Cumulative million-person transfers; a person may move more than once |
| Trade volume | Cumulative units of supplies exported |

Initial stocks are five ticks of demand, capped; credits are 90 + phase mod 50; cohesion starts at 800. Initial trust is weight/30 clamped to 0–32. Initially inactive links are closed.

## Ordered phases (before physical damage)

1. **Local economy:** Demand is ceil(population in millions / 120). Production is floor(demand × efficiency × stability / 100,000), capped at 5,000. Doctrine efficiencies are 115, 145, 125 for custodian, mercantile and isolationist. Income is 3 + floor(stability/250). Consume demand from stocks; a shortage costs 45 cohesion, otherwise regain 6. No direct population is lost to a shortage in this version.
2. **Local repair:** With cohesion ≥200 and credits ≥32, a government whose stability is below its doctrine threshold (780,580,680) spends 32 credits to restore up to 65 stability.
3. **Diplomacy:** Trust changes by −4 for either endpoint cohesion <250; otherwise −2 at pressure ≥850, +2 at pressure ≥500, +1 otherwise. Accords require both doctrine thresholds (20,10,55), with 15 points of hysteresis to prevent oscillation. A trust below −20 or cohesion below 100 closes a route. Relations are recalculated before trading.
4. **Trade and joint repair:** Visit canonical edges starting from tick mod edge count, wrapping. An accord permits sale from a two-tick surplus to a one-tick deficit, up to 100 supplies and affordable by buyer credits, seller credit headroom and buyer stock headroom. Price is ceil(quantity/5). Trade increases trust by 2. Pressure ≥500 permits each endpoint to spend 18 credits to reduce pressure by up to 70; this precedes physics. There is no credit creation by trade. Stock is produced and consumed only by the economy or aid.
5. **Evacuation:** Below stability 450, a universe chooses the safest accord-connected neighbour (stability ≥650, cohesion ≥350, pressure <900, existing room; ties by cohesion then smallest ID). Plans use frozen post-repair population/risk. Process urgent sources first (lowest stability then ID); reserve capacity and charge credits before committing transfers. Each source can send max(1,floor(pop/12)), capped by 500 million, its available credits ×25, receiver room and remaining population above one million. Cost is ceil(quantity/25). Destination cohesion decreases by 10. Because source budgets and receiver reservations are evaluated before committing, no arrival can be remigrated or counted twice in the same tick.

Then run physical pressure/damage/collapse waves. Closed-by-collapse and permanently separated links cannot trade, repair or evacuate again. A physically intact relation closed by politics may recover later. Collapsed societies retain historical counters but stop producing or acting.

## Player and forecasting

Aid costs 20 global energy, delivers up to 200 supplies and restores up to 70 cohesion. Mediation costs 15 global energy and increases trust by 35 up to 100. Mediation takes effect on the next diplomacy phase, not immediately. Both reject unknown, dead or inactive targets atomically; global energy cannot be substituted for local credits. The council policy includes aid and mediation candidates in the same 20-tick simulation rollouts used by the legacy defend policy.

## Invariants and complexity

- Sum of living population plus cumulative population lost stays equal to initial population.
- Evacuation totals reconcile across origin, destination and link ledgers.
- Trade totals reconcile across links.
- All stock, cohesion, trust and capacity bounds are preserved.
- Inactive links remain diplomatically closed.
- Canonical edge ordering, urgency sorting and explicit tie-breaks ensure replay determinism.

A civic update visits every world and edge a bounded number of times, and sorts at most V evacuation plans: O(E + V log V), O(E+V) temporary storage. The complete tick retains the original O(E+V²) worst-case cascade bound.

This is a first-pass strategy economy, not a balanced final campaign. In particular, bilateral trust abstracts political complexity, supplies are a single commodity and treaties never enable military action.
