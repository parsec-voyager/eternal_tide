"""A map made of copies of itself for the Godot host (ErCopies, crates/godot/src/copies.rs), written by hand: its rules
(what a piece is made of and where it holds smaller copies: the engine's copies/rules.rs has the format), where the
drone starts in it, and the flight's settings, the latter taken from a map the add-on exported (its "scene", "rig",
"config", "configs" and "sky").

    python3 tools/copies_map.py godot/maps/torus_strapwork.json fork godot/maps/fork.copies.json

shape is "fork": a bare branch that ends in three, one half its size going straight on, one half its size leaning, and
one a quarter of its size and mirrored, each with an odd mark on its side to tell its turns and mirrors by, and so on
for ever.

A map point p is at center + unit p of the home piece: the center three decimal strings, exact to their last digit, so a
map can start any number of digits down (--center x y z --unit u, a digit of the center for each of the unit's and a few
more). The drone starts at the center, looking along --look with --up over it (z up), sized for how far the surface is.
With --down and the ids of copies, all of that is told in the copy they come to one after the other, from the home piece
down:

    python3 tools/copies_map.py ... --down leaning mirrored straight straight
"""

import argparse
import json
import math
from decimal import Decimal, getcontext

from march_map import look


def kept(quaternion):
    """A turn to the digits every reader of the file has alike (past 15 of them the engine's JSON may be a hair off)"""
    return [round(x, 15) for x in quaternion]


def turn(axis, degrees):
    """A turn about an axis (a unit vector), as a quaternion (w, x, y, z)"""
    half = math.radians(degrees) / 2
    return kept([math.cos(half), *(math.sin(half) * x for x in axis)])


def then(first, second):
    """The turn that's first and then second"""
    (a, b, c, d), (e, f, g, h) = second, first
    return kept([
        a * e - b * f - c * g - d * h, a * f + b * e + c * h - d * g,
        a * g - b * h + c * e + d * f, a * h + b * g - c * f + d * e,
    ])


X, Y, Z = [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]


def fork():
    """The first tree flown: three exits, told apart by their colors"""
    tip = [0.0, 0.0, 1.0]
    # (each copy's foot is a little thinner than the tip it stands on: the tip's ball holds it)
    branch = {"from": [0.0, 0.0, 0.0], "to": tip, "radii": [0.07, 0.037]}
    mark = {"from": [0.045, 0.0, 0.42], "to": [0.115, 0.035, 0.5], "radii": [0.02, 0.012], "color": [0.95, 0.93, 0.88]}

    def exit(name, turned, scale, color, mirror=False):
        copy = {"id": name, "kind": "branch", "position": tip, "turn": turned, "scale": scale, "color": color}
        return {**copy, "mirror": True} if mirror else copy

    return {
        "kinds": {"branch": {"solids": [branch, mark], "color": [0.62, 0.60, 0.57], "copies": [
            exit("straight", turn(Z, 137.5), 0.5, [0.16, 0.28, 0.66]),
            exit("leaning", then(turn(Z, 70.0), turn(Y, 55.0)), 0.5, [0.95, 0.70, 0.22]),
            exit("mirrored", then(turn(Z, 20.0), turn(Y, -60.0)), 0.25, [0.86, 0.36, 0.45], mirror=True),
        ]}},
        "home": "branch", "endless": False, "seed": 1,
    }


def carried(copy, v, point):
    """A point of a copy's (Decimals) in the piece that holds it, or a way of its"""
    # (a turn's numbers as the engine takes them, to 2^-60: its rules.rs)
    w, x, y, z = (Decimal(math.floor(part * 2**60 + 0.5)) / 2**60 for part in copy["turn"])
    size = w * w + x * x + y * y + z * z
    a, b, c = (-v[0] if copy.get("mirror") else v[0]), v[1], v[2]
    # (the turn's quaternion, whatever its length)
    turned = [
        ((w * w + x * x - y * y - z * z) * a + 2 * (x * y - w * z) * b + 2 * (x * z + w * y) * c) / size,
        (2 * (x * y + w * z) * a + (w * w - x * x + y * y - z * z) * b + 2 * (y * z - w * x) * c) / size,
        (2 * (x * z - w * y) * a + 2 * (y * z + w * x) * b + (w * w - x * x - y * y + z * z) * c) / size,
    ]
    if not point:
        return turned
    return [Decimal(at) + Decimal(copy["scale"]) * t for at, t in zip(copy["position"], turned)]


def down(rules, path, center, unit, ways):
    """A start told in the copy a path of ids comes to, in the home piece: its center, its unit and its ways"""
    kind, copies = rules["home"], []
    for name in path:
        copies.append(next(copy for copy in rules["kinds"][kind]["copies"] if copy["id"] == name))
        kind = copies[-1]["kind"]
    for copy in reversed(copies):
        center = carried(copy, center, True)
        ways = [carried(copy, way, False) for way in ways]
        unit *= copy["scale"]
    return center, unit, [[float(x) for x in way] for way in ways]


# Each shape's rules, and where it's seen from at the start: the place, and the way there
SHAPES = {"fork": (fork, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3])}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("flight_from")
    parser.add_argument("shape", choices=sorted(SHAPES))
    parser.add_argument("out")
    parser.add_argument("--name")
    parser.add_argument("--center", nargs=3)
    parser.add_argument("--unit", type=float, default=0.001)
    parser.add_argument("--look", nargs=3, type=float)
    parser.add_argument("--up", nargs=3, type=float, default=Z)
    parser.add_argument("--down", nargs="*", default=[])
    a = parser.parse_args()
    with open(a.flight_from) as file:
        exported = json.load(file)
    make, center, ahead = SHAPES[a.shape]
    rules = make()
    # (as many digits as the start is deep, and a float's more)
    getcontext().prec = 40 + len(a.down)
    ways = [[Decimal(x) for x in way] for way in (a.look or ahead, a.up)]
    center, unit, (ahead, up) = down(rules, a.down, [Decimal(x) for x in a.center or center], a.unit, ways)
    rig = dict(exported["rig"], drone_scale=1.0, camera_rotation=look(ahead, up))
    data = {
        "format": 1, "kind": "copies", "name": a.name or a.shape, "rules": rules,
        "center": [f"{x:f}" for x in center], "unit": unit, "camera": [0.0, 0.0, 0.0], "sky": exported["sky"],
        "config": exported.get("config"),
        "configs": exported["configs"], "scene": exported["scene"], "rig": rig,
    }
    with open(a.out, "w") as file:
        json.dump(data, file, indent=1)


if __name__ == "__main__":
    main()
