# Milestone 1 verification

Verified locally using rustc 1.100.1 and the committed dependency lockfile.

- `cargo test --locked --no-default-features`: 12 integration tests passed, 0 failed.
- `cargo check --locked --features client --bin incursion`: passed.
- `cargo run --locked --bin incursion-cli -- 42 100 observe`: 7 of 16 realities survived, 42,065 million simulated population lost.
- `cargo run --locked --bin incursion-cli -- 42 100 defend`: 12 of 16 realities survived, 11,614 million simulated population lost.
- `git diff --check`: passed.

These figures are fictional in-game state, not real-world data. The forecasting policy is not guaranteed to outperform observation on other seeds. The graphical client was type-checked but not visually tested in this headless environment. GitHub Actions workflow is supplied but its remote result is not yet verified.
