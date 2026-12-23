# Campaigns and narrative (0.7)

The campaign director adds authored scenario templates, procedural mission targets,
decision events and epilogues to the same deterministic simulation. It is not a
separate game mode with fake outcomes: all pressure, stability, fleet, research,
trade and population values come from the authoritative simulation. Sandbox
retains the 0.6 campaign rules exactly; the story layer is optional.

## Scenario selection

| Scenario | Premise | Mechanics |
|---|---|---|
| Sandbox | Free survival | No narrative or modified initial graph |
| Academy | First Authority watch | No military, four guided lessons, no timed crises |
| Fracture | Resonance storm | Weakest quarter capped at 630 stability; selected links start at least 540 pressure |
| Exodus | Threatened population corridors | Weakest quarter capped at 460 stability; selected links start at least 420 pressure |
| Cold War | Rival powers in a brittle network | Requires warfare; territory and border goals |

Academy sets the weakest world to 550 stability. Fracture and Exodus select the
weakest quarter (minimum one), sorting by stability then stable identity. Live
links are sorted by descending coupling, then index, rotated by seed modulo
link count, and the first quarter-count links receive the pressure floor.
No population is created or destroyed at initialization. The other scenarios
retain procedural generation untouched. Difficulty remains independently selected.

## Chapter missions

Each non-tutorial campaign has up to four chapters, opening at ticks 0, 30,
65 and 100. A mission lasts 22 ticks and is evaluated immediately after every
accepted command and every tick. It may complete before its deadline, fail
when the target becomes inactive, or expire at the deadline. A completed
mission grants 20 command energy (capped at 150) exactly once; failure does
not artificially alter physical survival. The director never reopens a
resolved mission. Scheduled chapters that never open before terminal defeat
are not counted as completed.

Each scenario uses a different sequence of objectives. Targets and baselines
are derived from the world at opening time:

| Chapter | Fracture | Exodus | Cold War |
|---|---|---|---|
| 1 | Restore weakest living world by 120 stability (cap 1000) | Increase cumulative evacuation by 100M | Increase Authority territory count by one |
| 2 | Reduce most dangerous live link by 130 pressure | Increase cumulative trade by 100 supplies | Reduce most dangerous live link by 130 pressure |
| 3 | Complete four additional technologies globally | Complete four additional technologies globally | Increase Authority territory count by one |
| 4 | Preserve at least 90% of opening population until deadline | Same | Same |

Pressure goals require the link remain active; permanently severing it does
not count. The danger ordering is pressure, coupling and lower link index.
If there is no qualifying target, use the preservation objective instead.
Evacuation and trade are cumulative movements/shipments, not unique persons.
Preservation goals are only evaluated for success at their deadline; other
missions can complete early. Deadlines are capped by the 150-tick campaign.

Academy is sequential instead of scheduled:
1. Stabilise the nominated weakest world.
2. Mediate the nominated incident route.
3. Fund the nominated laboratory.
4. Advance five ticks.

The first three require the exact accepted command, not merely an automated
simulation event. Each lesson has 25 ticks; a failed lesson stops tutorial
progress and the player must restart to retry. Finishing four lessons ends
the tutorial guidance, not the physical campaign, which can continue to
its normal deadline. The CLI auto policy follows these lessons directly.

## Crisis decisions

Non-Academy stories open one crisis at each of ticks 12, 45, 82 and 119,
provided an active route exists. The target is the current most dangerous
link and its weaker endpoint (stable ID tie-break). Crisis types are selected
by seed plus window index modulo three; Fracture begins with Resonance,
Exodus with Refugee Corridor. Every crisis is independent and keeps its
permanent ID, opening time, deadline, target and outcome in history.

The eight-tick response window adds 6 pressure per tick to the target link.
The player chooses whether to protect the local reality or exploit its
instability to replenish command reserves:

| Crisis | Protect cost | Protect pressure relief / stability repair | Exploit surge / stability harm |
|---|---:|---:|---:|
| Resonance storm | 25 | 240 / 70 | 180 / 65 |
| Refugee corridor | 30 | 150 / 130 | 120 / 100 |
| Lost archive signal | 20 | 190 / 90 | 220 / 45 |

Protection costs energy, improves the target's existing physical state,
adds two solidarity, and subtracts 8 pressure per tick from the link for
the 12-tick interval after the command. Exploitation grants up to 20 energy
(cap 150), adds pressure and reduces stability, subtracts two solidarity,
and adds 12 pressure per tick for the same interval. A missed deadline adds
100 pressure and subtracts 45 stability, one solidarity and adds 5 pressure
per tick for eight ticks. All values clamp to normal bounds; the intervention
cannot kill directly (stability floors at one); the existing physical tick
and cascades determine any losses. Effects apply to the same indexed link,
and no pressure applies once the link is inactive. A route lost through
collapse or separation cancels its pending crisis without a fabricated
reward or penalty. Unaffordable/duplicate/unknown decisions are atomic.

These are original authored dilemmas with procedural targets, not generated
free-form AI dialogue. The refugee corridor's protection affects the local
physical conditions; civilians move only through the existing evacuation
system, not an extra population ledger.

## Endings

The actual timeline outcome remains the primary criterion. Population,
entropy or residual critical-incursion defeats receive distinct epilogues.
Victory has three variants: Iron Mandate if solidarity is negative,
Concord if at least three missions completed and solidarity >= 2
(or the Academy with >= 3 completed), otherwise Continuity. The endings
are a narrative classification, not an alternative way to win. Pending
missions/crises close when the simulation terminates and the ending is
recorded once. The physical, military and story histories are replayable.

## Order and determinism

The scenario modifies only the generated initial graph before civic/research/
timeline/warfare construction. At each tick the director resolves expired
crises and opens eligible crisis windows after timeline pre-tick sync but
before phase drift. Crisis pressure bias joins the existing physical formula.
After physics, warfare synchronisation and timeline objectives, the director
evaluates chapter progress, lost targets and epilogue. Every successful
intervention also updates mission progress immediately, including while paused.
There are at most four missions and four crises, independent of graph size.
Target selection scans the graph rather than consuming a global random stream.

The save remains event sourced; ruleset 7 persists scenario name and crisis
commands alongside all previous commands. Rulesets 5 and 6 reconstruct as
Sandbox and verify their original state fingerprints before upgrade. Replay
includes completed objectives, choices, solidarity, expiry effects and epilogue
in the full simulation fingerprint. No save changes are made by inspecting history.

## Play

Desktop starts with Fracture and warfare enabled, paused in the campaign view.
At tick zero before any accepted action, press O to cycle scenarios, Y for
difficulty and T to toggle warfare where compatible. R restarts; F cycles
eight views. I focuses the pending crisis target or current targeted objective.
L protects and K exploits the pending crisis; the panel shows costs and impact.
Choose Academy via O and follow its displayed S/M/G/N prompts. Replay remains
read-only; F5/F9 save/load as before.

Headless examples:

```sh
cargo run --bin incursion-cli -- story academy 42 16 story 10 academy.save auto
cargo run --bin incursion-cli -- story fracture 42 16 standard 12 fracture.save observe
cargo run --bin incursion-cli -- order fracture.save crisis 0 protect
cargo run --bin incursion-cli -- resume fracture.save 138 auto
cargo run --bin incursion-cli -- replay fracture.save 12
cargo run --bin incursion-cli -- inspect fracture.save
cargo run --bin incursion-cli -- story cold-war 42 16 standard 150 coldwar.save auto
```

The story CLI enables warfare for Cold War only; the desktop permits it in
Fracture, Exodus and Sandbox too. Existing `record`/`record-war` and the ten
headless modes remain sandbox. Manual orders also support stabilise, mediate
and fund, allowing completion of the Academy directly from a saved campaign.
The auto controller evaluates crisis responses and rewards mission completion
and solidarity modestly, retaining survival as its principal score.
