"""A raptor's mesh, the Earth's true shape by the old joke ("both the round and the flat Earthers were wrong"), for
tools/wrap_shape.py (docs/earth.md, "On other shapes"): our own, made of rounded limbs put together here, no model of
anyone's.

    python3 tools/raptor.py <out.obj> [--fine 0.022]

It strides toward +x, z up, its mouth open and its tail up, about 6 units long; --fine: how far apart its points are
(0.022: some 72,000 of them). One closed surface without handles.

Needs numpy and scipy (pip).
"""

import argparse

import numpy as np
from scipy.ndimage import map_coordinates, zoom

# Each limb: how softly it grows out of the rest, how much narrower than deep it is (across, y), then the points its curve
# goes through from the body out: x, y, z and how thick it is there
BODY = [
    # The trunk, the neck
    (0.0, 0.80, [(-0.25, 0, 0.08, 0.45), (0.20, 0, 0.02, 0.56), (0.75, 0, -0.04, 0.56), (1.25, 0, 0.06, 0.48),
                 (1.62, 0, 0.32, 0.40), (1.86, 0, 0.70, 0.32), (1.98, 0, 1.02, 0.285), (2.14, 0, 1.28, 0.27)]),
    # The tail, straight out behind and up
    (0.18, 0.90, [(0.00, 0, 0.08, 0.47), (-0.80, 0, 0.24, 0.38), (-1.60, 0, 0.52, 0.285), (-2.40, 0, 0.87, 0.195),
                  (-3.05, 0, 1.18, 0.120)]),
    # The head: the skull and the upper jaw, and the lower one hanging open
    (0.10, 0.74, [(2.10, 0, 1.31, 0.270), (2.36, 0, 1.38, 0.275), (2.66, 0, 1.33, 0.235), (2.92, 0, 1.25, 0.195),
                  (3.08, 0, 1.20, 0.160)]),
    (0.06, 0.85, [(2.16, 0, 1.10, 0.190), (2.42, 0, 0.90, 0.155), (2.66, 0, 0.76, 0.130), (2.84, 0, 0.67, 0.105)]),
]
# The brow and the eye, on both sides
FACE = [
    (0.05, 1.0, [(2.28, 0.150, 1.590, 0.060), (2.62, 0.130, 1.510, 0.048)]),
    (0.02, 1.0, [(2.44, 0.195, 1.440, 0.060), (2.45, 0.195, 1.440, 0.060)]),
]


def leg(side, knee, ankle, ball):
    """A hind leg: the thigh, the shin, the long foot it stands on, three toes with their claws and the sickle claw"""
    y = 0.40 * side
    (kx, kz), (ax, az), (bx, bz) = knee, ankle, ball
    parts = [(0.18, 1.0, [(0.02, 0.24 * side, 0.02, 0.40), (0.5 * kx + 0.02, 0.35 * side, 0.50 * kz, 0.36),
                          (kx, y, kz, 0.235)]),
             (0.10, 1.0, [(kx - 0.03, y, kz + 0.04, 0.225), (0.5 * (kx + ax) - 0.07, y, 0.5 * (kz + az) - 0.02, 0.205),
                          (ax, y, az, 0.155)]),
             (0.06, 1.0, [(ax, y, az, 0.160), (0.5 * (ax + bx), y, 0.5 * (az + bz), 0.145), (bx, y, bz, 0.155)])]
    for turn, long in ((-0.60, 0.34), (0.0, 0.42), (0.60, 0.34)):
        ahead = lambda far, up, thick, t=turn: (bx + far * np.cos(t), y + far * np.sin(t), bz + up, thick)  # noqa: E731
        parts.append((0.04, 1.0, [ahead(0, -0.01, 0.125), ahead(0.5 * long, 0.02, 0.112), ahead(long, -0.03, 0.098)]))
        parts.append((0.02, 1.0, [ahead(long, -0.01, 0.080), ahead(long + 0.09, -0.02, 0.066),
                                  ahead(long + 0.15, -0.07, 0.046)]))
    parts.append((0.03, 1.0, [(bx - 0.02, y - 0.08 * side, bz + 0.13, 0.078),
                              (bx + 0.13, y - 0.17 * side, bz + 0.26, 0.068),
                              (bx + 0.27, y - 0.20 * side, bz + 0.25, 0.048)]))
    return parts


def arm(side, elbow, wrist):
    """An arm, bent at the elbow, its hand hanging, three claws"""
    (ex, ez), (wx, wz) = elbow, wrist
    y = 0.42 * side
    parts = [(0.12, 1.0, [(1.40, 0.22 * side, 0.02, 0.23), (0.5 * (1.40 + ex), 0.36 * side, 0.5 * ez, 0.185),
                          (ex, y, ez, 0.150)]),
             (0.05, 1.0, [(ex, y, ez, 0.150), (0.5 * (ex + wx), y, 0.5 * (ez + wz), 0.142), (wx, y, wz, 0.122)]),
             (0.04, 1.0, [(wx, y, wz, 0.122), (wx + 0.10, y, wz - 0.13, 0.128)])]
    for out in (-1, 0, 1):
        x, z, long = wx + 0.10, wz - 0.14, 0.29 - 0.04 * abs(out)
        parts.append((0.025, 1.0, [(x, y + 0.07 * out, z, 0.078), (x + 0.12, y + 0.15 * out, z - 0.5 * long, 0.068),
                                   (x + 0.07, y + 0.20 * out, z - long, 0.046)]))
    return parts


def curve(joints, cuts=6):
    """A smooth curve through a limb's points, cut into straight pieces (Catmull and Rom's)"""
    p = np.concatenate([[2 * joints[0] - joints[1]], joints, [2 * joints[-1] - joints[-2]]])
    t = np.arange(cuts)[:, None] / cuts
    parts = [0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - 3 * c + d - a) * t**3)
             for a, b, c, d in zip(p[:-3], p[1:-2], p[2:-1], p[3:])]
    return np.concatenate([*parts, joints[-1:]])


def round_cone(p, a, b, ra, rb):
    """How far points are from the hull of two balls (its surface: 0)"""
    far = np.linalg.norm(b - a)
    along = (p - a) @ (b - a) / far
    off = np.sqrt(np.maximum(((p - a) ** 2).sum(-1) - along**2, 0))
    lean = np.clip((ra - rb) / far, -0.99, 0.99)
    t = np.clip((along - off * lean / np.sqrt(1 - lean**2)) / far, 0, 1)
    return np.hypot(along - t * far, off) - (ra + (rb - ra) * t)


def raptor(p):
    """How far points are from it, about (its surface: 0)"""
    parts = list(BODY)
    for side in (-1, 1):
        parts += [(soft, wide, [(x, y * side, z, r) for x, y, z, r in joints]) for soft, wide, joints in FACE]
    parts += leg(-1, (0.24, -0.76), (-0.40, -1.24), (-0.20, -1.94))
    parts += leg(1, (0.74, -0.60), (0.44, -1.26), (0.82, -1.84))
    parts += arm(-1, (1.28, -0.50), (1.68, -0.84))
    parts += arm(1, (1.46, -0.46), (1.92, -0.70))
    whole = None
    for soft, wide, joints in parts:
        joints = curve(np.array(joints, float))
        middle = joints[0, 1]
        squeezed = p.copy()
        squeezed[:, 1] = middle + (p[:, 1] - middle) / wide
        mine = np.full(len(p), np.inf)
        for a, b in zip(joints[:-1], joints[1:]):
            mine = np.minimum(mine, round_cone(squeezed, a[:3], b[:3], a[3], b[3]))
        if whole is None:
            whole = mine
        else:
            share = np.maximum(soft - np.abs(whole - mine), 0) / max(soft, 1e-9)
            whole = np.minimum(whole, mine) - share**2 * soft / 4
    return whole


def sampled(low, high, step):
    """raptor() on a grid, worked out only near its surface: elsewhere it's a grid four times as coarse's"""
    sizes = np.ceil((high - low) / step / 4).astype(int) * 4 + 1
    places = lambda index: low + step * index  # noqa: E731
    coarse = np.stack(np.meshgrid(*[np.arange(0, n, 4) for n in sizes], indexing="ij"), -1)
    rough = raptor(places(coarse.reshape(-1, 3))).reshape(coarse.shape[:-1])
    field = zoom(rough, sizes / np.array(rough.shape), order=1, grid_mode=False, mode="nearest")
    near = np.argwhere(np.abs(field) < 8 * step)
    field[tuple(near.T)] = raptor(places(near))
    return field


def unpinched(field):
    """The field without places where the surface would touch itself (a grid square with two corners inside across from
    each other): the corner nearest the surface is taken over to the other side"""
    for _ in range(50):
        pinched = 0
        for axis in range(3):
            f = np.moveaxis(field, axis, 0)
            four = np.stack([f[:, :-1, :-1], f[:, 1:, :-1], f[:, 1:, 1:], f[:, :-1, 1:]], -1)
            inside = four < 0
            at = np.argwhere((inside[..., 0] == inside[..., 2]) & (inside[..., 1] == inside[..., 3])
                             & (inside[..., 0] != inside[..., 1]))
            pinched += len(at)
            for i, j, k in at:
                which = np.argmin(np.abs(four[i, j, k]))
                where = (i, j + (which in (1, 2)), k + (which in (2, 3)))
                f[where] = -1e-4 * np.sign(f[where])
        if not pinched:
            return field
    raise SystemExit("the raptor touches itself")


def surface(field, step):
    """A field's surface where it's 0: one point a grid cell it goes through, and a square across each side of the grid it
    cuts"""
    inside = field < 0
    corners = np.array(list(np.ndindex(2, 2, 2)))
    part = lambda c: inside[tuple(slice(k, n - 1 + k) for k, n in zip(c, inside.shape))]  # noqa: E731
    count = sum(part(c).astype(int) for c in corners)
    cells = np.argwhere((count > 0) & (count < 8))
    number = np.full(count.shape, -1)
    number[tuple(cells.T)] = np.arange(len(cells))
    # The point: the middle of where the cell's sides are cut
    total, cuts = np.zeros((len(cells), 3)), np.zeros(len(cells))
    for a in corners:
        for axis in np.eye(3, dtype=int)[a == 0]:
            x, y = field[tuple((cells + a).T)], field[tuple((cells + a + axis).T)]
            cut = (x < 0) != (y < 0)
            t = np.where(cut, x / np.where(cut, x - y, 1), 0)
            total += cut[:, None] * (a + t[:, None] * axis)
            cuts += cut
    squares = []
    for axis in range(3):
        u, v, along = np.roll(np.eye(3, dtype=int), (-1 - axis, 0), (0, 1))
        here = tuple(slice(0, n - a) for n, a in zip(inside.shape, along))
        there = tuple(slice(a, n) for n, a in zip(inside.shape, along))
        at = np.argwhere(inside[here] != inside[there])
        four = np.stack([number[tuple((at - back).T)] for back in (0 * u, u, u + v, v)], 1)
        squares.append(np.where(inside[tuple(at.T)][:, None], four, four[:, ::-1]))
    return (cells + total / cuts[:, None]) * step, np.concatenate(squares)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--fine", type=float, default=0.022)
    options = parser.parse_args()
    step, low = options.fine, np.array([-3.6, -0.95, -2.25])
    field = unpinched(sampled(low, np.array([3.4, 0.95, 1.75]), step))
    points, squares = surface(field, step)

    # Evened out: each point to the middle of those round it, then back onto the surface
    links = np.concatenate([squares[:, [k, (k + 1) % 4]] for k in range(4)])
    beside = np.bincount(links[:, 0], minlength=len(points))[:, None]
    slopes = np.gradient(field, step)
    look = lambda a, p: map_coordinates(a, (p / step).T, order=1, mode="nearest")  # noqa: E731
    for _ in range(12):
        middles = np.stack([np.bincount(links[:, 0], points[links[:, 1], k], len(points)) for k in range(3)], 1) / beside
        points = 0.4 * points + 0.6 * middles
        for _ in range(2):
            slope = np.stack([look(s, points) for s in slopes], 1)
            points -= slope * (look(field, points) / np.maximum((slope**2).sum(1), 0.25))[:, None]
    # Each square two triangles, cut the shorter way
    across = [np.linalg.norm(points[squares[:, k]] - points[squares[:, k + 2]], axis=1) for k in (0, 1)]
    squares = np.where((across[0] <= across[1])[:, None], squares, np.roll(squares, -1, axis=1))
    faces = np.concatenate([squares[:, [0, 1, 2]], squares[:, [0, 2, 3]]])
    points += low

    edges = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    shared, counts = np.unique(edges, axis=0, return_counts=True)
    print(f"{len(points)} points, {len(faces)} triangles; sides of other than two triangles {(counts != 2).sum()}, "
          f"handles and parts: {1 - (len(points) - len(shared) + len(faces)) // 2} (0: one closed surface)")
    with open(options.out, "w") as out:
        out.writelines(f"v {x:.6f} {y:.6f} {z:.6f}\n" for x, y, z in points)
        out.writelines(f"f {a} {b} {c}\n" for a, b, c in faces + 1)


if __name__ == "__main__":
    main()
