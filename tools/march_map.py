"""A solid fractal's map file for the Godot host (ErMarch, crates/godot/src/march.rs), written by hand: which fractal,
where the drone starts in it, and the flight's settings, the latter taken from a map the add-on exported (its "scene",
"rig", "config", "configs" and "sky").

    python3 tools/march_map.py godot/maps/torus_strapwork.json menger godot/maps/menger.march.json
    python3 tools/march_map.py godot/maps/torus_strapwork.json mandelbulb godot/maps/mandelbulb.march.json
    python3 tools/march_map.py godot/maps/torus_strapwork.json mandelbox godot/maps/mandelbox.march.json

fractal is "menger" (the Menger sponge, its whole cube from -1 to 1), "mandelbulb" (power 8, within 1.25 of the origin),
"romanesco" (the broccoli, its tip at 0, down to -0.95), "land" (mountains carved by water, march::land: --island is a
file the engine's example "island" has made, in the map as 16 and 8 bits a point, and without one it's a cone with seven
ridges, for tests; --cut, --hold and --seed are crates/godot/src/march.rs's),
"mandelbox" (--scale 2: from -6 to 6 each way; -1.5, from -2 to 2, is the other well-known one; --inner is its ball
fold's inner radius), one of its versions in STEPS below, which the map gets as its steps, "gyroid" (caves in the walls
of caves, a ball within 6 of the origin), "hilbert" (Hilbert's curve of space as a tube, its whole cube from -1 to 1),
"koch" (a land of pyramids on pyramids, its ground the plane z = 0, all of it) or one of march_shapes.py's (two of which
need numpy). A map point p is at center + unit p in it: the center three decimal strings, exact to their last digit, so a
map can start any number of digits down (--center x y z --unit u, a digit of the center for each of the unit's and a few
more). The drone starts at the center, looking along --look with --up over it (z up), sized for how far the surface is.
resolution is the share of the view's pixels drawn, across and down (1: every one; in a headset where it starts);
palette, if given in the file, four colors (sRGB, 0 to 1).
"""

import argparse
import base64
import json
import math
import struct

from march_shapes import SHAPES

# Where each starts: outside, a corner of the cube or the bulb's side ahead (but for the halls, which have no outside)
STARTS = {
    "menger": (["1.63", "-2.71", "1.42"], [-1.63, 2.71, -1.42]),
    "mandelbulb": (["1.31", "-1.97", "0.83"], [-1.31, 1.97, -0.83]),
    "land": (["0.38", "-0.58", "0.27"], [-0.38, 0.58, -0.2]),
    "mandelbox": (["7.9", "-13.1", "6.3"], [-7.9, 13.1, -6.3]),
    "truncated_octahedron": (["2.1", "-3.5", "1.8"], [-2.1, 3.5, -1.8]),
    "dodecahedron_flake": (["1.63", "-2.71", "1.42"], [-1.63, 2.71, -1.42]),
    "apollonian_gasket": (["0.82", "-1.37", "0.71"], [-0.82, 1.37, -0.71]),
    # (in one of the halls)
    "kleinian_halls": (["1.15", "1.1", "1.05"], [-1.0, -0.35, -0.3]),
    "romanesco": (["1.35", "-0.3", "0.1"], [-1.35, 0.3, -0.63]),
    "jerusalem_cube": (["1.63", "-2.71", "1.42"], [-1.63, 2.71, -1.42]),
    "gyroid": (["5.3", "-8.3", "4.2"], [-5.3, 8.3, -4.2]),
    "hilbert": (["1.6", "-2.3", "1.9"], [-1.6, 2.3, -1.98]),
    "koch": (["0.35", "-1.1", "0.55"], [-0.35, 1.1, -0.5]),
    "painted_canyons": (["7.17", "4.78", "4.1"], [-7.17, -4.78, -4.1]),
    "skyscrapers": (["6.5", "4.33", "3.72"], [-6.5, -4.33, -3.72]),
    "slate_cliffs": (["13.57", "9.05", "7.75"], [-13.57, -9.05, -7.75]),
}

# A turn by 60 degrees about (1, 1, 1)
TURN = [2 / 3, -1 / 3, 2 / 3, 2 / 3, 2 / 3, -1 / 3, -1 / 3, 2 / 3, 2 / 3]
# Versions of the Mandelbox, the user's picks of twelve (1 January 2027): the steps, how far from 0 it reaches, and how
# far out a point is on its way to infinity. With no turn it's within 2 side (s + 1) / (s - 1) of 0 each way, for a box
# of that side and a scale s; the turned one's reach was worked out cube by cube (none beyond 10.6 stays)
STEPS = {
    "painted_canyons": ([["box", 1.0], ["ball", 0.7, 1.0], ["scale", 3.0], ["add"]], 6.929, 16.0),
    "skyscrapers": ([["box", 0.6], ["ball", 0.4, 1.0], ["scale", 2.0], ["add"]], 6.236, 14.4),
    "slate_cliffs": ([["box", 1.0], ["ball", 0.5, 1.0], ["turn", *TURN], ["scale", 2.0], ["add"]], 10.6, 31.8),
}

# A fractal's own colors, in place of the sponge's: a bud's crease to its tip
PALETTES = {"romanesco": [[0.248, 0.437, 0.152], [0.506, 0.68, 0.272], [0.767, 0.854, 0.437], [0.906, 0.931, 0.626]]}


def look(ahead, up):
    """A camera's rotation (w, x, y, z), looking along ahead (its own -Z) with up over it (its own Y): turned to point
    that way first, then rolled about it (looking straight along up or against it, not rolled)"""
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
    # (straight along up or against it, that's all rounding)
    roll = math.atan2(-right, over) if math.hypot(right, over) > 1e-9 * math.hypot(*up) else 0.0
    return times(level, [math.cos(roll / 2), 0.0, 0.0, math.sin(roll / 2)])


def cone(size=64):
    """An island for a test: a cone with seven ridges, as the engine's example "island" tells its own"""
    island = {"high": [], "lines": []}
    for at in range(size * size):
        x, y = at % size / size * 2 - 1, at // size / size * 2 - 1
        r, ridge = math.hypot(x, y), math.cos(7 * math.atan2(y, x) + 3 * math.hypot(x, y))
        island["high"].append(round(256 * ((0.7 - r) * 14 + 2 * ridge * r)))
        island["lines"].append(round(120 * ridge))
    return island


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("flight_from")
    parser.add_argument("fractal", choices=sorted(STARTS))
    parser.add_argument("out")
    parser.add_argument("--name")
    parser.add_argument("--center", nargs=3)
    parser.add_argument("--unit", type=float, default=0.001)
    parser.add_argument("--look", nargs=3, type=float)
    parser.add_argument("--up", nargs=3, type=float, default=[0.0, 0.0, 1.0])
    parser.add_argument("--resolution", type=float, default=0.5)
    parser.add_argument("--scale", type=float, default=2.0)
    parser.add_argument("--inner", type=float, default=0.5)
    parser.add_argument("--island")
    parser.add_argument("--cut", type=float, default=0.35)
    parser.add_argument("--hold", type=float, default=0.95)
    parser.add_argument("--seed", type=int, default=1)
    a = parser.parse_args()
    with open(a.flight_from) as file:
        exported = json.load(file)
    center, ahead = STARTS[a.fractal]
    rig = dict(exported["rig"], drone_scale=1.0, camera_rotation=look(a.look or ahead, a.up))
    data = {
        "format": 1, "kind": "march", "name": a.name or a.fractal, "fractal": a.fractal, "center": a.center or center,
        "unit": a.unit, "camera": [0.0, 0.0, 0.0], "resolution": a.resolution, "sky": exported["sky"],
        "config": exported.get("config"), "configs": exported["configs"], "scene": exported["scene"], "rig": rig,
    }
    if a.fractal == "mandelbox":
        data.update(scale=a.scale, inner=a.inner)
    if a.fractal in SHAPES:
        data.update(SHAPES[a.fractal]())
    if a.fractal in PALETTES:
        data["palette"] = PALETTES[a.fractal]
    if a.fractal == "land":
        island = cone()
        if a.island:
            with open(a.island) as file:
                island = json.load(file)
        bits = {"high": "h", "lines": "b"}
        packed = {key: struct.pack(f"<{len(island[key])}{kind}", *island[key]) for key, kind in bits.items()}
        data["island"] = {key: base64.b64encode(some).decode() for key, some in packed.items()}
        data.update(cut=a.cut, hold=a.hold, seed=a.seed)
    if a.fractal in STEPS:
        data["steps"], data["within"], data["bailout"] = STEPS[a.fractal]
    with open(a.out, "w") as file:
        json.dump(data, file, indent=1)


if __name__ == "__main__":
    main()
