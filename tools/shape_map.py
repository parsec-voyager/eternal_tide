"""An Earth map of its own shape: the Earth's tiles wrapped onto a shape instead of its globe (docs/earth.md), written by
hand like tools/sphere_map.py's maps: the flight's settings and the sky taken from any map the add-on exported.

    python3 tools/shape_map.py <exported map> <tiles> <shape> <out.earth.json> [--even] [--lens mm]
                                                      [--start x,y,z]

The tiles: "google" (the player's own key, and a billed session a run), or "made-up:<folder>"
(tools/made_up_planet.py), no network and no Google. The shape: a file of tools/wrap_shape.py's, or "none" for the plain
globe, to compare with. The fog and the haze are as high as the ground under them is stretched, unless --even: then
they're as high all over. The map starts 30,000 km in front of the shape, or at --start (km), looking at its middle.
"""

import argparse
import json
import math
from pathlib import Path


def looking(start):
    """The camera's turn (a quaternion, w first) at a place, looking at the map's middle, its top up"""
    x, y, z = (0.0 - k for k in start)  # (never -0.0: straight above, atan2 would turn the view over)
    turn, tilt = math.atan2(-x, y) / 2, math.atan2(math.hypot(x, y), -z) / 2
    return [math.cos(turn) * math.cos(tilt), math.cos(turn) * math.sin(tilt),
            math.sin(turn) * math.sin(tilt), math.sin(turn) * math.cos(tilt)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("exported")
    parser.add_argument("tiles")
    parser.add_argument("shape")
    parser.add_argument("out")
    parser.add_argument("--even", action="store_true")
    parser.add_argument("--lens", type=float, default=18.0)
    parser.add_argument("--start", default="0,-30000,0")
    options = parser.parse_args()
    start = [1000.0 * float(x) for x in options.start.split(",")]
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
    rig.update(drone_scale=2.0e6, clip=[0.5, 5.0e5], camera_rotation=looking(start))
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
