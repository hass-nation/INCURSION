# Production candidate (1.2 alpha)

## Download and launch

The [Desktop packages workflow](https://github.com/hass-nation/INCURSION/actions/workflows/package.yml)
builds optimized x86-64 Windows and Linux packages on pull requests and main.
Open a successful run and download the matching artifact. Inside it is the
platform archive and SHA-256 checksum file. Extract the archive, preserving
permissions on Linux, and launch `incursion.exe` or `./incursion`.
The accompanying `incursion-cli` executable runs without a GPU.

For Linux, a 64-bit desktop with X11-compatible display, supported GPU/driver
and ALSA runtime is required for the packaged client. Packages are built on
Ubuntu 22.04; older Linux distributions are not supported or verified.
Windows requires a 64-bit Windows desktop and a supported GPU/driver.
Packages are not signed installers, and unsigned binary warnings may appear.
No assets need to be downloaded: visual textures and audio samples are
generated in-process. Build from source with:

```sh
cargo build --release --locked --features client-audio --bins
```

Use `--features client` rather than `client-audio` for a graphics-only build.
A matching version tag (for example `v0.9.0`) triggers the same package workflow,
then creates a GitHub Release with archives and checksums (prerelease for prerelease tags) after both targets
succeed. Ordinary branches only produce workflow artifacts; they do not make
a public release.

## Save management

The client now uses three manual slots and a dedicated automatic slot. Select
the slot in the pause menu. F5 saves the live campaign to the selected manual
slot; F9 loads the selected slot. The menu shows primary health and whether
a previous generation is available. **Load previous** explicitly loads
the backup into memory without replacing the primary. A later explicit save
may replace the primary. The auto slot is loadable but reserved for automatic
writes. Enable Autosave in the menu to checkpoint every 10-tick interval and
at terminal state. It is off by default. Replay never writes a snapshot.
Saving an identical campaign is a no-op and preserves its previous generation.

The store sets its root to `INCURSION_DATA_DIR` if specified; otherwise
`%LOCALAPPDATA%/INCURSION` on Windows, `$XDG_DATA_HOME/incursion` or
`~/.local/share/incursion` on Linux, and
`~/Library/Application Support/INCURSION` on macOS. If none is available,
it uses `incursion-data` in the working directory.
One writer per data directory is supported. Previous generations are
validated before rotation, backup failure aborts a primary write, and a corrupt
primary does not overwrite the previous generation. Each file uses the existing
temporary-file / fsync / rename mechanism. This is not a transactional
multi-file database, cloud sync or protection from disk failure.

Legacy `incursion.quicksave` files are not automatically moved. Import a
validated legacy or CLI save into a slot, or export/recover to a separate file:

```sh
incursion-cli slots list
incursion-cli slots import 1 incursion.quicksave
incursion-cli slots export 1 exported.save
incursion-cli slots recover 1 recovered.save
incursion-cli stats recovered.save
```

Save format remains unchanged. Classic campaigns use ruleset 7; Alpha uses ruleset 8; Chronicles uses ruleset 9; Infrastructure uses ruleset 10; Exploration uses ruleset 11. The campaign summary
includes population survival, entropy, mission progress, battles, decisions,
and campaign-local accomplishments derived from current state (not a global
achievement service).

## Settings and performance

Pause-menu switches change pacing (0.5×, 1×, 2×), reduced motion (static hazard
rings and no fleet interpolation), and opt-in autosave, alongside existing
sound control. Settings apply to the current application session, not across
restarts. Simulation remains integer-tick deterministic; changing visual speed
does not alter the rules. The telemetry and fleet entity synchronizers now
skip redundant work using explicit revision/tick/selection/input keys;
animation/layout still run each frame. The canvas remains fixed at 1280×800;
reduced-motion support is not a full accessibility certification.

## Repeatable audit

```sh
cargo run --release --locked --bin incursion-cli -- audit 0 3000 16 4 audit.csv
cargo run --release --locked --bin incursion-cli -- audit 0 3000 16 1 audit-serial.csv
```

The audit executes two policies per seed (observe and deterministic triage,
at most one accepted action each tick). Scenario and difficulty cycle through
all 15 strata; optional warfare alternates every 15 seeds, except Academy
and Cold War where the scenario enforces its mode. Every tick checks the
population ledger, energy bounds, IDs, stability and pressure limits.
Every ending is encoded and decoded and compared to the original entire
campaign. Parallel workers return rows in deterministic seed order.
The CSV includes final status, survival, entropy, mission count, military
activity, commands and state fingerprint. The CLI prints aggregate metrics
and elapsed wall time separately; timings are not part of CSV.

Triage tries tutorial actions, protects pending crises, separates the highest
pressure convergence link, stabilises the weakest world below 650, then
purges entropy above its threshold. It uses existing command validation.
It is neither the forecast controller nor an optimal human strategy. See
[measured balance report](balance-v09.md) for results and remaining issues.
