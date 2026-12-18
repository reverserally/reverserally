# Replays and compatibility

## Playback compatibility

Support ordinary replays from [`release::BASELINE`](../crates/engine/src/release.rs)
through the current `view_schema`. Play the recorded motion and outcome directly.
Rendering can evolve. Never resimulate an ordinary replay with new physics,
controller state or AI. Refuse newer or unsupported files untouched.

`recording::stored` owns the launch, manifest and scene snapshots.
`race::stored` owns race observations. Convert to and from live types at the
boundary. For additive fields provide defaults that restore older observations.
For other changes add an upgrade at `recording::view::FORMAT` and follow the
[release version rules](SETUP.md#release-versions). Review the stored shape
descriptors under `tests/fixtures/replay-shape` before updating them. Test both
old reads and new recordings. A shape check alone cannot prove playback.

A recording can contain complete car packs, track data and driver names.
Generate test recordings in disposable directories using approved inputs.
Keep incomplete prefixes recoverable, respect writer locks and preserve
unrelated output when a recording fails.

`--diagnostic-replay --record FILE.rrr` includes full simulation state for
debugging and continuation. Checkpoints, traces and live rewind are tied to
the build. Playback compatibility does not extend to resuming those states.

## Driving inputs

Local controllers apply the stick deadzone before recording or sending input.
Each tick carries four bytes in throttle, brake, left, right order. Zero means
released and one means full input, preserving older recordings. Partial input
uses whole percentages 1 through 99 with the high bit set. Multiplayer press
history keeps the strength of a tap even if the release arrives first.
The separate `player-controls-v1` scenario format stays binary.

## Inspect a race

The AI tools run without a renderer. Use a new directory per run. These examples use the bundled Marshal and Aragon.

```sh
cargo xtask run --no-default-features --bin native-gr2-ai -- --tracks Aragon --laps 1 --ticks 12000 --require-complete --output output/solo
cargo xtask run --no-default-features --bin native-gr2-traffic -- --tracks Aragon --cars 4 --ticks 3000 --inspect-at 500 --output output/traffic
cargo xtask run --no-default-features --bin native-replay-inspect -- --replay run.rrr --stride 25 --output output/trace
```

Use `native-gr2-ai` to check lap completion and excursions for a solo driver. `native-gr2-traffic` adds opponents. Compare the same seed with `--ghost-field` to isolate traffic decisions and contacts. Leave `--timing` off for correctness checks.

`native-replay-inspect` writes recorded observations to `trace.jsonl`. For planner decisions, record with `--diagnostic-replay` on the same build. Pass `--inspect-at 500,600` to examine decisions or `--export-at 500` to save a checkpoint and race state. Resume with `--checkpoint FILE --race FILE --ticks 1000 --output output/continued`. Ordinary replays cannot resume a simulation.
