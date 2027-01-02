"""The solid fractals that are lists of steps (the engine's march::steps) a map file holds itself: SHAPES, each what
march_map.py puts in the file. spec/maps-and-hosts.md has the fields, docs/research.md where the shapes come from.

- "truncated_octahedron": 24 copies of itself, a third as big, one in each of its corners. They overlap: its faces are
  walls with holes, and in the middle there's a room. (At a quarter the copies only touch, and it's thin as a net.)
- "dodecahedron_flake": 20 copies, one in each corner, as big as just touch at their own corners.
- "apollonian_gasket": balls packed so that every gap between them holds another that touches all about it, without end;
  but every two that would touch meet at an angle of pi / 7 instead, so there's a round hole between them where they
  would: each ball is hollow, and there's a way into it.
- "jerusalem_cube": a cube (E. Baird, 2011) with a cross cut through it from each side: what's left is 8 cubes in its
  corners and between them, in the middles of its edges, 12 as much smaller again, each like the whole.
- "kleinian_halls": endless rooms, a unit out to each wall, and about every second corner of them a ball that space is
  turned inside out in, over and over: what's left is vaults with round windows, into smaller ones.
"""

import math

PHI = (1.0 + math.sqrt(5.0)) / 2.0

# A cube's mirrors, and those between its three ways: into one 48th of it
SIDES = [["mirror", 1, 0, 0, 0], ["mirror", 0, 1, 0, 0], ["mirror", 0, 0, 1, 0]]
ORDER = [["mirror", 1, -1, 0, 0], ["mirror", 1, 0, -1, 0], ["mirror", 0, 1, -1, 0]]


def flake(mirrors, corner, scale):
    """Copies of itself in all the corners that the mirrors take to this one, each 1 / scale of it. Colored by its holes:
    what's so far in from a copy's outside is the wall of one"""
    within = math.hypot(*corner)
    return {
        "steps": [*mirrors, ["scale", scale], ["shift", *((1.0 - scale) * x + 0.0 for x in corner)]],
        "within": within, "coloring": ["inside", round(0.72 * within, 3)],
    }


def dodecahedron_flake():
    # Seven mirrors of its symmetry and one of them again, in this order, take any point into the same 120th of it (found
    # by trying them all: no seven do)
    a, b = PHI / 2.0, (1.0 - PHI) / 2.0
    mirrors = [(a, b, -0.5), (b, -0.5, a), (a, b, -0.5), (0.0, 1.0, 0.0), (-0.5, a, -b)]
    return flake([*SIDES, *(["mirror", *way, 0] for way in mirrors)], (1.0, 1.0, 1.0), 2.0 + PHI)


def ball(center, radius):
    """Space turned inside out in a ball (but for its middle thousandth, or a point there would go out without end)"""
    there, back = ["shift", *(-x for x in center)], ["shift", *center]
    fold = ["ball", 0.001 * radius, radius]
    return [there, fold, back] if any(center) else [fold]


def apollonian_gasket(meeting=7):
    # Four balls about a fifth in the middle and a sixth about them all. Its symmetry is that of the four's tetrahedron,
    # of a ball about the middle that takes the sixth to the fifth, and of the ball through the places where three of
    # the four and the sixth touch. Two that touch are at an angle of 0 (pi / infinity), and the last two mirrors at pi / 6;
    # at less they don't, by the smaller of the two mirrors made smaller
    r = math.sqrt(6.0) - 2.0
    off = 3.0 * r / (4.0 - r)
    across = 1.0 - off
    square, leaning = across**2 - off**2, across * math.cos(math.pi / meeting)
    middle = leaning - math.sqrt(leaning**2 - square)
    ends = [off + across**2 / (x - off) for x in (middle, -middle)]
    center, radius = sum(ends) / 2.0, abs(ends[0] - ends[1]) / 2.0
    tetrahedron = [["mirror", -1, -1, 0, 0], ["mirror", -1, 0, -1, 0], ["mirror", 0, -1, -1, 0]]
    steps = [*tetrahedron, *ball([center / math.sqrt(3.0)] * 3, radius), *ball([0.0] * 3, middle)]
    marks, within = settled_by(steps, ORDER, 24)
    return {"steps": steps, "within": within, "settles": {"steps": ORDER, "marks": marks}, "coloring": ["grown", 3]}


def kleinian_halls(meeting=5):
    # (the ball meets the walls at pi / 5)
    steps = [["rooms", 1], *ball([0.0] * 3, 1.0 / math.cos(math.pi / meeting))]
    marks, _ = settled_by(steps, [*SIDES, *ORDER], 16)
    return {
        "steps": steps, "settles": {"steps": [*SIDES, *ORDER], "marks": marks}, "coloring": ["grown", 6],
        # (stone, and glass)
        "palette": [[0.95, 0.85, 0.66], [0.13, 0.60, 0.62], [0.90, 0.38, 0.36], [0.30, 0.30, 0.78]],
    }


def jerusalem_cube():
    # The corner cubes are s of the whole and those on the edges s^2, and two of the one and one of the other make up an
    # edge: 2 s + s^2 = 1. Put in order, x the largest, the point is by the edge cube if it's under the corner one (z < s^2)
    # and nearer to the one's side than to the other's bottom. That one is the corner cube's own corner cube, by it,
    # mirrored: it sleeps a round and then goes on as that does.
    s = math.sqrt(2.0) - 1.0
    awake = [["awake", 1, 0, 0, 0], ["awake", 0, 1, 0, 0], ["mirror", 0, 0, 1, 0]]
    edge = ["sleep", 0, 0, 1, -s * s, 0, -1, 1, 1.0 - 3.0 * s * s]
    scale = 1.0 / s
    return {
        "steps": [*awake, *ORDER, edge, ["scale", scale], ["shift", *[1.0 - scale] * 3]],
        "within": math.sqrt(3.0), "coloring": ["inside", 1.2],
    }


SHAPES = {
    "truncated_octahedron": lambda: flake([*SIDES, *ORDER], (2.0, 1.0, 0.0), 3.0),
    "dodecahedron_flake": dodecahedron_flake, "apollonian_gasket": apollonian_gasket,
    "kleinian_halls": kleinian_halls, "jerusalem_cube": jerusalem_cube,
}


def settled_by(steps, mirrors, count):
    """The marks of steps that only mirror and turn balls inside out (the engine's Settling): points of their fractal,
    put through the mirrors, by which any point that has settled is told how far it is from the fractal. And how far from
    the middle the fractal goes. Needs numpy"""
    import numpy as np

    rng = np.random.default_rng(1)

    def fold(z, steps):
        """A round of the steps, and which points a ball turned"""
        turned = np.zeros(len(z), bool)
        for name, *n in steps:
            if name == "mirror":
                way, past = np.array(n[:3], float), np.minimum(z @ n[:3] + n[3], 0.0)
                z = z - np.outer(past, 2.0 * way / (way @ way))
            elif name == "rooms":
                z = n[0] - np.abs((z + n[0]) % (4.0 * n[0]) - 2.0 * n[0])
            elif name == "shift":
                z = z + n
            else:
                square = (z * z).sum(1)
                inside = square < n[1] ** 2
                z = np.where(inside[:, None], z * (n[1] ** 2 / np.maximum(square, 1e-30))[:, None], z)
                turned |= inside
        return z, turned

    # The mirrors and balls, each as what it does to points and how much it stretches there: many of them one after the
    # other, at random, take a small ball of points to ever smaller ones, which end at the fractal
    def turned_out(z, c, r):
        by = r * r / ((z - c) ** 2).sum(1)
        return c + (z - c) * by[:, None], by

    def mirrored(z, way, offset):
        return z - np.outer(z @ way + offset, 2.0 * way / (way @ way)), 1.0

    does, center = [], np.zeros(3)
    for name, *n in steps:
        if name == "shift":
            center = center - n
        elif name == "ball":
            does.append(lambda z, c=center, r=n[1]: turned_out(z, c, r))
        else:
            ways = [(n[:3], n[3])] if name == "mirror" else [(s * row, n[0]) for row in np.eye(3) for s in (1.0, -1.0)]
            does += [lambda z, w=np.array(way, float), o=offset: mirrored(z, w, o) for way, offset in ways]
    z = rng.uniform(0.1, 0.3, (40000, 3))
    last, size, points = np.zeros(len(z), int), np.ones(len(z)), []
    for turn in range(150):
        last = (last + rng.integers(1, len(does), len(z))) % len(does)
        for k, do in enumerate(does):
            z[last == k], by = do(z[last == k])
            size[last == k] *= by
        if turn >= 130:
            points.append(z[(size < 1e-6) & ((z * z).sum(1) < 9.0)])
    points = np.concatenate(points)
    within = float(np.sqrt((points * points).sum(1).max()))
    points = np.unique(fold(points, mirrors)[0].round(9), axis=0)
    # Places where a point settles, as the steps leave it
    settled = rng.uniform(-1.6, 1.6, (1500, 3))
    for _ in range(200):
        settled, turned = fold(settled, steps)
        if not turned.any():
            break
    settled = fold(settled, mirrors)[0]
    nearest = [int(((points - z) ** 2).sum(1).argmin()) for z in settled]
    far = np.sqrt(((settled - points[nearest]) ** 2).sum(1))
    # The nearest point to the place told worst by those there are, and so on
    told, marks = np.full(len(settled), np.inf), []
    for _ in range(count):
        mark = points[nearest[int((told / far).argmax())]]
        marks.append([float(x) for x in mark])
        told = np.minimum(told, np.sqrt(((settled - mark) ** 2).sum(1)))
    worst = float((told / far).max())
    assert worst < 1.05, f"{count} marks leave a place told {worst:.2f} times too far"
    return marks, math.ceil(1e4 * within) / 1e4
