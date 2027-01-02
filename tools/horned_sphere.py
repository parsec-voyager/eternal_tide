"""The Alexander horned sphere as a map made of copies (tools/copies_map.py's "horned"): a ball with two horns that
reach for each other, each split in two before they meet, linked like a chain's rings, and in the gap between either
pair the same again, smaller, and so on for ever.

A piece is a gate: what's between two horns' ends, a unit to either side of its middle. Either horn forks into two
prongs, one horn's up and down, the other's to the sides, and a pair's tips come round to face each other across a
smaller gate. A prong is two bends, one way and then farther the other, and gets thinner by the same share of every
length, so the whole horn runs on without a seam however deep it's followed.
"""

import math

LAPIS, TURQUOISE, SAFFRON, ROSE = [0.16, 0.28, 0.66], [0.20, 0.71, 0.70], [0.95, 0.70, 0.22], [0.86, 0.36, 0.45]
CREAM = [0.93, 0.90, 0.84]

# A gate: how far from its middle the two smaller ones are and how big, how thick a horn is where it forks, how far a
# prong bends before it bends back (degrees), and how far a gate is turned round its own way in the next. So no horn is
# nearer another than a third of how thick it is, and it's as far to the one in front as to those beside it
OFF, SCALE, THICK, BEND, ROLL = 0.29, 0.36, 0.15, 98.0, 45.0
# The sphere's radius is 1. Its two horns: the gate between them, how round the arc is they come to it by, how far short
# of straight down they end on the sphere (degrees), how round the corner is where they come out of it, and how many
# cones that's cut in
GATE, ARC, SHORT, CORNER, CONES = 0.95, 0.95, 12.5, 0.35, 21


def kept(vector):
    return [round(x, 15) for x in vector]


def bend(start, middle, axis, degrees, radii, color=None):
    solid = {"bend": kept(middle), "axis": kept(axis), "from": kept(start), "degrees": round(degrees, 12),
             "radii": kept(radii)}
    return {**solid, "color": color} if color else solid


def prong():
    """One prong of the horn that comes from the left, in the plane of x and y: its two bends, each where it starts, its
    circle's middle, its axis, how far it goes round, and how thick it is at its ends; and how much thinner it gets by
    the unit"""
    lean = math.radians(BEND)
    # (two circles that touch: the first touches the horn's way at -1, the second ends over the smaller gate's end)
    both = (SCALE + OFF + 1) / (1 + math.sin(lean) - math.cos(lean))
    second = OFF + 1 - both * math.sin(lean)
    first = both - second
    long = [first * lean, second * (lean + math.pi / 2)]
    between = THICK + (SCALE - 1) * THICK * long[0] / sum(long)
    meet = [-1 + first * math.sin(lean), first * (1 - math.cos(lean)), 0.0]
    far = [meet[0] + second * math.sin(lean), meet[1] - second * math.cos(lean), 0.0]
    return [
        ([-1.0, 0.0, 0.0], [-1.0, first, 0.0], [0.0, 0.0, 1.0], BEND, [THICK, between]),
        (meet, far, [0.0, 0.0, -1.0], BEND + 90, [between, SCALE * THICK]),
    ], (1 - SCALE) * THICK / sum(long)


def gate(held, left, right):
    """What's between two horns' ends, held being the kind in its two gaps, and the horns' colors"""
    def opposite(v):
        # (half a turn about the horn's own way)
        return [v[0], -v[1], -v[2]]

    def across(v):
        # (half a turn about the way between y and z: the horn from the right is the one from the left, turned so)
        return [-v[0], v[2], v[1]]

    solids = []
    for start, middle, axis, degrees, radii in prong()[0]:
        for turned, color in [(lambda v: v, left), (opposite, left), (across, right), (lambda v: across(opposite(v)), right)]:
            solids.append(bend(turned(start), turned(middle), turned(axis), degrees, radii, color))
    # (a smaller gate's own way, x, is y between the left horn's prongs, and z between the right one's)
    half = math.radians(ROLL) / 2
    left_turn = product([0.5, 0.5, 0.5, 0.5], [math.cos(half), math.sin(half), 0.0, 0.0])
    right_turn = product([0.0, 0.0, math.sqrt(0.5), math.sqrt(0.5)], left_turn)
    return {"solids": solids, "copies": [
        {"id": "left", "kind": held, "position": [OFF, 0.0, 0.0], "turn": kept(left_turn), "scale": SCALE},
        {"id": "right", "kind": held, "position": [-OFF, 0.0, 0.0], "turn": kept(right_turn), "scale": SCALE},
    ]}


def product(p, q):
    """The turn that's q and then p (quaternions, w first)"""
    (a, b, c, d), (e, f, g, h) = p, q
    return [
        a * e - b * f - c * g - d * h, a * f + b * e + c * h - d * g, a * g - b * h + c * e + d * f,
        a * h + b * g - c * f + d * e,
    ]


def sphere(held):
    """The ball and its two horns, and the first gate over it"""
    whole = math.radians(180 - SHORT)
    # Round from a gate's end (ARC from the arc's middle, straight up), out and down, to where the horn's way goes
    # straight on to the ball's middle
    at = [-GATE - ARC * math.sin(whole), ARC * math.cos(whole)]
    way = [math.cos(whole), math.sin(whole)]
    long = at[0] / way[0]
    high = long * way[1] - at[1]
    # (as thick at the gate as that's horns are there, and getting thinner as they do)
    tip, sine = GATE * THICK, prong()[1]
    foot = tip + sine * ARC * whole
    # The corner at its foot: round about a ring that touches the ball and the horn, as cones each touching it. How thick
    # the horn would be if it went on getting thinner no more, where it comes nearest to the ring: found by going round
    last, thin = math.asin(sine), foot
    for _ in range(50):
        ring = math.sqrt((1 + CORNER) ** 2 - (thin + CORNER) ** 2)
        along, out = ring - CORNER * sine, thin + CORNER * (1 - math.cos(last))
        ends = along - out * math.tan(last)
        thin += foot + sine * (long - ends) - out / math.cos(last)
    first = math.atan2(ring, thin + CORNER)
    corner = []
    for k in range(CONES + 1):
        angle = last + (first - last) * (1 - k / CONES)
        along, out = ring - CORNER * math.sin(angle), thin + CORNER * (1 - math.cos(angle))
        # (the ball inside the horn whose skin touches the ring there)
        corner.append((along - out * math.tan(angle), out / math.cos(angle)))
    assert ends < long, "the corner at a horn's foot goes on into its bend"
    solids = [{"from": [0.0, 0.0, 0.0], "to": [0.0, 0.0, 0.0], "radii": [1.0, 1.0]}]
    for side in (1, -1):
        cones = [*corner, (long, foot)]
        for (a, first), (b, second) in zip(cones, cones[1:]):
            ends = [kept([side * way[0] * x, 0.0, way[1] * x]) for x in (a, b)]
            solids.append({"from": ends[0], "to": ends[1], "radii": kept([first, second])})
        # (from its foot round to the gate, which is straight up from the arc's middle)
        start = [side * way[0] * long, 0.0, way[1] * long]
        solids.append(bend(start, [-side * GATE, 0.0, high], [0.0, side, 0.0], 180 - SHORT, [foot, tip]))
    copies = [{"id": "gate", "kind": held, "position": [0.0, 0.0, round(high + ARC, 15)], "turn": [1.0, 0.0, 0.0, 0.0],
               "scale": GATE}]
    return {"solids": solids, "color": CREAM, "copies": copies}


def horned(seed):
    """Each size in the next of four colors, its two horns two apart"""
    wheel = [LAPIS, TURQUOISE, SAFFRON, ROSE]
    kinds = {"sphere": sphere("gate0")}
    for k, color in enumerate(wheel):
        kinds[f"gate{k}"] = gate(f"gate{(k + 1) % 4}", color, wheel[(k + 2) % 4])
    return {"kinds": kinds, "home": "sphere", "endless": False, "seed": seed}
