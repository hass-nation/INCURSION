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
