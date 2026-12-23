# v0.9 deterministic balance baseline

Local release-mode run: 3,000 distinct seeds (0–2999), 16 initial realities,
all five scenarios and all three difficulties, 200 paired seeds per stratum.
Two policies on each seed: 6,000 complete campaigns, with full journal
round-trip and per-tick invariants. The four-worker and one-worker CSVs
were byte-identical (SHA-256
`6821acbe40f231f283dec046e9834087bd822357ab1e2cb570159df89405ba67`).
Reproduce using the commands in [production guide](production.md).
The observed timings include simulation, checking and reconstruction:
2.48 s four workers versus 8.16 s one worker in the local environment
(3.29× throughput improvement for this one run; not a cross-device benchmark).

| Difficulty | Seeds/policy | Observe wins | Triage wins | Observe mean survival | Triage mean survival |
|---|---:|---:|---:|---:|---:|
| Story | 1000 | 113 | 604 | 46.83% | 63.44% |
| Standard | 1000 | 0 | 120 | 57.61% | 61.45% |
| Expert | 1000 | 0 | 15 | 66.47% | 67.87% |
| Overall | 3000 | 113 | 739 | 56.97% | 64.25% |

Observe: 2,774 population defeats and 113 entropy defeats.
Triage: 2,167 population defeats and 94 entropy defeats; 38,829 accepted
commands. Expert ends earlier under a higher survival requirement, so its
mean surviving population is not directly comparable as a measure of ease.

A separate stress run on 150 distinct seeds and 64 initial realities
(300 complete campaigns) also passed reconstruction and invariant checks.
Neither policy won any campaign (mean survival 60.62% observe, 60.58%
triage). This indicates that scaling the graph is not yet balanced, and
the simplistic triage policy can be counterproductive at high node counts.

These are selected deterministic policy experiments, not human playtests.
There is no evidence that Standard/Expert are impossible; the heuristic does
not optimise research, fleets or alliances. Do not use these numbers as a
promised player win rate. No ruleset change has been made in v0.9 to preserve
existing saves. A later balance milestone should compare forecasting and
strategic policies on held-out seeds, scale pressure/energy with network size,
and use human playtests to set appropriate difficulty targets before changing
the ruleset and migration format.
