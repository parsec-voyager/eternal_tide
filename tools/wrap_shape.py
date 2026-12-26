"""The Earth wrapped onto a shape keeping its angles: a closed mesh without holes made into the file the engine reads
(crates/earth/src/shape.rs), for an Earth map's "shape" (docs/earth.md).

    python3 tools/wrap_shape.py <mesh.obj> <out.shape> [--flat] [--turn lat,lon,roll] [--front x,y,z] [--voxel km]
                                                    [--most 100]

The mesh: one closed surface without handles, z up, any size: the shape's area is made the Earth's. A shape with eyes or
other parts of its own is joined into one first. Its triangles are taken as they are, so a smooth shape comes finely cut
(80,000 or so, even); with --flat they're the shape's own flat faces, cut finely here, their edges kept sharp.
--turn: where on the Earth the shape's front is (degrees; --front: the point of the mesh it's nearest to, the mesh's
front, -y, unless given), and how far north is turned from the shape's up there. --voxel: how coarse the air's field is
(100 km). A mesh with a triangle of no area (a point on another's edge, as joins and decimation leave them) is refused,
and nothing is written if the result isn't to be used: with a triangle turned over, or ground more than --most times its
size on Earth (100), as a broken mesh has it, or one with a long thin limb: next to nothing of the Earth lands on that.

How: a dipole solved for on the surface with the cotangent Laplacian (Haker et al. 2000) and wrapped onto the sphere;
the side about each pole solved again from its rim, by turns, since the dipole squeezes one pole to nothing; then the
sphere moved onto itself by the Moebius map that puts the surface's area evenly about its center, so no part of the shape
gets nearly all the Earth. That keeps angles; the scale is what's left over, and it's printed: how many times its size on
Earth the ground is, least to most.

Needs numpy, scipy, libigl, and triangle for --flat (pip).
"""

import argparse
import struct
import sys

import igl
import numpy as np
import scipy.sparse as sparse
from scipy.ndimage import gaussian_filter
from scipy.sparse.linalg import splu

EARTH = 6371008.8


def cotangents(points, faces):
    """The surface's Laplacian: off the diagonal, less half the cotangents of the angles across each edge"""
    rows, columns, values = [], [], []
    for k in range(3):
        i, j, across = faces[:, k], faces[:, (k + 1) % 3], faces[:, (k + 2) % 3]
        a, b = points[i] - points[across], points[j] - points[across]
        half = 0.5 * (a * b).sum(1) / np.maximum(np.linalg.norm(np.cross(a, b), axis=1), 1e-30)
        rows += [i, j]
        columns += [j, i]
        values += [-half, -half]
    count = len(points)
    index = (np.concatenate(rows), np.concatenate(columns))
    matrix = sparse.coo_matrix((np.concatenate(values), index), shape=(count, count)).tocsr()
    return sparse.diags(np.asarray(matrix.sum(1)).ravel()) - matrix


def solve(matrix, right):
    """matrix x = right, complex: a symmetric matrix, its factors kept sparse"""
    factors = splu(matrix.tocsc(), permc_spec="MMD_AT_PLUS_A", options={"SymmetricMode": True}, diag_pivot_thresh=0.0)
    return factors.solve(right.real) + 1j * factors.solve(right.imag)


def to_sphere(z):
    d = 1 + np.abs(z) ** 2
    return np.stack([2 * z.real / d, 2 * z.imag / d, (np.abs(z) ** 2 - 1) / d], 1)


def areas(points, faces):
    """Each point's third of its faces' areas, and the faces'"""
    e1, e2 = points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]]
    whole = np.linalg.norm(np.cross(e1, e2), axis=1) / 2
    return np.bincount(faces.ravel(), np.repeat(whole, 3) / 3, len(points)), whole


def balanced(ways, weights):
    """The sphere moved onto itself (Moebius maps of the ball) till the weights' middle is its center"""
    for _ in range(200):
        middle = (ways * weights[:, None]).sum(0)
        far = np.linalg.norm(middle)
        if far < 1e-10:
            break
        c = middle * (0.5 if far > 0.3 else 0.75)
        den = 1 - 2 * (ways * c).sum(1) + c @ c
        ways = ((1 - c @ c) * (ways - c) - ((ways - c) ** 2).sum(1)[:, None] * c) / den[:, None]
        ways /= np.linalg.norm(ways, axis=1)[:, None]
    return ways


def stretch(points, faces, ways):
    """How far from keeping angles each face is (its longest stretch over its shortest: 1 is exact), and whether it's
    turned over"""
    e1, e2 = points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]]
    long = np.linalg.norm(e1, axis=1)
    u = e1 / long[:, None]
    normal = np.cross(e1, e2)
    v = np.cross(normal / np.maximum(np.linalg.norm(normal, axis=1), 1e-300)[:, None], u)
    b, c = (e2 * u).sum(1), (e2 * v).sum(1)
    d1, d2 = ways[faces[:, 1]] - ways[faces[:, 0]], ways[faces[:, 2]] - ways[faces[:, 0]]
    j1 = d1 / long[:, None]
    j2 = (d2 - b[:, None] * j1) / np.maximum(c, 1e-300)[:, None]
    e, f, g = (j1 * j1).sum(1), (j1 * j2).sum(1), (j2 * j2).sum(1)
    q = np.sqrt((e - g) ** 2 + 4 * f * f)
    turned = (np.cross(d1, d2) * ways[faces].sum(1)).sum(1) < 0
    return np.sqrt((e + g + q) / np.maximum(e + g - q, 1e-300)), turned


def wrapped(points, faces):
    """The ways from the Earth's center to the surface's points, angles kept"""
    laplacian = cotangents(points, faces)
    weights, whole = areas(points, faces)
    weights /= weights.sum()
    # The dipole at a big face at the surface's back
    middles = points[faces].mean(1)
    near = np.argsort(((middles - middles[np.argmax(middles[:, 1])]) ** 2).sum(1))[:50]
    a, b, c = faces[near[np.argmax(whole[near])]]
    ab = points[b] - points[a]
    long = np.linalg.norm(ab)
    foot = (points[c] - points[a]) @ ab / long**2
    high = np.linalg.norm(points[c] - points[a] - foot * ab)
    right = np.zeros(len(points), complex)
    right[a] = -1 / long + 1j * (1 - foot) / high
    right[b] = 1 / long + 1j * foot / high
    right[c] = -1j / high
    rest = np.delete(np.arange(len(points)), a)
    z = np.zeros(len(points), complex)
    z[rest] = solve(laplacian[rest][:, rest], right[rest]).conj()
    z -= (z * weights).sum()
    ways = balanced(to_sphere(z / np.median(np.abs(z))), weights)
    # Each side of the sphere solved again from its rim, the dipole's own first
    first = ways[a].copy()
    for pole in (first, -first):
        side = np.cross(pole, np.eye(3)[np.argmin(np.abs(pole))])
        side /= np.linalg.norm(side)
        frame = np.stack([np.cross(side, pole), side, pole], 1)
        seen = ways @ frame
        flat = (seen[:, 0] + 1j * seen[:, 1]) / np.maximum(1 + seen[:, 2], 1e-300)
        inside, outside = np.flatnonzero(np.abs(flat) < 1.6), np.flatnonzero(np.abs(flat) >= 1.6)
        solved = to_sphere(solve(laplacian[inside][:, inside], -(laplacian[inside][:, outside] @ flat[outside])))
        solved[:, 2] *= -1
        seen[inside] = solved
        ways = seen @ frame.T
    ways = balanced(ways, weights)
    ratio, turned = stretch(points, faces, ways)
    share = whole / whole.sum()
    print(f"angles: longest over shortest stretch {(ratio * share).sum():.4f} on average, 99% of faces under "
          f"{np.quantile(ratio, 0.99):.3f}, {turned.sum()} of {len(faces)} faces turned over")
    return ways, turned.sum()


def turned(points, ways, front, place):
    """The ways turned so that the point nearest `front` is at place's latitude and longitude, the shape's up there
    turned from north by its roll (degrees)"""
    at = np.argmin(((points - front) ** 2).sum(1))
    near = np.argsort(((points - points[at]) ** 2).sum(1))[:40]
    slope = np.linalg.lstsq(points[near] - points[at], ways[near] - ways[at], rcond=None)[0]
    x = ways[at]
    up = slope[2] - x * (slope[2] @ x)
    up /= np.linalg.norm(up)
    lat, lon, roll = np.radians(place)
    out = np.array([np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), np.sin(lat)])
    north = np.array([-np.sin(lat) * np.cos(lon), -np.sin(lat) * np.sin(lon), np.cos(lat)])
    north = north * np.cos(roll) + np.cross(north, out) * np.sin(roll)
    was = np.stack([x, up, np.cross(x, up)], 1)
    now = np.stack([out, north, np.cross(out, north)], 1)
    ways = ways @ (now @ was.T).T
    return ways / np.linalg.norm(ways, axis=1)[:, None]


def cut(points, faces, size):
    """Flat faces cut into triangles about `size` a side, their edges shared, finer toward the faces' corners: the
    points, the triangles, and the face each is of"""
    import triangle

    out, sides, small, own = list(points), {}, [], []

    def side(a, b):
        key = (min(a, b), max(a, b))
        if key not in sides:
            count = max(1, int(np.ceil(np.linalg.norm(points[a] - points[b]) / size)))
            along = np.arange(1, count) / count
            if count > 2:
                along = 0.5 - 0.5 * np.sign(0.5 - along) * np.abs(1 - 2 * along) ** 0.8
            sides[key] = list(range(len(out), len(out) + len(along)))
            out.extend(points[key[0]] * (1 - s) + points[key[1]] * s for s in along)
        return sides[key] if a == key[0] else sides[key][::-1]

    for face, (a, b, c) in enumerate(faces):
        ring = [a, *side(a, b), b, *side(b, c), c, *side(c, a)]
        x = (points[b] - points[a]) / np.linalg.norm(points[b] - points[a])
        normal = np.cross(x, points[c] - points[a])
        y = np.cross(normal / np.linalg.norm(normal), x)
        flat = np.stack([(np.array([out[i] for i in ring]) - points[a]) @ axis for axis in (x, y)], 1)
        count = len(ring)
        around = np.stack([np.arange(count), (np.arange(count) + 1) % count], 1)
        made = triangle.triangulate({"vertices": flat, "segments": around}, f"pYYq28a{0.5 * size * size:.12f}")
        index = ring + list(range(len(out), len(out) + len(made["vertices"]) - count))
        out.extend(points[a] + u * x + v * y for u, v in made["vertices"][count:])
        small += [[index[i] for i in t] for t in made["triangles"]]
        own += [face] * len(made["triangles"])
    return np.array(out), np.array(small), np.array(own)


def ups(points, faces, own, normals):
    """The way up at each point, and whether it's on a sharp edge. On an edge it's the way whose part along each of
    its faces' normals is 1, so the ground a height over each face meets there (no longer than 2, at the sharpest)"""
    if own is None:
        up = np.zeros_like(points)
        for k in range(3):
            np.add.at(up, faces[:, k], normals)
        return up / np.linalg.norm(up, axis=1)[:, None], np.zeros(len(points), np.uint8)
    touching = [set() for _ in points]
    for corners, face in zip(faces, own):
        for i in corners:
            touching[i].add(face)
    up, creased = np.zeros_like(points), np.zeros(len(points), np.uint8)
    for i, mine in enumerate(touching):
        around = normals[list(mine)]
        if (around @ around[0]).min() > 1 - 1e-9:
            up[i] = around[0]
            continue
        creased[i] = 1
        up[i] = np.linalg.lstsq(around, np.ones(len(around)), rcond=1e-3)[0]
        up[i] *= min(1.0, 2.0 / np.linalg.norm(up[i]))
        if (around @ up[i]).min() < 0.2:
            up[i] = around.mean(0) / max(np.linalg.norm(around.mean(0)), 0.2)
    return up, creased


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mesh")
    parser.add_argument("out")
    parser.add_argument("--flat", action="store_true")
    parser.add_argument("--turn", default="0,0,0")
    parser.add_argument("--front")
    parser.add_argument("--voxel", type=float, default=100.0)
    parser.add_argument("--most", type=float, default=100.0)
    options = parser.parse_args()
    numbers = lambda text: np.array([float(x) for x in text.split(",")])  # noqa: E731

    points, _, _, faces, _, _ = igl.readOBJ(options.mesh)
    points, faces = np.asarray(points, float), np.asarray(faces, np.int64)
    if faces.shape[1] != 3:
        sys.exit("the mesh: triangles only")
    edges = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    shared, counts = np.unique(edges, axis=0, return_counts=True)
    used = len(np.unique(faces))
    if (counts != 2).any() or used - len(shared) + len(faces) != 2 or used != len(points):
        sys.exit("the mesh: not one closed surface without holes or handles")
    # (its area 1 from here on, so nothing below depends on the size it was drawn in)
    drawn = np.sqrt(areas(points, faces)[1].sum())
    points = points / drawn
    corners = points[faces]
    none = np.flatnonzero(~(areas(points, faces)[1] > 1e-10))
    if len(none):
        at = ", ".join(f"{i + 1} (at {', '.join(f'{x:.4g}' for x in corners[i].mean(0) * drawn)})" for i in none[:5])
        sys.exit(f"the mesh: faces of no area, {len(none)} in all: {at}{', ...' if len(none) > 5 else ''}. "
                 "Merge or dissolve their points (in Blender: Mesh, Clean Up, Degenerate Dissolve)")
    if (corners[:, 0] * np.cross(corners[:, 1], corners[:, 2])).sum() < 0:
        faces = faces[:, [0, 2, 1]]

    def normals_of(p, f):
        n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
        return n / np.maximum(np.linalg.norm(n, axis=1), 1e-300)[:, None]

    own, normals = None, normals_of(points, faces)
    if options.flat:
        points, faces, own = cut(points, faces, np.sqrt(areas(points, faces)[0].sum() / 60000))
    print(f"{len(points)} points, {len(faces)} triangles")
    ways, over = wrapped(points, faces)
    front = numbers(options.front) / drawn if options.front else points[np.argmin(points[:, 1])]
    ways = turned(points, ways, front, numbers(options.turn))

    # The shape's area the Earth's, its middle the origin; and each point's scale, its faces' area over theirs on Earth
    weights, _ = areas(points, faces)
    unit = np.sqrt(4 * np.pi * EARTH**2 / weights.sum())
    points = (points - (points * weights[:, None]).sum(0) / weights.sum()) * unit
    weights *= unit**2
    scale = np.sqrt(weights / (areas(ways, faces)[0] * EARTH**2))
    if over or not scale.max() <= options.most:
        sys.exit(f"nothing written: {over} triangles are turned over, and the ground is up to {scale.max():.4g} times "
                 f"its size on Earth (--most {options.most:g}). Is a smooth shape cut too coarsely, or does "
                 "the mesh have thin triangles or a thin limb?")
    up, creased = ups(points, faces, own, normals)

    # The air's field: each voxel's distance off the shape (km), and the ground's scale nearest it (octaves), blurred:
    # out from an edge the nearest ground changes at once from one face's to the next's, and the glow was streaked
    step = options.voxel * 1e3
    low = points.min(0) - 1.2e6
    sizes = np.ceil((points.max(0) + 1.2e6 - low) / step).astype(int) + 1
    grid = np.stack(np.meshgrid(*[low[k] + step * np.arange(sizes[k]) for k in range(3)], indexing="ij"), -1)
    far, face, nearest = [np.asarray(x) for x in igl.signed_distance(
        grid.reshape(-1, 3), points, faces, sign_type=igl.SIGNED_DISTANCE_TYPE_FAST_WINDING_NUMBER)[:3]]
    around = faces[face]
    share = 1 / np.maximum(np.linalg.norm(nearest[:, None] - points[around], axis=2), 1.0)
    octaves = (np.log2(scale)[around] * share).sum(1) / share.sum(1)
    octaves = gaussian_filter(octaves.reshape(sizes), 2.0, mode="nearest").ravel()
    field = np.stack([far.ravel() / 1e3, octaves], 1).astype("<f2").reshape(*sizes, 2).transpose(2, 1, 0, 3)

    with open(options.out, "wb") as out:
        out.write(b"ETSHAPE1" + struct.pack("<4I", len(points), len(faces), int(options.flat), 0))
        out.write(struct.pack("<3I", *sizes) + struct.pack("<4d", *low, step))
        for array, kind in ((ways, "<f8"), (points, "<f8"), (up, "<f4"), (scale, "<f4"), (creased, "u1"),
                            (faces, "<u4"), (field, "<f2")):
            out.write(np.ascontiguousarray(array).astype(kind).tobytes())
    order = np.argsort(scale)
    whole = np.cumsum(weights[order]) / weights.sum()
    at = [scale[order][np.searchsorted(whole, q)] for q in (0.05, 0.5, 0.95)]
    print(f"scale: {scale.min():.2f} at least, {at[0]:.2f}, {at[1]:.2f} and {at[2]:.2f} at 5, 50 and 95% of the "
          f"shape's area, {scale.max():.2f} at most; size {np.ptp(points, axis=0).round(-3) / 1e3} km")


main()
