# Interdimensional infrastructure (1.2.0-alpha.1)

Ruleset 10 extends Chronicles (9) without changing the existing universe
graph, chronology or campaign objectives. New desktop campaigns default to
Infrastructure; all prior profiles remain selectable. An Authority can
construct facilities on any living world, even when military rivals own it.
These are independent civilian installations, not military territory.

## Construction and costs

Each world has four independent installation slots and a two-project FIFO
queue. The first project advances one tick at a time if stability is at least
350 and local cohesion at least 200. Starting construction requires stability
at least 400. Projects reserve their full energy, supplies and credits at
submission; rejected orders consume nothing. Only the queue head progresses.
The starting world, existing installations and pending work remain unchanged
by a cancelled command unless the cancellation was explicitly accepted.

| Installation | L1 energy | L1 supplies | L1 credits | L1 ticks | Effect per powered level |
|---|---:|---:|---:|---:|---|
| Anchor | 24 | 75 | 40 | 4 | +4 pressure damping on every attached route |
| Bastion | 28 | 90 | 48 | 5 | -5 percentage points incursion damage, -8 points cascade shock |
| Laboratory | 20 | 65 | 36 | 4 | +3 research insight per powered tick, capped normally |
| Relay | 18 | 60 | 32 | 3 | +40 supply units/tick of route throughput |

One of each kind per world; each has three levels. For target level 2 or 3,
add (level - 1) times 8 energy, 40 supplies, 22 credits and 2 ticks to the
listed base price/duration. An upgrade requires the corresponding technology
(Phase anchors, Cascade shields, Survey probes or Gate logistics respectively)
and a living installation. The previous level continues supplying effects
while the upgrade is under construction, subject to power and damage.
Completion replaces it at full integrity. A destroyed slot can be rebuilt at
level 1. The project cannot be queued twice. Cancelling refunds half the
unworked local material/credit cost (rounded down, capped by stock storage);
energy is never refunded. Project and refund ledgers track actual paid and
returned quantities.

## Power, maintenance, damage

After construction, each live installation draws its level in local credits
every tick in fixed order: anchor, bastion, laboratory, relay. At cohesion
below 200 or insufficient credits it goes offline instead of overspending.
Power is re-evaluated each tick. Offline installations are still physical
assets and may be damaged. Laboratory insight is awarded before civic and
ordinary research phases. Other operational effects enter physics and logistics.
Maintenance competes with existing civic/research budgets.

Installations have 1,000 integrity. They take the same post-mitigation total
physical harm dealt to their world (including military battle damage) after
the ordinary damage accumulation, and the same accumulated shock in each
collapse wave. Bastions reduce incursion and cascade damage through the normal
aggregate calculation; they do not shield the initial military battle damage.
Effects are frozen within each simultaneous damage phase, not retroactively
removed. Bastion reduction stacks with existing research and cultural
capstones; maximum combined shock reduction is 89 percentage points.

An installation at zero integrity is destroyed once, loses power and
cancels its pending upgrade without refund. A surviving damaged installation
may be repaired immediately by spending 12 energy, 30 supplies and 15 local
credits to restore up to 350 integrity. It cannot revive a ruined installation
or world. When a reality collapses or is merged away, all its installations
are destroyed and remaining projects cancelled without refund. Branches
inherit no installation or project. Existing sites remain indexed by stable
world ID; a terminal campaign freezes unfinished queues.

## Supply corridors

Relays add automatic, conservative one-hop supply transfers before ordinary
civic production. At least one endpoint must have a powered relay. The route
must be live, unseparated, pressure <=750, have an Accord, and not connect
military owners at War. Both endpoint relays add their throughput: two level-3
relays can transfer up to 240 units on a route in a tick. A donor retains
three ticks of population demand; a recipient is replenished toward two
ticks of demand, at most the existing storage cap. Demand is ceil(population
in millions / 120), minimum one. All donor surplus and recipient deficit
budgets are frozen before transfer selection and decremented as routes reserve
quantities. Imports cannot become exports in that tick, nor can overlapping
routes overspend stock. Route order rotates with simulation tick, avoiding
permanent low-index priority. These are local corridor flows, not a global
optimal multi-hop planner or a separate convoy simulation. Existing civic
trade and migration are unchanged and follow this phase. Every transfer
conserves supplies exactly within this subsystem; construction and production
remain separate economic sources/sinks.

## Desktop and CLI

Select the **Build** tab, pick a world and cycle installation kind with Q/E
(or Previous/Next). Build B, upgrade U, repair H, cancel construction X
operate on that kind only in this view. The existing commands on other tabs
retain their original meanings. The panel displays queue order and remaining
ticks, integrity, operational status, resources, quote, prerequisite,
total deliveries and selected route maximum throughput. Gold worlds have
queued work, green have powered infrastructure, red have offline/destroyed
facilities. Green connection lines mark eligible relay corridors, not
necessarily current shipments. Paused replay is inspection-only.

```sh
cargo run --locked --bin incursion-cli -- infrastructure sandbox 42 16 story 0 demo.save observe
cargo run --locked --bin incursion-cli -- order demo.save build 8 anchor
cargo run --locked --bin incursion-cli -- order demo.save build 8 relay
cargo run --locked --bin incursion-cli -- order demo.save cancel-construction 8 relay
cargo run --locked --bin incursion-cli -- resume demo.save 4 observe
cargo run --locked --bin incursion-cli -- order demo.save repair-installation 8 anchor
cargo run --locked --bin incursion-cli -- inspect demo.save 8
cargo run --locked --bin incursion-cli -- replay demo.save 2
```

The read-only advisor evaluates bounded infrastructure candidates with its
existing eight-tick horizon. The audit triage policy tries infrastructure
after urgent crises, separation, stabilisation and purge. It reserves at
least 60 energy before considering construction every six ticks before tick
100, periodically prioritising economic facilities. It is not an optimal
builder and does not guarantee victory. See [verification](verification.md).

## Compatibility

The journal adds build, upgrade, repair-installation and cancel-construction
commands, each taking a world ID and exact lowercase installation kind.
Ruleset 10 includes all installation state, queues, power and ledgers in the
fingerprint. Previous rulesets do not instantiate it; a real v1.1 save fixture
round-trips byte-identically. Ruleset 10 is a prerelease profile, not a claim
of fully balanced infrastructure, visual/audio hardware testing or a stable
release.
