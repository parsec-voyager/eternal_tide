"""The Earth wrapped onto a shape keeping its angles: a closed mesh without holes made into the file the engine reads
(crates/earth/src/shape.rs), for an Earth map's "shape" (docs/earth.md).

    python3 tools/wrap_shape.py <mesh.obj> <out.shape> [--flat] [--turn lat,lon,roll] [--front x,y,z] [--voxel km]
                                                    [--most 100] [--even 0.2 [--pull x,y,z,lat,lon] [--land planet]]

The mesh: one closed surface without handles, z up, any size: the shape's area is made the Earth's. A shape with eyes or
other parts of its own is joined into one first. Its triangles are taken as they are, so a smooth shape comes finely cut
(80,000 or so, even); with --flat they're the shape's own flat faces, cut finely here, their edges kept sharp.
--turn: where on the Earth the shape's front is (degrees; --front: the point of the mesh it's nearest to, the mesh's
front, -y, unless given), and how far north is turned from the shape's up there. --voxel: how coarse the air's field is
(100 km). A mesh with a triangle of no area (a point on another's edge, as joins and decimation leave them) is refused,
and nothing is written if the result isn't to be used: with a triangle turned over, or ground more than --most times its
size on Earth (100), as a broken mesh has it, or one with a long thin limb: next to nothing of the Earth lands on that.
--even: for a shape with such limbs, its angles given up as far as it takes to keep the sizes near the Earth's; the
higher the number, the more the sizes count against the angles (0.2 for tools/raptor.py's). --pull: a point of the mesh
drawn to a latitude and longitude, as often as one likes, with --even only; --turn is then just where it starts from.
--land, with --even: the folder of a made-up planet (tools/made_up_planet.py), for its coasts: what's given up is given up
in the open sea then, where nobody sees it, and the land nearly keeps its angles. Pull the thin ends to the sea. The mesh
comes coarser for it (some 17,000 points): each triangle is cut in four here, and the surface rounded.

How: a dipole solved for on the surface with the cotangent Laplacian (Haker et al. 2000) and wrapped onto the sphere;
the side about each pole solved again from its rim, by turns, since the dipole squeezes one pole to nothing; then the
sphere moved onto itself by the Moebius map that puts the surface's area evenly about its center, so no part of the shape
gets nearly all the Earth. That keeps angles; the scale is what's left over, and it's printed: how many times its size on
Earth the ground is, least to most. With --even it's only the start: the surface is spread over the sphere by its area
(spread()), then moved till its angles and its sizes together are as near the Earth's as they get (evened()), and with
--land on from there, by turns, each place counting by how near the land is (landed()).

Needs numpy, scipy, libigl, and triangle for --flat (pip).
"""

import argparse
import struct
import sys

import igl
import numpy as np
import scipy.sparse as sparse
from scipy.ndimage import gaussian_filter, label
from scipy.sparse.csgraph import connected_components
from scipy.sparse.linalg import splu
from scipy.spatial import cKDTree

EARTH = 6371008.8
# How hard --pull draws, against the angles' and the sizes' sum
PULL = 1000.0
# --land's turns: what the sizes count for on land and at sea, the angles at sea (on land 1), and how hard --pull draws
LAND = ((0.3, 0.3, 1.0, 100), (0.05, 0.05, 0.5, 50), (0.01, 0.02, 0.3, 20), (0.002, 0.02, 0.15, 10),
        (0.0005, 0.02, 0.07, 10), (0.0005, 0.02, 0.05, 10)) + 4 * ((0.0005, 0.02, 0.02, 10),)
# The sizes wanted there, areas on the shape for those on Earth: the land a little larger for it
LAND_SIZE, SEA_SIZE = 3.0, 0.6
# Ground more times its size on Earth than this counts for more and more: the air is as many times as thick there
LARGE = 5.0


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


def sides(faces):
    return np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])


def halves(faces, above):
    """The faces split in two, each half in one piece, without holes, and its rim meeting itself nowhere: `above`, tidied"""
    edges = np.sort(sides(faces), 1)
    order = np.lexsort((edges[:, 1], edges[:, 0]))
    own = np.tile(np.arange(len(faces)), 3)[order]
    one, other, edges = own[::2], own[1::2], edges[order[::2]]
    for _ in range(100):
        before = above.copy()
        for side in (True, False):
            same = (above[one] == side) & (above[other] == side)
            links = sparse.coo_matrix((np.ones(same.sum()), (one[same], other[same])), shape=(len(faces),) * 2)
            piece = connected_components(links, directed=False)[1]
            above[(above == side) & (piece != np.bincount(piece[above == side]).argmax())] = not side
        met = np.bincount(edges[above[one] != above[other]].ravel(), minlength=faces.max() + 1)
        above[np.isin(faces, np.flatnonzero(met > 2)).any(1)] = True
        if (above == before).all():
            return above
    sys.exit("the mesh: it can't be cut in two")


def spread(points, faces, ways):
    """The ways moved so that each place has about as much of the Earth as of the shape, and few triangles turned over:
    evened()'s start, as from an angle-keeping map's (a thin limb's end a millionth of its size there) it gets nowhere.
    Each half of the sphere by itself, as a net of springs in a disk, which folds nowhere (Tutte), the springs made
    weaker by turns where the surface is squeezed (Yoshizawa et al. 2004)"""
    above, out = halves(faces, ways[faces].sum(1)[:, 2] > 0), np.zeros_like(ways)
    turns = None
    for side, sign in ((True, 1), (False, -1)):
        ids, mine = np.unique(faces[above == side], return_inverse=True)
        mine, count, own = mine.reshape(-1, 3), len(ids), points[ids]
        one_way = sides(mine)
        rim = one_way[~np.isin(one_way @ [count, 1], one_way @ [1, count])]
        following, ring = dict(rim.tolist()), [rim[0, 0]]
        while len(ring) < len(rim):
            ring.append(following[ring[-1]])
        ring = np.array(ring)
        if turns is None:
            long = np.linalg.norm(own[np.roll(ring, -1)] - own[ring], axis=1)
            turns = np.zeros(len(points))
            turns[ids[ring]] = 2 * np.pi * (np.cumsum(long) - long) / long.sum()
        z = np.zeros(count, complex)
        z[ring] = np.exp(1j * sign * turns[ids[ring]])
        inner = np.setdiff1d(np.arange(count), ring)
        links = np.unique(np.concatenate([one_way, one_way[:, ::-1]]), axis=0)
        pull, (weights, whole) = np.ones(len(links)), areas(own, mine)
        for _ in range(16):
            pull /= np.bincount(links[:, 0], pull, count)[links[:, 0]]
            net = sparse.identity(count) - sparse.coo_matrix((pull, links.T), shape=(count, count)).tocsr()
            factors, held = splu(net[inner][:, inner].tocsc()), -(net[inner][:, ring] @ z[ring])
            z[inner] = factors.solve(held.real) + 1j * factors.solve(held.imag)
            a, b, c = z[mine].T
            squeezed = 0.5 * np.log(whole / np.maximum(((b - a).conj() * (c - a)).imag, 1e-300))
            squeezed = np.bincount(mine.ravel(), np.repeat(whole * squeezed, 3), count) / (3 * weights)
            pull *= np.exp(-0.5 * np.clip(squeezed[links[:, 1]] - np.median(squeezed), -4, 4))
        # (the disk onto half the sphere, areas kept)
        far = np.minimum(np.abs(z), 1)
        flat = z * np.sqrt(2 - far**2)
        out[ids] = np.stack([flat.real, sign * flat.imag, sign * (1 - far**2)], 1)
    return out


def evened(points, faces, ways, even, pulls, pull=PULL, land=None, steps=100):
    """The ways moved till no small move makes the sum over the surface less of how far from keeping its angles each
    place is (half its longest stretch over its shortest and back) and `even` times how far from the Earth's own size
    (half its area over that on Earth and back). pulls: points of the shape, and the ways they're drawn to, `pull` hard.
    Newton's steps, each face's sum made convex: it is, in how its corners and its area move. Triangles turned over count
    as ones with next to no area, less and less of it while there are any (Garanzha et al. 2021).
    land: what the two count for at a place on Earth instead (asked()); then no triangle may be turned over"""
    size = 1 / np.sqrt(areas(points, faces)[1].sum() / (4 * np.pi))
    points = points * size
    corners, (weights, whole) = points[faces], areas(points, faces)
    count, spring, aim = len(points), np.zeros(len(points)), np.zeros_like(points)
    for place, way in pulls:
        near = ((points - points[np.argmin(((points - size * place) ** 2).sum(1))]) ** 2).sum(1) < 0.1**2
        spring[near], aim[near] = pull * weights[near], way
    # A face's stretches squared and summed: this form of its corners
    form = np.zeros((len(faces), 3, 3))
    for k, i, j in ((0, 1, 2), (1, 2, 0), (2, 0, 1)):
        across = ((corners[:, i] - corners[:, k]) * (corners[:, j] - corners[:, k])).sum(1) / (4 * whole**2)
        form[:, [i, j], [i, j]] += across[:, None]
        form[:, [i, j], [j, i]] -= across[:, None]
    # What counts for how much: the angles, the area on Earth, and the area on the shape for that on Earth
    one = np.ones(len(faces))
    angles, small, large = one, even * one, even * one

    def measured(ways, soft):
        at = ways[faces]
        stretches = np.einsum("fij,fik,fjk->f", form, at, at)
        area = (at[:, 0] * np.cross(at[:, 1] - at[:, 0], at[:, 2] - at[:, 0])).sum(1) / (2 * whole)
        kept = 0.5 * (area + np.hypot(area, soft)) if soft else area
        if kept.min() <= 0:
            return np.inf, at, stretches, area, kept
        total = (whole * (angles * stretches / kept + small * kept + large / kept)).sum() / 2
        return total + (spring * ((ways - aim) ** 2).sum(1)).sum() / 2, at, stretches, area, kept

    index = (2 * faces[:, :, None] + np.arange(2)).reshape(-1, 6)
    places = np.repeat(index, 6, 1).ravel(), np.tile(index, 6).ravel()
    for _ in range(steps):
        least = measured(ways, 1.0)[3].min()
        soft = 0.0 if least > 0 else 2 * max(-least, 1e-4)
        if land:
            _, at, stretches, area, _ = measured(ways, soft)
            angles, small, large = land(at.sum(1), stretches / area / 2, area)
        total, at, stretches, area, kept = measured(ways, soft)
        side = np.cross(ways, np.where(np.abs(ways[:, :1]) < 0.6, [[1.0, 0, 0]], [[0, 1.0, 0]]))
        side /= np.linalg.norm(side, axis=1)[:, None]
        axes = np.stack([side, np.cross(ways, side)], 1)
        mine = axes[faces]
        by_stretch = 2 * np.einsum("fcak,fcj,fjk->fca", mine, form, at).reshape(-1, 6)
        over = np.stack([np.cross(at[:, 1], at[:, 2]), np.cross(at[:, 2], at[:, 0]), np.cross(at[:, 0], at[:, 1])], 1)
        by_area = np.einsum("fcak,fck->fca", mine, over).reshape(-1, 6) / (2 * whole)[:, None]
        if soft:
            by_area *= (0.5 * (1 + area / np.hypot(area, soft)))[:, None]
        above = angles * stretches + large
        slope = whole[:, None] * ((angles / kept)[:, None] * by_stretch
                                  + (small - above / kept**2)[:, None] * by_area) / 2
        slope = np.bincount(index.ravel(), slope.ravel(), 2 * count)
        slope += (spring[:, None] * np.einsum("nak,nk->na", axes, ways - aim)).ravel()
        mixed = by_stretch[:, :, None] * by_area[:, None, :]
        bend = np.einsum("fij,fiak,fjbk->fiajb", form, mine, mine).reshape(-1, 6, 6) * (angles / kept)[:, None, None]
        bend += (above / kept**3)[:, None, None] * by_area[:, :, None] * by_area[:, None, :]
        bend -= 0.5 * (mixed + mixed.transpose(0, 2, 1)) * (angles / kept**2)[:, None, None]
        bend = sparse.coo_matrix(((whole[:, None, None] * bend).ravel(), places), shape=(2 * count,) * 2).tocsr()
        bend += sparse.diags(np.repeat(spring, 2))
        unit = sparse.diags(1 / np.sqrt(bend.diagonal()))
        step = -(unit @ solve(unit @ bend @ unit + 1e-9 * sparse.identity(2 * count), unit @ slope).real)
        far = 1.0
        while True:
            moved = ways + far * np.einsum("na,nak->nk", step.reshape(-1, 2), axes)
            moved /= np.linalg.norm(moved, axis=1)[:, None]
            less = total - measured(moved, soft)[0]
            if less > -1e-4 * far * (slope @ step) or far < 1e-6:
                break
            far *= 0.6
        if less > 0:
            ways = moved
        if not soft and less < 1e-5 * total:
            break
    return ways


def landed(points, faces, ways, pulls, folder):
    """evened()'s map moved on so that it's the land that keeps its angles and the open sea that gives them up: the sea
    looks the same however it's stretched. By turns (LAND), the land's sizes let go of more and more; then once more with
    the mesh made finer, whose points, triangles and ways are given back"""
    near = shore(folder)
    for turn, (even, at_sea, sea, pull) in enumerate(LAND + LAND[-1:]):
        if turn == len(LAND):
            points, faces, ways = finer(points, faces, ways)

        def asked(ways, warp, area, even=even, at_sea=at_sea, sea=sea):
            on = near(ways / np.linalg.norm(ways, axis=1)[:, None])
            # (land stretched the more counts the more, so that none is left far behind the rest)
            angles = sea ** (1 - on) * np.where(on > 0.8, np.clip(warp + np.sqrt(np.maximum(warp**2 - 1, 0)), 1, 8), 1)
            sizes, wanted = even**on * at_sea ** (1 - on), LAND_SIZE**on * SEA_SIZE ** (1 - on)
            return angles, sizes * wanted, sizes / wanted * np.clip(1 / (LARGE**2 * np.maximum(area, 1e-9)), 1, 1e3) ** 2

        ways = evened(points, faces, ways, even, pulls, pull, asked, 24)
    return points, faces, ways


def finer(points, faces, ways):
    """Each triangle cut in four and the surface rounded (Loop 1987), the ways along with it, but for those that would
    turn a triangle over: they stay, or are halfway"""
    count, one_way = len(points), sides(faces)
    pairs, index = np.unique(np.sort(one_way, 1), axis=0, return_inverse=True)
    index, across = index.ravel(), np.roll(faces, 1, 1).T.ravel()
    around = np.bincount(pairs.ravel(), minlength=count)
    share = (5 / 8 - (3 / 8 + np.cos(2 * np.pi / around) / 4) ** 2)[:, None]

    def rounded(values):
        middles, mean = 3 / 8 * values[pairs].sum(1), np.zeros_like(values)
        np.add.at(middles, index, values[across] / 8)
        for k in (0, 1):
            np.add.at(mean, pairs[:, k], values[pairs[:, 1 - k]])
        return np.concatenate([(1 - share) * values + share / around[:, None] * mean, middles])

    (a, b, c), (ab, bc, ca) = faces.T, count + index.reshape(3, -1)
    cut = np.stack([a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca], 1).reshape(-1, 3)
    moved, plain = rounded(ways), np.concatenate([ways, ways[pairs].sum(1) / 2])
    while True:
        at = moved[cut]
        over = (at[:, 0] * np.cross(at[:, 1], at[:, 2])).sum(1) < 0.3 * (
            plain[cut[:, 0]] * np.cross(plain[cut[:, 1]], plain[cut[:, 2]])).sum(1)
        back = np.unique(cut[over])
        if (moved[back] == plain[back]).all():
            return rounded(points), cut, moved / np.linalg.norm(moved, axis=1)[:, None]
        moved[back] = plain[back]


def shore(folder):
    """How near the land is (1: on it or within 150 km, 0: 700 km off or more) at ways from the Earth's center. The land:
    from the coast of tools/made_up_planet.py's folder, on a grid of 0.2 degrees, without islands under 2,000 km2"""
    with open(f"{folder}/coast.bin", "rb") as file:
        x0, y0, x1, y1 = np.fromfile(file, "<f4", 4 * int(np.fromfile(file, "<u4", 1)[0])).reshape(-1, 4).astype(float).T
    lats, land = 89.9 - 0.2 * np.arange(900), np.zeros((900, 1801), int)
    for row, lat in zip(land, lats):
        cut = (np.minimum(y0, y1) <= lat) & (np.maximum(y0, y1) > lat)
        x = x0[cut] + (lat - y0[cut]) / (y1[cut] - y0[cut]) * (x1[cut] - x0[cut])
        np.add.at(row, np.clip(np.ceil((x + 180) / 0.2 - 0.5).astype(int), 0, 1800), 1)
    parts, count = label(np.cumsum(land, axis=1)[:, :1800] % 2, np.ones((3, 3)))
    size = np.bincount(parts.ravel(), np.repeat(22.24**2 * np.cos(np.radians(lats)), 1800), count + 1)
    size[0] = 0
    i, j = np.nonzero(size[parts] > 2000)
    tree = cKDTree(outward(lats[i], 0.2 * j - 179.9).T)

    def near(ways):
        far = tree.query(ways, distance_upper_bound=0.11)[0]
        on = np.clip((700 - np.minimum(far, 1) * EARTH / 1e3) / 550, 0, 1)
        return on * on * (3 - 2 * on)

    return near


def warped(points, faces, ways, folder):
    """How far from keeping its angles the map is, printed; the number of triangles turned over"""
    ratio, turned = stretch(points, faces, ways)
    parts = [("the shape", areas(points, faces)[1])]
    if folder:
        middles = ways[faces].sum(1)
        on = shore(folder)(middles / np.linalg.norm(middles, axis=1)[:, None]) == 1
        parts.append(("the Earth's land and coasts", areas(ways, faces)[1] * on))
    order = np.argsort(ratio)
    for name, whole in parts:
        share = np.cumsum(whole[order]) / whole.sum()
        half, most = (ratio[order][np.searchsorted(share, q)] for q in (0.5, 0.95))
        print(f"evened: longest over shortest stretch {half:.2f} and {most:.2f} at 50 and 95% of {name}")
    print(f"{turned.sum()} faces turned over")
    return turned.sum()


def outward(lat, lon):
    """The way from the Earth's center to a latitude and longitude (degrees)"""
    lat, lon = np.radians([lat, lon])
    return np.array([np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), np.sin(lat)])


def turned(points, ways, front, place):
    """The ways turned so that the point nearest `front` is at place's latitude and longitude, the shape's up there
    turned from north by its roll (degrees)"""
    at = np.argmin(((points - front) ** 2).sum(1))
    near = np.argsort(((points - points[at]) ** 2).sum(1))[:40]
    slope = np.linalg.lstsq(points[near] - points[at], ways[near] - ways[at], rcond=None)[0]
    x = ways[at]
    up = slope[2] - x * (slope[2] @ x)
    up /= np.linalg.norm(up)
    out, (lat, lon, roll) = outward(*place[:2]), np.radians(place)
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


def write(path, ways, points, up, scale, creased, faces, voxel, flat=False):
    """The file the engine reads: a mesh of the shape's (meters, about its middle), for each point the way there from the
    Earth's center, the way up, the ground's scale and whether it's on a sharp edge (only a shape with flat faces has
    them), its triangles, and the air's field, `voxel` km coarse"""
    # The air's field: each voxel's distance off the shape (km), and the ground's scale nearest it (octaves), blurred:
    # out from an edge the nearest ground changes at once from one face's to the next's, and the glow was streaked
    step = voxel * 1e3
    low = points.min(0) - 1.2e6
    sizes = np.ceil((points.max(0) + 1.2e6 - low) / step).astype(int) + 1
    grid = np.stack(np.meshgrid(*[low[k] + step * np.arange(sizes[k]) for k in range(3)], indexing="ij"), -1)
    far, face, nearest = [np.asarray(x) for x in igl.signed_distance(
        grid.reshape(-1, 3), points, faces, sign_type=igl.SIGNED_DISTANCE_TYPE_FAST_WINDING_NUMBER)[:3]]
    if (points[faces[:, 0]] * np.cross(points[faces[:, 1]], points[faces[:, 2]])).sum() < 0:
        far = -far  # (its triangles face in: a shape inside out, the air's in the hollow)
    around = faces[face]
    share = 1 / np.maximum(np.linalg.norm(nearest[:, None] - points[around], axis=2), 1.0)
    octaves = (np.log2(scale)[around] * share).sum(1) / share.sum(1)
    octaves = gaussian_filter(octaves.reshape(sizes), 2.0, mode="nearest").ravel()
    field = np.stack([far.ravel() / 1e3, octaves], 1).astype("<f2").reshape(*sizes, 2).transpose(2, 1, 0, 3)

    with open(path, "wb") as out:
        out.write(b"ETSHAPE1" + struct.pack("<4I", len(points), len(faces), int(flat), 0))
        out.write(struct.pack("<3I", *sizes) + struct.pack("<4d", *low, step))
        for array, kind in ((ways, "<f8"), (points, "<f8"), (up, "<f4"), (scale, "<f4"), (creased, "u1"),
                            (faces, "<u4"), (field, "<f2")):
            out.write(np.ascontiguousarray(array).astype(kind).tobytes())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mesh")
    parser.add_argument("out")
    parser.add_argument("--flat", action="store_true")
    parser.add_argument("--turn", default="0,0,0")
    parser.add_argument("--front")
    parser.add_argument("--even", type=float, default=0.0)
    parser.add_argument("--pull", action="append", default=[])
    parser.add_argument("--land")
    parser.add_argument("--voxel", type=float, default=100.0)
    parser.add_argument("--most", type=float, default=100.0)
    options = parser.parse_args()
    if (options.pull or options.land) and not options.even:
        parser.error("--pull and --land: only with --even")
    if options.land and options.flat:
        parser.error("--land: not with --flat")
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
    if options.even:
        ways = spread(points, faces, ways)
    ways = turned(points, ways, front, numbers(options.turn))
    if options.even:
        pulls = [(p[:3] / drawn, outward(*p[3:])) for p in map(numbers, options.pull)]
        ways = evened(points, faces, ways, options.even, pulls)
        if not pulls:
            # (nothing held it: it may have turned on the way)
            ways = turned(points, ways, front, numbers(options.turn))
        if options.land:
            points, faces, ways = landed(points, faces, ways, pulls, options.land)
            normals = normals_of(points, faces)
            print(f"made finer: {len(points)} points, {len(faces)} triangles")
        over = warped(points, faces, ways, options.land)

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

    write(options.out, ways, points, up, scale, creased, faces, options.voxel, options.flat)
    order = np.argsort(scale)
    whole = np.cumsum(weights[order]) / weights.sum()
    at = [scale[order][np.searchsorted(whole, q)] for q in (0.05, 0.5, 0.95)]
    print(f"scale: {scale.min():.2f} at least, {at[0]:.2f}, {at[1]:.2f} and {at[2]:.2f} at 5, 50 and 95% of the "
          f"shape's area, {scale.max():.2f} at most; size {np.ptp(points, axis=0).round(-3) / 1e3} km")


if __name__ == "__main__":
    main()
