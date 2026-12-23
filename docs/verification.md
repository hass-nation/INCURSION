# Milestone 1 verification

Verified locally using rustc 1.100.1 and the committed dependency lockfile.

- `cargo test --locked --no-default-features`: 12 integration tests passed, 0 failed.
- `cargo check --locked --features client --bin incursion`: passed.
- `cargo run --locked --bin incursion-cli -- 42 100 observe`: 7 of 16 realities survived, 42,065 million simulated population lost.
- `cargo run --locked --bin incursion-cli -- 42 100 defend`: 12 of 16 realities survived, 11,614 million simulated population lost.
- `git diff --check`: passed.

These figures are fictional in-game state, not real-world data. The forecasting policy is not guaranteed to outperform observation on other seeds. The graphical client was type-checked but not visually tested in this headless environment. GitHub Actions workflow is supplied but its remote result is not yet verified.

## Milestone 2 (0.2)

Verified locally on the same Rust toolchain: 20 tests passed (12 original physics tests, 4 civic unit tests and 4 civic integration tests). The Bevy client passed cargo check with the civic UI enabled.

Seed 42, 16 universes, 100 ticks:

| Mode | Final living | Population lost (million) | Local repairs | Joint repairs | Active accords | Migration (million transfers) | Trades (supplies) |
|---|---:|---:|---:|---:|---:|---:|---:|
| civilisations | 10 | 20,119 | 97 | 38 | 6 | 3,645 | 584 |
| council | 14 | 7,648 | 100 | 53 | 19 | 2,863 | 361 |

These fictional simulation outputs are specific to the chosen seed and settings, not universal results. Cumulative migration counts movements, not unique people. The original observe and defend policies remain physics-only. No graphical playtest or remote CI conclusion is claimed.

## Milestone 3 (0.3)

Local verification: 29 tests passed (20 existing, six research unit tests and three research integration tests), formatting check passed, Bevy type-check passed, all six CLI smoke runs completed. The research invariant suite runs 12 seeded 32-world simulations for 180 iterations, checks deterministic paired replay, research prerequisites, resources, population conservation, surveyed/mission counts and one active mission per origin. The original four modes retain their seed-42 results.

Seed 42, 16 realities, 100 ticks:

| Mode | Survivors | Population lost (million) | Discoveries | Relics | Null lattices | Survey successes | Failed / cancelled |
|---|---:|---:|---:|---:|---:|---:|---:|
| frontier | 10 | 19,619 | 81 | 6 | 3 | 17 | 3 / 0 |
| director | 16 | 0 | 98 | 6 | 5 | 23 | 2 / 0 |

This is not a general performance guarantee. Initial balancing made technologies too effective; costs were increased and damping/reductions reduced before verification. The UI has not been visually playtested.

## Milestone 4 (0.4)

Verified locally: 38 tests passed (29 previous plus nine timeline tests); formatting and Bevy compilation checks passed. All eight CLI modes completed. The original six retain exactly their previous seed-42 population outcomes. Dynamic tests exercise 16 seeded campaigns, append-only IDs, adjacency uniqueness, array alignment, population conservation, migration/trade/mission ledgers, atomic commands, branch capacity, merged archives, scars, cancellation and terminal objectives.

Seed 42, 16 original realities, 150-tick deadline:

| Mode | Result | Living | Population lost (million) | Entropy | Branches | Mergers | Crises | Critical links |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| timeline | Defeat (entropy) | 17 | 21,906 | 1,000 | 10 | 0 | 7 | 0 |
| campaign | Victory | 21 | 0 | 52 | 10 | 5 | 7 | 0 |

Both began with 77,395 million simulated people. Survivor counts can exceed 16 because of genuine graph growth; population is split, not created. The victory is one seeded result, not guaranteed for all seeds. The graphical map was type-checked, not visually playtested.

## Milestone 5 (0.5)

Local verification: 45 tests passed (38 prior, two save-format unit tests and
five persistence/intelligence integration tests); Bevy client type-check passed.
The new tests cover same-tick command order, dynamic topology, all encoded
command variants, save replacement, corrupted and re-signed invalid files,
difficulty-dependent simulation, historical lineage and independent forecast
execution. Seed 42 Standard auto-policy smoke test saved at tick 30 (5 decisions),
resumed to tick 45 (6 decisions) and replayed tick 20; the final state had 17
living realities and zero million losses. Inspect exposes genealogy separately.
These are reproducible synthetic simulation results, not a balance claim.
The graphical client was type-checked, not visually playtested.

## Milestone 6 (0.6)

Local verification: 56 tests passed (45 prior plus five warfare unit tests
and six warfare integration tests). Formatting and Bevy client type-check
passed. New coverage includes simultaneous combat, stalemates, route attrition
and cancellation, diplomatic cooldown/recall/betrayal, physical coupling,
18 seeded campaigns with exact paired replay and fleet/population accounting,
branch/merge retirement, a genuine 0.5 save fixture, and non-mutating military
intelligence. The prior merge test also exercises the warfare-enabled mode.

Seed 42, 16 initial realities, Standard, 150 ticks:

| Mode | Campaign outcome | Battles | Captures | Surviving population (million) | Entropy |
|---|---|---:|---:|---:|---:|
| warfare | Defeat (entropy) | 18 | 17 | 51,044 | 1,000 |
| warfront | Victory | 53 | 39 | 69,660 | 272 |

Both started with 77,395 million simulated people. Capture counts are events
and may include repeated changes of ownership. One smoke run recorded a
warfare campaign at tick zero, issued a diplomatic order, resumed to tick 30
with nine accepted decisions, replayed tick 15 and inspected its genealogy.
At tick 30 the save had 18 living realities, five battles, three captures,
and zero population loss. These are deterministic test scenarios, not a
claim that difficulty or military strategies are balanced. The desktop
client was type-checked, not visually playtested.

## Milestone 7 (0.7)

Local verification: 64 tests passed (56 prior plus three story unit tests and
five story integration tests); formatting and Bevy client type-check passed.
The story tests cover tutorial actions and one-time rewards, crisis choices,
deadline and lost-route effects, insufficient energy, three victory epilogues,
genuine version 5/6 save fixtures, read-only forecasts, and 24 seeded story
campaigns with population conservation and precise journal reconstruction.

Seed 42, 16 initial realities:

| Scenario / policy | Difficulty | Final tick | Completed missions | Ending | Population lost (million) |
|---|---|---:|---:|---|---:|
| Academy auto | Story | 10 | 4 | Ongoing | 0 |
| Fracture observe to 12, protect crisis 0, resume auto | Standard | 150 | 3 | Concord | 14,066 |
| Exodus auto | Story | 150 | 4 | Continuity | 0 |
| Cold War auto | Standard | 150 | 3 | Concord | 18,726 |

The Fracture save reconstructed tick 12 including *all* accepted decisions
at that tick (including the first command issued by the resumed auto policy).
Different choices change pressure, energy and longer-lived effects rather than
only changing text. These deterministic examples are not claims of universal
scenario balance. The desktop was type-checked, not visually playtested.

## Milestone 8 (0.8)

Local verification: 69 engine/presentation tests passed (64 previous,
three map geometry tests, two PCM generation tests) and one headless Bevy
client integration test passed. The latter drives the real ECS update chain:
select Academy, set difficulty, launch, focus and complete tutorial commands,
step, enter replay, verify interventions do not modify the live journal,
return live, resume without applying an edited menu draft, select a map world,
zoom and fit. The audio-free and audio-enabled client configurations
type-check, and formatting passes.

The save format and simulation ruleset remain unchanged. CI also checks
the optional audio build and exercises the desktop interaction test. Local
audio type-check used the installed ALSA runtime library through temporary
pkg-config metadata; CI installs the standard development package.
Actual window rendering, text fit on physical displays and audio output
were not playtested because the local environment has no graphical display
or sound device. The audio feature is optional and the layout is fixed-size.

## Milestone 9 (0.9)

Local verification: 73 engine tests (69 prior plus two audit and two managed
save tests) and two headless Bevy interaction tests passed. The additional
client test exercises actual menu controls for speed, motion and autosave,
manual save rotation, automatic slot isolation, replay isolation and explicit
previous-generation recovery. Both desktop feature variants type-check;
local audio uses the installed ALSA runtime library with temporary pkg-config
metadata, while CI installs the normal development package. Formatting passed.

The [balance audit](balance-v09.md) ran 6,000 campaigns across 3,000 distinct
seeds with exact save round-trips, identical serial and parallel CSV output,
and a 300-campaign 64-world stress run. It is diagnostic; the current ruleset
remains version 7 and existing saves are unchanged. Windows and Linux
packaging jobs build the release binaries, run engine tests and execute
the packaged-platform CLI audit. Visual and audio device testing, installer
signing, a persistent settings file and human balance testing are outstanding.

## Playable alpha (1.0.0-alpha.1)

Local verification: 79 engine tests and three headless Bevy client tests
passed, including explicit Academy lesson advice, campaign progression,
unchanged legacy replay, and Alpha save reconstruction. Formatting and
both desktop feature configurations type-check. The audio check uses the
same temporary ALSA metadata described above. The genuine v0.7 save fixture
(seed 42, 24 ticks, seven decisions) round-trips byte-for-byte with its
original fingerprint `511eb5ae552661d7`. The original Classic audit over
seeds 0–2999 also reproduced the v0.9 CSV SHA-256
`6821acbe40f231f283dec046e9834087bd822357ab1e2cb570159df89405ba67`.

The [held-out calibration](balance-alpha.md) ran 12,600 distinct
profile/policy/map-size trials with exact serial/parallel reproduction.
The command advisor is deterministic and non-mutating; the player must
explicitly apply its suggestion. These tests are not human playtesting.
Actual graphical rendering, physical audio, subjective balance and final
platform package verification remain separate release gates.

## Milestone 11: Chronicles

89 local engine tests and four headless desktop tests passed. They exercise the genuine ruleset-8
save fixture (seed 42, tick 24, four accepted commands, fingerprint
`6664b5e2b44e852f`), existing ruleset-7 fixture, atomic choices, exact effect
windows, expiry vs route loss, stable branch ancestry, real lab/trust changes,
capstone cost/completion and distinct rival diplomatic decisions. Thirty-two
seeded campaigns validate population/fleet ledgers and exact replay. The
headless desktop test clicks Archive, selects an incident, protects it and
checks that replay cannot modify the live journal. Both desktop feature
configurations type-check; actual GPU rendering, audio and human balance
testing are still outstanding.

A paired audit used 600 seeds (130000–130599), 16 worlds, both policies and
both Alpha and Chronicles profiles. A further 200 seeds were repeated at
64 worlds with Chronicles (2,800 distinct profile/policy/map-size trials).
Each campaign verifies ledgers and exact save reconstruction. Serial and
four-worker Chronicles 16-world CSVs matched byte-for-byte with SHA-256
`b03c7a6dde05621fadfc0ac455d77dc95ed5fa2c75c722e788767a0a50cb4cfb`.

| Profile and size | Observe wins | Triage wins | Triage mean survival |
|---|---:|---:|---:|
| Alpha / 16 | 164/600 | 457/600 | 88.01% |
| Chronicles / 16 | 163/600 | 448/600 | 87.62% |
| Chronicles / 64 | 54/200 | 124/200 | 86.68% |

Chronicles introduces meaningful tradeoffs, not a claimed improvement in win
rates: triage wins nine fewer on this paired sample. Large Expert remains hard.
Reproduce via `incursion-cli audit 130000 600 16 4 out.csv chronicles`,
repeat with one worker, and with the `alpha` profile. The large-map command
uses 200 seeds and 64 worlds. These are scripted policy trials, not player
statistics.

## Milestone 12: Infrastructure

99 engine tests and five headless desktop tests passed locally in the
milestone checks, including upfront cost and rejection atomicity, FIFO pause
and cancellation, technology-gated upgrades, upkeep brownouts, repair,
damage/destruction, conservative contested-route logistics, branch/retirement
and actual pressure change. The authentic ruleset-9 save fixture (seed 42,
tick 24, two commands, fingerprint `ef5f80b5d1df77c2`) re-encodes exactly.
Forty seeded infrastructure campaigns check the infrastructure queue ledger,
population and military formation ledgers each tick and exact save
reconstruction. The desktop test clicks the Build tab, queues/cancels two
facilities, advances to completion and confirms replay isolation. Both client
feature configurations type-check; local optional audio check uses the
installed ALSA runtime with temporary pkg-config metadata. No display or sound
device playtest was conducted.

The paired audit used seeds 150000–150899 at 16 worlds and both policies under
Chronicles and Infrastructure; 300 of the same seeds were repeated at 64
worlds under Infrastructure (4,200 distinct profile/policy/map-size trials).
Every run checked replay and infrastructure invariants. Serial and four-worker
Infrastructure CSVs matched exactly, SHA-256
`57a12b033c5ce086a5002f7e69ad8a231b3d039ccff4e74a2fa92bd008ad0448`.

| Profile / size | Observe victories | Triage victories | Triage mean survival |
|---|---:|---:|---:|
| Chronicles / 16 | 230/900 | 674/900 | 88.02% |
| Infrastructure / 16 | 230/900 | 657/900 | 87.12% |
| Infrastructure / 64 | 79/300 | 184/300 | 87.73% |

On 16-world Infrastructure triage runs, the policy completed 2,424
installations/upgrades, suffered 206 destruction events and delivered 65,704
supply units; the 64-world sample completed 494, suffered 76 destruction
events and delivered 25,217 units. Counts include repeated construction and
upgrades rather than unique worlds. Observe creates no installations. The
triage comparison lost 17 more campaigns than Chronicles: construction/upkeep
cost and marginal benefits need human playtesting, not a claim of stronger
strategies. The audit's triage policy changes under ruleset 10, so it does not
isolate the causal effect of any individual facility.

Reproduce with `incursion-cli audit 150000 900 16 4 out.csv infrastructure`;
repeat with one worker or the Chronicles profile, and with 300 seeds and 64
worlds. The historical CSV schema remains unchanged; infrastructure
ledger totals are printed separately.
