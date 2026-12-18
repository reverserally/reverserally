"""Run with python -B -m unittest discover -s tools -p test_trailer.py."""
import argparse
import filecmp
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import trailer

requires_director = unittest.skipUnless(trailer.DIRECTOR.is_file(), "Build native-director first")


class ScoutTests(unittest.TestCase):
    def test_director_selection_is_explicit(self):
        with tempfile.TemporaryDirectory() as tmp:
            take = Path(tmp).resolve()
            archive = take / "director"
            archive.mkdir()
            binary = archive / trailer.DIRECTOR.name
            binary.touch()
            replay = take / "run.rrr"
            with patch.object(subprocess, "run") as run:
                trailer.director("scout", replay, take / "field")
                self.assertEqual(run.call_args.args[0][0], trailer.DIRECTOR)
                for chosen in (archive, binary):
                    trailer.director("scout", replay, take / "field", binary=chosen)
                    self.assertEqual(run.call_args.args[0][0], binary)


class RaceScoutTests(unittest.TestCase):
    def test_best_complete_windows_per_slot_include_the_last_sample(self):
        cars = [([(0, 0, 0)] * 7, [1, 1, 1, 0, 2, 4, 6])]
        shots = list(trailer.racing_windows(cars, 0, 2, 1, None, None))
        self.assertEqual([(s["start"], s["end"], s["mean_speed"]) for s in shots],
                         [(4, 6, 4), (0, 2, 1)])
        self.assertIsNone(shots[0]["rival"])
        self.assertIsNone(shots[0]["mean_gap"])
        self.assertFalse(list(trailer.racing_windows(cars, 0, 2, 0, 10, None)))
        self.assertFalse(list(trailer.racing_windows(cars, 0, 7, 0, None, None)))

    def test_gap_follows_one_rival_across_the_whole_shot(self):
        cars = [([(x, 0, 0) for x in xs], [10, 20, 30]) for xs in
                [[0, 0, 0], [1, 1, 10], [10, 2, 1]]]
        self.assertFalse(list(trailer.racing_windows(cars, 0, 2, 0, 3, None)))
        self.assertFalse(list(trailer.racing_windows(cars, 0, 2, 21, 4, None)))
        shot, = trailer.racing_windows(cars, 0, 2, 20, 4, None)
        self.assertEqual((shot["rival"], shot["mean_gap"]), (1, 4))

    def test_contacts_block_both_boundaries_and_other_drivers(self):
        cars = [([(0, 0, 0)] * 8, [10] * 8)] * 3
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "contacts.jsonl"
            log.write_text('{"tick":2,"cars":[[1,2]],"scenery":[]}\n'
                           '{"tick":6,"cars":[],"scenery":[{"car":1,"impact":false}]}\n')
            hits = trailer.contact_ticks(log, 8, 3)
            for slot in range(3):
                shot, = trailer.racing_windows(cars, slot, 2, 0, None, hits)
                self.assertEqual((shot["start"], shot["end"]), (3, 5))
            log.write_text('{"tick":8,"cars":[[0,2]],"scenery":[]}')
            with self.assertRaisesRegex(ValueError, "contact row"):
                trailer.contact_ticks(log, 8, 3)
            log.write_text('{"tick":1,"cars":[[0,3]],"scenery":[]}')
            with self.assertRaisesRegex(ValueError, "contact slot"):
                trailer.contact_ticks(log, 8, 3)

    def scan(self, out, *args):
        return subprocess.run([sys.executable, "-B", trailer.__file__, "scout", *args,
                               "--out", out], capture_output=True)

    @requires_director
    def test_diagnostic_take_preserves_a_runnable_director(self):
        track = trailer.ROOT / "assets/tracks/RR/kaward.trk"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            roster = root / "grid.json"
            trailer.write(roster, [dict(name="Driver", short_name="DRV", controller="ai", skill=100,
                                        car=str(trailer.ROOT / "assets/cars/RR/ReverseRally.car"), car_index=0,
                                        primary_color=[200, 30, 30], secondary_color=[230, 235, 240])])
            for name, flags in (("normal", []), ("verified", [track, "--no-contacts"])):
                result = self.scan(root / name, track, *flags, "--roster", roster,
                                   "--ticks", "40", "--window", ".2")
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertFalse((root / "normal/take-000/director").exists())
            self.assertTrue((root / "normal/take-000/run.rrr").is_file())
            self.assertFalse((root / "normal/take-000/playback.rrr").exists())
            take = root / "verified/take-000"
            archive = take / "director"
            for folder in (take, root / "verified/take-001"):
                self.assertTrue((folder / "run.rrr").is_file())
                self.assertTrue((folder / "playback.rrr").is_file())
            shots = json.loads((root / "verified/shots.json").read_text(encoding="utf-8"))
            self.assertEqual({Path(shot["replay"]) for shot in shots},
                             {take / "playback.rrr", root / "verified/take-001/playback.rrr"})
            self.assertEqual(trailer.take_replay(take, archive), take / "run.rrr")
            binary = archive / trailer.DIRECTOR.name
            self.assertFalse(binary.samefile(trailer.DIRECTOR))
            self.assertTrue(filecmp.cmp(trailer.DIRECTOR, binary, shallow=False))
            sibling = root / "verified/take-001/director" / trailer.DIRECTOR.name
            with binary.open("rb") as stream:
                digest = hashlib.sha256()
                for block in iter(lambda: stream.read(1024 * 1024), b""):
                    digest.update(block)
            cached = root / "verified/.director/objects" / digest.hexdigest()
            if cached.exists():
                self.assertTrue(binary.samefile(cached))
                self.assertTrue(binary.samefile(sibling))
            else:
                self.assertTrue(filecmp.cmp(trailer.DIRECTOR, sibling, shallow=False))
            tools = Path("assets/terrain-tools")
            for source in (trailer.DIRECTOR.parent / tools).rglob("*"):
                if source.is_file():
                    dest = archive / source.relative_to(trailer.DIRECTOR.parent)
                    self.assertTrue(filecmp.cmp(source, dest, shallow=False))
            engine = Path("assets/sounds/RR/engine.wav")
            if (trailer.DIRECTOR.parent / engine).is_file():
                self.assertFalse((archive / engine).samefile(trailer.DIRECTOR.parent / engine))
                plan = root / "plan.json"
                trailer.write(plan, dict(width=640, height=360, slot=0, camera="follow",
                                         frames=[dict(tick=1), dict(tick=2)]))
                trailer.director("wav", take / "run.rrr", plan, root / "sound.wav",
                                 "--fps", "60", binary=archive)
                trailer.director("wav", take / "playback.rrr", plan, root / "playback.wav",
                                 "--fps", "60")
                self.assertTrue(filecmp.cmp(root / "sound.wav", root / "playback.wav", shallow=False))
            result = self.scan(root / "again", take / "run.rrr", "--window", ".2",
                               "--director", archive, "--no-contacts")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertFalse((root / "again/take-000/field/playback.rrr").exists())
            self.assertTrue(filecmp.cmp(take / "field/0.csv", root / "again/take-000/field/0.csv",
                                        shallow=False))

    def test_skip_missing_line_before_record_and_keep_other_sources(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            empty, valid, replay = root / "empty.trk", root / "valid.track", root / "run.rrr"
            out = root / "out"
            calls = []

            def run(command, path, *args, **kwargs):
                calls.append((command, path))
                if command == "has-ai-line":
                    reply = b"false\n" if path == empty else b"true\n"
                    return subprocess.CompletedProcess([], 0, stdout=reply)

            argv = ["trailer", "scout", str(empty), str(valid), str(replay),
                    "--roster", "grid.json", "--window", "1", "--out", str(out)]
            shot = dict(slot=0, start=0, end=100, mean_speed=1, rival=None)
            with patch.object(sys, "argv", argv), patch.object(trailer, "director", run), \
                    patch.object(trailer, "race_shots", return_value=[shot]):
                trailer.main()
            self.assertEqual(calls, [("has-ai-line", empty), ("has-ai-line", valid),
                                     ("record", valid), ("scout", out / "take-001/run.rrr"),
                                     ("scout", replay)])
            self.assertFalse((out / "take-000").exists())
            self.assertFalse((out / "failed.json").exists())
            self.assertEqual(json.loads((out / "skipped.json").read_text(encoding="utf-8")),
                             [str(empty)])
            shots = json.loads((out / "shots.json").read_text(encoding="utf-8"))
            self.assertEqual([s["source"] for s in shots], [str(valid), str(replay)])

    def test_no_candidates_and_invalid_track_are_distinct_from_skips(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            empty, bad = root / "empty.track", root / "bad.trk"
            for inputs in ([empty], [empty, bad]):
                out = root / str(len(inputs))
                argv = ["trailer", "scout", *map(str, inputs), "--roster", "grid.json",
                        "--window", "1", "--out", str(out)]
                checks = [subprocess.CompletedProcess([], 0, stdout=b"false"),
                          subprocess.CalledProcessError(1, ["has-ai-line"])]
                with patch.object(sys, "argv", argv), patch.object(trailer, "director", side_effect=checks), \
                        self.assertRaises(SystemExit) as result:
                    trailer.main()
                self.assertEqual(result.exception.code, 1)
                self.assertEqual(json.loads((out / "shots.json").read_text()), [])
                self.assertEqual(json.loads((out / "skipped.json").read_text(encoding="utf-8")),
                                 [str(empty)])
                self.assertEqual((out / "failed.json").exists(), bad in inputs)

    def test_turn_uses_shorter_angle_and_rejects_stops_and_straights(self):
        def turn(*xz):
            return trailer.turn_degrees([(x, i * 10, z) for i, (x, z) in enumerate(xz)],
                                        0, len(xz) - 1)
        self.assertEqual(turn((1, 0), (0, 0), (0, 1)), 90)
        self.assertEqual(turn((0, 0), (1, 0), (1, -1)), 90)
        self.assertEqual(turn((0, 0), (0, 0), (0, -1)), 0)
        self.assertAlmostEqual(turn((0, 0), (-1, .01), (-2, 0)), 1.14588, places=4)
        self.assertEqual(turn((0, 0), (1, 0), (2, 0)), 0)

    def test_corner_counts_distinct_visitors_including_boundaries(self):
        cars = [([(x, 0, 0) for x in xs], [10] * 5) for xs in
                [[2, 1, 0, 1, 2], [4, 4, 4, 4, 1], [4, 4, 4, 4, 4]]]
        corner = trailer.corner_windows(cars, 2, (0, 0, 1))
        self.assertEqual(corner.counts, [1, 1, 2])
        def filtered(slot):
            return list(trailer.racing_windows(cars, slot, 2, 0, None, None,
                                               corner=corner, min_cars=2))
        shot, = filtered(0)
        self.assertEqual((shot["start"], shot["end"], shot["apex_tick"]), (2, 4, 2))
        self.assertEqual(filtered(1)[0]["apex_tick"], 4)
        self.assertFalse(filtered(2))

    def test_impact_limits_only_verified_events_and_checks_both_cars(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "contacts.jsonl"
            log.write_text('{"tick":1,"cars":[[0,1]],"scenery":[{"car":2}]}\n'
                           '{"tick":2,"cars":[],"scenery":[{"car":0}]}\n')
            speeds = [[(0, 0), (0, 0), (0, 2)], [(3, 0), (0, 4), (0, 40)],
                      [(0, 0), (20, 0), (20, 0)]]
            near = [[True] * 3, [False] * 3, [False] * 3]
            self.assertEqual(trailer.contact_ticks(log, 3, 3, speeds), [0, 20, 2])
            self.assertEqual(trailer.contact_ticks(log, 3, 3, speeds, near), [0, 5, 2])
            self.assertEqual(trailer.contact_ticks(log, 3, 3, near=near), bytes([0, 1, 1]))

    def test_combined_filters_include_exact_threshold_and_require_evidence(self):
        with tempfile.TemporaryDirectory() as tmp:
            take = Path(tmp)
            (take / "run.rrr").touch()
            for slot in (0, 1):
                (take / f"{slot}.csv").write_text(
                    "tick,x,y,z,vx,vy,vz\n0,0,0,0,3,200,0\n1,1,0,0,3,0,0\n2,1,0,-1,0,0,-4\n")
            args = (take, "--window", ".02", "--corner", "1", "0", ".5", "--min-cars", "2",
                    "--min-turn", "90", "--max-gap", "0", "--min-speed", "3", "--slot", "1")
            self.assertEqual(self.scan(take / "missing", *args, "--max-impact", "5").returncode, 1)
            (take / "contacts.jsonl").write_text('{"tick":2,"cars":[[0,1]],"scenery":[]}')
            result = self.scan(take / "exact", *args, "--max-impact", "5")
            self.assertEqual(result.returncode, 0, result.stderr)
            shot, = json.loads((take / "exact/shots.json").read_text(encoding="utf-8"))
            self.assertEqual([shot[k] for k in ("turn_degrees", "peak_impact", "apex_tick",
                                                "corner_cars")], [90, 0, 1, 2])
            whole = (take, "--window", ".02", "--min-turn", "90", "--max-impact")
            self.assertEqual(self.scan(take / "limit", *whole, "5").returncode, 0)
            self.assertEqual(self.scan(take / "hard", *whole, "4.99").returncode, 1)
            self.assertEqual(self.scan(take / "straight", take, "--window", ".02",
                                       "--min-turn", "91").returncode, 1)

    def test_archived_takes_rank_all_slots_and_keep_partial_results(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            good, missing = root / "good", root / "missing"
            for folder in (good, missing):
                folder.mkdir()
                (folder / "run.rrr").touch()
                for slot in range(2):
                    rows = ["tick,x,y,z,vx,vy,vz"] + [
                        f"{i},0,{slot * 3},4,3,200,{slot * 4}" for i in range(3)]
                    (folder / f"{slot}.csv").write_text("\n".join(rows))
            (good / "contacts.jsonl").touch()
            out = root / "out"
            result = self.scan(out, missing, good, "--window", "0.02", "--max-gap", "3",
                               "--no-contacts")
            self.assertEqual(result.returncode, 1)
            self.assertEqual(json.loads((out / "failed.json").read_text(encoding="utf-8")),
                             [str(missing)])
            shots = json.loads((out / "shots.json").read_text(encoding="utf-8"))
            self.assertEqual([(s["slot"], s["mean_speed"]) for s in shots], [(1, 5), (0, 3)])
            self.assertEqual(shots[0]["contacts"], str(good / "contacts.jsonl"))
            result = self.scan(root / "solo", missing, "--slot", "0", "--window", ".02")
            self.assertEqual(result.returncode, 0, result.stderr)
            shot, = json.loads((root / "solo/shots.json").read_text(encoding="utf-8"))
            self.assertIsNone(shot["contacts"])

    def test_new_races_require_a_roster(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            result = self.scan(out, "track.trk", "--window", "1")
            self.assertEqual(result.returncode, 2)
            self.assertIn(b"--roster", result.stderr)
            self.assertFalse(out.exists())

    def test_invalid_filters_fail_before_recording(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            for args in [("--min-speed", "1"), ("--window", "0.001"),
                         ("--max-impact", "0"), ("--corner", "0", "0", "1"),
                         ("--window", "1", "--min-turn", "181"),
                         ("--window", "1", "--min-turn", "nan"),
                         ("--window", "1", "--corner", "0", "0", "0"),
                         ("--window", "1", "--min-cars", "2"),
                         ("--window", "1", "--max-impact", "-1"),
                         ("--window", "1", "--max-impact", "1", "--no-contacts"),
                         ("--window", "1", "--max-gap", "nan"),
                         ("--window", "1", "--min-speed", "-1")]:
                with self.subTest(args=args):
                    result = self.scan(out, "track.trk", "--roster", "grid.json", *args)
                    self.assertEqual(result.returncode, 2)
                    self.assertFalse(out.exists())

    def test_invalid_start_search_fails_before_recording(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            for args in [("--window", "1"), ("--roster", "grid.json"),
                         ("--roster", "g", "--window", "1", "--max-impact", "0"),
                         ("--roster", "g", "--window", "1", "--ticks", "99"),
                         ("--roster", "g", "--window", "1", "--seed", "-1"),
                         ("--roster", "g", "--window", "1", "--seed", str(2**32 - 1)),
                         ("--roster", "g", "--window", "1", "race.rrr")]:
                with self.subTest(args=args):
                    self.assertEqual(self.scan(out, "track.trk", "--starts", "2", *args).returncode, 2)
                    self.assertFalse(out.exists())


class StartScoutTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.roster = self.root / "grid.json"
        self.drivers = [
            dict(controller="ai", car="packs/original.car", car_index=1, skill=105, grid_slot=2),
            dict(controller="ai", car="${REVERSERALLY_EXTERNAL_ASSETS}/a.car", car_index=4),
            dict(controller="ai", car="packs/original.car", car_index=0, skill=92, grid_slot=0)]
        trailer.write(self.roster, self.drivers)
        self.out = self.root / "output"
        self.recorded = []
        self.scouted = []

    def run_search(self, logs, *extra):
        def fake(command, source, *args, **kwargs):
            if command == "has-ai-line":
                return subprocess.CompletedProcess([], 0, stdout=b"true")
            if command == "record":
                grid, take = args[:2]
                self.assertIn("--diagnostic", args)
                self.assertEqual(args[args.index("--ticks") + 1], "3")
                self.recorded.append(int(args[args.index("--seed") + 1]))
                take.mkdir()
                (take / "run.rrr").touch()
                log = logs[len(self.recorded) - 1]
                if log is not None:
                    (take / "contacts.jsonl").write_text(log)
                return
            self.assertEqual(command, "scout")
            field, flag = args
            self.assertEqual(flag, "--all")
            self.scouted.append(source)
            field.mkdir()
            for slot in range(3):
                # The faster overlapping window at tick 1 must not hide a launch.
                (field / f"{slot}.csv").write_text(
                    "tick,x,y,z,vx,vy,vz\n0,0,0,0,0,0,0\n1,1,0,0,3,0,0\n"
                    "2,2,0,0,6,0,0\n3,3,0,0,60,0,0\n")

        argv = ["trailer", "scout", "track.trk", "--starts", str(len(logs)), "--seed", "0",
                "--roster", str(self.roster), "--out", str(self.out), "--window", ".02",
                "--slot", "0", *extra]
        with patch.object(sys, "argv", argv), patch.object(trailer, "director", fake):
            trailer.main()

    def test_grid_changes_preserve_driver_indices_paths_and_input(self):
        before = self.roster.read_bytes()
        variants = list(trailer.start_grids(self.roster, 0, 4))
        self.assertEqual(variants, list(trailer.start_grids(self.roster, 0, 4)))
        for seed, drivers in variants:
            grid = [d["grid_slot"] for d in drivers]
            self.assertEqual(sorted(grid), [0, 1, 2])
            self.assertEqual(grid == [2, 1, 0], seed % 2 == 0)
            self.assertEqual([d["car_index"] for d in drivers], [1, 4, 0])
            self.assertEqual(drivers[0]["car"], str(self.root / "packs/original.car"))
            self.assertEqual(drivers[1]["car"], self.drivers[1]["car"])
            self.assertEqual(drivers[2]["skill"], 92)
        self.assertEqual(before, self.roster.read_bytes())
        self.drivers[0]["grid_slot"] = 1
        self.roster.write_text(json.dumps(self.drivers))
        with self.assertRaisesRegex(ValueError, "grid slots"):
            next(trailer.start_grids(self.roster, 0, 2))

    def test_contacts_across_field_block_through_endpoint_then_stop_on_success(self):
        self.run_search(['{"tick":2,"cars":[[1,2]],"scenery":[]}',
                         '{"tick":1,"cars":[],"scenery":[{"car":1}]}',
                         '{"tick":3,"cars":[[0,1]],"scenery":[]}', ""])
        self.assertEqual(self.recorded, [0, 1, 2])
        shot, = json.loads((self.out / "shots.json").read_text())
        self.assertEqual(self.scouted, [Path(shot["replay"])])
        self.assertEqual([shot[k] for k in ("seed", "start", "end", "slot", "mean_speed")],
                         [2, 0, 2, 0, 3])
        self.assertTrue(Path(shot["roster"]).is_file())
        attempts = json.loads((self.out / "starts.json").read_text())
        self.assertEqual([s["first_contact"] for s in attempts], [2, 1, 3])
        self.assertEqual([s["accepted"] for s in attempts], [False, False, True])

    def test_exhausted_budget_and_failed_verification_are_different(self):
        with self.assertRaises(SystemExit) as result:
            self.run_search(["", ""], "--min-speed", "4")
        self.assertEqual(result.exception.code, 1)
        self.assertEqual(self.recorded, [0, 1])
        self.assertEqual(json.loads((self.out / "shots.json").read_text()), [])
        self.assertFalse((self.out / "failed.json").exists())

    def test_missing_contact_evidence_aborts_instead_of_trying_another_seed(self):
        with self.assertRaises(SystemExit) as result:
            self.run_search([None, ""])
        self.assertEqual(result.exception.code, 1)
        self.assertEqual(self.recorded, [0])
        self.assertTrue((self.out / "failed.json").is_file())


class CornerCameraTests(unittest.TestCase):
    def setUp(self):
        self.take = dict(apex_tick=300)
        self.rows = [None] * 650
        self.recipe = dict(locked_pitch=-11, range=[-1, 2], camera=[
            dict(time=0, eye=[0, 5, 0], yaw=170, fov=20),
            dict(time=1, eye=[-10, 8, 2], yaw=-170, fov=30)])

    def test_pitch_stays_locked_and_yaw_takes_the_short_arc(self):
        frames = trailer.camera_frames(self.take, self.rows, self.recipe, 24)
        for f in frames:
            x, y, z = [a - b for a, b in zip(f["target"], f["eye"])]
            self.assertAlmostEqual(math.degrees(math.atan2(y, math.hypot(x, z))), -11)
        self.assertEqual(frames[0]["eye"], frames[24]["eye"])
        self.assertEqual(frames[-1]["eye"], frames[48]["eye"])
        self.assertEqual(frames[30]["eye"][0], -1.5625)
        self.assertEqual(frames[36]["eye"], [-5, 6.5, 1])
        self.assertEqual(frames[36]["fov"], 25)
        self.assertAlmostEqual(frames[36]["target"][0], -5)
        self.assertGreater(frames[36]["target"][2], 1)

    def test_reuses_keys_at_different_apex_ticks_without_retiming(self):
        for fps in (24, 30, 60):
            for tick in (200, 400):
                frames = trailer.camera_frames(dict(apex_tick=tick), self.rows, self.recipe, fps)
                self.assertEqual(len(frames), fps * 3)
                self.assertEqual(frames[fps]["tick"], tick)
                for i, f in enumerate(frames):
                    self.assertAlmostEqual(f["tick"], tick - 100 + i * 100 / fps)

    def test_outside_world_can_be_disabled_without_changing_camera_motion(self):
        frames = trailer.camera_frames(self.take, self.rows, self.recipe, 24)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            recipe = out / "input.json"
            trailer.write(recipe, dict(self.recipe, effects={"outside_world": False}))
            args = argparse.Namespace(recipe=recipe, fps=24, width=640, hd=False,
                                      plan_only=True, wav=False, director=None, settings=None)
            trailer.camera_move(args, dict(self.take, slot=0, start=0, end=649), self.rows, out)
            plan = json.loads((out / "camera.json").read_text())
            self.assertIs(plan["outside_world"], False)
            self.assertEqual(plan["frames"], frames)

    def test_follow_uses_the_same_ticks_and_selected_car_without_keyframes(self):
        recipe = dict(camera="follow", follow_span=28, follow_tilt=48, range=[-1, 2],
                      settings={"graphics": {"looks": {"motion_blur": True}}})
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            path = out / "input.json"
            trailer.write(path, recipe)
            args = argparse.Namespace(recipe=path, fps=60, width=640, hd=False,
                                      plan_only=True, wav=True, director=out / "director", settings=None)
            take = dict(self.take, slot=2, start=0, end=649, replay="race.rrr")
            with patch.object(trailer, "director") as director:
                trailer.camera_move(args, take, self.rows, out)
            director.assert_called_once_with("wav", "race.rrr", out / "camera.json",
                                             out / "camera.wav", "--fps", "60", binary=args.director)
            plan = json.loads((out / "camera.json").read_text())
            keys = trailer.camera_frames(self.take, self.rows, self.recipe, args.fps)
            self.assertEqual(plan["frames"], [{"tick": f["tick"]} for f in keys])
            self.assertEqual(plan["slot"], 2)
            for key in ("camera", "follow_span", "follow_tilt", "settings"):
                self.assertEqual(plan[key], recipe[key])

    def test_follow_controls_are_optional_bounded_and_exclusive_to_chase(self):
        recipe = dict(camera="follow", range=[-1, 2])
        for change in ({}, dict(follow_span=6), dict(follow_tilt=15),
                       dict(follow_span=200, follow_tilt=90)):
            frames = trailer.camera_frames(self.take, self.rows, dict(recipe, **change), 24)
            self.assertEqual(frames[24], {"tick": 300})
        for change in (dict(follow_span=5), dict(follow_span=201), dict(follow_span=6.5),
                       dict(follow_tilt=True), dict(follow_tilt=14), dict(follow_tilt=91),
                       dict(locked_pitch=0), dict(range=[-4, 0])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                trailer.camera_frames(self.take, self.rows, dict(recipe, **change), 24)
        with self.assertRaises(ValueError):
            trailer.camera_frames(self.take, self.rows, dict(self.recipe, follow_span=28), 24)

    @requires_director
    def test_director_rejects_bad_follow_plans_before_opening_a_replay(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for i, (fields, message) in enumerate((
                (dict(follow_span=201), "camera.view_height"),
                (dict(follow_tilt=14), "camera.tilt"),
                (dict(camera="track", follow_span=28), "require camera = follow"),
                (dict(camera=None), "eye, target and fov"),
                (dict(frames=[dict(tick=1, fov=40)]), "eye, target and fov"),
            )):
                with self.subTest(fields=fields):
                    plan = root / f"{i}.json"
                    shot = dict(width=640, height=360, slot=0, camera="follow", frames=[dict(tick=1)])
                    trailer.write(plan, {**shot, **fields})
                    result = subprocess.run([trailer.DIRECTOR,
                                             "render", root / "race.rrr", plan, root / "out"],
                                            capture_output=True, text=True)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(message, result.stderr)
                    self.assertFalse((root / "out").exists())

    def test_camera_keeps_preset_model_and_passes_nested_overrides(self):
        settings = {"graphics": {"headlights": False, "looks": {"bloom": False}},
                    "effects": {"smoke": {"amount": 1.5}}}
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp).resolve()
            recipe = out / "input.json"
            trailer.write(recipe, dict(self.recipe, effects={"night": True}, settings=settings))
            args = argparse.Namespace(recipe=recipe, fps=24, width=640, hd=None,
                                      plan_only=False, wav=False, director=None, settings=out / "base.json")
            take = dict(self.take, slot=0, start=0, end=649, replay="race.rrr")
            with patch.object(trailer, "director") as director, patch.object(trailer, "ffmpeg"):
                trailer.camera_move(args, take, self.rows, out)
            plan = json.loads((out / "camera.json").read_text())
            self.assertEqual(plan["settings"], settings)
            self.assertIs(plan["night"], True)
            self.assertEqual(plan["frames"], trailer.camera_frames(self.take, self.rows, self.recipe, 24))
            director.assert_called_once_with("render", "race.rrr", out / "camera.json", out / "camera",
                                             "--settings", args.settings, binary=None)

    def test_recipe_settings_are_presentation_only(self):
        for value in (None, [], {"game": {}}, {"graphics": False}, {"effects": 2}):
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "Shot settings"):
                trailer.shot_settings({"settings": value})

    @requires_director
    def test_director_rejects_bad_settings_before_creating_a_take(self):
        # Use a released player file. The distribution template needs the build's version stamp.
        preset = trailer.ROOT / "tests/fixtures/data-0.6.4/settings/settings.json"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for i, (settings, message) in enumerate((
                ({"game": {"reverse_track": True}}, "unknown field"),
                ({"graphics": {"looks": {"blooom": True}}}, "graphics.looks.blooom"),
                ({"graphics": {"headlights": "false"}}, "Invalid shot graphics"),
                ({"graphics": {"anisotropy": 3}}, "graphics.anisotropy"),
                ({"effects": {"dust": {"amount": 5}}}, "effects.dust.amount"),
            )):
                plan = root / f"{i}.json"
                trailer.write(plan, dict(width=640, height=360, slot=0, frames=[
                    dict(tick=1, eye=[0, 5, 0], target=[0, 0, 2], fov=40)], settings=settings))
                result = subprocess.run([trailer.DIRECTOR,
                                         "render", root / "race.rrr", plan, root / "out",
                                         "--settings", preset],
                                        capture_output=True, text=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(message, result.stderr)
                self.assertFalse((root / "out").exists())

    def test_rejects_bad_keys_missing_apex_and_short_handles(self):
        key = self.recipe["camera"][0]
        for change in (dict(locked_pitch=91), dict(locked_pitch=float("nan")), dict(range=[1, 1]),
                       dict(range=[-4, 1]), dict(range=[0, 5]), dict(effects={"frames": True}),
                       dict(camera=[]), dict(camera=[key, dict(key, time=.001)]),
                       dict(camera=[dict(key, eye=[0, 1])]), dict(camera=[dict(key, fov=0)]),
                       dict(camera=[dict(key, yaw=float("inf"))]), dict(camera=[dict(key, pitch=0)])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                trailer.camera_frames(self.take, self.rows, dict(self.recipe, **change), 24)
        with self.assertRaisesRegex(ValueError, "apex_tick"):
            trailer.camera_frames({}, self.rows, self.recipe, 24)
        with self.assertRaisesRegex(ValueError, "interpolation"):
            trailer.camera_frames(self.take, self.rows[:497], self.recipe, 24)

    def test_camera_plan_from_scout_index(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            csv = folder / "trajectory.csv"
            csv.write_text("tick\n" + "".join(f"{i}\n" for i in range(800)))
            index = folder / "shots.json"
            trailer.write(index, [dict(self.take, trajectory=str(csv), start=0, end=799, slot=2)])
            recipe = folder / "recipe.json"
            trailer.write(recipe, self.recipe)
            out = folder / "move"
            result = subprocess.run([sys.executable, "-B", trailer.__file__, "camera", index, "0",
                                     "--recipe", recipe, "--width", "640",
                                     "--plan-only", "--out", out], capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            plan = json.loads((out / "camera.json").read_text())
            self.assertEqual((plan["width"], plan["height"], plan["slot"]), (640, 360, 2))
            self.assertEqual(plan["frames"], trailer.camera_frames(self.take, self.rows, self.recipe, 24))

    def test_angle_sheet_uses_apex_or_midpoint_per_angle(self):
        rows = [dict(x=i, y=0, z=0) for i in range(10)]
        args = argparse.Namespace(angles=[0, 30], distance=10, height=2, fov=26, width=512,
                                  hd=True, director=None, settings=None)
        for extra, middle in [({}, 5), (dict(apex_tick=4), 4)]:
            take = dict(slot=1, start=2, end=8, replay="race.rrr", **extra)
            with self.subTest(extra=extra), tempfile.TemporaryDirectory() as tmp, \
                    patch.object(trailer, "director") as director, patch.object(trailer, "ffmpeg"):
                out = Path(tmp)
                trailer.sheet(args, take, rows, out)
                frames = json.loads((out / "views.json").read_text())["frames"]
                self.assertEqual([frame["tick"] for frame in frames], [2, middle, 8] * 2)
                self.assertNotEqual(frames[0]["eye"], frames[3]["eye"])
                self.assertIn("--hd", director.call_args.args)


if __name__ == "__main__":
    unittest.main()
