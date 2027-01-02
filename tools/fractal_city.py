"""The fractal city as a map made of copies (tools/copies_map.py's "city"): a square of streets and towers, where every
window of a tower is a small tower that stands out of its wall, every roof holds a city of its own, and so do the
streets between them, and so on for ever.

A piece is a square a unit wide, its ground at z = 0, in CELLS by CELLS cells. What's built on it is boxes of whole
cells, and every cell of a wall, a roof or the ground that's left open holds a piece as big as the cell. A tower has two
colors, its walls' and its windows', and a window's windows have the next one: so a tower's all of a piece from far off,
and there's another color to be found in it from nearer.
"""

import itertools
import math

CELLS = 6
FINEST = 0.004
# The colors of walls (linear), each with the one of its windows: round the color wheel, a step at a time, so that a wall
# looks much the same from just before its windows are to be seen as from just after
WALLS = {
    "cream": ([0.84, 0.76, 0.62], "gold"),
    "gold": ([0.90, 0.60, 0.27], "brick"),
    "brick": ([0.64, 0.23, 0.13], "plum"),
    "plum": ([0.40, 0.19, 0.38], "glass"),
    "glass": ([0.13, 0.32, 0.54], "aqua"),
    "aqua": ([0.34, 0.63, 0.65], "cream"),
}
STREET = [0.16, 0.165, 0.18]
# A wall's windows, as they stand out of it by a cell: from where (x along the wall, y up), how wide and how high
WINDOWS = {
    "grid": [(0.5, 0.5, 2, 2), (3.5, 0.5, 2, 2), (0.5, 3.5, 2, 2), (3.5, 3.5, 2, 2)],
    "fins": [(0, 0, 1, 6), (2, 0, 1, 6), (4, 0, 1, 6)],
    "bands": [(0, 1, 6, 1), (0, 4, 6, 1)],
}
# What's built on a square: each box from where, how wide, deep and high (from where up, how far), which of a few colors
# it has and what its walls are like
BLOCKS = [
    [(1, 1, 2, 2, 0, 8, 0, "fins"), (4, 1, 2, 2, 0, 3, 1, "grid"), (1, 4, 2, 2, 0, 4, 2, "bands"),
     (4, 4, 2, 2, 0, 6, 3, "grid")],
    [(1, 1, 5, 5, 0, 1, 1, "bands"), (2, 2, 3, 3, 1, 4, 1, "grid"), (3, 3, 1, 1, 5, 6, 1, "fins")],
    [(1, 1, 2, 5, 0, 3, 3, "grid"), (4, 1, 2, 2, 0, 10, 0, "bands"), (4, 4, 2, 2, 0, 2, 2, "grid")],
    [(1, 1, 3, 3, 0, 5, 2, "bands"), (5, 1, 1, 3, 0, 7, 0, "fins"), (1, 5, 3, 1, 0, 2, 1, "grid"),
     (5, 5, 1, 1, 0, 4, 3, "grid")],
]
# Which of these is where on the whole, WIDE by WIDE squares
WIDE = 3
PLAN = [[0, 2, 3], [3, 1, 0], [2, 0, 1]]
# The low walls about what's open, in a shade of its color
LOW = [(1, 1, 4, 1), (4, 3, 1, 2), (1, 4, 1, 1)]
SHADE = 1.25


def kept(vector):
    return [round(x, 12) for x in vector]


def turn(x, y, z):
    """The turn (a quaternion, w first) that brings the axes to these three unit vectors along axes"""
    m = list(zip(x, y, z))
    squares = [1 + m[0][0] + m[1][1] + m[2][2], 1 + m[0][0] - m[1][1] - m[2][2], 1 - m[0][0] + m[1][1] - m[2][2],
               1 - m[0][0] - m[1][1] + m[2][2]]
    most = squares.index(max(squares))
    crossed = [[None, m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]],
               [None, None, m[0][1] + m[1][0], m[0][2] + m[2][0]], [None, None, None, m[1][2] + m[2][1]]]
    double = 2 * math.sqrt(squares[most])
    return [double / 4 if k == most else crossed[min(k, most)][max(k, most)] / double for k in range(4)]


def built(boxes, ground):
    """A square with boxes built on it (from x, y, z in cells, their sizes, their color, and the kinds their walls and
    their roofs hold), ground being the kinds its open ground holds"""
    solids, copies = [], []

    def hold(kinds, at, axes):
        copies.append({"id": f"{len(copies)}", "kind": kinds if len(kinds) > 1 else kinds[0], "position": kept(x / CELLS for x in at),
                       "turn": kept(turn(*axes)), "scale": 1 / CELLS})

    def within(box, at):
        return all(low < x < low + long for x, low, long in zip(at, box[0], box[1]))

    boxes = [([x - CELLS / 2, y - CELLS / 2, z], size, *rest) for (x, y, z), size, *rest in boxes]
    for low, size, color, walls, roofs in boxes:
        middle = [(a + s / 2) / CELLS for a, s in zip(low, size)]
        solids.append({"box": kept(middle), "half": kept(s / 2 / CELLS for s in size), "color": color})
        for way, out in itertools.product(range(3), (1, -1)):
            if way == 2 and out < 0:
                continue
            # (a wall's own up is up, and a roof's is y)
            z = [out if k == way else 0 for k in range(3)]
            y = [0, 1, 0] if way == 2 else [0, 0, 1]
            x = [y[1] * z[2] - y[2] * z[1], y[2] * z[0] - y[0] * z[2], y[0] * z[1] - y[1] * z[0]]
            for a, b in itertools.product(range(size[(way + 1) % 3]), range(size[(way + 2) % 3])):
                at = [0, 0, 0]
                at[way] = low[way] + (size[way] if out > 0 else 0)
                at[(way + 1) % 3] = low[(way + 1) % 3] + a + 0.5
                at[(way + 2) % 3] = low[(way + 2) % 3] + b + 0.5
                if not any(within(other, [p + 0.5 * q for p, q in zip(at, z)]) for other in boxes):
                    hold(roofs if way == 2 else walls, at, (x, y, z))
    for i, j in itertools.product(range(CELLS), repeat=2):
        at = [i + 0.5 - CELLS / 2, j + 0.5 - CELLS / 2, 0]
        if not any(within(other, [at[0], at[1], 0.5]) for other in boxes):
            hold(ground, at, ([1, 0, 0], [0, 1, 0], [0, 0, 1]))
    return {"solids": solids, "copies": copies}


def town(name):
    return [f"{name} {k}" for k in range(len(BLOCKS))]


def low(color, name):
    shade = kept(min(x * SHADE, 1.0) for x in color)
    return built([([x, y, 0], [w, d, 1], shade, [name], [name]) for x, y, w, d in LOW], [name])


def blocks(which, off, low):
    """What's built on a square whose open ground holds low, the colors those so many on"""
    names = list(WALLS)
    boxes = []
    for x, y, w, d, z, h, color, windows in BLOCKS[which]:
        name = names[(off + color) % len(names)]
        boxes.append(([x, y, z], [w, d, h], WALLS[name][0], [f"{name} {windows}"], town(name)))
    return built(boxes, [low])


def city(seed):
    kinds = {"street": low(STREET, "street")}
    for off, (name, (color, other)) in enumerate(WALLS.items()):
        kinds[name] = low(color, name)
        for k in range(len(BLOCKS)):
            kinds[f"{name} {k}"] = blocks(k, off + 1, name)
        for windows, places in WINDOWS.items():
            # (a window's own wall is flat on, its windows in it)
            boxes = [([x, y, 0], [w, h, 1], WALLS[other][0], [other], [f"{other} grid"]) for x, y, w, h in places]
            kinds[f"{name} {windows}"] = built(boxes, [name])
    for k in range(len(BLOCKS)):
        kinds[f"town {k}"] = blocks(k, 2 * k, "street")
    # The whole: squares side by side on a plate a cell thick, whose edge and underside are a wall with windows too
    copies = []
    for i, j in itertools.product(range(WIDE), repeat=2):
        at = [i - (WIDE - 1) / 2, j - (WIDE - 1) / 2]
        copies.append({"id": f"{i}{j}", "kind": f"town {PLAN[j][i]}", "position": [*at, 0.0],
                       "turn": [1.0, 0.0, 0.0, 0.0], "scale": 1.0})
        copies.append({"id": f"under{i}{j}", "kind": "glass grid", "position": [*at, -1 / CELLS],
                       "turn": kept(turn([1, 0, 0], [0, -1, 0], [0, 0, -1])), "scale": 1.0})
    for side, k in itertools.product(range(4), range(WIDE * CELLS)):
        sine, cosine = [0, 1, 0, -1][side], [1, 0, -1, 0][side]
        out, along = [cosine, sine, 0], [-sine, cosine, 0]
        aside = (k + 0.5) / CELLS - WIDE / 2
        copies.append({"id": f"edge{side}{k}", "kind": "glass bands", "position": kept(
            [out[0] * WIDE / 2 + along[0] * aside, out[1] * WIDE / 2 + along[1] * aside, -0.5 / CELLS]),
                       "turn": kept(turn(along, [0, 0, 1], out)), "scale": 1 / CELLS})
    plate = {"box": [0.0, 0.0, kept([-0.5 / CELLS])[0]], "half": kept([WIDE / 2, WIDE / 2, 0.5 / CELLS])}
    kinds["city"] = {"color": STREET, "solids": [plate], "copies": copies}
    return {"kinds": kinds, "home": "city", "endless": False, "seed": seed, "finest": FINEST}
