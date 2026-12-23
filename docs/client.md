# Desktop command deck (1.3 alpha)

The optional Bevy 0.15 client is a presentation of the same deterministic
campaign that the CLI runs. It does not introduce new simulation rules,
randomness, save formats or externally sourced fictional content.

## Play

```sh
cargo run --release --features client --bin incursion
# Optional device playback (Linux: install libasound2-dev):
cargo run --release --features client-audio --bin incursion
```

Choose a scenario, difficulty, seed and starting count (8–48, in steps of
eight). Academy requires warfare off and Cold War requires warfare on.
Launch creates a fresh paused campaign; resume retains the current campaign
without applying menu draft settings. Load uses the selected managed slot; errors are displayed rather than replacing state. Load previous explicitly loads the validated backup. See [production guide](production.md) for save locations and importing legacy quicksaves.
Opening the menu pauses simulation. Enter launches the draft and Escape
resumes an existing session. F10 opens the menu from gameplay.

The map covers the left side of the command deck. Click a world or link,
right-drag the viewport and scroll to zoom around the cursor. The plus/minus
buttons zoom about the map center; Fit map restores the starting view.
The selection caption, pressure, active objective or crisis, command feedback
and four global indicators provide context. The nine telemetry tabs change
the contextual command buttons without changing simulation state. Replay is
read-only: intervention buttons are disabled while viewing a snapshot.
The same keyboard shortcuts remain supported; Escape exits replay.

## Architecture

- `presentation.rs` is entirely independent of Bevy. Projection, cursor-anchored
  navigation, bounded zoom/pan and clipped line segments use logical screen
  coordinates. Picking uses the same projection as rendering and prioritizes
  visible nodes over intersecting links, then deterministic IDs for ties.
- `client/deck.rs` handles menu draft configuration and hit regions, forwards
  gameplay commands through virtual keys to the existing validated campaign
  dispatcher, and displays state derived from the active live or replay view.
- `client/effects.rs` builds a seeded star/nebula texture, shaded planets and
  transparent hazard rings at runtime. It lays out entities after the map is
  synchronized, clips edges, hides offscreen markers, pulses critical links,
  interpolates fleet markers between ticks and shows transient live crisis /
  collapse alerts. No effect advances campaign time or writes the journal.
- `soundscape.rs` generates original mono PCM WAV samples from mathematical
  waveforms, including a periodic 16-second ambient loop and command, crisis,
  loss and conclusion cues. `client/audio.rs` installs optional Bevy playback,
  suppresses live cues in menus/replay, limits concurrent cues and supports
  mute. Audio-free builds do not require sound system libraries.

The update order is pointer dispatch, command dispatch, authoritative tick,
map/fleet synchronization, telemetry redraw, animation state, layout, and
deck refresh. Optional audio follows deck refresh. The view resets its
transient animation history on campaign replacement or replay navigation.

## Scope and verification

The interface uses a fixed 1280 × 800 logical canvas, mouse and keyboard, and
procedurally generated 2D art. It has no mobile, accessibility-navigation,
resizable-window, or 3D mode. Opening the menu pauses; optional automatic checkpoints run at tick intervals, not on menu entry.
Classic ruleset 7 and Alpha ruleset 8 remain supported; Chronicles ruleset 9 also remains supported; Infrastructure ruleset 10 remains supported; new desktop campaigns default to Exploration ruleset 11. The [Explore tab](exploration.md) shows uncharted signals and expedition state. The [Build tab](infrastructure.md) uses the same validated journal commands and displays construction, facilities and supply corridors. The [Archive and incident controls](chronicles.md) expose cultural history and capstones, and preserve replay isolation. The [alpha guide](alpha.md) explains onboarding and command advice. Audio playback and actual GPU
rendering require suitable devices; the headless ECS tests exercise input
and state changes without claiming a rendered or audible playtest.
