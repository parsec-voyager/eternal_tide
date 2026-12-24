"""A solid fractal's map file for the Godot host (ErMarch, crates/godot/src/march.rs), written by hand: which fractal,
where the drone starts in it, and the flight's settings, the latter taken from a map the add-on exported (its "scene",
"rig", "config", "configs" and "sky").

    python3 tools/march_map.py godot/maps/torus_strapwork.json menger godot/maps/menger.march.json
    python3 tools/march_map.py godot/maps/torus_strapwork.json mandelbulb godot/maps/mandelbulb.march.json
    python3 tools/march_map.py godot/maps/torus_strapwork.json mandelbox godot/maps/mandelbox.march.json

fractal is "menger" (the Menger sponge, its whole cube from -1 to 1), "mandelbulb" (power 8, within 1.25 of the origin)
or "mandelbox" (--scale 2: from -6 to 6 each way; -1.5, from -2 to 2, is the other well-known one; --inner is its ball
fold's inner radius). A map point p is at center + unit p in it: the center three decimal strings, exact to their last digit, so a
map can start any number of digits down (--center x y z --unit u, a digit of the center for each of the unit's and a
few more). The drone starts at the center, looking along --look with --up over it (z up), sized for how far the surface
is. resolution is the share of the view's pixels drawn, across and down (1: every one; in a headset where it starts); palette, if given in the file,
four colors (sRGB, 0 to 1).
"""

import argparse
import json
import math

# Where each starts: outside, a corner of the cube or the bulb's side ahead
STARTS = {
    "menger": (["1.63", "-2.71", "1.42"], [-1.63, 2.71, -1.42]),
    "mandelbulb": (["1.31", "-1.97", "0.83"], [-1.31, 1.97, -0.83]),
    "mandelbox": (["7.9", "-13.1", "6.3"], [-7.9, 13.1, -6.3]),
}


def look(ahead, up):
    """A camera's rotation (w, x, y, z), looking along ahead (its own -Z) with up over it (its own Y)"""

    def unit(v):
        size = math.sqrt(sum(x * x for x in v))
        return [x / size for x in v]

    def cross(a, b):
        return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]

    ahead = unit(ahead)
    right = unit(cross(ahead, up))
    over = cross(right, ahead)
    m = [[right[k], over[k], -ahead[k]] for k in range(3)]
    # (each part's size by the diagonal, its sign by what's off it; the biggest kept positive)
    parts = [
        [1 + m[0][0] + m[1][1] + m[2][2], m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]],
        [m[2][1] - m[1][2], 1 + m[0][0] - m[1][1] - m[2][2], m[0][1] + m[1][0], m[0][2] + m[2][0]],
        [m[0][2] - m[2][0], m[0][1] + m[1][0], 1 - m[0][0] + m[1][1] - m[2][2], m[1][2] + m[2][1]],
        [m[1][0] - m[0][1], m[0][2] + m[2][0], m[1][2] + m[2][1], 1 - m[0][0] - m[1][1] + m[2][2]],
    ]
    return unit(max((parts[k] for k in range(4)), key=lambda q: max(q)))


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
    with open(a.out, "w") as file:
        json.dump(data, file, indent=1)


if __name__ == "__main__":
    main()
