"""The flat Earth of those who believe in it, as a shape for an Earth map (docs/earth.md, "On other shapes"): a disk with
the north pole at its middle and Antarctica all round its rim, the ice wall that keeps the sea in.

    python3 tools/flat_earth.py <out.shape> [--wall km] [--thick km] [--voxel km]

Their map is the azimuthal equidistant one (the United Nations' emblem has it too): every place as far from the north pole
as on Earth, in its own direction. So along a meridian the ground has its own size everywhere, and across it's stretched,
the more the further south: 1.6 times at the equator, 2.6 at Sydney, 5 at 60 degrees south. It doesn't keep angles, as
tools/wrap_shape.py's shapes do: that's how the flat Earth looks. Heights and the air go by the two stretches' mean.

At 80 degrees south the ice goes up in a wall (--wall: how high, 400 km, to be seen from space), over it and down the
disk's side (--thick: how thick it is, 2,000 km), and the last of it covers the underside, the south pole at its middle:
there's ground wherever one flies, all of it the Earth's. Seen from above, Greenwich's meridian points to the map's front.

Needs what tools/wrap_shape.py does.
"""

import argparse

import numpy as np
from scipy.ndimage import gaussian_filter1d

from wrap_shape import EARTH, areas, write

# The wall's foot, degrees from the north pole; how wide its inner face and its top are, and how round its edges, km
FOOT = 170.0
SLOPE, TOP, ROUND = 120.0, 350.0, 30.0
# How far apart the mesh's points are at most, km, on the disk and round the wall
APART = 160.0
# The last ten degrees of ice cover the wall and the underside, 20 times their size. Its heights, its air and the tiles'
# detail go by this many times at most: the wall in view asked for four times the tiles without it
MOST = 8.0


def outline(wall, thick):
    """The disk cut from its middle out, over the wall and back underneath: how far out, how high (km), and how far from
    the north pole that is on Earth (radians), finer where it bends"""
    foot = np.radians(FOOT) * EARTH / 1e3
    rim = foot + SLOPE + TOP
    corners = np.array([[0, 0], [foot, 0], [foot + SLOPE, wall], [rim, wall], [rim, -thick], [0, -thick]])
    lengths = np.linalg.norm(np.diff(corners, axis=0), axis=1)
    ends = np.concatenate([[0], np.cumsum(lengths)])
    step = 2.0
    along = np.arange(0, ends[-1], step)
    out, up = (np.interp(along, ends, corners[:, k]) for k in (0, 1))
    # (rounded where it isn't straight: the middles of both sides stay where they are)
    smooth = [gaussian_filter1d(x, ROUND / step, mode="nearest") for x in (out, up)]
    near = (along > ends[1] - 200) & (along < ends[-2] + 200)
    out, up = np.where(near, smooth[0], out), np.where(near, smooth[1], up)
    # Up to the wall's foot every place is as far out as on Earth; from there the same stretch all the way to the south pole
    from_pole = np.where(along < ends[1], along / EARTH * 1e3,
                         np.pi - np.radians(180 - FOOT) * (ends[-1] - along) / (ends[-1] - ends[1]))
    bend = np.hypot(np.gradient(np.gradient(out, step), step), np.gradient(np.gradient(up, step), step))
    apart = np.clip(0.35 / np.maximum(bend, 1e-9), 12.0, np.where(along < ends[-2] + 200, APART, 2 * APART))
    apart = np.minimum(apart, 12.0 + 0.5 * np.min(
        [np.abs(along - end) for end in ends[1:-1]], axis=0))
    rings = np.concatenate([[0], np.cumsum(step / apart)[:-1]])
    at = np.linspace(0, rings[-1], int(rings[-1]) + 2)[1:-1]
    return tuple(np.interp(at, rings, x) for x in (out, up, from_pole))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--wall", type=float, default=400.0)
    parser.add_argument("--thick", type=float, default=2000.0)
    parser.add_argument("--voxel", type=float, default=125.0)
    options = parser.parse_args()

    # Rings round the axis, from the north pole to the south pole, each with as many points as it's long
    points, ways, faces = [[0.0, 0.0, 0.0]], [[0.0, 0.0, 1.0]], []
    last, turns_last = np.array([0]), np.array([0.0])
    for ring, (out, up, from_pole) in enumerate(zip(*outline(options.wall, options.thick))):
        count = max(6, int(np.ceil(2 * np.pi * out / APART)))
        turns = (np.arange(count) + 0.5 * (ring % 2)) / count
        lon = 2 * np.pi * turns
        mine = len(points) + np.arange(count)
        points += np.stack([out * np.sin(lon), -out * np.cos(lon), np.full(count, up)], 1).tolist()
        ways += np.stack([np.sin(from_pole) * np.cos(lon), np.sin(from_pole) * np.sin(lon),
                          np.full(count, np.cos(from_pole))], 1).tolist()
        faces += between(last, turns_last, mine, turns)
        last, turns_last = mine, turns
    thick = options.thick
    faces += [[a, len(points), b] for a, b in zip(last, np.roll(last, -1))]
    points, ways = np.array(points + [[0.0, 0.0, -thick]]) * 1e3, np.array(ways + [[0.0, 0.0, -1.0]])
    faces = np.array(faces)

    corners = points[faces]
    up = np.zeros_like(points)
    for k in range(3):
        np.add.at(up, faces[:, k], np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]))
    up /= np.linalg.norm(up, axis=1)[:, None]
    scale = np.minimum(np.sqrt(areas(points, faces)[0] / (areas(ways, faces)[0] * EARTH**2)), MOST)
    turned = ((ways[faces[:, 0]] * np.cross(ways[faces[:, 1]], ways[faces[:, 2]])).sum(1) <= 0).sum()
    assert turned == 0, f"{turned} triangles turned over"
    write(options.out, ways, points, up, scale, np.zeros(len(points), np.uint8), faces, options.voxel)
    print(f"{len(points)} points, {len(faces)} triangles; scale {scale.min():.2f} at least, {scale.max():.2f} at most; "
          f"size {np.ptp(points, axis=0).round(-3) / 1e3} km")


def between(inner, turns_in, outer, turns_out):
    """The triangles between two rings of points, where round the axis each is (0 to 1): always the nearer next"""
    if len(inner) == 1:
        return [[inner[0], a, b] for a, b in zip(outer, np.roll(outer, -1))]
    made, i, j = [], 0, 0
    at = lambda turns, k: turns[k % len(turns)] + k // len(turns)  # noqa: E731
    while i < len(inner) or j < len(outer):
        a, b = inner[i % len(inner)], outer[j % len(outer)]
        if j < len(outer) and (i == len(inner) or at(turns_out, j + 1) <= at(turns_in, i + 1)):
            made.append([a, b, outer[(j + 1) % len(outer)]])
            j += 1
        else:
            made.append([a, b, inner[(i + 1) % len(inner)]])
            i += 1
    return made


if __name__ == "__main__":
    main()
