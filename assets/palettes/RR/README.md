# RR default palette

`ReverseRally.pal` is an original ReverseRally palette, authored for this project.
It retains GR1's index roles so existing tracks, scenery and car details use the
right colour families. Its RGB values were chosen independently, not extracted
from an original palette or produced by tinting one. The muted ground ramps were
derived from earlier RR anchors by lowering saturation and adjusting hue.

Ground colours stay muted so GR1 tracks keep a tone close to the original game:
yellow-green grass, soft brown earth, beige sand and near-neutral road greys.
Paint, water and scenery colours remain saturated enough to read against them.
Red paint (115..119), scenery red (148..150) and scenery blue (180..182) are
deep, with little green or blue crosstalk, so kerbs, soft walls, booths and
stand roofs read like GR1's instead of pink or sky blue.
Each ramp interpolates sRGB bytes linearly between a few anchor entries.

The editable source is `rr-default.gpl`, a GIMP palette with one labelled entry
per index. The PAL is a standard 256-colour RIFF PAL, version `0x300`, with zero
entry flags and no extra chunks or trailing bytes. Keep both files in sync.

The editable source labels GR1's material/scenery index roles. Driver paints
replace indices 0..7 at runtime. Keep those roles when changing RGB values.
Hay bales speckle between straw entries 152..154, darkest first; car faces
painted 152 share that ramp.

The game and editor automatically look for `palettes/RR/ReverseRally.pal` in the
data-local assets and external collection, then fall back to the packaged copy
beside the executable. Explicit palette selections remain explicit and missing
files report errors.

Desktop tester packages include the PAL, editable source and this provenance
note. Android requires an imported palette and ships no game content in the APK.
