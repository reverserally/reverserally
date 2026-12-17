# RR sound pack sources

These scripts synthesize the WAV files of the original RR sound pack in
[`../sounds/RR`](../sounds/RR/README.md), which describes the samples and how
to regenerate them. They write there; the Node scripts take `--out DIR` to
write elsewhere.
Generation is an explicit authoring step, never a Cargo build or runtime
dependency, and game packages do not include the scripts.

| Script | Writes |
| --- | --- |
| `build-sound-pack.mjs` | The five required samples (Node 18 or newer) |
| `build-weather.py` | Rain loops and thunder (`uv run`) |
| `build-ambience.mjs` | Trackside sounds (Node 18 or newer) |

Run each with `--check` from the repository root to compare its output with
the committed samples.
