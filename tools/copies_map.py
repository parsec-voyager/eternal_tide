"""A map made of copies of itself for the Godot host (ErCopies, crates/godot/src/copies.rs), written by hand: its rules
(what a piece is made of and where it holds smaller copies: the engine's copies/rules.rs has the format), where the
drone starts in it, and the flight's settings, the latter taken from a map the add-on exported (its "scene", "rig",
"config", "configs" and "sky").

    python3 tools/copies_map.py godot/maps/torus_strapwork.json fork godot/maps/fork.copies.json

shape is one of:
- "fork": a bare branch that ends in three, one half its size going straight on, one half its size leaning, and one a
  quarter of its size and mirrored, each with an odd mark on its side to tell its turns and mirrors by, and so on for
  ever. The first branch is the biggest.
- "climb": the same without a biggest: the first branch is itself one of a bigger one's three, that one of a bigger
  one's, and so on up for ever, which of the three each time by the seed (--seed).
- "odd": without a biggest too, of two kinds of branch, picked by the seed at every fork and on the way up: the fork's,
  and a bent one that ends in four of odd angles and sizes.
- "forest": 44 trees on a round island, each of one of four kinds picked by the seed, which also says where they
  stand and how big each is. The forest has an edge; every tree in it goes on for ever.
- "cantor": the Cantor cubes, a cube's eight corners each a third its size and made of its own eight, without a biggest:
  a kind with a whole shape and no solids. (The add-on's digit fractals, this one and the Sierpinski tetrahedron, need
  no making: a .fractal.json copied to a name that ends in .copies.json is read as one.)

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
import random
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


def toward(way):
    """The turn that takes a branch's own way, up, straight to another"""
    x, y, z = (part / math.hypot(*way) for part in way)
    size = math.sqrt((1 + z) ** 2 + x * x + y * y)
    return kept([(1 + z) / size, -y / size, x / size, 0.0])


def aside(lean, round_, twist=0.0):
    """The turn of a branch that leans so far that way round, itself turned about its own way first (degrees)"""
    return then(turn(Z, twist), then(turn(Y, lean), turn(Z, round_)))


def leaf(at, axis, size, color):
    """A leaf: a thin disk"""
    way = [round(part / math.hypot(*axis), 4) for part in axis]
    at = [round(part, 4) for part in at]
    return {"disk": at, "axis": way, "radii": [size, round(0.03 * size, 5)], "color": color}


def leaves(count, size, color):
    """Leaves at the end of a branch: one over its tip and the others down its sides"""
    made = []
    for k in range(count):
        way, lean = math.radians(137.5 * k + 20.0), math.radians(20.0 + 25.0 * (k % 3))
        out, up = (size, 1.0 - 0.4 * k / count) if k else (0.0, 1.0 + 0.4 * size)
        across, along = math.cos(way), math.sin(way)
        axis = [-math.sin(lean) * across, -math.sin(lean) * along, math.cos(lean)]
        made.append(leaf([out * across, out * along, up], axis, size, color))
    return made


def branched(kind, held, radii, color, tips, more=()):
    """A kind that's one branch, with a copy at its tip for each turn and scale; one that leads holds the kind itself (a
    pine's trunk goes on for ever), the others what's held"""
    copies = [{"id": f"{k}", "kind": kind if leads else held, "position": TIP, "turn": turned, "scale": scale}
              for k, (turned, scale, leads) in enumerate(tips)]
    solids = [{"from": [0.0, 0.0, 0.0], "to": TIP, "radii": radii}, *more]
    return {kind: {"solids": solids, "color": color, "copies": copies}}


def round_about(tips, step=137.5):
    """Copies at a tip, each leaning so far (degrees) and so big, one a step round from the last"""
    return [(aside(lean, step * k, 50.0 * k), scale, False) for k, (lean, scale) in enumerate(tips)]


def oak():
    bark, green = [0.42, 0.32, 0.24], [0.46, 0.62, 0.22]
    crown = round_about([(8, 0.48), (46, 0.44), (54, 0.40), (62, 0.36)])
    return {
        **branched("oak", "oak limb", [0.10, 0.06], bark, round_about([(6, 0.50), (40, 0.48), (48, 0.45), (56, 0.42)])),
        **branched("oak limb", "oak twig", [0.10, 0.05], bark, crown, leaves(3, 0.40, green)),
        **branched("oak twig", "oak twig", [0.05, 0.025], bark, crown, leaves(1, 0.36, green)),
    }


def poplar():
    bark, gold = [0.84, 0.82, 0.76], [0.94, 0.74, 0.22]
    crown = round_about([(5, 0.58), (26, 0.40), (30, 0.36), (36, 0.32)])
    return {
        **branched("poplar", "poplar limb", [0.07, 0.045], bark, crown),
        **branched("poplar limb", "poplar twig", [0.07, 0.04], bark, crown, leaves(3, 0.26, gold)),
        **branched("poplar twig", "poplar twig", [0.035, 0.02], bark, crown, leaves(1, 0.28, gold)),
    }


def pine():
    """A trunk that goes on up for ever, five limbs round it at each length, and flat sprays of needles on those"""
    bark, needles = [0.45, 0.31, 0.23], [0.22, 0.50, 0.33]
    whorl = [(aside(1.5, 40.0, 67.0), 0.78, True)]
    # (a limb's own x is down)
    whorl += [(aside(100.0, 72.0 * k), 0.66, False) for k in range(5)]
    spray = [(turn(X, lean), scale, False) for lean, scale in ((3.0, 0.52), (50.0, 0.40), (-46.0, 0.38))]
    stem = {"id": "stem", "kind": "pine stem", "position": [0.0, 0.0, 0.35], "turn": turn(Z, 0.0), "scale": 0.5}
    trunk = {"from": [0.0, 0.0, 0.0], "to": [0.0, 0.0, 0.35], "radii": [0.06, 0.05]}
    return {
        "pine": {"solids": [trunk], "color": bark, "copies": [stem]},
        **branched("pine stem", "pine limb", [0.09, 0.07], bark, whorl),
        **branched("pine limb", "pine twig", [0.045, 0.025], bark, spray, [
            leaf([-0.06, 0.0, 0.55], [-1.0, 0.0, 0.1], 0.38, needles),
            leaf([-0.03, 0.0, 1.1], [-1.0, 0.0, 0.0], 0.34, needles),
        ]),
        **branched("pine twig", "pine twig", [0.04, 0.02], bark, spray, [
            leaf([-0.05, 0.0, 0.8], [-1.0, 0.0, 0.05], 0.36, needles),
        ]),
    }


# Nine ends, as in the first tree drawn for this in Blender: each branch is as thick, and its copy as big, as it's long
NINE = [[-5, 0, 5], [0, 5, 5], [5, 0, 5], [0, -5, 5], [0, 0, 15], [-5, -5, 10], [5, 5, 10], [5, -5, 10], [-5, 5, 10]]


def maple():
    """Nine branches from one place, on a trunk"""
    bark, red = [0.42, 0.29, 0.25], [0.88, 0.34, 0.16]
    kinds = {}
    for kind, more in (("maple limb", []), ("maple twig", leaves(1, 0.26, red))):
        solids, copies = [], []
        for k, end in enumerate(NINE):
            at, long = [round(x / 15, 6) for x in end], math.hypot(*end) / 15
            radii = [round(0.035 * long, 5), round(0.014 * long, 5)]
            solids.append({"from": [0.0, 0.0, 0.0], "to": at, "radii": radii})
            scale = round(0.4 * long, 5)
            copies.append({"id": f"{k}", "kind": "maple twig", "position": at, "turn": toward(end), "scale": scale})
        kinds[kind] = {"solids": solids + more, "color": bark, "copies": copies}
    crown = {"id": "crown", "kind": "maple limb", "position": [0.0, 0.0, 0.7], "turn": turn(Z, 0.0), "scale": 1.2}
    trunk = {"from": [0.0, 0.0, 0.0], "to": [0.0, 0.0, 0.7], "radii": [0.075, 0.045]}
    return {"maple": {"solids": [trunk], "color": bark, "copies": [crown]}, **kinds}


# How far out the forest's trees stand, how many of them, and how many mounds
STAND, TREES, MOUNDS = 7.0, 44, 14
MOSSES = [[0.40, 0.50, 0.26], [0.50, 0.52, 0.28], [0.36, 0.45, 0.28], [0.50, 0.42, 0.29]]
# Its island, from the top: how far down each layer's middle is, how far out it goes, half how thick it is, its color
LAYERS = [
    (0.35, 8.0, 0.35, [0.44, 0.48, 0.29]), (1.1, 7.4, 0.55, [0.45, 0.37, 0.29]), (2.1, 6.1, 0.7, [0.50, 0.44, 0.37]),
    (3.2, 4.6, 0.8, [0.44, 0.39, 0.34]), (4.4, 3.0, 0.9, [0.49, 0.44, 0.39]),
]


def forest(seed):
    """Trees of a few kinds on an island, with low mounds of moss and of earth"""
    # Each tree where it's the farthest from all the others, of a few places tried
    chance = random.Random(seed)
    stands = []
    for _ in range(TREES):
        tried = []
        for _ in range(12):
            far, way = STAND * math.sqrt(chance.random()), chance.uniform(0.0, math.tau)
            at = (far * math.cos(way), far * math.sin(way))
            tried.append((min([math.dist(at, other) for other in stands], default=0.0), at))
        stands.append(max(tried)[1])
    copies = [{
        "id": f"tree {k + 1}", "kind": ["pine", "oak", "poplar", "maple"], "position": [round(x, 3), round(y, 3), 0.0],
        "turn": aside(chance.uniform(0.0, 5.0), chance.uniform(0.0, 360.0), chance.uniform(0.0, 360.0)),
        "scale": round(chance.uniform(0.9, 1.5), 3),
    } for k, (x, y) in enumerate(stands)]
    solids = [{"disk": [0.0, 0.0, -deep], "axis": Z, "radii": [far, thick], "color": color}
              for deep, far, thick, color in LAYERS]
    for k in range(MOUNDS):
        far, way = (STAND - 0.6) * math.sqrt(chance.random()), chance.uniform(0.0, math.tau)
        wide = chance.uniform(0.5, 1.6)
        solids.append({
            "disk": [round(far * math.cos(way), 3), round(far * math.sin(way), 3), 0.0], "axis": Z,
            "radii": [round(wide, 3), round(0.03 + 0.09 * (k + 1) / MOUNDS, 4)], "color": chance.choice(MOSSES),
        })
    solids.append({"from": [0.0, 0.0, -4.6], "to": [0.3, 0.2, -7.0], "radii": [1.9, 0.4], "color": [0.42, 0.37, 0.33]})
    kinds = {**pine(), **oak(), **poplar(), **maple(), "forest": {"solids": solids, "copies": copies}}
    return {"kinds": kinds, "home": "forest", "endless": False, "seed": seed}


def cantor(seed):
    # (a color a face, the low and the high along x, y and z; and a shade a corner)
    faces = [[0.55, 0.30, 0.12], [0.93, 0.62, 0.20], [0.20, 0.22, 0.52], [0.30, 0.62, 0.92], [0.42, 0.10, 0.30],
             [0.90, 0.32, 0.55]]
    corners = [[x, y, z] for x in (0, 2) for y in (0, 2) for z in (0, 2)]
    copies = [{
        "id": "".join(map(str, corner)), "kind": "cube", "position": [(place - 1) / 3 for place in corner],
        "turn": [1.0, 0.0, 0.0, 0.0], "scale": 1 / 3, "color": [round(1.0 - 0.05 * k, 2)] * 3,
    } for k, corner in enumerate(corners)]
    cube = {"whole": {"shape": "cube", "colors": faces}, "copies": copies}
    return {"kinds": {"cube": cube}, "home": "cube", "endless": True, "seed": seed}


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
    "forest": (forest, 1, ["9.6", "-3.8", "2.5"], [-9.6, 3.8, -1.5]),
    "cantor": (cantor, 1, ["0.03", "-0.02", "0.01"], [0.7, 0.6, 0.35]),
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
