# Game content

Only the RR folders under cars, tracks, palettes and sounds are default
collections in distributions. Keep personal additions outside these folders.
See [credits and permissions](../CREDITS.md).

Regenerate the original packs from their editable sources. Omit `--check` to
write the outputs. Explicit generation keeps normal builds independent of
Node and Python.

```sh
node assets/car-sources/build-default-pack.mjs --check
node assets/sound-sources/build-sound-pack.mjs --check
node assets/sound-sources/build-ambience.mjs --check
uv run assets/sound-sources/build-weather.py --check
```

Keep the palette source beside its PAL. The [terrain tools](terrain-tools/README.md)
have their own licenses and separate platform releases.

## GR1 terrain

When adding GR1 tracks to `tracks/RR`, prepare their portable terrain from the
repository root on Windows with Vulkan.

```sh
cargo xtask run --no-default-features --bin native-terrain -- prepare-materials \
  --track-dir assets/tracks/RR --cache-dir assets/terrain --work-dir output/terrain \
  --runner assets/terrain-tools/windows/llvm21/realesrgan-ncnn-vulkan.exe \
  --models assets/terrain-tools/models
```

Include the resulting `assets/terrain/*.rrmat` files with the tracks. Layouts
with the same ground map share one file. Keep personal caches outside this
directory because it ships with the game.
