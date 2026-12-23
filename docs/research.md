# Milestone 3: Research and dimensional expeditions

`Simulation::with_research(graph)` enables civilisations plus research. All older constructors and CLI modes retain their prior rules. The Bevy client uses research mode, and the CLI adds `frontier` (autonomous only) and `director` (autonomous plus the global forecasting controller).

## Technology tree

| Technology | Research points | Prerequisites | Effect |
|---|---:|---|---|
| Resonance mapping | 65 | none | 1 pressure damping per incident edge |
| Gate logistics | 60 | none | Faster evacuation, +150 evacuation cap, reduces expedition risk by 110 per thousand |
| Survey probes | 95 | Resonance mapping | Enables expeditions |
| Phase anchors | 125 | Resonance mapping | 5 further pressure damping per edge, 12% less direct damage |
| Cascade shields | 165 | Phase anchors | 35% less cascade shock damage |
| Supply synthesis | 130 | Gate logistics | +25 points of supply production efficiency |
| Sanctuary networks | 135 | Gate logistics | +250 evacuation cap; increases current destination capacity by 25% once on discovery |
| Null lattice | 240 | Cascade shields, Survey probes, one recovered relic | 9 additional pressure damping per edge; 15% less direct damage and 15% less shock damage |

Effects are additive. The maximum local direct damage reduction is 27%; maximum shock reduction is 50%. Each live edge uses the sum of its endpoints' damping. A protected world retains its original damage type; reduction is applied per edge using integer truncation before summation. Separation still blocks all shock and pressure transfer. Logistics improves an evacuation source's fractional population budget from 1/12 to 1/8 and raises its existing per-tick 500-million cap. Technology never overrides closed borders, capacity, costs, or a world's death.

## Research economy and priority

Each living laboratory holds one progress value per technology and a known bitset represented by booleans. Completion requires both prerequisites and the local relic gate. Progress survives switching projects; only the remaining points needed are consumed. Automatic priority uses doctrine, maximum incident pressure, stock shortages, partial progress, and stable enum order as a tie-break. The player can set an eligible project or return a lab to autonomous control. This changes no resources directly.

A living faction with cohesion ≥200 produces base points equal to 1 + floor(stability/350) + floor(cohesion/400). If its existing credit balance is at least 18, it spends 2 credits for 2 more points. A bilateral accord with at least one neighbour that already knows the selected project grants up to 2 additional points per tick; knowledge is snapshotted before any discoveries so it cannot propagate through multiple worlds in the same tick. Sharing never bypasses prerequisites. Laboratories spend up to 8 stored insight per tick after regular points; unused insight remains available, capped at 300.

A grant exchanges 24 global energy for up to 35 insight. It does not instantly unlock a technology. Each completed technology stays known permanently; collapsed laboratories stop working and lose their active priorities, but retain historical records.

## Expeditions

A survey requires a live origin with Survey probes and stability ≥500, an incident physically live non-closed route with pressure ≤750, no completed survey, no active survey on that edge or from that origin, and no cooldown.

- Global sponsorship costs 30 energy. Autonomous launch candidates are considered every fourth tick with rotating universe order; governments pay 35 local credits and reserve at least 25 additional credits.
- The autonomous candidate is the eligible incident edge with lowest pressure, then smallest index.
- Flight duration is 4 + floor(launch pressure/200) ticks. Routes retain one mission per edge, and an origin can have at most one mission in flight. A counter-based hash of immutable graph signature, origin and attempt number determines the roll; no wall clock or mutable randomness enters the outcome.
- The risk at arrival is floor(current pressure/2) + floor((1000 − origin stability)/3), minus 110 if the origin knows Gate logistics, bounded to 0–900. A roll in [0,999] below risk fails.
- Physical separation, endpoint collapse, or diplomatic closure cancels an in-flight mission immediately at the next relevant state transition, even before its arrival. Success/failure/cancellation consumes the original cost; no duplicate reward or refund.
- Every returned mission releases edge and origin reservations and establishes an eight-tick cooldown. Success permanently marks the route surveyed. A separate hash of the route signature identifies rare relic routes (roughly one quarter of signatures), fixed before launch. The first successful survey grants up to 25 insight or 60 insight plus one relic. A relic stays with the discovering civilisation; it is not transferable in this version.

Each attempt has exactly one of four ledger states: in flight, succeeded, failed or cancelled. Successful research expeditions do not represent population migration and have no population cost in this version; failure loses the invested resources and opportunity.

## Tick ordering

1. Global energy and phase drift.
2. Civilisation production, trade, repairs and evacuation use technology from prior ticks.
3. Resolve expiring missions, snapshot knowledge, allocate local research and complete discoveries; launch autonomous missions.
4. Apply newly completed physical effects in the current pressure/damage phase; run simultaneous cascade waves.
5. Close invalid diplomatic routes, cancel invalid expeditions and clear destroyed laboratories' active priorities.

The research step requires O(V*T + E) work and space with fixed T=8 technologies: each edge and incident adjacency list is traversed a bounded number of times, and active-origin indexing avoids repeated mission scans. The original cascade bound remains dominant. Effects and all authoritative state are integer-valued.

## Controls and limits

`F` cycles physical, civilisation and research telemetry; `Q/E` select technology, `P` prioritises it, `U` restores autonomy, `G` grants funding, and `X` launches a survey on the selected connection. Control costs and rejection reasons appear in telemetry. The headless director policy now evaluates eligible grants and launches alongside the existing physical/civic actions. It does not search every possible project override.

This is a deterministic fiction simulation, not a scientific model. Technology is one shared tree with differing faction priorities, not separate research trees per civilisation. Relics gate only the Null Lattice and have no trade mechanism yet.
