"""A map made of copies of itself for the Godot host (ErCopies, crates/godot/src/copies.rs), written by hand: its rules
(what a piece is made of and where it holds smaller copies: the engine's copies/rules.rs has the format), where the
drone starts in it, and the flight's settings, the latter taken from a map the add-on exported (its "scene", "rig",
"config", "configs" and "sky").

    python3 tools/copies_map.py godot/maps/torus_strapwork.json fork godot/maps/fork.copies.json

shape is one of:
- "fork": a bare branch that ends in three, one half its size going straight on, one half its size leaning, and one a
  quarter of its size and mirrored, each with an odd mark on its side to tell its turns and mirrors by, and so on for
  ever. The first branch is the biggest. "climb": the same without a biggest: the first branch is itself one of a bigger
- one's three, that one of a bigger one's,
  and so on up for ever, which of the three each time by the seed (--seed).
- "odd": without a biggest too, of two kinds of branch, picked by the seed at every fork and on the way up: the fork's,
  and a bent one that ends in four of odd angles and sizes.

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


TIP = [0.0, 0.0, 1.0]


def offshoot(name, turned, scale, color, mirror=False):
    """A branch at a branch's tip (which kind it is: plant() has it)"""
    copy = {"id": name, "position": TIP, "turn": turned, "scale": scale, "color": color}
    return {**copy, "mirror": True} if mirror else copy


# The fork's three exits, told apart by their colors, and the odd branch's four
THREE = [
    offshoot("straight", turn(Z, 137.5), 0.5, [0.16, 0.28, 0.66]),
    offshoot("leaning", then(turn(Z, 70.0), turn(Y, 55.0)), 0.5, [0.95, 0.70, 0.22]),
    offshoot("mirrored", then(turn(Z, 20.0), turn(Y, -60.0)), 0.25, [0.86, 0.36, 0.45], mirror=True),
]
FOUR = [
    offshoot("on", then(turn(Z, 51.3), turn(X, 12.7)), 0.47, [0.20, 0.52, 0.45]),
    offshoot("out", then(turn(Z, 201.0), turn(Y, 43.1)), 0.361, [0.80, 0.45, 0.25]),
    offshoot("back", then(turn(Z, 88.8), turn(Y, -101.7)), 0.283, [0.55, 0.40, 0.66], mirror=True),
    offshoot("up", then(turn(Z, 311.0), turn(X, -66.6)), 0.217, [0.78, 0.76, 0.40]),
]


def branch(points, radii, copies):
    """A kind of branch: rounded cones from point to point, a mark on its side to tell its turns and mirrors by, and
    what's at its tip (a copy's foot is a little thinner than the tip it stands on: the tip's ball holds it)"""
    ends = zip(points, points[1:], radii, radii[1:])
    solids = [{"from": a, "to": b, "radii": [thick, thin]} for a, b, thick, thin in ends]
    mark = {"from": [0.045, 0.0, 0.42], "to": [0.115, 0.035, 0.5], "radii": [0.02, 0.012], "color": [0.95, 0.93, 0.88]}
    return {"solids": [*solids, mark], "color": [0.62, 0.60, 0.57], "copies": copies}


def plant(kinds, endless, seed):
    """The rules of a tree of such kinds, any of them at any tip"""
    names = list(kinds)
    for kind in kinds.values():
        kind["copies"] = [{**copy, "kind": names[0] if len(names) == 1 else names} for copy in kind["copies"]]
    return {"kinds": kinds, "home": names[0], "endless": endless, "seed": seed}


def three():
    return branch([[0.0, 0.0, 0.0], TIP], [0.07, 0.037], THREE)


def fork(seed):
    """The first tree flown"""
    return plant({"branch": three()}, False, seed)


def climb(seed):
    return plant({"branch": three()}, True, seed)


def odd(seed):
    bent = branch([[0.0, 0.0, 0.0], [0.05, 0.03, 0.45], TIP], [0.066, 0.05, 0.036], FOUR)
    return plant({"branch": three(), "bent": bent}, True, seed)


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


# Each shape's rules by the seed, the seed if none's given, and where it's seen from at the start: the place, and the
# way there
SHAPES = {
    "fork": (fork, 1, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3]),
    "climb": (climb, 2, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3]),
    "odd": (odd, 4, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3]),
}


def outgrows(exported):
    """An exported map's flight where the drone may grow past the size it starts at (auto scale's Max Distance From the
    Start off), for a map that has no top to fly out of"""
    exported = json.loads(json.dumps(exported))
    for settings in (exported["scene"]["control_settings"], (exported.get("config") or {}).get("auto_scale_config")):
        if settings is not None:
            settings.update({"auto_scale_max_at_start": False, "auto_scale_max_distance": 0.0})
    return exported


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("flight_from")
    parser.add_argument("shape", choices=sorted(SHAPES))
    parser.add_argument("out")
    parser.add_argument("--name")
    parser.add_argument("--seed", type=int)
    parser.add_argument("--center", nargs=3)
    parser.add_argument("--unit", type=float, default=0.001)
    parser.add_argument("--look", nargs=3, type=float)
    parser.add_argument("--up", nargs=3, type=float, default=Z)
    parser.add_argument("--down", nargs="*", default=[])
    a = parser.parse_args()
    with open(a.flight_from) as file:
        exported = json.load(file)
    make, seed, center, ahead = SHAPES[a.shape]
    rules = make(seed if a.seed is None else a.seed)
    if rules["endless"]:
        exported = outgrows(exported)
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
