"""An Earth map of its own shape: the Earth's tiles wrapped onto a shape instead of its globe (docs/earth.md), written by
hand like tools/sphere_map.py's maps: the flight's settings and the sky taken from any map the add-on exported.

    python3 tools/shape_map.py <exported map> <tiles> <shape> <out.earth.json> [--even] [--lens mm]
                                                      [--start x,y,z] [--toward x,y,z] [--up x,y,z]
                                                      [--height km]

The tiles: "google" (the player's own key, and a billed session a run), or "made-up:<folder>"
(tools/made_up_planet.py), no network and no Google. The shape: a file of tools/wrap_shape.py's, or "none" for the plain
globe, to compare with. The fog and the haze are as high as the ground under them is stretched, unless --even: then
they're as high all over. The map starts 30,000 km in front of the shape, or at --start (km), looking at its middle, or
--toward another point, its top toward --up (the map's z). --height: how high that is over the nearest ground, 23,600 km
unless given. Auto scale keeps the drone as far off the ground for its size as it starts, a twelfth of it big here: a
start much nearer that doesn't say so has a drone that's all but on the ground, all the way down.
"""

import argparse
import json
import math
from pathlib import Path


def looking(view, up):
    """The camera's turn (a quaternion, w first) that has it look along a way, its top toward another"""
    back = [-k for k in view]
    right = cross(up, back)
    if not any(right):  # (straight up or down: its top to the map's front or back, as just beside it)
        right = [1.0, 0.0, 0.0]
    back, right = unit(back), unit(right)
    m = list(zip(right, cross(back, right), back))
    # (its largest part first, from the turn's matrix)
    q = [1 + m[0][0] + m[1][1] + m[2][2], 1 + m[0][0] - m[1][1] - m[2][2],
         1 - m[0][0] + m[1][1] - m[2][2], 1 - m[0][0] - m[1][1] + m[2][2]]
    k = q.index(max(q))
    x, y, z = m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]
    a, b, c = m[1][0] + m[0][1], m[0][2] + m[2][0], m[2][1] + m[1][2]
    row = [[q[0], x, y, z], [x, q[1], a, b], [y, a, q[2], c], [z, b, c, q[3]]][k]
    return unit([(-1 if row[0] < 0 else 1) * r + 0.0 for r in row])


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def unit(a):
    return [k / math.hypot(*a) for k in a]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("exported")
    parser.add_argument("tiles")
    parser.add_argument("shape")
    parser.add_argument("out")
    parser.add_argument("--even", action="store_true")
    parser.add_argument("--lens", type=float, default=18.0)
    parser.add_argument("--start", default="0,-30000,0")
    parser.add_argument("--toward", default="0,0,0")
    parser.add_argument("--up", default="0,0,1")
    parser.add_argument("--height", type=float, default=23600.0)
    options = parser.parse_args()
    start, toward, up = ([1000.0 * float(x) for x in point.split(",")]
                         for point in (options.start, options.toward, options.up))
    view = [b - a for a, b in zip(start, toward)]
    if not any(view):
        parser.error("--start and --toward are one point: no way to look")
    if not any(up):
        parser.error("--up is no way at all")
    exported = json.load(open(options.exported))
    configs, scene, rig = exported["configs"], exported["scene"], exported["rig"]
    # The start's size is by the nearest ground, all of it: the whole Earth is in the air's reach from 30,000 km
    configs["default"].update(auto_scale=True, horizon=False)
    configs["default"]["auto_scale_config"]["auto_scale_mesh"] = True
    limits = {"min_scale": 1e-6, "max_scale": 3.3e7}
    config = {
        "loop": False, "loop_factor": 10.0, "wrap": False, **limits,
        "auto_scale": True, "auto_scale_config": {"auto_scale_mesh": True, "auto_scale_split_axes": False},
        "tidal_lock": False, "tidal_lock_config": {"tidal_lock_mesh": True, "tidal_lock_split_axes": False},
        "horizon": True, "horizon_config": {"horizon_mesh": True},
    }
    scene["control_settings"].update(loop=False, wrap=False, auto_scale_max_at_start=False, default_clip_start=0.5, **limits)
    scene["unit_scale"] = 1.0
    # (the clip's ratio at most a million: Godot's culling fails past that)
    rig.update(drone_scale=2.0e6 * options.height / 23600.0, clip=[0.5, 5.0e5], camera_rotation=looking(view, up))
    rig["lens"]["lens"] = options.lens
    out = Path(options.out)
    made = {
        "kind": "earth", "format": 1, "name": out.name.removesuffix(".earth.json"), "tiles": options.tiles,
        "camera": start,
        "earth": {"error": 16.0, "base": -430.0, "valley": 2.0, "least": 1.0, "motion": True},
        "air": {
            "color": [0.114, 0.352, 0.913], "distance": 23000.0, "haze_height": 1200.0,
            "clear": [5.8e-6, 13.5e-6, 33.1e-6], "clear_height": 8000.0, "extinction": [0.349, 0.256, 0.179],
            "even": options.even,
        },
        "config": config, "configs": configs, "scene": scene, "rig": rig,
    }
    if options.shape != "none":
        made["shape"] = options.shape
    out.write_text(json.dumps(made))


if __name__ == "__main__":
    main()
