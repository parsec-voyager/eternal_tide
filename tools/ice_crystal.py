"""The ice crystal (tools/copies_map.py has it among its shapes): a six-sided snowflake in three dimensions, whose arms
grow smaller arms, and spikes across its plane that hold smaller flakes.

A flake lies in its own x and y. An arm or a spike runs along its own z from 0 to 1, and an arm's flat in the flake's
plane: its x is across it there, its y straight out. Everything has flat sides: a six-sided bar is three boxes crossed.
No two of them may end in one plane where that's seen: their two colors would flicker there.
"""
import math

from copies_map import X, Y, Z, then, turn

ICE, SKY, SEA, VIOLET, LILAC, MINT = (
    [0.50, 0.95, 1.0], [0.10, 0.72, 1.0], [0.10, 0.36, 1.0], [0.34, 0.44, 1.0], [0.80, 0.48, 1.0], [0.30, 1.0, 0.80])

# An arm's smaller arms: how far along it, and how big; the spikes at one of those places; and the flake at its tip.
# These and how wide an arm is say how many pieces there are to see at once: a headset is given 80,000 at the most
ARMS, SPIKES, TIP = ((0.32, 0.24), (0.54, 0.30), (0.77, 0.18)), (0.54, 0.16), 0.12
# The flakes along a spike, and along the two big ones through the crystal's middle
FLAKES, MAST_FLAKES = ((0.62, 0.36),), ((0.42, 0.48), (0.72, 0.33), (1.0, 0.20))


def held(name, kind, scale, along=0.0, turned=(1.0, 0.0, 0.0, 0.0)):
    return {"id": name, "kind": kind, "position": [0.0, 0.0, along], "turn": list(turned), "scale": scale}


def six_sided(name, radius, low, high, color):
    """A six-sided bar or plate along z, the radius from its middle to a corner: two kinds, a box of two of its sides and
    three of those"""
    half = [radius / 2, round(radius * math.sqrt(0.75), 15), (high - low) / 2]
    return {
        f"{name}'s sides": {"solids": [{"box": [0.0, 0.0, (low + high) / 2], "half": half, "color": color}]},
        name: {"copies": [held(f"sides {k + 1}", f"{name}'s sides", 1.0, turned=turn(Z, 60.0 * k)) for k in range(3)]},
    }


def blade(wide, thick, long, color):
    return {"box": [0.0, 0.0, long / 2], "half": [wide, thick, long / 2], "color": color}


def spike(flakes):
    """A bar across the plane with flakes along it, every other one turned by half a sixth"""
    return {"copies": [held("bar", "spike's bar", 1.0)] + [
        held(f"flake {k + 1}", "flake", size, along, turn(Z, 30.0 * (k % 2))) for k, (along, size) in enumerate(flakes)]}


def crystal(seed):
    arm = [held("bar", "bar", 1.0)]
    for k, (along, size) in enumerate(ARMS):
        for side, lean in (("right", 60.0), ("left", -60.0)):
            arm.append(held(f"{side} {k + 1}", "arm", size, along, turn(Y, lean)))
    along, size = SPIKES
    arm += [held(side, "spike", size, along, turn(X, lean)) for side, lean in (("up", -90.0), ("down", 90.0))]
    flake = [held("plate", "plate", 0.33), held("middle", "middle", 0.17)]
    flake += [held(f"arm {k + 1}", "arm", 0.98, turned=then(turn(Y, 90.0), turn(Z, 60.0 * k))) for k in range(6)]
    return {"home": "crystal", "endless": False, "seed": seed, "kinds": {
        "crystal": {"copies": [
            held("flake", "flake", 0.98), held("up", "mast", 0.9), held("down", "mast", 0.9, turned=turn(X, 180.0))]},
        "mast": spike(MAST_FLAKES),
        "flake": {"copies": flake},
        "arm": {
            "solids": [blade(0.055, 0.009, 0.62, SEA), blade(0.036, 0.013, 0.985, SKY)],
            "copies": arm + [held("tip", "flake", TIP, 1.0, turn(X, -90.0))],
        },
        "spike": spike(FLAKES),
        **six_sided("bar", 0.022, 0.0, 1.0, ICE),
        **six_sided("spike's bar", 0.0286, 0.0, 1.0, LILAC),
        **six_sided("plate", 1.0, -0.05, 0.05, VIOLET),
        **six_sided("middle", 1.0, -0.16, 0.16, MINT),
    }}
