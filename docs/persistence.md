# Campaign command and persistence (0.5–1.2 alpha)

## Authoritative state and replay

`Campaign` owns a seeded dynamic-timeline `Simulation` and an ordered journal of
accepted interventions. Actions are validated by the existing simulation before
being appended. Rejected actions do not change the journal or consume resources.
The journal is independent of the 256-event telemetry ring. Tick advancement
runs the same deterministic systems as before; replay does not re-run the
automated player's policy, only its recorded decisions.

Historical snapshots reconstruct from tick zero, applying commands in recorded
order at their original tick before advancing again. A snapshot at tick T includes
all commands accepted at T. The desktop replay is read-only, pauses the campaign,
and Escape returns to the original live state. Save always writes the live state,
even while inspecting a historical snapshot.

## Save format

UTF-8, LF-terminated text, format version 1, ruleset 7 (Classic), 8 (Alpha), 9 (Chronicles), or 10 (Infrastructure). Fixed header and fields:
seed, original universe count, difficulty name, warfare on/off, scenario name, final tick, number of decisions,
then one `tick command arguments` row per decision. The final two rows are
`state` and `checksum`, each a 16-digit hexadecimal FNV-1a value. The state
fingerprint covers the entire reconstructed simulation's Rust Debug representation;
the checksum covers all prior bytes including the state line's terminating LF.
Neither is cryptographic or a protection against deliberate forgery.

Replay reconstructs topology, economy, laboratories, missions, scars, lineage,
events and counters from the original seed, rather than deserialising graph
tombstones. A mismatched ruleset, invalid command, impossible final tick,
trailing fields, non-monotonic tick order or mismatched state is rejected.
Limits: 256 KiB, 4096 accepted decisions, 2–256 starting realities, at most 150 ticks.
Loading reads at most the byte limit plus one. Saving writes and synchronises
a uniquely named sibling temporary file before renaming it over the destination;
the containing directory is not fsynced, so this is not a guarantee of recovery
after power failure. Concurrent writers are last-successful-rename wins.
Ruleset changes (including changes to Debug representation or command semantics)
require a version bump. Ruleset 5 and 6 saves verify their original fingerprints and load as Sandbox; ruleset 5 has warfare disabled, ruleset 6 retains its saved warfare flag. Saving upgrades them to ruleset 7. Ruleset 7 saves retain their exact historical fingerprint and remain on Classic; ruleset 8 fingerprints include the immutable Alpha profile and omit the new absent Chronicle state. Ruleset 9 includes the entire Chronicle state and accepts the new incident command, `incident <id> <protect|exploit>`. Ruleset 10 includes installations, queue progress, power and infrastructure ledgers; commands are build/upgrade/repair-installation/cancel-construction with world ID and kind. Real ruleset 8 and 9 save fixtures verify byte-exact compatibility, using version-specific fingerprint projections. The header determines the rules used during reconstruction. Other unsupported rulesets are rejected. No arbitrary custom-graph import exists.

## Classic difficulty

All modes use the same generation and civilisation/research rules. These
parameters affect actual simulation advancement and objective evaluation.

| Rule | Story | Standard | Expert |
|---|---:|---:|---:|
| Minimum original population retained | 50% | 65% | 75% |
| Maximum final entropy | 850 | 700 | 600 |
| Maximum final critical links | 5 | 3 | 2 |
| Energy regeneration per tick | 5 | 3 | 2 |
| Base entropy per tick | 1 | 2 | 3 |
| Crisis interval (ticks) | 30 | 20 | 15 |
| Autonomous branch interval (ticks) | 20 | 15 | 12 |

Every campaign ends by tick 150. Standard retains the 0.4 rules. Difficulty
is immutable after campaign creation; restart before choosing a different level. The Alpha profile has separate budget, damage and network-scaling rules described in [alpha guide](alpha.md).

## Intelligence and genealogy

The intelligence report clones the current simulation and advances it up to
20 ticks (8 in the client/CLI), stopping at terminal states. Reports show
the minimum stability and first predicted collapse tick of each currently
living reality, current highest active incident pressure and critical link
count, additional population loss, and final projected entropy. Priority is
first collapse tick, minimum stability, descending maximum pressure, then
ascending ID. This is an exact conditional projection with *no further player
commands*, not a probability or guarantee. Newly branched worlds contribute
to aggregate losses but are not listed individually in that report.

Genealogy distinguishes birth ancestry (root to selected), immediate children
and merge successors (selected to final surviving or collapsed identity).
The client highlights ancestors or projected collapsing worlds in the
appropriate views. Forecasts are cached by state revision, tick and journal length.

## CLI

```sh
cargo run --bin incursion-cli -- record 42 16 standard 30 campaign.save auto
cargo run --bin incursion-cli -- resume campaign.save 15 auto
cargo run --bin incursion-cli -- replay campaign.save 20
cargo run --bin incursion-cli -- inspect campaign.save 0
```

Record and resume default to observation if no policy is specified; `auto`
uses the existing forecasting controller. Resume replaces the given save
only after successful load and advancement. Replay and inspect never write.
The desktop supports F5/F9 quicksave/restore in the working directory, brackets
to move five ticks backward/forward, Escape to return live, Y to cycle difficulty
at tick zero before any accepted command, and F for nine telemetry views. See [warfare](warfare.md) for additional commands and the military ruleset.

Ruleset 7 also journals `crisis <id> <protect|exploit>` and reconstructs story missions, crises and endings. See [story](story.md).
