"""The Gothic cathedral (tools/copies_map.py has it among its shapes): halls whose windows and doors are smaller halls,
and rose windows made of smaller rose windows.

x goes to the right, y on into the building and z up; a hall is 1 wide, a window too, and a rose reaches 1 from its
middle. Arches, ribs and rings are parts of circles, and each side of a pointed arch is one about the other's foot.

No two flat sides of different colors may lie in one plane where that's seen: they'd flicker there. So a floor goes on
under its walls, its tiles end short of its edges, and posts go down into it.
"""
import math

from copies_map import X, Y, Z, turn

ONE, EAST, NORTH = [1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]
SIDES = ((-1, "left"), (1, "right"))

STONE, PALE, HONEY, TILE = [0.84, 0.76, 0.63], [0.97, 0.92, 0.82], [0.83, 0.58, 0.33], [0.36, 0.15, 0.17]
# The stone of the chapels to the left and to the right, as if in the evening sun and in the shade
WARM, COOL = [0.90, 0.68, 0.60], [0.60, 0.72, 0.88]
RUBY, COBALT, GOLD, TEAL, VIOLET = (
    [0.84, 0.12, 0.20], [0.12, 0.28, 0.80], [0.98, 0.70, 0.16], [0.08, 0.60, 0.56], [0.52, 0.24, 0.74])

# How high a hall's arches spring, how much higher their tops are, and how long a bay is
SPRING, RISE, BAY = 1.0, math.sqrt(3) / 2, 0.5
TOP = SPRING + RISE
# How thick a hall's arches are, half of it
RIB = 0.028
# At a chapel's end: how wide its two big windows are and how high they stand, the middle of the rose over them, and how
# far that reaches (so far that it's whole in the arch round it); and how wide the door under them is. These say how many
# pieces there are to see at once, as do the small roses' spokes and a window's bars: a headset is given 80,000 at the most
WINDOW, SILL = 0.44, 0.54
ROSE, REACH = SPRING + 0.541, 0.227
DOOR = 0.25


def plus(a, b, by=1.0):
    return [x + by * y for x, y in zip(a, b)]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def kept(numbers):
    return [round(float(x), 6) for x in numbers]


def tinted(solid, color):
    return [{**solid, "color": color} if color else solid]


def cone(a, b, first, second=None, color=None):
    """A round bar from one point to another, so thick at each (half of it)"""
    return tinted({"from": kept(a), "to": kept(b), "radii": kept([first, second or first])}, color)


def box(low, high, color=None):
    middle, half = ([(b + way * a) / 2 for a, b in zip(low, high)] for way in (1, -1))
    return tinted({"box": kept(middle), "half": kept(half)}, color)


def post(x, y, wide, low, high, color=None):
    return box([x - wide, y - wide, low], [x + wide, y + wide, high], color)


def bend(middle, axis, start, degrees, thick, color=None):
    """A round bar along a part of a circle"""
    solid = {"bend": kept(middle), "axis": kept(axis), "from": kept(start), "degrees": round(degrees, 6)}
    return tinted({**solid, "radii": kept([thick] * 2)}, color)


def ring(middle, far, thick, color=None):
    return bend(middle, NORTH, plus(middle, EAST, far), 360.0, thick, color)


def half_arch(foot, across, up, half, high, thick, color=None):
    """From its foot straight up at first, and round to its top, half across and high up"""
    far = (half * half + high * high) / (2 * half)
    degrees = math.degrees(math.atan2(high, far - half))
    return bend(plus(foot, across, far), cross([-x for x in across], up), foot, degrees, thick, color)


def arch(middle, across, wide, thick, color=None, up=Z, high=None, legs=0.0):
    """A pointed arch about a middle at the height it springs, on legs so long"""
    solids = []
    for way in (1, -1):
        foot = plus(middle, across, -way * wide / 2)
        solids += half_arch(foot, [way * x for x in across], up, wide / 2, high or wide * RISE, thick, color)
        if legs:
            solids += cone(plus(foot, up, -legs), foot, thick, color=color)
    return solids


def copy(name, kind, at, scale, turned=ONE, color=None, mirror=False):
    spot = {"id": name, "kind": kind, "position": kept(at), "turn": list(turned), "scale": round(scale, 6)}
    return {**spot, **({"color": color} if color else {}), **({"mirror": True} if mirror else {})}


def pier(x, y, thick, shafts=6):
    """A column of thin shafts about a thick one, on a square foot and under a square head"""
    solids = post(x, y, 1.9 * thick, -0.005, 0.07, PALE) + cone([x, y, 0.06], [x, y, SPRING - 0.06], thick)
    for k in range(shafts):
        angle = 2 * math.pi * (k + 0.5) / shafts
        u, v = x + 1.15 * thick * math.cos(angle), y + 1.15 * thick * math.sin(angle)
        solids += cone([u, v, 0.07], [u, v, SPRING - 0.06], 0.36 * thick)
    solids += cone([x, y, SPRING - 0.13], [x, y, SPRING - 0.05], thick, 1.7 * thick, PALE)
    return solids + post(x, y, 2.0 * thick, SPRING - 0.05, SPRING - 0.015, PALE)


def rose(lights, thick, deep, middle, colors):
    """A rose window that looks along -y: round lights about a middle one, each a smaller rose, the middle set back, so
    that it's a funnel of roses. Without a kind for its middle that's a ring"""
    sine = math.sin(math.pi / lights)
    light = sine / (1 + sine)
    hub = 0.97 * (1 - 2 * light)
    solids, copies = ring([0, 0, 0], 1.0, thick, colors[0]), []
    if middle:
        solids += ring([0, 0.6 * thick, 0], 1.0 + 1.1 * thick, 0.5 * thick, PALE)
        copies.append(copy("middle", middle, [0, deep, 0], hub, color=colors[1]))
    else:
        solids += ring([0, deep, 0], hub, 0.5 * thick, colors[1])
    spoke, size = (1.0, 0.95) if middle else (0.4, 0.85)
    for k in range(lights):
        angle, between = (2 * math.pi * (k + x) / lights + math.pi / 2 for x in (0.5, 0.0))
        out, far = [math.cos(between), 0, math.sin(between)], 1 - light
        solids += cone(out, plus([0, deep, 0], out, hub), 0.55 * spoke * thick, 0.35 * spoke * thick, PALE)
        copies.append(copy(
            f"light {k + 1}", "small rose", [far * math.cos(angle), 0.1 * deep, far * math.sin(angle)], size * light,
            turn(Y, 90 - math.degrees(angle)), colors[2 + k % (len(colors) - 2)]))
    return {"solids": solids, "color": STONE, "copies": copies}


def tracery():
    """A window of bars alone: two smaller ones in it and a rose in its head"""
    solids = arch([0, 0, SPRING], EAST, 1.0, 0.030, PALE, legs=SPRING)
    solids += cone([0, 0.02, 0], [0, 0.02, SPRING + 0.12], 0.026) + cone([-0.5, 0.02, 0], [0.5, 0.02, 0], 0.026)
    copies = [copy(name, "tracery", [0.235 * side, 0.02, SILL], 0.44) for side, name in SIDES]
    return {"solids": solids, "color": STONE,
            "copies": copies + [copy("rose", "small rose", [0, 0.03, ROSE], 1.02 * REACH)]}


def floor(low, high, across, along, first=0):
    """Tiles by turns, so many each way, on pale stone"""
    (x, y), (to_x, to_y) = low, high
    wide, long, hair = (to_x - x) / across, (to_y - y) / along, 0.002
    solids = box([x - 0.02, y, -0.03], [to_x + 0.02, to_y, 0.0], PALE)
    for a in range(across):
        for b in range(along):
            if (a + b + first) % 2 == 0:
                solids += box([x + a * wide + hair, y + b * long + hair, -0.02],
                              [x + (a + 1) * wide - hair, y + (b + 1) * long - hair, 0.004], TILE)
    return solids


def hall(bays, rib, walls):
    """Arches over so many bays, ribs from pier to pier and a floor; and maybe walls, with windows over them"""
    long, solids, copies = BAY * bays, floor([-0.5, 0.0], [0.5, BAY * bays], 3, bays), []
    for k in range(bays + 1):
        y, end = BAY * k, k in (0, bays)
        solids += arch([0, y, SPRING], EAST, 1.0, rib * (1.3 if end else 1.0), PALE)
        for way in (-1, 1):
            solids += arch([0, y + 1.1 * way * rib, SPRING], EAST, 1.0 - 2.0 * rib, 0.42 * rib)
            solids += pier(0.5 * way, y, rib * (1.45 if end else 1.2))
    half = math.hypot(0.5, BAY / 2)
    for k in range(bays):
        y = BAY * (k + 0.5)
        # (the ribs from corner to corner, as high as the arches)
        for u in (-1, 1):
            for v in (-1, 1):
                solids += half_arch([0.5 * u, y + BAY / 2 * v, SPRING], [-0.5 * u / half, -BAY / 2 * v / half, 0], Z,
                                    half, RISE, 0.55 * rib, HONEY)
        for side, name in SIDES:
            solids += arch([0.5 * side, y, SPRING], NORTH, BAY, 0.9 * rib)
            if walls:
                copies.append(copy(
                    f"window {k + 1} {name}", "tracery", [0.5 * side, y, 0.56], 0.44, turn(Z, -90.0 * side)))
    for side, _ in SIDES if walls else ():
        x = 0.5 * side
        solids += box([x - 0.018, 0.01, -0.01], [x + 0.018, long - 0.01, 0.53])
        solids += box([x - 0.03, 0.01, 0.53], [x + 0.03, long - 0.01, 0.56], PALE)
    return solids + cone([0, 0, TOP], [0, long, TOP], 0.55 * rib, color=HONEY), copies


def chapel():
    """A hall whose end is a window: two lights side by side and a door under them, each a hall again, and a rose"""
    solids, copies = hall(3, RIB, True)
    y = BAY * 3
    solids += box([-0.5, y - 0.03, SILL - 0.06], [0.5, y + 0.03, SILL], PALE)
    for (side, name), color in zip(SIDES, (WARM, COOL)):
        copies.append(copy(name, "chapel", [0.25 * side, y, SILL], WINDOW, color=color, mirror=side < 0))
        copies.append(copy(f"niche {name}", "tracery", [0.29 * side, y, 0], DOOR))
        copies.append(copy(f"corner {name}", "small rose", [0.315 * side, y, SPRING + 0.403], 0.049))
    copies += [copy("rose", "rose", [0, y, ROSE], REACH), copy("door", "chapel", [0, y, 0], DOOR)]
    return {"solids": solids, "color": STONE, "copies": copies}


def spire():
    """A stage of an open spire of eight sides, and the next one on it"""
    solids, copies, high, less = [], [], 1.5, 0.70
    corners = [(math.cos(math.pi * (k + 0.5) / 4), math.sin(math.pi * (k + 0.5) / 4)) for k in range(8)]
    for k, ((a, b), (c, d)) in enumerate(zip(corners, corners[1:] + corners[:1])):
        solids += cone([a, b, 0], [c, d, 0], 0.06) + cone([a, b, 0], [less * a, less * b, high], 0.07, 0.05, PALE)
        # (a side leans in: up along it)
        x, y, wide = (a + c) / 2, (b + d) / 2, math.hypot(c - a, d - b)
        slant = math.hypot(math.hypot(x, y) * (1 - less), high)
        up = [-x * (1 - less) / slant, -y * (1 - less) / slant, high / slant]
        beside = [(c - a) / wide, (d - b) / wide, 0]
        solids += arch(plus([x, y, 0], up, 0.5), beside, 0.72 * wide, 0.03, up=up, legs=0.5)
        copies.append(copy(f"pinnacle {k + 1}", "pinnacle", [1.03 * a, 1.03 * b, 0], 0.13))
        copies.append(copy(f"light {k + 1}", "small rose", plus([x, y, 0], up, 1.24), 0.15,
                           turn(Z, math.degrees(math.atan2(y, x)) + 90)))
    return {"solids": solids, "color": STONE, "copies": copies + [copy("next", "spire", [0, 0, high], less)]}


def pinnacle():
    """A small solid spire with four smaller ones about it"""
    solids = post(0, 0, 0.30, 0, 1.15) + post(0, 0, 0.37, 1.15, 1.27, PALE)
    solids += cone([0, 0, 1.2], [0, 0, 3.2], 0.32, 0.03, PALE) + cone([0, 0, 3.25], [0, 0, 3.25], 0.09, color=GOLD)
    corners = [math.pi * (k / 2 + 0.25) for k in range(4)]
    return {"solids": solids, "color": STONE, "copies": [
        copy(f"side {k + 1}", "pinnacle", [0.42 * math.cos(a), 0.42 * math.sin(a), 0.9], 0.24)
        for k, a in enumerate(corners)]}


def tower(x, name):
    """A tower of four stages by the front, windows in all its sides, and a spire on it"""
    solids, copies, high, wide = [], [], 0.62, 0.29
    for stage in range(4):
        z, thick = high * stage, 0.052 - 0.006 * stage
        for k, (a, b) in enumerate(((-1, -1), (1, -1), (1, 1), (-1, 1))):
            u, v = x + a * wide, b * wide
            solids += post(u, v, thick, z - 0.015, z + high)
            u_out, v_out = u + 0.5 * a * thick, v + 0.5 * b * thick
            solids += post(u_out, v_out, 0.72 * thick, z - 0.015, z + 0.72 * high)
            for s, t in ((a, 0), (0, b)):
                edge = [u + s * thick, v + t * thick]
                solids += cone([*edge, z + 0.03], [*edge, z + high - 0.05], 0.30 * thick, color=PALE)
            copies.append(copy(
                f"{name} {stage + 1} pinnacle {k + 1}", "pinnacle", [u_out, v_out, z + 0.72 * high], 0.045))
        for side in (-1, 1):
            for low, more in ((z + high - 0.045, 0.014), (z + high - 0.02, 0.026)):
                far, t, at = wide + thick + more, 0.8 * (thick + more), side * wide
                solids += box([x - far, at - t, low], [x + far, at + t, low + 0.022], PALE)
                solids += box([x + at - t, -far, low], [x + at + t, far, low + 0.022], PALE)
            (ahead, turned), (beside, aside) = (
                (("front", 0.0), ("left", -90.0)) if side < 0 else (("back", 180.0), ("right", 90.0)))
            for m, which in ((-1, 2), (1, 1)):
                copies.append(copy(f"{name} {stage + 1} {ahead} {which}", "tracery",
                                   [x + 0.122 * m, side * wide, z + 0.03], 0.236, turn(Z, turned)))
                copies.append(copy(f"{name} {stage + 1} {beside} {which}", "tracery",
                                   [x + side * wide, 0.122 * m, z + 0.03], 0.236, turn(Z, aside)))
    return solids, copies + [copy(f"{name} spire", "spire", [x, 0, 4 * high], 0.36)]


def crossing(long, rib):
    """Where the arms cross: its piers and ribs, each arm a whole chapel, and the spire over it"""
    solids, copies, middle = floor([-0.5, long], [0.5, long + 1.0], 4, 4), [], long + 0.5
    half = math.sqrt(0.5)
    for side, name in SIDES:
        for y in (long, long + 1.0):
            solids += pier(0.5 * side, y, 1.9 * rib, 8)
        solids += arch([0.5 * side, middle, SPRING], NORTH, 1.0, 1.3 * rib, PALE)
        for v in (-1, 1):
            solids += half_arch([0.5 * side, middle + 0.5 * v, SPRING], [-side * half, -v * half, 0], Z, half, RISE,
                                0.8 * rib, HONEY)
        copies.append(copy(f"arm {name}", "chapel", [0.5 * side, middle, 0], 1.0, turn(Z, -90.0 * side)))
    solids += arch([0, long + 1.0, SPRING], EAST, 1.0, 1.3 * rib, PALE)
    copies += [copy("choir", "chapel", [0, long + 1, 0], 1.0), copy("spire", "spire", [0, middle, TOP + 0.02], 0.42)]
    return solids, copies


def front():
    """A doorway in steps, the great rose, a gable, and a tower either side"""
    solids, copies = [], [copy("great rose", "great rose", [0, -0.01, 1.285], 0.40),
                          copy("finial", "pinnacle", [0, -0.05, 2.45], 0.07)]
    for k, thick in enumerate((0.030, 0.020, 0.026, 0.020)):
        solids += arch([0, -0.02 - 0.042 * k, 0.42], EAST, 0.50 + 0.085 * k, thick, None if k % 2 else PALE, legs=0.42)
    for side, name in SIDES:
        solids += cone([0.56 * side, -0.05, 1.50], [0, -0.05, 2.45], 0.035, color=PALE)
        solids += cone([0.50 * side, -0.05, 1.50], [0, -0.05, 2.33], 0.016)
        solids += cone([0.56 * side, -0.05, 0.0], [0.56 * side, -0.05, 1.50], 0.022, color=PALE)
        solids += cone([0.50 * side, -0.05, 0.0], [0.50 * side, -0.05, 1.50], 0.016)
        for k in range(1, 7):
            up = k / 7
            copies.append(copy(
                f"crocket {k} {name}", "pinnacle", [0.56 * side * (1 - up), -0.05, 1.52 + 0.95 * up], 0.035))
        own, held = tower(0.86 * side, name)
        solids, copies = solids + own, copies + held
    return solids, copies


def building():
    """The whole of it: a nave with chapels along it, and buttresses between them"""
    bays, rib = 4, 1.1 * RIB
    long = BAY * bays
    solids, copies = hall(bays, rib, False)
    for own, held in (crossing(long, rib), front()):
        solids, copies = solids + own, copies + held
    for (side, name), color in zip(SIDES, (WARM, COOL)):
        for k in range(bays):
            copies.append(copy(f"chapel {k + 1} {name}", "chapel", [0.5 * side, BAY * (k + 0.5), 0], 0.44,
                               turn(Z, -90.0 * side), color))
            # (in steps, each with an arc to the vault and a pinnacle on it)
            x, y = 0.86 * side, BAY * (k + 1)
            for wide, high in ((0.090, 0.55), (0.065, 0.95), (0.042, 1.28)):
                solids += box([x - wide, y - 0.027, -0.02], [x + wide, y + 0.027, high])
                solids += box([x - wide - 0.01, y - 0.034, high - 0.02],
                              [x + wide + 0.01, y + 0.034, high + 0.002], PALE)
            solids += half_arch([0.82 * side, y, 1.12], [-side, 0, 0], Z, 0.32, 0.32, 0.020)
            copies.append(copy(f"buttress {k + 1} {name}", "pinnacle", [x, y, 1.28], 0.065))
    # What it all stands on, in steps
    for k in range(3):
        out, low, color = 0.09 * k, -0.012 - 0.05 * k, None if k % 2 else PALE
        for x, y, to in ((1.32, -0.52 - out, long + 0.2), (2.2, long - 0.3 - out, long + 1.3 + out),
                         (0.8, long + 1.0, long + 2.7 + out)):
            solids += box([-x - out, y, low - 0.05], [x + out, to, low], color)
    return {"solids": solids, "color": STONE, "copies": copies}


def cathedral(seed):
    return {"home": "cathedral", "endless": False, "seed": seed, "kinds": {
        "cathedral": building(), "chapel": chapel(), "spire": spire(), "pinnacle": pinnacle(), "tracery": tracery(),
        "great rose": rose(12, 0.045, 0.55, "rose", [COBALT, RUBY, GOLD, TEAL, RUBY, VIOLET]),
        "rose": rose(8, 0.055, 0.7, "great rose", [RUBY, COBALT, GOLD, TEAL]),
        "small rose": rose(6, 0.07, 0.6, None, [GOLD, RUBY, COBALT, VIOLET]),
    }}
