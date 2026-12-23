# Warfare and territorial strategy (0.6)

Warfare is an optional layer above the existing dynamic-timeline campaign.
The Continuity Authority (player), the Veylan Compact and the Meridian Assembly
are original fictional strategic powers. They control fleets and territory,
not the civic population. A two-world campaign has two powers; no third
power is manufactured. The environmental survival objective remains unchanged:
military domination is not a substitute for population, entropy and critical-link
objectives. The authority can still issue global physical/civic/research interventions
in any reality, even those outside its military territory.

## Initial control and force economy

The first capital is picked by seed modulo the living universe count.
Each subsequent capital maximises its shortest weighted distance from all
existing capitals, breaking ties by lower universe ID. A multi-source Dijkstra
pass assigns each world to the closest capital, using cost `1001 - weight`
and lower faction ID as a tie-break. In a custom graph where living components
cannot be reached, the world ID modulo faction count assigns a fallback.
Initial garrison strength is `24 + floor(stability/50)`. Strength represents
abstract fleet formations, not crew or civilian population. Each faction
starts with 60 treasury credits; treasury caps at 400.

At each tick, every owned reality produces
`floor((1 + min(8, population_millions/1000)) * stability/1000)` credits.
Recruiting costs 24 treasury, creates 12 formations and cannot raise a
garrison above 100 through recruitment (transfers may exceed that cap).
Authority recruitment additionally costs 12 global command energy.
An accepted recruit increments the commissioned ledger exactly once.

## Travel, battles and control

- Deploy a positive integer strength up to the origin garrison along an
  incident, non-separated link with pressure below 900 to a living world.
  The target must be owned by the launching faction or at war with it.
  No fleet can launch from an origin already hosting an in-flight departure.
- Remove units from the origin immediately; transit lasts
  `2 + floor((1000-weight)/250) + floor(pressure/300)` ticks.
  Authority launches cost 8 global energy. Fleets have permanent increasing IDs.
- At arrival, lose `floor(units * floor(pressure/250) / 10)` formations.
  All remaining arrivals to a destination are aggregated by faction before
  any ownership changes. Friendly arrivals reinforce the defending force.
- If hostile arrivals remain, the largest force wins only if larger than
  all others combined; surviving strength is largest minus the rest.
  Otherwise the defender retains territory with zero garrison. All other
  formations are lost. Allied factions cannot invade one another, but an
  independent expedition against a common enemy still competes for its claim.
  No attacker receives civilian population as a separate resource: ownership
  changes the military layer, and physical population remains in place.
- A battle contributes `min(120, 10 + floor(formations_lost/2))` to that
  world's stability damage during the same tick. This feeds the normal
  simultaneous damage and collapse cascade rather than inventing a second
  population-loss mechanism. A hostile border adds 9 pressure per tick;
  an allied border subtracts 5; each active fleet on a link adds 4.
- If either endpoint collapses or a link is permanently separated, active
  fleets on that route are lost. If the destination changes owner or a
  treaty blocks attack, formations return to their origin if still owned by
  their faction; otherwise they are lost. Cancellations occur immediately
  after authoritative commands, battles and timeline updates.

Every faction maintains the invariant:
`commissioned = lost + sum(owned garrisons) + sum(in-flight fleet units)`.
A branch inherits the parent's owner and one quarter of its garrison, with
the same amount deducted from its parent. A merge transfers the retired
source's garrison if the surviving identity is owned by the same faction;
otherwise its formations are retired as losses. Collapsed worlds have no
owner or garrison. Civilian population conservation remains governed by
the original timeline ledger, independently of fleet accounting.

## Diplomatic and autonomous strategy

Faction relations are symmetric peaceful, allied or at war. The Compact and
Assembly start at war if three factions exist. A declaration or a settlement
changes both sides atomically. Each pair has an eight-tick diplomatic cooldown.
Alliance requires peaceful relations and an existing shared living enemy.
An alliance can be broken by a declaration of war after the cooldown.
Authority diplomatic commands cost 15 energy. These are abstract enforced
treaties, not a negotiation or probabilistic acceptance system; treaties do
not automatically create joint armies or alter civilian trade accords.

Every eight ticks the autonomous council evaluates each contested border:
high average pressure (550+) or a threefold force imbalance prompts peace;
shared enemies prompt alliances; safe borders and adequate strength encourage
war; an alliance without a common enemy may break if the stronger power has
more than double the weaker's formations. The council can act toward the
Authority, so player treaties are not permanent.

Rivals recruit one exposed/depleted garrison on their staggered three-tick
cadence. On their staggered two-tick deployment cadence, they score vulnerable
enemy territories (including friendly fleets already en route), avoid
high-pressure links, and reinforce weak threatened friendly territories.
The Compact keeps a smaller reserve (10) and prioritises expansion; the
Assembly keeps 18 in reserve and weights attacks lower. Each candidate uses
stable ID/link tie-breaks and no randomness outside initial seeded generation.
The AI is a local heuristic, not optimal multi-hop planning; it cannot move
across allied territory. The CLI forecasting Authority evaluates military
orders alongside physics, research and civic responses, with modest rewards
for held territory and remaining fleet strength.

## Tick order

1. Run timeline pre-tick effects and synchronise new territory records.
2. Drift phases, run civic and research systems.
3. Cancel invalid fleet routes; resolve all arrivals simultaneously.
4. Produce resources, evaluate diplomacy, recruit and launch rival fleets.
5. Add military pressure bias to dimensional coupling and battle damage to
   stability damage. Resolve the existing collapse waves.
6. Close civilian/research routes, update timeline objectives and synchronise
   retired territories and fleets.

The military layer records events in the bounded telemetry stream, while the
full campaign journal records accepted player orders and regenerates rival
actions during replay. No wall clock or mutable global RNG is part of state.

## How to play

The default desktop Fracture campaign includes warfare. Press F until the War Room:
cyan Authority, coral Compact, violet Assembly, grey archived worlds.
Small coloured fleet markers progress along their links using simulation
ticks. Left/right select realities; Tab selects an incident link.
C recruits; V deploys half the selected owned garrison along the selected
link; 1/2/3 establish Peace/Alliance/War with the selected world's faction.
T toggles warfare only at tick zero before any accepted command. Y cycles
difficulty under the same condition. Existing save/replay controls remain.

```sh
cargo run --bin incursion-cli -- 42 150 warfare
cargo run --bin incursion-cli -- 42 150 warfront
cargo run --bin incursion-cli -- record-war 42 16 standard 0 war.save observe
cargo run --bin incursion-cli -- order war.save diplomacy 1 war
cargo run --bin incursion-cli -- inspect war.save 0
cargo run --bin incursion-cli -- resume war.save 20 auto
cargo run --bin incursion-cli -- replay war.save 10
```

The CLI also supports `order war.save recruit <world>` and
`order war.save deploy <world> <link> <units>`. Orders reject invalid input
without replacing the existing save. `warfare` observes rival AI with no
Authority commands; `warfront` enables the Authority forecasting controller.
Existing eight CLI modes and `record` remain non-warfare.

## Save compatibility and boundaries

Ruleset 6 adds a warfare on/off field and recruit/deploy/diplomacy commands.
Version-5 saves load with warfare disabled, verify their original full-state
fingerprint and upgrade when next saved. Version 6 saves (and their 0.7 successor) include fleet,
ownership, treasury and diplomacy state in the reconstructed fingerprint.

Graph size remains bounded at 256 identities, at most one active departure
per origin, three factions, 150 campaign ticks and bounded recruitment.
Initial placement is a handful of Dijkstra passes, O((V+E) log V). Rival
decisions scan links and incident adjacency; current pressure calculation
scans active fleets for each link (O(EF), F <= V). No networking, individual
ship simulation, campaign-specific faction victory or graphical asset
production is implemented. All parameters are original gameplay abstractions,
not a real-world conflict or physics model.

The intelligence view projects additional battles, ownership changes,
Authority territorial delta and formation losses over its normal horizon
alongside dimensional instability. Like the original forecast, this clones
the current state and applies no additional player commands.
