# File compatibility

Treat input as untrusted. Bound counts, lengths and expanded sizes before
allocation. Keep original bytes and unknown fields. Verify identity before
publishing edits atomically. Browsing never changes records.

## Cars

A `.car` pack starts with little-endian u32 record size and count. Size must be
`0x540` (1,344), count positive, and file length at least `8 + count * 1344`.
Only the declared records are decoded and selectable. Unknown trailing bytes,
including extra complete records, are ignored as in the original loader. The
optional HD extension supplies presentation data only. Declared records
retain all existing validation; truncated packs and count overflow fail. Source
identity uses the full file, including trailing data, without rewriting it.
Names occupy the first 16 bytes of each record, using NUL-terminated CP1252.
Select by an unambiguous name or record index. Offsets below are record-relative;
parameters/vectors use little-endian float32. Only active mesh entries are read.

| Offset | Storage | Meaning |
| --- | --- | --- |
| `0x010` | 3 floats | Body/collision dimensions |
| `0x01c` | 4 floats | Wheel radii: RF, LF, RR, LR |
| `0x02c` | 14 floats | Surface grip |
| `0x064` | 14 floats | Surface slowdown |
| `0x09c` | 8 floats | Air resistance, downforce, power, top speed, sliding, mass, balance, AI value |
| `0x0bc` | byte | Body vertex count, at most 30 |
| `0x0bd` | byte | Shadow/contact point count: visual limit 15, physics limit 10 |
| `0x0be` | byte | Body index count, multiple of 3, at most 120 |
| `0x0bf` | byte | Shadow index count, multiple of 3, at most 30 |
| `0x0c0` | byte | Head flag: 0 visible, 1 hidden |
| `0x0c1` | 120 bytes | Body triangle indices |
| `0x139` | 40 bytes | Color index per body triangle |
| `0x161` | 30 bytes | Shadow triangle indices |
| `0x17f` | byte | Reserved |
| `0x180` | 30 XYZ vectors | Body positions |
| `0x2e8` | 30 XYZ vectors | Authored vertex normals |
| `0x450` | 15 XYZ vectors | Shadow/contact positions |
| `0x504` | 4 XYZ vectors | Wheel centers: RF, LF, RR, LR |
| `0x534` | XYZ vector | Head center |

### Embedded HD car models (version 1)

The extension follows the declared records. It changes appearance only.
Collision, contact points and handling always come from the SD record.
Retain arbitrary trailing bytes, including when removing the last HD model.
The GLB budget is 128 body triangles. Validate manifest ranges and hashes.

| Extension offset | Storage | Meaning |
| --- | --- | --- |
| 0 | 8 bytes | `RRHDGLB` followed by NUL |
| 8 | u32 LE | Version: 1 |
| 12 | u32 LE | UTF-8 JSON manifest length |
| 16 | u64 LE | Binary payload length |
| 24 | JSON bytes | Manifest, without padding |
| 24 + JSON length | Binary bytes | Embedded GLBs addressed by manifest ranges |

## Track files

### GR1

RR reads headerless GR1 tracks and versions 1.02/1.03/1.05/1.0A/1.10/1.20.
World sizes are 1..255 and authored land IDs are 0..15. Version labels here reflect
the hexadecimal header fields below. Decoded headerless tracks report version 0.
All integers are little-endian. Reads are
bounded by the declared main-data end; files over 32 MiB fail before allocation.
Admission does not certify every original-engine trajectory.

| Offset/block | Encoding | Meaning |
| --- | --- | --- |
| 0, 2 | u16, two bytes | Version `0x0102`, `0x0103`, `0x0105`, `0x010A`, `0x0110` or `0x0120`, then ASCII `GR` |
| 4 | u32 | Absolute end of main data |
| 8 | u8 | World square side length |
| 9 | u8 | Water level, multiplied by 0.05 |
| 10, 12 | i16 each | View angle and rotation in degrees |
| 14, 15 (1.05/1.0A/1.10/1.20) | u8 each | Zoom in hundredths and finish-line flag |
| 14 (1.02/1.03), 16 (1.05/1.0A/1.10/1.20) | u16 count in 1.02, u32 otherwise; u16 words | Land RLE: upper 12 bits run length, lower 4 bits land ID |
| After land | u16 count, bytes | Exactly 4,096 height samples |
| Objects | u16 count, 8 bytes each | u8 kind, u8 auxiliary, u16 X, Z, heading |
| Pits | u8 count, 6 bytes each | Three u16 values per record |
| Checkpoints | u8 count, 8 bytes each | Four u16 coordinates per gate |
| Limiters (1.20 only) | u8 count, 8 bytes each | Four u16 coordinates per strip |
| AI line | u16 count, 4 bytes each | Two u16 coordinates |
| Pit AI line | u8 count, 4 bytes each | Two u16 coordinates |
| Metadata | 538 bytes | Two opaque bytes, 30-byte author, 500-byte description, two opaque bytes, u32 cached lap length in meters |
| Main end onward | Trailer | Seven u16 times, seven 13-byte names, then opaque car/replay data |

The first six object records are grid positions, even when the kind is 1.
Handle them before scenery. A human-only unfinished course can omit the AI
line. Saving an authored GR1 track writes version 1.20.

### Authored camera

For header angle A and rotation R in radians, the original-world basis is:

```text
right   = (cos R,          0,      sin R)
down    = (sin R * sin A, -cos A, -cos R * sin A)
forward = (-sin R * cos A,-sin A,  cos R * cos A)
```

The GR1 camera fits terrain corners raised by two world units, with an 11/12
vertical margin, authored zoom and aspect correction below zoom 1. Horizontal
field of view is `2 * atan(0.5)`, about 53.13 degrees. Zero zoom is floored to
0.01. Track fitting uses the full window dimensions and updates on resize. The
bottom HUD overlays this view; showing or hiding it does not change camera
framing or projection. Dynamic zoom belongs to the follow camera and uses a
bounded visual copy of the authored AI line to anticipate track bends,
independently of car speed.


### GR2 revision 8

All multibyte numeric fields are little-endian. Offsets are decimal.

| Offset | Encoding | Meaning |
| --- | --- | --- |
| 0 | 6 bytes | ASCII `GR2TRK` |
| 6 | u8 | Revision, must be 8 |
| 7 | u64 | Section-length-table byte count, 80 |
| 15 | 10 × u64 | Lengths of the ten sections, in order |
| 95 | Section payloads | Consecutive blocks; lengths sum exactly to EOF |

| Section | Encoding | Contents |
| --- | --- | --- |
| 0 | Header, strings, opaque tail | Properties and metadata |
| 1 | u32 count; 12 bytes/entry | Grid: float32 X, Z, heading degrees |
| 2 | u32 count; 14 bytes/entry | Objects: u8 type, float32 X, Z, heading, u8 variant |
| 3 | u32 count; 16 bytes/entry | Gates: float32 center X, center Z, angle, width |
| 4 | u32 count; variable entries | Limiter polygons; u8 vertex count and float32 X/Z pairs |
| 5 | u32 count; 20 bytes/entry | Racing line: float32 X, Z, heading, left offset, right offset |
| 6 | u32 count; 20 bytes/entry | Pit line, same layout |
| 7 | LZMA-Alone stream | 2048 × 2048 surface-ID bytes (4,194,304 bytes) |
| 8 | LZMA-Alone stream | 256 × 256 float32 heights (262,144 bytes) |
| 9 | LZMA-Alone stream | Embedded JPEG preview |

## RR track defaults extension

Inside section 0, after its original 14-byte properties tail, RR may append:

| Offset | Encoding | Meaning |
| --- | --- | --- |
| 0 | 8 ASCII bytes | `RRTRKEXT` |
| 8 | u32 LE | Version 1 |
| 12 | u32 LE | Exact JSON byte length, at most 4096 |
| 16 | UTF-8 JSON | Defaults object |

Optional fields are `default_time_of_day` as integer minutes 0–1439,
`default_weather` as clear/partly_cloudy/overcast/foggy, `rain_probability` as
none/low/medium/high, and Boolean `use_gr1_objects`. Rain presets mean
0/10/30/60% per Random target, including its starting draw. Missing/null weather
fields are unspecified; object preference defaults false. The writer omits false
object preference and removes an entirely empty extension.

The extension belongs to section 0's declared length, never after the final
section or inside the description. Validate magic, version, exact length and
all fields; malformed/unknown extensions fail. No-op authoring retains bytes.

Time and weather defaults do not change course identity. The effective
GR1 object mode does, because it changes contacts. Other editors can drop
the extension.

## Palettes

RIFF PAL uses version `0x300` and 256 RGB entries with a spare byte each.
Keep the [editable palette and its index roles](../assets/palettes/RR/README.md)
in sync with the binary.
