"""Write flight plans (for tools/flight_sim.py) for a solid fractal's map, from where its file starts the drone:
- <shape>_dive.json: click the map, then dive at a point of the fractal itself, tracked exactly (a perfect pilot), for
  as many loops as the flight lasts. The point's digits are random kept ones down to 2^-40 of a cell (3^-26 where a
  cell's copies are a third its size), so every loop shows something new, rather than a corner, whose view repeats.
- <shape>_climb.json: click the map, then fly away from the nearest wall, out into ever bigger space.
- <shape>_cruise.json: no click (free flight, scale fixed), straight ahead through the fractal.

Usage: Blender -b <map.blend> --python make_flights.py -- <map object> <shape> <out dir> [--seed N] [--duration S]
"""
import bpy
import json
import math
import os
import random
import sys
from fractions import Fraction

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__)))))    # the repo
from eternal_return import copies  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:]
name, shape, out_dir = args[:3]
seed = int(args[args.index("--seed") + 1]) if "--seed" in args else 1
duration = float(args[args.index("--duration") + 1]) if "--duration" in args else 20.0
rng = random.Random(seed)
obj = bpy.data.objects[name]
copies.adopt(obj)
world = copies.map_of(obj)
camera = bpy.data.objects["Drone_Camera"]
eye = copies.map_point(obj, camera.matrix_world.translation)
distance, way = world.measure(obj[copies.STATE], eye, 1.0e-6)
near = eye + distance * np.array(way)

# The map as its file has it: the biggest piece it tells of is a unit across, about (0, 0, 0), and the map's origin is
# at its center
told = json.loads(world.file(obj[copies.STATE]))
unit, center = Fraction(told["unit"]), [Fraction(c) for c in told["center"]]
kind = told["rules"]["kinds"][told["rules"]["home"]]
f = round(1.0 / kind["copies"][0]["scale"])
kept = [[round((p + 0.5) * f - 0.5) for p in copy["position"]] for copy in kind["copies"]]
aim = [c + Fraction(float(n)) * unit for c, n in zip(center, near)]


def beside(corner, size):
    """How far the nearest wall's point is from a cell, squared"""
    return sum(max(c - a, a - c - size, 0) ** 2 for a, c in zip(aim, corner))


# Down from there, each time to the kept cell nearest the nearest wall's point, to one about as big as that's far off
corner, size = [Fraction(-1, 2)] * 3, Fraction(1)
for _ in range(max(0, round(-math.log(distance * float(unit), f)))):
    size /= f
    corner = min(([c + d * size for c, d in zip(corner, digit)] for digit in kept), key=lambda c: beside(c, size))
# Then random kept digits below it: the corner they lead to is a point of the fractal
for _ in range(40 if f == 2 else 26):
    size /= f
    corner = [c + d * size for c, d in zip(corner, rng.choice(kept))]
point = [(x - c) / unit for x, c in zip(corner, center)]
# Exact, as fractions: the harness reads strings exactly (a float holds neither a ternary digit nor 46 bits as decimal)
look_at = [str(v) for v in point]
location = [float(v) for v in eye]
target = np.array([float(v) for v in point])
print(f"start {np.round(eye, 3)}, nearest wall {distance:.3f} away, diving at {np.round(target, 3)} "
      f"({np.linalg.norm(target - eye):.3f} away)")

clip = [0.1, camera.data.clip_end / camera.data.clip_start * 0.1]
click = [{"t": 0.0, "throttle": 0.0, "click": 0}, {"t": 0.02, "click": 1}]
plans = {
    "dive": {"start": {"relative_to": name, "location": location, "click_at": look_at, "look_at": look_at,
                       "track": True, "scale": 1.0, "clip": clip, "click_select": name},
             "duration": duration,
             "sticks": click + [{"t": 0.5, "throttle": 0.0}, {"t": 1.0, "throttle": 0.5}]},
    "climb": {"start": {"relative_to": name, "location": location, "click_at": look_at,
                        "look_at": [2 * a - b for a, b in zip(location, near.tolist())], "scale": 1.0, "clip": clip,
                        "click_select": name},
              "duration": duration,
              "sticks": click + [{"t": 0.5, "throttle": 0.0}, {"t": 1.0, "throttle": 0.6}]},
    "cruise": {"start": {"relative_to": name, "location": location, "look_at": look_at, "scale": 1.0, "clip": clip},
               "duration": duration / 2,
               "sticks": [{"t": 0.0, "throttle": 0.0}, {"t": 0.5, "throttle": 0.0}, {"t": 1.0, "throttle": 0.4}]},
}
os.makedirs(out_dir, exist_ok=True)
for kind, plan in plans.items():
    path = os.path.join(out_dir, f"{shape}_{kind}.json")
    with open(path, "w") as file:
        json.dump(plan, file, indent=1)
    print("wrote", path)
