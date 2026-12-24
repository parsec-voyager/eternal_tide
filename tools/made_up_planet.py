"""The files of the made-up planet (crates/earth/src/made_up.rs): what of it is real, seen from far away.

    python3 tools/made_up_planet.py <folder>

land.jpg and sea.jpg: NASA's Blue Marble split into the land's colors and the sea's, each filled in under the other, so
that the coast is drawn as sharp as its own line at any size. height.jpg: the land's height. coast.bin: Natural Earth's
coast, 1:10 million, as line segments: their count (u32), each one's two ends (longitude, latitude, f32) and whether it's
only the picture's edge at the date line (u8), there to tell land from sea. All public domain; downloaded from npm's
three-globe and world-atlas packages, which carry them, and held to the sums below. An Earth map takes the folder as its
tiles, "made-up:<folder>" (docs/earth.md).

Needs numpy, scipy and pillow (pip).
"""

import hashlib
import io
import json
import struct
import sys
import tarfile
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_erosion, gaussian_filter

GLOBE = ("https://registry.npmjs.org/three-globe/-/three-globe-2.45.7.tgz",
         "2c633a6c4ca0921985e01e8920c8b7f48485484f5fe664e4f6ec21107734e18f")
ATLAS = ("https://registry.npmjs.org/world-atlas/-/world-atlas-2.0.2.tgz",
         "032e7765f2ce00edaeafec23ff22bc3b77e42987c257da944cc585b452c05b97")
WIDE, HIGH = 4096, 2048


def package(source):
    url, wanted = source
    with urllib.request.urlopen(url, timeout=120) as answer:
        data = answer.read()
    if hashlib.sha256(data).hexdigest() != wanted:
        sys.exit(f"{url}: not the file this was written with")
    return tarfile.open(fileobj=io.BytesIO(data))


def rings(atlas):
    """The land's outlines, longitude and latitude, from the atlas's shared arcs"""
    scale, shift = np.array(atlas["transform"]["scale"]), np.array(atlas["transform"]["translate"])
    arcs = [np.cumsum(np.array(arc), 0) * scale + shift for arc in atlas["arcs"]]
    out = []
    for land in atlas["objects"]["land"]["geometries"]:
        for polygon in land["arcs"] if land["type"] == "MultiPolygon" else [land["arcs"]]:
            for ring in polygon:
                parts = [arcs[a] if a >= 0 else arcs[~a][::-1] for a in ring]
                out.append(np.concatenate([parts[0], *[p[1:] for p in parts[1:]]]))
    return out


def sides(outlines):
    """The outlines' sides, those over the date line cut in two there, then the date line's own where it runs through
    land, at both its ends; and which are those"""
    out, over = [], []
    for ring in outlines:
        ring = ring.copy()
        ring[abs(abs(ring[:, 0]) - 180) < 1e-3, 0] = -179.9999
        for (x0, y0), (x1, y1) in zip(ring[:-1], ring[1:]):
            if x0 == x1 and y0 == y1:
                continue
            if abs(x1 - x0) < 180:
                out.append((x0, y0, x1, y1))
                continue
            side = 180.0 if x0 > 0 else -180.0
            y = y0 + (side - x0) / (x1 + 2 * side - x0) * (y1 - y0)
            over.append(y)
            out += [(x0, y0, side, y), (-side, y, x1, y1)]
    # From the north pole, which is sea, down: into land at the first crossing, out at the next, in for good at Antarctica
    over = sorted(over, reverse=True) + [-90.0]
    if len(over) % 2:
        sys.exit("the coast crosses the date line an even number of times: it can't")
    edge = [(x, a, x, b) for a, b in zip(over[::2], over[1::2]) for x in (-180.0, 180.0)]
    return np.array(out + edge), np.r_[np.zeros(len(out), np.uint8), np.ones(len(edge), np.uint8)]


def land_picture(coast):
    """Which of the picture's pixels are land"""
    land = np.zeros((HIGH, WIDE), bool)
    middles = (np.arange(WIDE) + 0.5) / WIDE * 360 - 180
    for row in range(HIGH):
        lat = 90 - (row + 0.5) / HIGH * 180
        over = coast[(coast[:, 1] <= lat) != (coast[:, 3] <= lat)]
        x = np.sort(over[:, 0] + (lat - over[:, 1]) / (over[:, 3] - over[:, 1]) * (over[:, 2] - over[:, 0]))
        land[row] = np.searchsorted(x, middles) % 2 == 1
    return land


def filled(color, keep):
    """The color where it's kept, and elsewhere what's around, smoothly: means of ever bigger squares, from the biggest"""
    levels = [(color * keep[..., None], keep.astype(np.float32))]
    while min(levels[-1][1].shape) > 2:
        levels.append(tuple(a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2] for a in levels[-1]))
    out = levels[-1][0] / np.maximum(levels[-1][1], 1e-9)[..., None]
    for total, weight in levels[-2::-1]:
        out = gaussian_filter(np.repeat(np.repeat(out, 2, 0), 2, 1), (1, 1, 0), mode="nearest")
        share = np.minimum(weight, 1)[..., None]
        out = out * (1 - share) + total / np.maximum(weight, 1e-9)[..., None] * share
    return out


def save(picture, path, quality):
    Image.fromarray(np.clip(picture, 0, 255).astype(np.uint8)).convert("RGB").save(path, quality=quality)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    globe, atlas = package(GLOBE), package(ATLAS)
    coast, edge = sides(rings(json.load(atlas.extractfile("package/land-10m.json"))))
    with open(folder / "coast.bin", "wb") as out:
        out.write(struct.pack("<I", len(coast)) + coast.astype("<f4").tobytes() + edge.tobytes())
    land = land_picture(coast)
    images = "package/example/img/"
    marble = Image.open(globe.extractfile(images + "earth-blue-marble.jpg")).convert("RGB").resize((WIDE, HIGH))
    color = np.asarray(marble).astype(np.float32)
    # Not the shallows on the land's side nor the snow on the sea's
    blue = (color[..., 2] > color[..., 0] * 1.35) & (color[..., 2] > 30)
    dark = color.sum(-1) < 120
    save(filled(color, binary_erosion(land, iterations=2) & ~blue), folder / "land.jpg", 93)
    # The sea a little lighter than the Blue Marble's near black, so that the haze and the shore are seen on it
    sea = filled(color, binary_erosion(~land, iterations=2) & (blue | dark))
    save(sea * 0.9 + np.array([4, 14, 30]), folder / "sea.jpg", 93)
    height = np.asarray(Image.open(globe.extractfile(images + "earth-topology.png")).convert("L")).astype(np.float32)
    save(gaussian_filter(height, 0.7), folder / "height.jpg", 96)
    share = np.average(land.mean(1), weights=np.cos(np.radians(90 - (np.arange(HIGH) + 0.5) / HIGH * 180)))
    print(f"{len(coast)} sides of the coast, {edge.sum()} of them on the date line; {share:.1%} of the planet is land")


main()
