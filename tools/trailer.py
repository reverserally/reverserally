"""Scout races, compare camera angles and film replay shots. See docs/REPLAY.md."""
import argparse
import csv
from itertools import accumulate
import json
import math
from pathlib import Path
import random
import subprocess
import sys
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[1]
DIRECTOR = ROOT / "target/debug" / ("native-director.exe" if sys.platform == "win32" else "native-director")
DNXHR_HQ = ("-an", "-c:v", "dnxhd", "-profile:v", "dnxhr_hq", "-pix_fmt", "yuv422p",
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709")


def write(path, data):
    with path.open("x", encoding="utf-8") as file:
        json.dump(data, file, indent=2, ensure_ascii=False)


def director(*args, stdout=None, binary=None):
    # Only the operator can select an executable. A replay or shot index can
    # come from another machine and must never implicitly supply one.
    binary = binary.resolve() if binary else DIRECTOR
    if binary.is_dir():
        binary /= DIRECTOR.name
    return subprocess.run([binary, *args], cwd=ROOT, check=True, stdout=stdout)


def trajectory(path):
    with path.open() as file:
        rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(file)]
    if not rows or any(row["tick"] != i for i, row in enumerate(rows)):
        raise ValueError(f"Missing trajectory samples in {path}")
    return rows


def contact_ticks(path, count, slots, velocities=None, near=None):
    """A verified log is sparse, even empty. Missing evidence is an error."""
    if not path.is_file():
        raise ValueError(f"Missing {path}. Record with --diagnostic for contact filtering.")
    hits = bytearray(count) if velocities is None else [0.0] * count
    previous = 0
    with path.open(encoding="utf-8") as file:
        for line in file:
            row = json.loads(line)
            tick, cars, scenery = row["tick"], row["cars"], row["scenery"]
            if (type(tick) is not int or not previous < tick < count
                    or not isinstance(cars, list) or not isinstance(scenery, list)
                    or not (cars or scenery)
                    or any(not isinstance(pair, list) or len(pair) != 2 for pair in cars)):
                raise ValueError(f"Invalid contact row in {path} at tick {tick}")
            events = cars + [[hit["car"]] for hit in scenery]
            if any(type(i) is not int or not 0 <= i < slots for event in events for i in event):
                raise ValueError(f"Invalid contact slot in {path} at tick {tick}")
            if velocities is None:
                hits[tick] = 1
            else:
                # The verified contact at tick t belongs to the step from t-1 to t.
                # Use the velocity vector so a glancing deflection also registers.
                for event in events:
                    if near is not None and not any(near[i][tick] for i in event):
                        continue
                    for i in event:
                        delta = math.dist(velocities[i][tick - 1], velocities[i][tick])
                        hits[tick] = max(hits[tick], delta)
            previous = tick
    return hits


def means(values, size):
    """One mean per possible start tick, including the final complete window."""
    sums = list(accumulate(values, initial=0))
    for i in range(len(sums) - size):
        yield (sums[i + size] - sums[i]) / size


def turn_degrees(positions, start, end):
    """Compare short entry and exit chords in the horizontal plane."""
    span = min(25, max(1, (end - start) // 5))

    def heading(i):
        x, _, z = positions[i]
        a, _, b = positions[i + span]
        return math.atan2(b - z, a - x) if math.hypot(a - x, b - z) > 1e-6 else None

    entry, departure = heading(start), heading(end - span)
    if entry is None or departure is None:
        return 0.0
    return abs(math.degrees(math.remainder(departure - entry, math.tau)))


class CornerWindows(NamedTuple):
    x: float
    z: float
    near: list
    visits: list
    counts: list


def corner_windows(cars, ticks, corner):
    """Count distinct cars inside the circle at any sample of each window."""
    x, z, radius = corner
    near, visits = [], []
    counts = [0] * max(0, len(cars[0][0]) - ticks)
    for positions, _ in cars:
        near.append(bytearray(math.hypot(a - x, b - z) <= radius for a, _, b in positions))
        inside = bytearray(len(counts))
        last = -1
        for end, present in enumerate(near[-1]):
            if present:
                last = end
            start = end - ticks
            if 0 <= start <= last:
                inside[start] = 1
                counts[start] += 1
        visits.append(inside)
    return CornerWindows(x, z, near, visits, counts)


def racing_windows(cars, slot, ticks, min_speed, max_gap, hits, *,
                   min_turn=None, corner=None, min_cars=1, max_impact=None):
    """Retain the fastest non-overlapping windows for one camera car."""
    positions, speeds = cars[slot]
    size = ticks + 1  # Both boundary poses are needed for fractional camera ticks.
    if len(positions) < size:
        return
    # One rival for the entire shot. Switching nearest cars can hide a big gap.
    best = [(math.inf, None)] * (len(positions) - ticks)
    for other, (rival, _) in enumerate(cars):
        if other != slot:
            for start, gap in enumerate(means(map(math.dist, positions, rival), size)):
                if gap < best[start][0]:
                    best[start] = gap, other
    matches = []
    for start, speed in enumerate(means(speeds, size)):
        gap, rival = best[start]
        if speed < min_speed or (max_gap is not None and gap > max_gap):
            continue
        if corner is not None and (not corner.visits[slot][start] or corner.counts[start] < min_cars):
            continue
        if min_turn is not None and turn_degrees(positions, start, start + ticks) < min_turn:
            continue
        matches.append((-speed, gap, start, rival))
    # Block contacts for every driver, but de-duplicate camera angles per slot.
    if max_impact is not None:
        blocked = bytearray(impact > max_impact for impact in hits)
    else:
        blocked = hits.copy() if hits is not None else bytearray(len(positions))
    for negative_speed, gap, start, rival in sorted(matches):
        end = start + ticks
        if blocked.find(b"\x01", start, end + 1) >= 0:
            continue
        blocked[start:end + 1] = b"\x01" * size
        shot = dict(slot=slot, start=start, end=end, mean_speed=-negative_speed,
                    rival=rival, mean_gap=gap if rival is not None else None)
        if min_turn is not None or corner is not None:
            shot["turn_degrees"] = turn_degrees(positions, start, end)
        if corner is not None:
            shot["corner_cars"] = corner.counts[start]
            shot["apex_tick"] = min(range(start, end + 1), key=lambda i: math.hypot(
                positions[i][0] - corner.x, positions[i][2] - corner.z))
        if max_impact is not None:
            shot["peak_impact"] = max(hits[start:end + 1])
        yield shot


def race_shots(args, field, contacts, *, starting_field=None):
    paths = sorted((p for p in field.glob("*.csv") if p.stem.isdecimal()),
                   key=lambda p: int(p.stem))
    if not paths or any(p.stem != str(i) for i, p in enumerate(paths)):
        raise ValueError(f"Expected contiguous car trajectories from 0.csv in {field}")
    if args.slot is not None and args.slot >= len(paths):
        raise ValueError(f"Unknown car slot {args.slot}")
    cars, velocities = [], []
    for path in paths:
        rows = trajectory(path)
        positions = [(r["x"], r["y"], r["z"]) for r in rows]
        speeds = [math.hypot(r["vx"], r["vz"]) for r in rows]
        if cars and len(positions) != len(cars[0][0]):
            raise ValueError(f"Trajectory lengths differ in {field}")
        if not all(math.isfinite(v) for p in positions for v in p) or not all(
                map(math.isfinite, speeds)):
            raise ValueError(f"Non-finite trajectory in {path}")
        cars.append((positions, speeds))
        if args.max_impact is not None:
            velocities.append([(r["vx"], r["vz"]) for r in rows])
    count = len(cars[0][0])
    hits = None
    if starting_field is not None:
        if len(cars) != starting_field or count <= args.window:
            raise ValueError(f"Incomplete starting field in {field}")
        # search_starts already checked the full field for contacts. Rank only
        # the launch so a faster overlapping window cannot displace it.
        cars = [(p[:args.window + 1], s[:args.window + 1]) for p, s in cars]
    corner = corner_windows(cars, args.window, args.corner) if args.corner else None
    if args.check_contacts and starting_field is None:
        hits = contact_ticks(contacts, count, len(cars), velocities or None,
                            corner.near if corner else None)
    slots = range(len(cars)) if args.slot is None else [args.slot]
    for slot in slots:
        for shot in racing_windows(cars, slot, args.window, args.min_speed, args.max_gap, hits,
                                   min_turn=args.min_turn, corner=corner, min_cars=args.min_cars,
                                   max_impact=args.max_impact):
            yield dict(trajectory=str(paths[slot]),
                       contacts=str(contacts) if args.check_contacts else None, **shot)


def start_grids(roster, seed, attempts):
    """Keep replay car indices stable. Only change the physical grid slots."""
    with roster.open("rb") as file:
        data = file.read(65537)
    if len(data) > 65536:
        raise ValueError("Roster exceeds the game's 64 KiB limit")
    drivers = json.loads(data)
    if (not isinstance(drivers, list) or not 2 <= len(drivers) <= 24
            or any(not isinstance(d, dict) or d.get("controller") != "ai" for d in drivers)):
        raise ValueError("--starts requires a roster of 2 to 24 AI drivers")
    initial = [d.get("grid_slot", i) for i, d in enumerate(drivers)]
    if any(type(s) is not int for s in initial) or sorted(initial) != list(range(len(drivers))):
        raise ValueError("Expected distinct zero-based grid slots")
    for driver in drivers:
        # The director resolves relative pack paths beside the roster file.
        car = driver.get("car")
        if not isinstance(car, str) or not car:
            raise ValueError("Each driver needs a car path")
        if not car.startswith(("${REVERSERALLY_EXTERNAL_ASSETS}/", "${REVERSERALLY_EXTERNAL_ASSETS}\\")):
            driver["car"] = str(roster.parent / car)
    rng = random.Random(seed)
    for i in range(attempts):
        # Keep giving the requested composition a chance with new reactions.
        slots = initial.copy()
        if i % 2:
            rng.shuffle(slots)
            if slots == initial:
                slots[0], slots[1] = slots[1], slots[0]
        yield seed + i, [dict(d, grid_slot=s) for d, s in zip(drivers, slots)]


def has_ai_line(source, binary):
    route = director("has-ai-line", source, stdout=subprocess.PIPE, binary=binary).stdout.strip()
    if route not in (b"true", b"false"):
        raise ValueError(f"Unexpected AI line check result: {route!r}")
    return route == b"true"


def record_track(args, source, roster, folder, seed):
    director("record", source, roster, folder, "--ticks", str(args.ticks),
             "--seed", str(seed),
             *(["--settings", args.settings.resolve()] if args.settings else []),
             *(["--diagnostic"] if args.diagnostic else []),
             binary=args.director)
    return take_replay(folder, args.director)


def take_replay(folder, director_binary):
    # Keep new shot lists usable after a rebuild. A selected director can
    # still work with its original trace, including takes predating playback.rrr.
    playback = folder / "playback.rrr"
    if director_binary is None and playback.is_file():
        return playback
    return folder / "run.rrr"


def search_starts(args, source, folder, roster, attempts):
    for i, (seed, drivers) in enumerate(start_grids(roster, args.seed, args.starts)):
        if args.slot is not None and args.slot >= len(drivers):
            raise ValueError(f"Unknown car slot {args.slot}")
        take = folder.with_name(f"{folder.name}-start-{i:03}")
        grid = take.with_suffix(".json")
        write(grid, drivers)
        grid_slots = [d["grid_slot"] for d in drivers]
        print(f"Start {i + 1}/{args.starts}: seed {seed}, grid {grid_slots}", flush=True)
        replay = record_track(args, source, grid, take, seed)
        field, contacts = take / "field", take / "contacts.jsonl"
        # Diagnostic recording has already verified the full field. Avoid a
        # second process and the trajectory export for starts with a collision.
        first = contact_ticks(contacts, args.ticks + 1, len(drivers)).find(b"\x01")
        launch = dict(source=str(source), replay=str(replay), roster=str(grid), seed=seed,
                      grid_slots=grid_slots, first_contact=first if first >= 0 else None)
        if 0 <= first <= args.window:
            print(f"Rejected: contact at tick {first}", flush=True)
            attempts.append(dict(launch, accepted=False))
            continue
        director("scout", replay, field, "--all", binary=args.director)
        shots = list(race_shots(args, field, contacts, starting_field=len(drivers)))
        attempts.append(dict(launch, accepted=bool(shots)))
        if shots:
            print(f"Clean start through tick {args.window}: {take}", flush=True)
            return [dict(launch, **shot) for shot in shots]
        print("Clean start, but no camera car matched the filters", flush=True)
    return []


def scout_source(args, source, folder, roster, attempts):
    field = folder / "field"
    contacts = folder / "contacts.jsonl"
    if source.is_dir():
        # A take directory explicitly selects archived observations. Never infer
        # a match from files that happen to sit beside an arbitrary .rrr.
        if not (source / "run.rrr").is_file():
            raise ValueError("A take directory needs run.rrr")
        replay = take_replay(source, args.director)
        contacts = source / "contacts.jsonl"
        if (source / "field").is_dir():
            field = source / "field"
        elif (source / "0.csv").is_file():
            field = source
        else:
            folder.mkdir()
    elif source.suffix.lower() == ".rrr":
        replay = source
        folder.mkdir()
    else:
        if not has_ai_line(source, args.director):
            return None
        if args.starts:
            return search_starts(args, source, folder, roster, attempts)
        replay = record_track(args, source, roster, folder, args.seed)
    if not field.exists():
        verify = args.check_contacts and source == replay
        director("scout", replay, field, "--all", *(["--contacts"] if verify else []),
                 binary=args.director)
        if verify:
            contacts = field / "contacts.jsonl"
    shots = race_shots(args, field, contacts)
    return [dict(source=str(source), replay=str(replay), **item) for item in shots]


def scout(args):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    roster = args.roster.resolve() if args.roster else None
    candidates = []
    attempts = []
    failures = []
    skipped = []
    for i, source in enumerate(args.sources):
        source = source.resolve()
        print(f"Scouting {source}", flush=True)
        try:
            shots = scout_source(args, source, out / f"take-{i:03}", roster, attempts)
            if shots is None:
                print(f"Skipping {source}: no usable AI racing line")
                skipped.append(str(source))
            else:
                candidates.extend(shots)
        except (subprocess.CalledProcessError, OSError, ValueError, KeyError, TypeError, csv.Error) as e:
            print(f"{source}: {e}", file=sys.stderr)
            failures.append(str(source))
    candidates.sort(key=lambda c: (-c["mean_speed"],
                                   math.inf if c["rival"] is None else c["mean_gap"]))
    for c in candidates[:10]:
        rival = "" if c["rival"] is None else f', rival {c["rival"]} gap {c["mean_gap"]:.2f}'
        extra = "".join(f" {key} {c[key]:.2f}" if isinstance(c[key], float)
                        else f" {key} {c[key]}" for key in
                        ("turn_degrees", "corner_cars", "apex_tick", "peak_impact") if key in c)
        print(f'{c["source"]} slot {c["slot"]} ticks {c["start"]}-{c["end"]} '
              f'speed {c["mean_speed"]:.2f}{rival}{extra}')
    index = out / "shots.json"
    write(index, candidates)
    if args.starts:
        write(out / "starts.json", attempts)
    if skipped:
        write(out / "skipped.json", skipped)
    if failures:
        write(out / "failed.json", failures)
        print(f"{len(failures)} inputs failed, see {out / 'failed.json'}", file=sys.stderr)
    print(f"{len(candidates)} shots in {index}")
    if failures or not candidates:
        sys.exit(1)


def mix(a, b, t):
    return a + (b - a) * t


def sample(rows, tick):
    if not 0 <= tick <= len(rows) - 1:
        raise ValueError(f"Tick {tick} outside the take. Select a shot with longer handles.")
    i = int(tick)
    a, b = rows[i], rows[min(i + 1, len(rows) - 1)]
    return [mix(a[k], b[k], tick - i) for k in ("x", "y", "z")]


def camera(rows, take, tick, angle, distance, height, fov, lead=0, lift=0.36):
    """A stable trackside axis from the direction of travel, independent of body roll."""
    a = rows[take["start"]]
    b = rows[take["end"]]
    yaw = math.atan2(b["z"] - a["z"], b["x"] - a["x"])
    heading = yaw - math.radians(angle)
    x, y, z = sample(rows, tick)
    target = [x + math.cos(heading) * lead, y + lift, z + math.sin(heading) * lead]
    eye = [target[0] - distance * math.sin(heading), y + height,
           target[2] + distance * math.cos(heading)]
    return dict(tick=tick, eye=eye, target=target, fov=fov)


def render(out, take, width, frames, name, hd, effects=None, *, plan_only=False, binary=None,
           settings=None):
    plan = out / f"{name}.json"
    write(plan, dict(width=width, height=width * 9 // 16, slot=take["slot"],
                     frames=frames, **(effects or {})))
    if not plan_only:
        flags = ["--settings", settings.resolve()] if settings else []
        if hd:
            flags.append("--hd")
        elif hd is False and (settings or (effects or {}).get("settings")):
            # A preset may select HD. Old directors without presets default to SD.
            flags.append("--hd=false")
        director("render", take["replay"], plan, out / name, *flags, binary=binary)


def export_wav(args, take, plan, output):
    flags = ["--settings", args.settings.resolve()] if args.settings else []
    director("wav", take["replay"], plan, output, "--fps", str(args.fps), *flags,
             binary=args.director)


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-v", "error", "-n", *args], check=True)


def sheet_options(stills):
    stills.add_argument("--angles", type=float, nargs="+", default=[-30, 0, 30])
    stills.add_argument("--height", type=float, default=0.7)
    stills.add_argument("--distance", type=float, default=10)
    stills.add_argument("--fov", type=float, default=26)


def sheet(args, take, rows, out):
    middle = take.get("apex_tick", (take["start"] + take["end"]) // 2)
    frames = [camera(rows, take, tick, angle, args.distance, args.height, args.fov)
              for angle in args.angles for tick in (take["start"], middle, take["end"])]
    render(out, take, args.width, frames, "views", args.hd, binary=args.director, settings=args.settings)
    ffmpeg("-i", out / "views/%05d.png", "-vf", f"tile=3x{len(args.angles)}:padding=2",
           "-frames:v", "1", "-update", "1", out / "sheet.png")


def camera_keys(keys, fps, first, end):
    """Ease poses between frame-aligned keys, holding the first and last poses."""
    times = [round(key["time"] * fps) for key in keys]
    if not keys or any(a >= b for a, b in zip(times, times[1:])):
        raise ValueError("Expected increasing camera keyframes after rounding to frames")
    i = 0
    for frame in range(first, end):
        while i + 1 < len(keys) and times[i + 1] < frame:
            i += 1
        j = min(i + 1, len(keys) - 1)
        u = max(0, (frame - times[i]) / (times[j] - times[i])) if i != j else 0
        yield keys[i], keys[j], u * u * (3 - 2 * u)


def shot_settings(recipe):
    """Keep the game's two presentation groups separate from the legacy camera switches."""
    settings = recipe.get("settings", {})
    if (not isinstance(settings, dict) or set(settings) - {"graphics", "effects"}
            or any(not isinstance(group, dict) for group in settings.values())):
        raise ValueError("Shot settings must contain only graphics and effects objects")
    return {"settings": settings} if settings else {}


def camera_frames(take, rows, recipe, fps):
    """Keyframe the camera in seconds from a scouted apex. Replay time is always 1x."""
    apex = take.get("apex_tick")
    if type(apex) is not int or not 0 <= apex < len(rows):
        raise ValueError("Expected an apex_tick from scout --window ... --corner X Z RADIUS")
    keys = {"range", "camera", "effects", "settings"}
    follow = isinstance(recipe, dict) and recipe.get("camera") == "follow"
    keys.update({"follow_span", "follow_tilt"} if follow else {"locked_pitch"})
    if not isinstance(recipe, dict) or set(recipe) - keys:
        raise ValueError("Use locked_pitch with keyframes or follow_span and follow_tilt with camera=follow")
    effects = recipe.get("effects", {})
    allowed = {"night", "ground_mist", "water_reflections", "wet", "dof", "tilt_shift", "outside_world"}
    if (not isinstance(effects, dict) or set(effects) - allowed
            or any(type(v) is not bool for v in effects.values())):
        raise ValueError("Expected boolean camera effects")

    def finite(value):
        return type(value) in (float, int) and math.isfinite(value)

    span = recipe.get("range")
    if not isinstance(span, list) or len(span) != 2 or not all(map(finite, span)):
        raise ValueError("Expected range [start, end] in seconds relative to the apex")
    first, end = (round(t * fps) for t in span)
    if not 1 <= end - first <= 14400:
        raise ValueError("Camera range must cover 1 to 14400 frames")

    frames = []
    for frame in range(first, end):
        tick = apex + frame * 100 / fps
        # Match the director's final-sample hold for fractional ticks.
        missing_handle = not tick.is_integer() and math.ceil(tick) >= len(rows) - 1
        if not 0 <= tick <= len(rows) - 1 or missing_handle:
            raise ValueError(f"Tick {tick} outside the take or missing the interpolation handle")
        frames.append(dict(tick=tick))
    if follow:
        for field, low, high in (("follow_span", 6, 200), ("follow_tilt", 15, 90)):
            if field in recipe and (type(recipe[field]) is not int or not low <= recipe[field] <= high):
                raise ValueError(f"{field} must be an integer from {low} to {high}")
        return frames

    pitch = recipe.get("locked_pitch")
    if not finite(pitch) or abs(pitch) > 90:
        raise ValueError("locked_pitch must be between -90 and 90 degrees")
    pitch = math.radians(pitch)
    keys = recipe.get("camera")
    if not isinstance(keys, list):
        raise ValueError("Expected at least one camera keyframe")
    for key in keys:
        if (not isinstance(key, dict) or set(key) != {"time", "eye", "yaw", "fov"}
                or not isinstance(key["eye"], list) or len(key["eye"]) != 3
                or not all(map(finite, [key["time"], *key["eye"], key["yaw"], key["fov"]]))
                or not 0 < key["fov"] < 180):
            raise ValueError("Each camera key needs time, eye [x,y,z], yaw and 0 < fov < 180")

    for sample_frame, (left, right, u) in zip(frames, camera_keys(keys, fps, first, end)):
        eye = [mix(x, y, u) for x, y in zip(left["eye"], right["eye"])]
        turn = math.remainder(right["yaw"] - left["yaw"], 360)
        yaw = math.radians(left["yaw"] + u * turn)
        # The replay camera uses Y up, zero yaw down -Z and positive yaw to the left.
        forward = (-math.sin(yaw) * math.cos(pitch), math.sin(pitch),
                   -math.cos(yaw) * math.cos(pitch))
        target = [x + 64 * v for x, v in zip(eye, forward)]
        sample_frame.update(eye=eye, target=target, fov=mix(left["fov"], right["fov"], u))
    return frames


def camera_move(args, take, rows, out):
    recipe = json.loads(args.recipe.read_text(encoding="utf-8"))
    frames = camera_frames(take, rows, recipe, args.fps)
    if frames[0]["tick"] < take["start"] or frames[-1]["tick"] > take["end"]:
        print("Warning: camera range extends beyond the filtered scout window", file=sys.stderr)
    write(out / "recipe.json", recipe)
    print(f'{len(frames)} frames at {args.fps} fps, real time, apex tick {take["apex_tick"]}',
          flush=True)
    options = {**recipe.get("effects", {}), **shot_settings(recipe)}
    if recipe["camera"] == "follow":
        options.update({k: recipe[k] for k in ("camera", "follow_span", "follow_tilt") if k in recipe})
    render(out, take, args.width, frames, "camera", args.hd, options,
           plan_only=args.plan_only, binary=args.director, settings=args.settings)
    if args.wav:
        export_wav(args, take, out / "camera.json", out / "camera.wav")
    if not args.plan_only:
        ffmpeg("-framerate", str(args.fps), "-i", out / "camera/%05d.png",
               "-vf", "scale=out_color_matrix=bt709", *DNXHR_HQ, out / "camera.mov")


def film(args, parser, *, video):
    if not 256 <= args.width <= 4096 or args.width % 16:
        parser.error("Use a width from 256 to 4096 divisible by 16")
    if video and args.width % 32:
        parser.error("Video width must be divisible by 32")
    takes = json.loads(args.takes.read_text(encoding="utf-8"))
    if not 0 <= args.index < len(takes):
        raise ValueError(f"Index {args.index} outside list of {len(takes)} takes")
    take = takes[args.index]
    rows = trajectory(Path(take["trajectory"]))
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    write(out / "take.json", take)
    return args.job(args, take, rows, out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    scan = commands.add_parser("scout", help="Record tracks or scan existing replays")
    scan.add_argument("sources", nargs="+", type=Path, help="tracks, .rrr replays or take directories")
    scan.add_argument("--out", type=Path, required=True)
    scan.add_argument("--slot", type=int, help="zero-based camera car (default: all)")
    scan.add_argument("--roster", type=Path, help="driver roster JSON, required for track inputs")
    scan.add_argument("--settings", type=Path, help="game settings JSON for track inputs")
    scan.add_argument("--ticks", type=int,
                      help="recording length (default: 3500, or one tick past the start window)")
    scan.add_argument("--seed", type=int, default=17, help="first world seed for new recordings (default: 17)")
    scan.add_argument("--diagnostic", action="store_true",
                      help="Verify regenerated AI, save an ordinary playback.rrr beside the "
                           "trace and archive the director for new runs")
    race = scan.add_argument_group("racing shots")
    race.add_argument("--window", type=float, required=True, metavar="SECONDS",
                      help="duration of each ranked shot (100 Hz)")
    race.add_argument("--starts", type=int, metavar="N",
                      help="try up to N seeds and grid orders per track for a contact-free "
                           "window from tick zero (requires --roster and --window)")
    race.add_argument("--min-speed", type=float, default=0,
                      help="minimum mean horizontal speed in world units/s")
    race.add_argument("--max-gap", type=float, help="maximum mean distance to one rival in world units")
    race.add_argument("--min-turn", type=float, metavar="DEGREES",
                      help="minimum net change in direction of travel across the shot (0 to 180)")
    race.add_argument("--corner", type=float, nargs=3, metavar=("X", "Z", "RADIUS"),
                      help="require the camera car to pass within RADIUS of X Z in render units")
    race.add_argument("--min-cars", type=int,
                      help="distinct cars visiting --corner within the shot, including the camera car")
    contact = race.add_mutually_exclusive_group()
    contact.add_argument("--no-contacts", action="store_true",
                         help="Exclude car and scenery contacts anywhere in the field (diagnostic runs)")
    contact.add_argument("--max-impact", type=float, metavar="DELTA_V",
                         help="maximum horizontal velocity change in units/s on a contact tick "
                              "inside --corner or across the whole field (diagnostic runs)")
    scan.set_defaults(job=scout)
    stills = commands.add_parser("sheet", help="Compare angles at the start, middle or apex, and end")
    move = commands.add_parser("camera", help="Film a scouted corner at 1x with keyframes or Chase view")
    for sub in (scan, stills, move):
        sub.add_argument("--director", type=Path,
                         help="trusted director executable or archive directory from a diagnostic take")
    for sub, width, job in [(stills, 512, sheet), (move, 1920, camera_move)]:
        sub.add_argument("takes", type=Path, metavar="shots.json")
        sub.add_argument("index", type=int, help="zero-based scout rank")
        sub.add_argument("--out", type=Path, required=True)
        sub.add_argument("--width", type=int, default=width, help="16:9 image width")
        sub.add_argument("--settings", type=Path, help="game graphics and effects preset for rendering")
        sub.set_defaults(job=job)
        models = sub.add_mutually_exclusive_group()
        models.add_argument("--hd", action="store_true", default=None, help="force HD models")
        models.add_argument("--sd", action="store_false", dest="hd", help="force SD models")
    sheet_options(stills)
    move.add_argument("--fps", type=int, choices=[24, 30, 60], default=24)
    move.add_argument("--wav", action="store_true", help="also export stereo replay audio at 48 kHz")
    move.add_argument("--recipe", type=Path, required=True,
                      help="JSON with range and locked-pitch keyframes or camera=follow, "
                           "follow_span (6–200 world units) and follow_tilt (15–90 degrees)")
    move.add_argument("--plan-only", action="store_true", help="write camera.json without rendering")
    args = parser.parse_args()
    if args.job is not scout:
        return film(args, parser, video=args.job is camera_move)

    if (args.ticks is not None and args.ticks <= 0) or (args.slot is not None and args.slot < 0):
        scan.error("Expected positive ticks and a nonnegative slot")
    if not math.isfinite(args.window * 100) or args.window < 0.01:
        scan.error("--window must be at least one tick (0.01 seconds)")
    args.window = round(args.window * 100)
    for value in (args.min_speed, args.max_gap, args.max_impact):
        if value is not None and (not math.isfinite(value) or value < 0):
            scan.error("--min-speed, --max-gap and --max-impact must be finite and nonnegative")
    if args.min_turn is not None and not 0 <= args.min_turn <= 180:
        scan.error("--min-turn must be between 0 and 180 degrees")
    if args.corner and (not all(map(math.isfinite, args.corner)) or args.corner[2] <= 0):
        scan.error("--corner requires finite coordinates and a positive radius")
    if args.min_cars is not None and (not args.corner or args.min_cars < 1):
        scan.error("--min-cars requires --corner and a positive count")
    args.min_cars = args.min_cars or 1
    if not 0 <= args.seed < 2**32:
        scan.error("--seed must be an unsigned 32-bit integer")
    tracks = [not p.is_dir() and p.suffix.lower() != ".rrr" for p in args.sources]
    if any(tracks) and not args.roster:
        scan.error("Track inputs require --roster")
    if args.starts is not None:
        if args.starts < 1:
            scan.error("--starts needs a positive attempt count")
        if not all(tracks):
            scan.error("--starts requires track inputs")
        if args.max_impact is not None:
            scan.error("--starts excludes all contacts and cannot use --max-impact")
        args.no_contacts = True
        if args.seed + args.starts > 2**32:
            scan.error("--starts would exceed the 32-bit seed range")
        if args.ticks is None:
            args.ticks = args.window + 1
        if args.ticks < args.window:
            scan.error("--ticks must cover the entire start window")
    elif args.ticks is None:
        args.ticks = 3500
    args.check_contacts = args.no_contacts or args.max_impact is not None
    args.diagnostic = args.diagnostic or args.check_contacts
    scout(args)


if __name__ == "__main__":
    main()
