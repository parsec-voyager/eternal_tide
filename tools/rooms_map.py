"""An endless rooms map's file for the Godot host (ErRooms, crates/godot/src/rooms.rs), written by hand: the room, its
beams, where the drone starts in it, and the flight's settings, the latter taken from a map the add-on exported (its
"scene", "rig", "config", "configs" and "sky").

    python3 tools/rooms_map.py godot/maps/torus_strapwork.json godot/maps/rooms.rooms.json

The room is the right-angled dodecahedron: in hyperbolic space of the right bend its walls meet square, so four rooms fit
round every beam and the room mirrored across its walls fills the space without end. --across is how far its opposite
walls are apart in meters (20: the bend radius is then 12.4 m), --beam how thick its beams are, --reach how far rooms are
drawn, --fog where the fog hides everything, all in meters. --flat makes an ordinary box of the same width instead, for
comparing. The drone starts at --at (from the room's middle), looking along --look with --up over it (z up), a meter of
its own to a meter, and grows no bigger: the scene's Max Scale is 1 and its Min Scale a thousandth.
"""

import argparse
import json
import math


def look(ahead, up):
    """A camera's rotation (w, x, y, z), looking along ahead (its own -Z) with up over it (its own Y): turned to point
    that way first, then rolled about it"""
    x, y, z = ahead
    pitch, turn = math.atan2(z, math.hypot(x, y)) + math.pi / 2, math.atan2(-x, y)

    def times(a, b):
        return [
            a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
            a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
            a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
            a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
        ]

    level = times(
        [math.cos(turn / 2), 0.0, 0.0, math.sin(turn / 2)], [math.cos(pitch / 2), math.sin(pitch / 2), 0.0, 0.0]
    )
    # up in the level camera's axes says how far to roll
    back = [level[0], -level[1], -level[2], -level[3]]
    _, right, over, _ = times(times(back, [0.0, *up]), level)
    roll = math.atan2(-right, over)
    return times(level, [math.cos(roll / 2), 0.0, 0.0, math.sin(roll / 2)])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("flight_from")
    parser.add_argument("out")
    parser.add_argument("--name", default="rooms")
    parser.add_argument("--across", type=float, default=20.0)
    parser.add_argument("--beam", type=float, default=1.2)
    parser.add_argument("--reach", type=float, default=54.0)
    parser.add_argument("--fog", type=float, default=80.0)
    parser.add_argument("--at", nargs=3, type=float, default=[1.2, 0.6, 2.5])
    parser.add_argument("--look", nargs=3, type=float, default=[0.35, 0.9, 0.25])
    parser.add_argument("--up", nargs=3, type=float, default=[0.0, 0.0, 1.0])
    parser.add_argument("--flat", action="store_true")
    a = parser.parse_args()
    with open(a.flight_from) as file:
        exported = json.load(file)
    phi = (1 + math.sqrt(5)) / 2
    away = a.across / 2
    if a.flat:
        bend, ways = None, [[s if k == j else 0.0 for k in range(3)] for j in range(3) for s in (1.0, -1.0)]
    else:
        # (sinh^2 of a wall's distance over the bend radius is phi / 2 where they meet square)
        bend = away / math.asinh(math.sqrt(phi / 2))
        ways = [w for s in (1.0, -1.0) for t in (phi, -phi) for w in ([0.0, s, t], [t, 0.0, s], [s, t, 0.0])]
    # The flight: no bigger than it starts, no loop nor wrap, the nearest beam what auto scale goes by, in or out of a
    # click's selection
    limits = {"loop": False, "wrap": False, "min_scale": 0.001, "max_scale": 1.0}
    scene = dict(exported["scene"])
    scene["control_settings"] = dict(
        scene["control_settings"], **limits, auto_scale=True, auto_scale_mesh=True, auto_scale_split_axes=False
    )
    config = exported.get("config")
    if config is not None:
        config = dict(config, **limits, auto_scale=True)
        config["auto_scale_config"] = dict(
            config["auto_scale_config"], auto_scale_mesh=True, auto_scale_split_axes=False
        )
    configs = dict(exported["configs"])
    if configs.get("default") is not None:
        configs["default"] = dict(configs["default"], **limits)
    # The sky: its color alone (no sun shines into rooms without end), the fog's end as far as it's asked to be, the
    # same for every color
    sky = dict(exported["sky"], sun=None)
    share = 0.3
    sky["fog"] = {"distance": a.fog / 2.17, "extinction": [share] * 3, "airlight": [share] * 3}
    data = {
        "format": 1, "kind": "rooms", "name": a.name, "bend": bend, "walls": [[*way, away] for way in ways],
        "beam": a.beam / 2, "reach": a.reach, "camera": a.at,
        "colors": {"beam": [0.85, 0.77, 0.61, 1.0], "first": [0.96, 0.30, 0.05, 1.0]},
        "sky": sky, "config": config, "configs": configs, "scene": scene,
        "rig": dict(exported["rig"], drone_scale=1.0, camera_rotation=look(a.look, a.up)),
    }
    with open(a.out, "w") as file:
        json.dump(data, file, indent=1)


if __name__ == "__main__":
    main()
