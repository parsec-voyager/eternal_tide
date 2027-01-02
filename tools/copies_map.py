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
- "forest": plants on a round island, one of a kind: a Queen Anne's lace in the middle, and a pine, an oak, a poplar and
  a maple round it. The forest has an edge; every plant in it goes on for ever.
- "pythagoras": the Pythagoras tree with cubes for its squares: on a cube's top two smaller ones stand as the squares on
  a right triangle's short sides do, the smaller turned a quarter round, to one side and the other by turns, and so on
  for ever, each size in the next of a wheel of colors. The first cube is the biggest.
- "horned": the Alexander horned sphere (tools/horned_sphere.py): a ball whose two horns reach for each other, split in
  two before they meet, and the two pairs likewise, and so on for ever, each size in the next of four colors.
- "city": a fractal city (tools/fractal_city.py): every window of a tower is a small tower, and every roof and street
  holds a city of its own, and so on for ever, each wall's windows in the next of six colors.
- "hoops": a ring and a horn bent round a third of a circle, nothing at its ends or about them, for the tests.
- "crystal": an ice crystal: a six-sided snowflake whose arms grow smaller arms, and spikes across its plane that hold
  smaller flakes (ice_crystal.py).
- "cathedral": a Gothic cathedral of round arches: halls whose windows and doors are smaller halls, and rose windows made
  of smaller rose windows (cathedral.py).
- "cantor": the Cantor cubes, a cube's eight corners each a third its size and made of its own eight, without a biggest:
  a kind with a whole shape and no solids. (The add-on's digit fractals, this one and the Sierpinski tetrahedron, need
  no making: a .fractal.json is read as one.)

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
import re
from decimal import Decimal, getcontext

from fractal_city import city
from horned_sphere import horned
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


def hoops(seed):
    about = {"axis": [0, 0, 1]}
    ring = {"bend": [0, 0, 0], **about, "from": [1, 0, 0], "degrees": 360, "radii": [0.1, 0.1], "color": [0.78, 0.63, 0.31]}
    horn = {"bend": [4, 0, 0], **about, "from": [5, 0, 0], "degrees": 120, "radii": [0.3, 0.2], "color": [0.31, 0.63, 0.78]}
    return {"kinds": {"hoops": {"solids": [ring, horn]}}, "home": "hoops", "endless": False, "seed": seed}


def toward(way):
    """The turn that takes a branch's own way, up, straight to another"""
    x, y, z = (part / math.hypot(*way) for part in way)
    size = math.sqrt((1 + z) ** 2 + x * x + y * y)
    return kept([(1 + z) / size, -y / size, x / size, 0.0])


def aside(lean, round_, twist=0.0):
    """The turn of a branch that leans so far that way round, itself turned about its own way first (degrees)"""
    return then(turn(Z, twist), then(turn(Y, lean), turn(Z, round_)))


def leaf(at, axis, size, color, thick=0.03):
    """A leaf: a thin disk"""
    way = [round(part / math.hypot(*axis), 4) for part in axis]
    at = [round(part, 4) for part in at]
    return {"disk": at, "axis": way, "radii": [size, round(thick * size, 5)], "color": color}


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


# Each of a plant's parts comes up this far round from the last, which is what makes its spirals (the golden angle)
GOLDEN = 180.0 * (3.0 - math.sqrt(5.0))
STALK, FROND, PETAL, CRIMSON = [0.50, 0.62, 0.32], [0.36, 0.54, 0.26], [0.90, 0.89, 0.85], [0.42, 0.04, 0.14]


def umbel(inner, outer, count, high, dome, thick, size, lean):
    """A kind that's an umbel: rays from one place, their ends in spirals on a low dome a unit wide (the first straight
    up, each after it a golden angle on and farther out). Each has a copy at its end, its own x outward: how big in the
    middle and at the rim, and how far leaning at the rim"""
    solids, copies = [], []
    for k in range(count):
        far, way = math.sqrt(k / (count - 0.5)), math.radians(GOLDEN * k)
        up = high + dome * (1.0 - far * far)
        across, along = far * math.cos(way), far * math.sin(way)
        # (a ray goes out before it goes up)
        bend = [round(x, 4) for x in (0.58 * across, 0.58 * along, 0.47 * up)]
        end = [round(x, 4) for x in (across, along, up)]
        radii = [thick, round(0.8 * thick, 5), round(0.4 * thick, 5)]
        solids += [{"from": [0.0, 0.0, 0.0], "to": bend, "radii": radii[:2]},
                   {"from": bend, "to": end, "radii": radii[1:]}]
        copies.append({
            "id": f"{k}", "kind": inner if far < 0.72 else outer, "position": end,
            "turn": aside(lean * far, GOLDEN * k % 360.0), "scale": round(size[0] + (size[1] - size[0]) * far, 4),
        })
    return {"solids": solids, "color": STALK, "copies": copies}


def petals(shape, color):
    """A floret's five petals: how far out the middle of each is and its radius, the first along its x"""
    made = []
    for k in range(5):
        (out, wide), way = shape[min(k, 5 - k)], math.radians(72.0 * k)
        across, along = math.cos(way), math.sin(way)
        # (a little cupped, and half as thick as a leaf)
        at, axis = [out * across, out * along, 0.12 * out], [-0.24 * across, -0.24 * along, 1.0]
        made.append(leaf(at, axis, wide, color, 0.015))
    return made


def bow(start, bend, end, t):
    """A point of a bowed stem that sets out from start toward the bend and ends at the end, t of the way (0 to 1)"""
    return [(1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(start, bend, end)]


def bowed(start, bend, end, thick, thin, steps=5):
    """Such a stem"""
    made, last = [], (start, thick)
    for k in range(1, steps + 1):
        at, now = bow(start, bend, end, k / steps), round(thick + (thin - thick) * k / steps, 4)
        at = [round(x, 4) for x in at]
        made.append({"from": last[0], "to": at, "radii": [last[1], now]})
        last = (at, now)
    return made


def lace():
    """Queen Anne's lace (Daucus carota): a head is an umbel of 55 rays, each with a small umbel of 34 florets, all in
    spirals, the outer florets with bigger petals on the outside; one floret in the middle of the head is dark red.
    Where the plant ends there, this one goes on: every floret holds a whole head"""
    head = {"id": "head", "kind": "lace head", "position": [0.0, 0.0, 0.03], "turn": turn(Z, 0.0), "scale": 0.40}
    even = [(0.56, 0.40)] * 3
    outer = [(0.82, 0.70), (0.62, 0.48), (0.46, 0.33)]
    umbels = umbel("lace floret", "lace ray", 34, 0.60, 0.16, 0.016, (0.14, 0.18), 34.0)
    heads = umbel("lace umbel", "lace umbel", 55, 0.80, 0.09, 0.011, (0.10, 0.145), 32.0)
    heads["copies"][0].update(kind="lace red", scale=0.062)
    # Its bracts, a ring of them under it, every other one smaller: a thin blade each, with thin lobes in pairs
    heads["copies"] += [{
        "id": f"bract {k + 1}", "kind": "lace bract", "position": [0.0, 0.0, 0.0], "scale": (0.62, 0.496)[k % 2],
        "turn": aside(100.0, 360.0 * k / 13),
    } for k in range(13)]
    blade = [[0.0, 0.0, 0.0], [0.02, 0.0, 0.5], [-0.06, 0.0, 1.0]]
    lobes = [{"from": a, "to": b, "radii": [0.016, 0.011]} for a, b in zip(blade, blade[1:])]
    for up, long in ((0.34, 0.42), (0.52, 0.36), (0.70, 0.24)):
        for side in (-1.0, 1.0):
            tip = [-0.03, round(0.5 * side * long, 4), round(up + 0.87 * long, 4)]
            lobes.append({"from": [0.01, 0.0, up], "to": tip, "radii": [0.011, 0.007]})
    # Its leaves: a stem, a pair of leaves at its tip and the rest of it going on
    pair = [(aside(5.0, 0.0), 0.78, True), (turn(X, 50.0), 0.42, True), (turn(X, -50.0), 0.42, True)]
    # The plant: a stem, three branches off it with a head each, and leaves at its foot and where the branches leave it
    foot, low, high, top = [0.0, 0.0, 0.0], [0.10, 0.04, 1.5], [-0.05, 0.10, 2.9], [0.06, 0.0, 4.3]
    solids = bowed(foot, [0.10, 0.0, 0.8], low, 0.095, 0.08) + bowed(low, [0.10, 0.08, 2.2], high, 0.08, 0.065)
    solids += bowed(high, [-0.20, 0.12, 3.6], top, 0.065, 0.05)
    copies = [{"id": "head", "kind": "lace head", "position": top, "turn": aside(6.0, 330.0), "scale": 2.0}]
    for name, start, bend, end, scale, (lean, way) in (
        ("low", low, [1.35, 0.85, 2.0], [1.75, 1.15, 3.35], 1.05, (16.0, 33.0)),
        ("high", high, [-1.15, 0.75, 3.3], [-1.55, 1.10, 4.45], 0.8, (20.0, 140.0)),
        ("late", low, [-0.75, -1.15, 1.8], [-1.0, -1.65, 2.95], 0.62, (24.0, 239.0)),
    ):
        solids += bowed(start, bend, end, 0.055, 0.03)
        copies.append({"id": name, "kind": "lace head", "position": end, "turn": aside(lean, way), "scale": scale})
    for k, (at, lean, way, scale) in enumerate([
        (foot, 52.0, 20.0, 0.48), (foot, 62.0, 75.0, 0.41), (foot, 48.0, 128.0, 0.45), (foot, 60.0, 180.0, 0.40),
        (foot, 50.0, 232.0, 0.47), (foot, 64.0, 282.0, 0.42), (foot, 54.0, 330.0, 0.44), (low, 50.0, 100.0, 0.34),
        (low, 52.0, 285.0, 0.32), (high, 48.0, 215.0, 0.24),
    ]):
        copies.append({"id": f"leaf {k + 1}", "kind": "lace leaf", "position": at, "turn": aside(lean, way),
                       "scale": scale})
    return {
        "lace": {"solids": solids, "color": STALK, "copies": copies},
        "lace head": heads, "lace umbel": umbels,
        "lace floret": {"solids": petals(even, PETAL), "color": PETAL, "copies": [head]},
        "lace ray": {"solids": petals(outer, PETAL), "color": PETAL, "copies": [head]},
        "lace red": {"solids": petals(even, CRIMSON), "color": CRIMSON, "copies": [head]},
        "lace bract": {"solids": lobes, "color": FROND},
        **branched("lace leaf", "lace leaf", [0.060, 0.052], FROND, pair),
    }


BARK, SPIKE, WOOD = [0.44, 0.40, 0.37], [0.19, 0.44, 0.27], [0.56, 0.38, 0.18]


def spike(name, held, radii, color):
    """A spike: a stiff leaf or a cone's scale, broad at its foot, with what's held on its tip, so big"""
    kind, scale = held
    tip = {"id": "tip", "kind": kind, "position": [0.0, 0.0, 0.97], "turn": turn(Z, 0.0), "scale": scale}
    steps = len(radii) - 1
    solids = [{"from": [0.0, 0.0, k / steps], "to": [0.0, 0.0, (k + 1) / steps], "radii": list(radii[k:k + 2])}
              for k in range(steps)]
    return {name: {"solids": solids, "color": color, "copies": [tip]}}


def puzzle():
    """A monkey puzzle tree (Araucaria araucana): a straight trunk ringed by the scars of the branches it lost, branches
    round it in fives, and all along them stiff leaves in spirals by the golden angle; round cones near the top, their
    scales in the same spirals. On the tip of every leaf a branch again, and on every scale's a cone"""
    # A branch's own x is down: it sinks a little, and its end comes up
    start, bend, end = [0.0, 0.0, 0.0], [0.17, 0.0, 0.55], [-0.06, 0.0, 1.0]
    leaves, scales = 55, 55
    shoot = {"solids": bowed(start, bend, end, 0.030, 0.014), "color": SPIKE, "copies": []}
    for k in range(leaves):
        t = (k + 0.8) / leaves
        ahead = [2 * (1 - t) * (b - a) + 2 * t * (c - b) for a, b, c in zip(start, bend, end)]
        x, _, z = (part / math.hypot(*ahead) for part in ahead)
        # (all the way round: across the branch, in the plane it bends in and out of it)
        way, lean = math.radians(GOLDEN * k), math.radians(62.0 - 40.0 * t**3)
        out = [math.cos(way) * z, math.sin(way), -math.cos(way) * x]
        axis = [math.sin(lean) * a + math.cos(lean) * b for a, b in zip(out, (x, 0.0, z))]
        at = [round(a + 0.015 * b, 4) for a, b in zip(bow(start, bend, end, t), out)]
        size = round(0.19 - 0.05 * t**2, 4)
        shoot["copies"].append({"id": f"{k}", "kind": "puzzle leaf", "position": at, "turn": toward(axis),
                                "scale": size})
    # A cone: its scales as even as the golden angle has them on a ball
    ball = {"solids": [{"from": [0.0] * 3, "to": [0.0] * 3, "radii": [0.8, 0.8]}], "color": WOOD, "copies": []}
    for k in range(scales):
        up, way = 1.0 - (2 * k + 1) / scales, math.radians(GOLDEN * k)
        level = math.sqrt(1.0 - up * up)
        axis = [level * math.cos(way), level * math.sin(way), up]
        ball["copies"].append({"id": f"{k}", "kind": "puzzle scale", "position": [round(0.72 * x, 4) for x in axis],
                               "turn": toward(axis), "scale": 0.46})
    high = 4.1
    trunk = [{"from": [0.0, 0.0, 0.0], "to": [0.02, 0.01, 2.0], "radii": [0.17, 0.12]},
             {"from": [0.02, 0.01, 2.0], "to": [0.0, 0.0, high], "radii": [0.12, 0.05]}]
    trunk += [{"disk": [0.0, 0.0, round(0.3 + 0.27 * k, 2)], "axis": Z, "radii": [round(0.18 - 0.007 * k, 4), 0.012]}
              for k in range(6)]
    whorls = [(2.0, 100.0, 1.55), (2.6, 92.0, 1.45), (3.15, 82.0, 1.25), (3.62, 68.0, 1.0), (3.97, 46.0, 0.75)]
    copies = [{"id": "top", "kind": "puzzle shoot", "position": [0.0, 0.0, high], "turn": turn(Z, 0.0), "scale": 0.6}]
    for k, (up, lean, long) in enumerate(whorls):
        for j in range(5):
            copies.append({
                "id": f"{k} {j}", "kind": "puzzle limb" if k < 1 else "puzzle shoot", "position": [0.0, 0.0, up],
                "turn": aside(lean, 72.0 * j + 36.0 * k), "scale": long,
            })
    for k, (up, out, way, size) in enumerate(((3.62, 0.62, 20.0, 0.17), (3.95, 0.42, 150.0, 0.15),
                                              (3.42, 0.80, 262.0, 0.16))):
        across, along = math.cos(math.radians(way)), math.sin(math.radians(way))
        at = [round(out * across, 4), round(out * along, 4), up + 0.45]
        trunk += [{**solid, "color": SPIKE} for solid in bowed([0.0, 0.0, up], [at[0], at[1], up], at, 0.035, 0.025)]
        copies.append({"id": f"cone {k + 1}", "kind": "puzzle cone", "position": at, "turn": aside(8.0, way),
                       "scale": size})
    # (a limb is a shoot with a pair at its sides, level with it)
    limb = [{"id": "on", "kind": "puzzle shoot", "position": [0.0, 0.0, 0.0], "turn": turn(Z, 0.0), "scale": 1.0}]
    limb += [{"id": side, "kind": "puzzle shoot", "position": [round(x, 4) for x in bow(start, bend, end, 0.38)],
              "turn": turn(X, lean), "scale": 0.55} for side, lean in (("left", 50.0), ("right", -50.0))]
    return {
        "puzzle": {"solids": trunk, "color": BARK, "copies": copies}, "puzzle limb": {"copies": limb},
        "puzzle shoot": shoot, "puzzle cone": ball,
        **spike("puzzle leaf", ("puzzle shoot", 0.19), (0.12, 0.02), SPIKE),
        **spike("puzzle scale", ("puzzle cone", 0.08), (0.44, 0.13, 0.035), WOOD),
    }


def dragon():
    """A dragon tree (Dracaena draco): a stout trunk that forks where it flowered, and each branch again, up into an
    umbrella; at every end a tuft of sword leaves, in spirals. In the heart of every tuft, where it would flower and
    fork next, a whole tree"""
    bark, sword, red = [0.62, 0.57, 0.50], [0.38, 0.55, 0.44], [0.70, 0.27, 0.17]
    # The forks' ends, level by level: how many, how far out the crown is there, how high its middle, how thick a branch
    levels = [(4, 0.55, 1.80, 0.155), (13, 1.15, 2.30, 0.110), (34, 1.90, 2.85, 0.070)]
    trunk = [0.0, 0.0, 1.25]
    solids, last = bowed([0.0, 0.0, 0.0], [0.08, 0.0, 0.6], trunk, 0.34, 0.24), [([0.0, 0.0], trunk)]
    for number, (count, wide, high, thick) in enumerate(levels):
        ends = []
        for k in range(count):
            far, way = math.sqrt((k + 0.5) / count), math.radians(GOLDEN * k + 50.0 * number)
            flat = [far * math.cos(way), far * math.sin(way)]
            end = [round(x, 4) for x in (wide * flat[0], wide * flat[1], high - 0.6 * wide / 1.95 * far * far)]
            # (out of the nearest end below, sideways first; narrow where it leaves it, as if tied off)
            _, foot = min(last, key=lambda other: math.dist(other[0], flat))
            bend = [0.35 * a + 0.65 * b for a, b in zip(foot[:2], end)] + [0.65 * foot[2] + 0.35 * end[2]]
            solids += bowed(foot, bend, end, round(0.8 * thick, 4), thick, 2)
            ends.append((flat, end))
        last = ends
    copies = [{"id": f"{k}", "kind": "dragon tuft", "position": end, "scale": 0.50,
               "turn": aside(38.0 * math.hypot(*flat), math.degrees(math.atan2(flat[1], flat[0])))}
              for k, (flat, end) in enumerate(last)]
    tuft = [{"from": [0.0, 0.0, 0.0], "to": [0.0, 0.0, 0.06], "radii": [0.13, 0.12], "color": red}]
    swords = 34
    for k in range(swords):
        lean, way = math.radians(112.0 - 78.0 * k / (swords - 1)), math.radians(GOLDEN * k)
        tip = [round(x, 4) for x in (math.sin(lean) * math.cos(way), math.sin(lean) * math.sin(way), math.cos(lean))]
        tuft.append({"from": [0.0, 0.0, 0.05], "to": tip, "radii": [0.050, 0.008]})
    heart = {"id": "heart", "kind": "dragon", "position": [0.0, 0.0, 0.12], "turn": turn(Z, 0.0), "scale": 0.11}
    return {"dragon": {"solids": solids, "color": bark, "copies": copies},
            "dragon tuft": {"solids": tuft, "color": sword, "copies": [heart]}}


# The forest's plants: one of each kind, where it stands and how big it is
STANDS = [
    ("lace", [0.0, 0.0], 1.25), ("maple", [6.524, 1.27], 1.362), ("poplar", [0.726, 6.452], 1.46),
    ("oak", [-6.119, -0.551], 1.438), ("pine", [2.132, -6.375], 1.435),
]
# (these are placed once the mounds are: so that whatever stood already stays as it was)
LATER = [("puzzle", [-4.2, -4.1], 1.25), ("dragon", [4.1, 4.0], 1.3)]
# How far out the plants may stand, and how many mounds there are
STAND, MOUNDS = 7.0, 14
MOSSES = [[0.40, 0.50, 0.26], [0.50, 0.52, 0.28], [0.36, 0.45, 0.28], [0.50, 0.42, 0.29]]
# Its island, from the top: how far down each layer's middle is, how far out it goes, half how thick it is, its color
LAYERS = [
    (0.35, 8.0, 0.35, [0.44, 0.48, 0.29]), (1.1, 7.4, 0.55, [0.45, 0.37, 0.29]), (2.1, 6.1, 0.7, [0.50, 0.44, 0.37]),
    (3.2, 4.6, 0.8, [0.44, 0.39, 0.34]), (4.4, 3.0, 0.9, [0.49, 0.44, 0.39]),
]


def forest(seed):
    """Plants on an island, one of a kind, with low mounds of moss and of earth"""
    chance = random.Random(seed)

    def planted(stands):
        return [{
            "id": kind, "kind": kind, "position": [*at, 0.0], "scale": scale,
            "turn": aside(chance.uniform(0.0, 5.0), chance.uniform(0.0, 360.0), chance.uniform(0.0, 360.0)),
        } for kind, at, scale in stands]

    copies = planted(STANDS)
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
    copies += planted(LATER)
    trees = {**lace(), **puzzle(), **dragon(), **pine(), **oak(), **poplar(), **maple()}
    kinds = {**trees, "forest": {"solids": solids, "copies": copies}}
    return {"kinds": kinds, "home": "forest", "endless": False, "seed": seed}


def evenly(hue, light=0.89, strong=0.12):
    """The linear color of a hue (degrees), each as light and as strong to the eye as any other (Oklab's numbers)"""
    a, b = strong * math.cos(math.radians(hue)), strong * math.sin(math.radians(hue))
    x = (light + 0.3963377774 * a + 0.2158037573 * b) ** 3
    y = (light - 0.1055613458 * a - 0.0638541728 * b) ** 3
    z = (light - 0.0894841775 * a - 1.2914855480 * b) ** 3
    return [round(min(max(part, 0.0), 1.0), 3) for part in (
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.7076147010 * z,
    )]


# How steep the Pythagoras tree's triangle is (degrees: the bigger cube cos 30 of the one it's on, the smaller half), and
# how many colors its wheel has (even: a generation's small cubes turn the other way than the next one's) from its first
# hue (degrees)
STEEP, WHEEL, FIRST = 30.0, 20, 30.0
# Nothing thinner is drawn (radians across): in its thick it has some 105,000 cubes all round so, near what the game draws
# at most. With more, those ahead would go away again as the drone flies on into the thick
FINEST = 0.0024


def pythagoras(seed):
    """A cube with two smaller ones on top, a kind a color. A cube goes on down into the one it's on, as far as the
    triangle between the two is high at its side, so nothing shows the sky under it"""
    c, s = math.cos(math.radians(STEEP)), math.sin(math.radians(STEEP))
    under = s / c
    tops = [
        ("big", [-0.5 + c * c / 2, 0.0, 1.0 + c * s / 2], -STEEP, c),
        ("small", [-0.5 + c * c + s * s / 2, 0.0, 1.0 + c * s / 2], 90.0 - STEEP, s),
    ]
    kinds = {}
    for k in range(WHEEL):
        copies = [{
            "id": name, "kind": f"cube{(k + 1) % WHEEL}", "position": [round(x, 15) for x in at], "scale": round(size, 15),
            "turn": then(turn(Z, 0.0 if name == "big" else 90.0 * (-1) ** k), turn(Y, lean)),
        } for name, at, lean, size in tops]
        kinds[f"cube{k}"] = {
            "solids": [{
                "box": [0.0, 0.0, round((1.0 - under) / 2, 15)], "half": [0.5, 0.5, round((1.0 + under) / 2, 15)],
                "color": evenly(FIRST + 360.0 * k / WHEEL),
            }],
            "copies": copies,
        }
    return {"kinds": kinds, "home": "cube0", "endless": False, "seed": seed, "finest": FINEST}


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


def crystal(seed):
    import ice_crystal
    return ice_crystal.crystal(seed)


def cathedral(seed):
    import cathedral as gothic
    return gothic.cathedral(seed)


# Each shape's rules by the seed, the seed if none's given, where it's seen from at the start: the place, and the way
# there; and what its sky has in place of the exported map's, if anything
SHAPES = {
    "fork": (fork, 1, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3]),
    "climb": (climb, 2, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3]),
    "odd": (odd, 4, ["1.1", "-2.9", "1.3"], [-1.0, 2.9, -0.3]),
    "forest": (forest, 1, ["3.9", "-3.6", "10.1"], [-3.9, 3.6, -4.6]),
    "city": (city, 1, ["2.35", "1.95", "1.85"], [-2.35, -1.95, -1.42]),
    "horned": (horned, 1, ["0.9", "-3.3", "2.2"], [-0.42, 3.3, -1.1]),
    "pythagoras": (pythagoras, 1, ["-3.0", "3.2", "2.0"], [0.9, -3.4, -0.05]),
    "hoops": (hoops, 1, ["2.5", "-4.5", "2.0"], [0.0, 4.5, -2.0]),
    "crystal": (crystal, 1, ["0.72", "-0.72", "0.42"], [-0.72, 0.72, -0.44], {"color": [0.004, 0.012, 0.05]}),
    "cathedral": (cathedral, 1, ["2.1", "-2.0", "1.75"], [-1.9, 2.6, -0.45],
                  {"color": [0.012, 0.020, 0.080], "sun": {"color": [1.0, 0.86, 0.68]}}),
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


def own_sky(sky, own={}):
    """A sky, what a shape has of its own in place of what's there, the sun's numbers one by one"""
    return {**sky, **{name: {**sky[name], **to} if isinstance(to, dict) else to for name, to in own.items()}}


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
    make, seed, center, ahead, *sky = SHAPES[a.shape]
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
        "center": [f"{x:f}" for x in center], "unit": unit, "camera": [0.0, 0.0, 0.0],
        "sky": own_sky(exported["sky"], *sky),
        "config": exported.get("config"),
        "configs": exported["configs"], "scene": exported["scene"], "rig": rig,
    }
    with open(a.out, "w") as file:
        # (a list of numbers on a line of its own)
        text = json.dumps(data, indent=1)
        file.write(re.sub(r"\[[^][{}\"]*\]", lambda numbers: " ".join(numbers[0].split()), text))


if __name__ == "__main__":
    main()
