"""The Earth turned inside out, as a shape for an Earth map (docs/earth.md, "On other shapes"): a hollow ball of its size
with the ground on the inside, its mountains toward the middle, and the drone in the hollow.

    python3 tools/inverted_earth.py <out.shape> [--facing longitude] [--voxel km]

A globe looked at from its inside has its continents the wrong way round, and its towns' writing with them. So the Earth
is mirrored here first, and everything in the hollow is as it should be: north up, east to the right, every angle and size
the Earth's own, its scale 1 all over. --facing: the longitude straight ahead (+y) from the map's front.

Its triangles face in, which is how the engine knows (Shape::inside_out). Needs what tools/wrap_shape.py does.
"""

import argparse

import igl
import numpy as np

from wrap_shape import EARTH, write

# The ball's mesh: an icosahedron's faces cut in four this many times over, its points 110 to 130 km apart
CUTS = 6


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--facing", type=float, default=0.0)
    parser.add_argument("--voxel", type=float, default=200.0)
    options = parser.parse_args()

    ways, faces = ball()
    # A way's east is to the right of its longitude seen from the middle: x and y change places, which mirrors it
    lon = np.arctan2(ways[:, 1], ways[:, 0]) - np.radians(options.facing)
    level = np.hypot(ways[:, 0], ways[:, 1])
    points = EARTH * np.stack([level * np.sin(lon), level * np.cos(lon), ways[:, 2]], 1)
    write(options.out, ways, points, -points / EARTH, np.ones(len(points)), np.zeros(len(points), np.uint8), faces,
          options.voxel)
    print(f"{len(points)} points, {len(faces)} triangles")


def ball():
    """A ball's points (unit) and triangles, counterclockwise from outside"""
    golden = (1 + 5**0.5) / 2
    points = np.array([[a, b * golden, 0] for a in (-1, 1) for b in (-1, 1)], float)
    points = np.concatenate([np.roll(points, k, 1) for k in range(3)])
    # (its faces: the threes of its points that are all 2 apart)
    near = np.abs(np.linalg.norm(points[:, None] - points, axis=2) - 2) < 1e-9
    faces = np.array([[a, b, c] for a in range(12) for b in range(a) for c in range(b)
                      if near[a, b] and near[b, c] and near[c, a]])
    a, b, c = points[faces].transpose(1, 0, 2)
    inward = (a * np.cross(b, c)).sum(1) < 0
    faces[inward] = faces[inward][:, ::-1]
    for _ in range(CUTS):
        points, faces = igl.upsample(points, faces)
        points /= np.linalg.norm(points, axis=1)[:, None]
    return points, faces


if __name__ == "__main__":
    main()
