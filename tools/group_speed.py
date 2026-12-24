#!/usr/bin/env python3
"""The group's speed against main's, by turns (group.sh's; the branch is a test, never merged):
    python3 tools/group_speed.py <main's checkout> <the group's checkout> <out folder> [map:way ...]
A way is dive (a light dive at 16 heights a second, tests/xr_loops.gd) or level (fast level flight, group_level.gd). Three
flights a side on each, main first and the group first by turns, vsync off, a new profile for each, nothing else running.
A line a flight, two for each map and way: SPEED OK, or SLOWER where the group's middle flight is over main's by more than
5% in the mean frame, or 25% in the longest ones (a dive: each second's longest, the middle one of them; level: what 99
frames in 100 stay under), and over main's own three. The last line says how many."""
import json
import pathlib
import re
import shutil
import statistics
import subprocess
import sys
import time

FLIGHTS = ["monkey_triangles_smooth:dive", "monkey_penrose_smooth:dive", "knot_smooth:level", "monkey_triangles_smooth:level"]
ROUNDS = 3
SKIP = 6
APP = "app_userdata/Eternal Tide Drone Sim/flights"
here = pathlib.Path(__file__).resolve().parent
folder = pathlib.Path.home() / ("Library/Application Support/Godot" if sys.platform == "darwin" else ".local/share/godot") / APP
sides = {"main": pathlib.Path(sys.argv[1]).resolve(), "group": pathlib.Path(sys.argv[2]).resolve()}
out = pathlib.Path(sys.argv[3]).resolve()
out.mkdir(parents=True, exist_ok=True)


def flown(side, where, game_map, *arguments):
    """A flight of a side's, and its log"""
    profile = f"test_profile_group_{time.time_ns()}.json"
    subprocess.run([sides[side] / "tools/godot_test.sh", where, "--disable-vsync", "--resolution", "1280x720", "--",
                    f"--map=res://maps/{game_map}.json", "--window", "--no-link", *arguments, f"--profile=user://{profile}"],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=400)
    (folder.parent / profile).unlink(missing_ok=True)
    return (where / "log.txt").read_text(errors="replace")


def dive(side, where, game_map):
    before = set(folder.glob("*.jsonl"))
    flown(side, where, game_map, "--test=res://tests/xr_loops.gd", "--light", "--autopilot=50", "--dive=16", "--span=30",
          "--quit-after", "--flight-log")
    new = sorted(set(folder.glob("*.jsonl")) - before)
    if len(new) != 1:
        sys.exit(f"{where}: {len(new)} new flight logs where one was to come (see its log.txt; is somebody flying?)")
    shutil.move(new[0], where / "flight.jsonl")
    rows = map(json.loads, (where / "flight.jsonl").read_text().splitlines())
    seconds = [row for row in rows if "fps" in row][SKIP:-1]
    if not seconds:
        sys.exit(f"{where}: too short a flight, see its log.txt")
    return 1000.0 * len(seconds) / sum(s["fps"] for s in seconds), statistics.median(s["worst_ms"] for s in seconds)


def level(side, where, game_map):
    log = flown(side, where, game_map, f"--test={here / 'group_level.gd'}")
    found = re.search(r"LEVEL SPEED ([\d.]+) ([\d.]+) ", log)
    if not found:
        sys.exit(f"{where}: no LEVEL SPEED line in its log.txt")
    return float(found[1]), float(found[2])


slower = 0
for flight in sys.argv[4:] or FLIGHTS:
    game_map, way = flight.split(":")
    frames = {side: [] for side in sides}
    for n in range(ROUNDS):
        for side in (["main", "group"] if n % 2 == 0 else ["group", "main"]):
            frame, long = (dive if way == "dive" else level)(side, out / f"{game_map}_{way}_{side}_{n + 1}", game_map)
            frames[side].append((frame, long))
            print(f"{game_map} {way} {side} {n + 1}: {frame:.2f} ms a frame ({1000 / frame:.1f} fps), the longest {long:.1f}",
                  flush=True)
            time.sleep(5)
    for k, (what, most) in enumerate([("a frame", 1.05), ("the longest", 1.25)]):
        one, two = ([f[k] for f in frames[side]] for side in ("main", "group"))
        a, b = statistics.median(one), statistics.median(two)
        bad = b > most * a and b > max(one)
        slower += bad
        print(f"{game_map} {way}, {what}: main {a:.2f} ms, the group {b:.2f} ms ({100 * (b / a - 1):+.1f}%): "
              f"{'SLOWER' if bad else 'SPEED OK'}", flush=True)
print("SPEED PASS" if not slower else f"SPEED FAIL ({slower})")
