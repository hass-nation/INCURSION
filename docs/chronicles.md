# Universe Chronicles (1.1.0-alpha.1)

Chronicles is ruleset 9, an opt-in simulation profile and the default of
v1.1 desktop campaigns. v1.2 defaults to Infrastructure, which extends it. Alpha (8) and Classic (7) remain selectable and
unchanged. All three profiles use the same original universe graph.
The Chronicles profile inherits the Alpha physics and objectives.

## Identities and history

Each reality receives a stable original name, 64-bit signature, founding
cycle and one of four cultures, using a counter-based seed hash. New
branches inherit their parent's culture and founding cycle but receive a
new name and signature; retired worlds remain in the archive. These names
do not replace the immutable graph IDs. Branches start with zero capstone
progress, preventing automatic duplication of completed research. The
fictional origin vignette describes its culture, not a claim about an
independently simulated ancient history.

| Culture | Trust tendency | Research affinity | Capstone | Permanent effect |
|---|---:|---|---|---|
| Assembly | +2 | Gate logistics, Sanctuary networks | Continuity flotilla | +200M evacuation capacity per transfer |
| Exchange | +1 | Gate logistics, Supply synthesis | Resonant foundries | +20 production efficiency |
| Enclave | -2 | Phase anchors, Cascade shields | Citadel lattice | +15 percentage points shock reduction |
| Observatory | 0 | Resonance mapping, Survey probes, Null lattice | Phase cartography | +4 pressure damping |

Trust drift for an open link adds the integer average of its two cultural
tendencies (truncated toward zero); closure checks and existing doctrine
thresholds remain. Active affinity research earns two extra points per tick
within the existing progress cap. Once all listed affinity technologies
are complete, the local world automatically starts the culture-specific
capstone, spending two local credits each tick that cohesion is at least
200. Progress increases by 1 + floor(cohesion / 500), capped at 36.
Ordinary research runs first, so the capstone competes for the same local
budget. Completion is logged exactly once; physics bonuses are available
immediately and civic bonuses from the next tick. No credits are spent by
completed or collapsed laboratories. The original eight-tech tree remains
intact; four additional culture-gated projects extend it.

## Incidents

Every 12 ticks, non-terminal campaigns with an available route can open one
incident. The seeded type chooses a target using current pressure (storm),
endpoint fragility (corridor), or coupling (archive signal); ties use a
seeded hash followed by stable link ID. The less stable endpoint hosts it.
Each incident has a five-tick response window, with choices valid strictly
before the deadline. The player can protect or exploit it; both are journaled.

| Incident | Protect cost / immediate pressure | Exploit energy / immediate pressure | Per-tick pressure bias (protect / exploit) |
|---|---|---|---|
| Phase storm | 24 / -140 | +20 / +100 | -8 / +9 |
| Refuge corridor | 18 / -70 | +20 / +60 | -4 / +6 |
| Archive signal | 20 / -90 | +20 / +80 | -6 / +7 |

The ongoing bias applies to the following eight ticks, on that route only.
Protecting a corridor also adds 180 supplies and 80 cohesion; exploiting
one removes up to 100 supplies and 80 cohesion. Protecting an archive signal
adds up to 35 local insight, capped by the normal lab limit. Pressure, energy,
supplies, cohesion and insight retain their existing bounds. Unanswered
incidents apply half their exploitation pressure surge at the start of their
deadline tick, before normal physics. Route loss and campaign termination
close pending incidents without a late pulse. Resolved incidents are immutable
records; their pressure effects cannot revive a severed or collapsed route.

The advisor considers both responses. Triage prioritises protection after
scripted crisis decisions. No autonomous advice is applied by the desktop.

## Rival personalities

Military factions retain existing names, territory, logistics, fleet ledgers
and command legality. In Chronicles, the Veylan Compact is expansionist
(pressure risk limit 700, reserve 8, attack bias 105, reinforcement bias 20).
The Meridian Assembly is a protector (risk limit 450, reserve 24, attack
bias 35, reinforcement bias 65). Pairwise diplomacy uses the more cautious
rival's threshold, or the sole rival's threshold for Authority relations.
Protectors avoid starting wars absent an expansionist rival driving the
decision; alliance betrayal requires a stronger expansionist. The Authority
remains player-controlled for recruitment/deployment, with existing automatic
pairwise diplomatic responses. All decisions obey the prior eligibility rules.

## Desktop and CLI

Open **Archive** to see the selected world's culture, genealogy, capstone and
the global incident history. In this view cyan = Assembly, gold = Exchange,
violet = Enclave, green = Observatory; ancestry is violet and an open incident
link is highlighted pink. Grey collapsed worlds remain grey. Outside Archive,
the regular stability palette is retained. Focus incident (I) selects its
world/link. Protect (L) and Exploit (K) respond to the open incident on Archive;
on Campaign the same keys respond to scripted crises. Replay cannot commit
either type of response. The Archive is also readable from historical snapshots.

```sh
cargo run --locked --bin incursion-cli -- chronicles sandbox 42 16 story 12 demo.save observe
cargo run --locked --bin incursion-cli -- order demo.save incident 0 protect
cargo run --locked --bin incursion-cli -- resume demo.save 9 observe
cargo run --locked --bin incursion-cli -- inspect demo.save 0
cargo run --locked --bin incursion-cli -- replay demo.save 12
```

The ruleset number and journal allow exact reconstruction; no independent
random stream, files, downloaded lore or assets enter the authoritative state.

## Audit and limitations

See [Chronicles verification](verification.md#milestone-11-chronicles) for
tests and paired audit results. These systems are new balance variables, not
human-tested tuning. The Archive is a fixed-size 2D interface; the culture
colours and incident highlights have headless state tests, not GPU screenshots.
There are three repeatable incident families, four cultural capstones and two
rival personalities; this is not a full narrative campaign rewrite.
