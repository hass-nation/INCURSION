# Alpha calibration: held-out seed comparison

The initial 300-seed development sample (0–299) was used to choose Alpha's
parameters. After freezing them, both profiles were audited on a distinct
seed range 100000–102999, 16 starting realities, five scenarios and three
difficulties (200 seeds per stratum). The same seed/scenario/difficulty/
warfare combination was compared with observe and one-action-per-tick
triage. Each campaign had its ledger checked after every tick and was
encoded and reconstructed at the end.

| Difficulty | Classic observe wins | Alpha observe wins | Classic triage wins | Alpha triage wins |
|---|---:|---:|---:|---:|
| Story (1000 per policy) | 116 | 776 | 606 | 991 |
| Standard (1000 per policy) | 2 | 84 | 129 | 886 |
| Expert (1000 per policy) | 0 | 0 | 7 | 417 |
| Overall (3000 per policy) | 118 | 860 | 742 | 2294 |

Mean population survival across all difficulties: Classic observe 57.05%,
Classic triage 64.60%, Alpha observe 68.18%, Alpha triage 88.17%.
Active triage won 76.47% of Alpha's 3,000 campaigns versus 24.73% in Classic.

A larger-map audit repeated 300 seeds from the held-out range at 64 worlds
(100 per difficulty/policy). Alpha triage won 100 Story, 70 Standard and
8 Expert campaigns; observe won 76 Story and zero Standard/Expert.
Thus scaling helps, but large Expert maps remain harsh, and passive Story
can often survive. These outcomes are not player win rates.

Reproduce (the CSV keeps the historical schema; choose distinct output
filenames per profile):

```sh
cargo run --release --locked --bin incursion-cli -- audit 100000 3000 16 4 alpha.csv alpha
cargo run --release --locked --bin incursion-cli -- audit 100000 3000 16 4 classic.csv classic
cargo run --release --locked --bin incursion-cli -- audit 100000 300 64 4 alpha64.csv alpha
cargo run --release --locked --bin incursion-cli -- audit 100000 3000 16 1 alpha-serial.csv alpha
```

12,600 distinct profile/policy/map-size trials completed. The 6,000-row
16-world Alpha CSV from four workers and one worker was byte-identical
(SHA-256 `1e81c92e95a13c8172b46b699c4f594d07a5f6c6367acdc73fde238b7943f137`).
The repeated serial run is not counted as a new trial. Ruleset 8 preserves
Classic campaigns and can be adjusted only through a new ruleset version.
