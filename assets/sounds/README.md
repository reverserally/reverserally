# ReverseRally sound packs

Put the WAV files in a named folder under `assets/sounds`, then select that
folder in Options. Start by copying the included `RR` folder and giving the copy
its own name. On Android, import a ZIP containing the whole sound pack.

## Required WAVs

| File | When it plays |
| --- | --- |
| `engine.wav` | Loops for each car, with pitch following engine speed. |
| `skid.wav` | Loops while tyres skid, with volume following the amount of skid. |
| `damage.wav` | Plays on impacts, with volume following the force of the hit. |
| `ding.wav` | Plays during the start countdown and on entry to the final lap before a car finishes. Also used at a lower pitch for enabled missed-checkpoint feedback and as the low-fuel fallback. |
| `yeah.wav` | Plays when the first car finishes, whether it is driven by a human or AI. |

## Optional WAVs

| File | When it plays |
| --- | --- |
| `fuel.wav` | Plays once when the human driver's low-fuel indicator appears. Refuelling can clear and rearm the warning. Uses the lower-pitched ding if omitted. At a lap crossing it takes priority over the fastest-lap and position calls. |
| `fastest-lap.wav` | Plays when a local human sets a new fastest eligible lap in a circuit race, including the finishing lap. A tie is silent. If this cue plays, it takes priority over the position call for that crossing. A fuel warning at a non-finishing crossing takes priority over it. |
| `p1.wav` to `p24.wav` | Calls the local human's lap-based position at a scored non-finishing lap crossing in a circuit race when it differs from the last position called. For example, `p3.wav` calls third place. Supply as many positions as you like. |
| `final-lap.wav` | Plays as the local human starts their final lap in a circuit race. It takes priority over the fastest-lap and position calls and plays after a fuel warning, and after the final-lap `ding.wav` when this driver leads. |
| `laps-left-2.wav` to `laps-left-10.wav` | Calls the laps the local human has left as they cross the line in a circuit race, by their own lap count. For example, `laps-left-5.wav` plays with five laps to go. Supply as many as you like. Timed races call them once the clock has run out and the last laps are set. Same priority as `final-lap.wav`. |
| `penalty-5.wav` | Plays when the local human misses a checkpoint and the time-penalty rule adds five seconds, as it does for the first three. Replaces that miss's ding. |
| `penalty-15.wav` | Plays for each later missed checkpoint, which adds fifteen seconds. Replaces that miss's ding. |
| `qualifying-over.wav` | Plays when the local human completes their qualifying run. |
| `win.wav` | Plays alongside `yeah.wav` when the local human wins a circuit race. |
| `finish.wav` | Plays when a local human takes the flag in a circuit race. If the driver wins and the pack includes `win.wav`, that cue takes its place. |
| `pit.wav` | Loops while the local human's car receives pit service. |
| `pit-release.wav` | Plays when the local human's car leaves pit service. |

Lap calls (`fastest-lap.wav`, `p1.wav` to `p24.wav`, `final-lap.wav`, the
laps-left calls, `win.wav`, `finish.wav`), penalty and qualifying calls,
missed-checkpoint dings and the fuel warning take turns, each starting after
the one before ends, so they never talk over each other. The final-lap
`ding.wav` plays at once and may overlap them and other final-lap dings.

## Weather WAVs

Rain plays from these optional files and crossfades from one to the other as
it grows heavier, with thunder in a storm. Leave one out and that layer stays
silent. The `RR` pack includes all three; GR1's `Default` pack has none.

| File | When it plays |
| --- | --- |
| `rain-soft.wav` | Loops in light and moderate rain. The game plays it 8 times louder than authored. |
| `rain-heavy.wav` | Loops as rain grows heavy, taking over from `rain-soft.wav`. The game plays it 3.2 times louder than authored. |
| `thunder.wav` | Loops in the heaviest rain, fading in from 70% intensity up to 0.85 of its authored level. Leave silence between rolls; the loop plays continuously. |

Rain volume in Options scales all three. A replacement at the RR loop's RMS
level, listed in its [README](RR/README.md#weather), sits in the mix as the RR
one does. Neither rain nor thunder plays on tracks that show rain as snow.

## Trackside WAVs

A track sounds by itself from these optional files. Each plays only where the
track has something that makes it, and only if the pack has the file: leave
one out and that sound stays silent, or put in your own to replace it. The
`RR` pack includes all of them; GR1's `Default` pack has none.

| File | When it plays |
| --- | --- |
| `crowd-murmur.wav` | Loops at stands and people beside the track while no car passes them. |
| `crowd-cheer.wav` | Loops at the same crowds as cars pass, at the start lights and at the finish. |
| `crowd-gasp.wav` | Plays once from the crowd that saw a hard crash. |
| `crowd-horn.wav` | An air horn in a stand now and then, at varied pitch. |
| `crowd-yeah.wav` | Plays once from the nearest stand as the start lights go out. |
| `birds.wav` | Loops in trees, bushes and hedges in daylight and dry weather. |
| `leaves.wav` | Loops in the same trees, bushes and hedges. |
| `crickets.wav` | Loops in the same trees, bushes and hedges after dark. |
| `cicadas.wav` | Loops in palms and cacti in daylight and dry weather. |
| `water.wav` | Loops at boats, piers and shores. |
| `whoosh.wav` | Loops as air rushing past walls, trees and other cars; the game sets its level and pitch from speed. |

Ambience volume in Options scales the crowds, wildlife and water; Pass-by volume scales
the whoosh. The game places every trackside sound where it comes from, so it
mixes stereo files to mono. It plays each loop's right ear half-way round from
its left, so make loops long enough that the two halves sound different.

## File rules

Use the lowercase filenames above. WAVs can be mono or stereo at 8–192 kHz.
The game places `engine.wav`, `skid.wav`, `damage.wav` and the trackside files
where they come from, so it mixes stereo versions of those to mono. The other
files play as authored. Each required file, `fuel.wav`, each weather file and
each trackside file may be up to 8 MiB. Each other optional file may be up to 1 MiB. Keep
announcements short and edit loops to join cleanly at the loop point. Replays
do not include the pack. Whoever watches a replay hears their own selected
pack.

Custom packs and extra cues are supported in the native game. The browser
game plays the `RR` pack.
