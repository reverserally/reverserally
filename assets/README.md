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
